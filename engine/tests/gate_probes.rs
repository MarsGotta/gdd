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
    assert_eq!(probe.facts["gates"][0]["gate"], "seal");
    assert_eq!(probe.facts["gates"][1]["gate"], "slow");
    assert_eq!(probe.facts["gates"].as_array().unwrap().len(), 2);
    assert_eq!(r.read(LOG), before);
    assert_eq!(passes_used(&r), used);
    assert!(!probe.has("wrote the gates step"), "{}", probe.out);

    let journal = r.read("gdd/log/probe.engine.jsonl");
    let entry = journal.lines().map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|entry| entry["probe"] == "slow").unwrap();
    assert_eq!(entry["gates"], probe.facts["gates"]);
    assert_eq!(entry["gates"][1]["result"], "pass");
    assert!(entry["gates"][1]["seconds"].is_number());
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
    assert_eq!(probe.facts["gates"][1]["result"], "fail");
    assert_eq!(probe.facts["gates"][1]["exit"], 7);
    assert_eq!(r.read(LOG), before);
    let journal = r.read("gdd/log/probe.engine.jsonl");
    let entry: Value = serde_json::from_str(journal.lines().last().unwrap()).unwrap();
    assert_eq!(entry["gates"][1]["result"], "fail");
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
    assert_eq!(probe.facts["gates"].as_array().unwrap().len(), 1);
    assert_eq!(probe.facts["gates"][0]["gate"], "seal");
    assert_eq!(probe.facts["gates"][0]["result"], "fail");
    assert_eq!(probe.facts["skipped"], json!([{"gate": "slow", "why": "seal failed first"}]));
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

fn with_hidden(location: Option<&str>) -> String {
    let hidden = location.map_or(String::new(), |location| format!("hidden: {location}\n"));
    BLUEPRINT.replace("guarantee: rule\n", &format!("guarantee: rule\n{hidden}"))
        .replace("  - id: review\n", "  - id: hidden\n    type: machine\n    command: 'echo hidden ran'\n    on: [touch, schedule, after-ship]\n  - id: review\n")
        .replace("tests, slow, review", "tests, slow, hidden, review")
}

#[test]
fn a_launched_role_probes_the_row_without_spending_a_pass_or_running_hidden() {
    let bp = with_hidden(None).replace("the Agent tool, with its model field", "sh probe-row.sh <model>");
    let r = Repo::with(&bp);
    let captured = r.dir.path().join("probe.json");
    let report = report_block("gdd-build", "done");
    r.write("probe-row.sh", &format!(
        "set -eu\ncp {LOG} '{captured}.before'\n'{BIN}' gates {ID} --only > '{captured}'\ncmp {LOG} '{captured}.before'\ncat <<'REPORT'\n{report}\nREPORT\n",
        captured = captured.display(),
    ));
    r.commit("Install the fake build role");
    brief_and_commit(&r, &[(PAGE, "new page\n")]);
    let before = r.read(LOG);
    let used = passes_used(&r);

    let denied = r.gdd_env(&["gates", ID, "--only", "hidden"], &[("GDD_AUTOMATION", "role")]);
    assert_eq!(denied.facts["refused"], "hidden-gate", "{}", denied.out);
    assert!(denied.facts["why"].as_str().unwrap().contains("judgment"), "{}", denied.out);
    assert!(denied.facts["instead"].as_str().unwrap().contains("gdd gates probe"), "{}", denied.out);

    assert_eq!(r.read(LOG), before);
    let build = r.gdd(&["launch", ID, "build", "--run"]);
    assert_eq!(build.code, 0, "{}", build.out);
    let output = std::fs::read_to_string(captured).unwrap();
    let row: Value = serde_json::from_str(output.lines().last().unwrap().strip_prefix("gdd ").unwrap()).unwrap();
    let ids: Vec<_> = row["gates"].as_array().unwrap().iter().map(|gate| &gate["gate"]).collect();
    assert_eq!(ids, ["seal", "tests", "slow"], "{output}");
    assert_eq!(passes_used(&r), used);

    let list = r.gdd(&["gates", ID, "--list"]);
    assert_eq!(list.code, 0, "{}", list.out);
    assert!(!list.out.contains("hidden"), "{}", list.out);
    for flag in ["--schedule", "--whole", "--after-ship"] {
        let run = r.gdd(&["gates", flag]);
        assert!(!run.facts["gates"].as_array().unwrap().iter().any(|gate| gate["gate"] == "hidden"), "{}", run.out);
    }
    let judge = r.gdd(&["gates", ID]);
    assert_eq!(judge.code, 0, "{}", judge.out);
    assert!(judge.facts["gates"].as_array().unwrap().iter().any(|gate| gate["gate"] == "hidden"), "{}", judge.out);
}

#[test]
fn a_trusted_change_can_be_judged_without_hidden_examples() {
    let r = Repo::with(&with_hidden(Some("judge-only")).replace("guarantee: rule", "guarantee: platform"));
    brief_and_commit(&r, &[(PAGE, "new page\n")]);
    let build = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(!run.facts["gates"].as_array().unwrap().iter().any(|gate| gate["gate"] == "hidden"), "{}", run.out);
}

#[test]
fn a_judgment_requires_hidden_examples_outside_the_builders_repository() {
    let examples = Repo::new();
    let location = format!("{:?}", examples.root.to_string_lossy());
    examples.git(&["rm", "-rf", "."]);
    examples.write("hidden.txt", "a private example\n");
    examples.commit("Keep only the hidden examples");
    let hash = examples.git(&["rev-parse", "HEAD"]);
    examples.git(&["rm", "hidden.txt"]);
    let empty = examples.commit("Remove the example");
    let missing = "d".repeat(40);
    for (hidden, exposure, expected) in [
        (&hash, "commit", "hidden-examples-visible"),
        (&hash, "blob", "hidden-examples-visible"),
        (&hash, "path", "hidden-examples-visible"),
        (&empty, "none", "hidden-examples-missing"),
        (&missing, "none", "hidden-examples-missing"),
        (&hash, "none", ""),
    ] {
        let r = Repo::with(&with_hidden(Some(&location)));
        if exposure == "commit" {
            r.git(&["fetch", "--no-tags", examples.root.to_str().unwrap(), &hash]);
        } else if exposure == "blob" {
            r.write("local.txt", "a private example\n");
            r.git(&["hash-object", "-w", "local.txt"]);
            std::fs::remove_file(r.path("local.txt")).unwrap();
        }
        prepare_hidden_judgment(&r, hidden, exposure == "path");
        let run = r.gdd(&["gates", ID]);
        if expected.is_empty() {
            assert_eq!(run.code, 0, "{}", run.out);
        } else {
            assert_eq!(run.facts["refused"], expected, "{exposure}: {}", run.out);
            assert!(run.facts["instead"].is_string(), "{}", run.out);
        }
    }
}

fn prepare_hidden_judgment(r: &Repo, hidden: &str, visible_path: bool) {
    let brief = r.gdd(&["brief", ID, "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on("gdd-seal/probe", Some("main"), &[("tests/probe.sh", "exit 0\n")], "Seal a visible check");
    let report = report_block("gdd-checks", "sealed")
        .replace("caught: none", &format!("caught: none\nhidden: {hidden}"));
    let checks = r.report(ID, "checks", &report, &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    let mut files = vec![(PAGE, "new page\n")];
    if visible_path {
        files.push(("hidden.txt", "even different content is visible\n"));
    }
    r.commit_on("work/probe", Some("gdd-seal/probe"), &files, "Change the page");
    let build = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
}

#[test]
fn a_handwritten_checks_event_cannot_supply_the_hidden_commit() {
    let examples = Repo::new();
    examples.git(&["rm", "-rf", "."]);
    examples.write("example.txt", "a private example\n");
    let hash = examples.commit("Keep the hidden example");
    let location = format!("{:?}", examples.root.to_string_lossy());
    let r = Repo::with(&with_hidden(Some(&location)));
    prepare_hidden_judgment(&r, &hash, false);

    let mut handwritten = r.log_lines(ID).into_iter().find(|line| line["step"] == "checks").unwrap();
    handwritten["seal"]["hidden"] = "d".repeat(40).into();
    r.write(LOG, &format!("{}{handwritten}\n", r.read(LOG)));
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.facts["gates"].as_array().unwrap().iter().any(|gate| gate["gate"] == "hidden"));
}

#[test]
fn a_tidy_with_no_sealed_checks_skips_hidden_examples() {
    for guarantee in ["rule", "platform"] {
        let r = Repo::with(&with_hidden(Some("judge-only")).replace("guarantee: rule", &format!("guarantee: {guarantee}")));
        let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        r.commit_on("work/probe", Some("main"), &[(PAGE, "new page\n")], "Tidy the page");
        let build = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
        assert_eq!(build.code, 0, "{}", build.out);
        let judge = r.gdd(&["gates", ID]);
        assert_eq!(judge.code, 0, "{}", judge.out);
        assert!(!judge.facts["gates"].as_array().unwrap().iter().any(|gate| gate["gate"] == "hidden"));
    }
}
