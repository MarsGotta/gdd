mod common;
use common::*;
use serde_json::{Value, json};

const ID: &str = "probe";
const PAGE: &str = "src/ui/page.txt";
const LOG: &str = "gdd/log/probe.jsonl";

fn brief_and_commit(r: &Repo, files: &[(&str, &str)]) -> String {
    let b = r.gdd(&["brief", ID, "--paths", PAGE]);
    assert_eq!(b.code, 0, "{}", b.out);
    r.commit_on("work/probe", Some("main"), files, "Change the page")
}

fn passes_used(r: &Repo) -> Value {
    r.gdd(&["limits", ID]).facts["caps"]["runs before the review"]["used"].clone()
}

#[test]
fn probing_a_before_review_check_leaves_the_pass_available() {
    let r = Repo::new();
    let head = brief_and_commit(&r, &[(PAGE, "new page\n")]);
    let build = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let before = r.read(LOG);
    let used = passes_used(&r);
    assert_eq!(used, 0.0);

    let probe = r.gdd(&["gates", ID, "--only", "slow"]);
    assert_eq!(probe.code, 0, "{}", probe.out);
    assert!(probe.has("probe of slow") && probe.has("To judge the change, run gdd gates probe"), "{}", probe.out);
    assert_eq!(probe.facts["head"], head);
    assert_eq!(probe.facts["checks"][0]["check"], "seal");
    assert_eq!(probe.facts["checks"][1]["check"], "slow");
    assert_eq!(probe.facts["checks"].as_array().unwrap().len(), 2);
    assert_eq!(r.read(LOG), before);
    assert_eq!(passes_used(&r), used);
    assert!(!probe.has("wrote the gates step"), "{}", probe.out);

    let journal = r.read("gdd/log/probe.engine.jsonl");
    let entry = journal.lines().map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|entry| entry["probe"] == "slow").unwrap();
    assert_eq!(entry["checks"], probe.facts["checks"]);
    assert_eq!(entry["checks"][1]["result"], "pass");
    assert!(entry["checks"][1]["seconds"].is_number());
    assert!(entry.get("wrote").is_none());

    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(passes_used(&r), 1.0);
    assert_eq!(r.log_lines(ID).iter().filter(|event| event["step"] == "gates").count(), 1);
}

#[test]
fn a_probe_reports_failure_even_if_the_check_would_be_skipped() {
    let bp = BLUEPRINT.replace(
        "    command: sh -c 'echo the slow check ran'\n    runs: before review\n    when: [':(glob)src/ui/**']",
        "    command: sh -c 'echo it failed; exit 7'\n    runs: before review\n    state: reports\n    when: [':(glob)src/core/**']",
    );
    let r = Repo::with(&bp);
    brief_and_commit(&r, &[(PAGE, "new page\n")]);
    let before = r.read(LOG);
    let probe = r.gdd(&["gates", ID, "--only", "slow"]);
    assert_eq!(probe.code, 1, "{}", probe.out);
    assert!(probe.has("would skip slow") && probe.has("it failed"), "{}", probe.out);
    assert_eq!(probe.facts["checks"][1]["result"], "fail");
    assert_eq!(probe.facts["checks"][1]["exit"], 7);
    assert_eq!(r.read(LOG), before);
    let journal = r.read("gdd/log/probe.engine.jsonl");
    let entry: Value = serde_json::from_str(journal.lines().last().unwrap()).unwrap();
    assert_eq!(entry["checks"][1]["result"], "fail");
}

#[test]
fn a_broken_seal_stops_the_probe_before_install_or_the_requested_check() {
    let bp = BLUEPRINT.replace("limits:\n  lines_per_change", "install: touch ready\nlimits:\n  lines_per_change");
    let r = Repo::with(&bp);
    brief_and_commit(&r, &[(PAGE, "new page\n"), ("AGENTS.md", "# Changed\n")]);
    let before = r.read(LOG);
    let probe = r.gdd(&["gates", ID, "--only", "slow"]);
    assert_eq!(probe.code, 1, "{}", probe.out);
    assert!(probe.has("the seal failed"), "{}", probe.out);
    assert_eq!(probe.facts["checks"].as_array().unwrap().len(), 1);
    assert_eq!(probe.facts["checks"][0]["check"], "seal");
    assert_eq!(probe.facts["checks"][0]["result"], "fail");
    assert_eq!(probe.facts["skipped"], json!([{"check": "slow", "why": "seal failed first"}]));
    assert!(!probe.err.contains("install    started"), "{}", probe.err);
    assert!(!probe.err.contains("slow       started"), "{}", probe.err);
    assert_eq!(r.read(LOG), before);
}

#[test]
fn an_unknown_probe_names_the_available_machine_checks() {
    let r = Repo::new();
    brief_and_commit(&r, &[(PAGE, "new page\n")]);
    let probe = r.gdd(&["gates", ID, "--only", "absent"]);
    assert_ne!(probe.code, 0, "{}", probe.out);
    assert!(probe.facts["why"].as_str().unwrap().contains("absent"), "{}", probe.out);
    assert!(probe.facts["instead"].as_str().unwrap().contains("seal, tests, slow"), "{}", probe.out);
}
