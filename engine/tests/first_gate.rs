mod common;
use common::*;
use serde_json::json;

const ID: &str = "first-page";
const PLAN: &str = "gdd/gates.yaml";
const PAGE: &str = "src/ui/page.txt";
const TEST: &str = "tests/first-page.sh";
const CONFIG: &str = "contract: gdd/2\nlevels:\n  fake:\n    light: model-a\n    standard: model-b\n    deep: model-c\n";

fn project(protection: &str) -> Repo {
    let r = Repo::new();
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.write(PLAN, &format!("{CONFIG}gates: []\n"));
    r.write("gdd/protected", protection);
    r.write("gdd/backlog.md", &BACKLOG.lines().filter(|l| !l.contains("standing-checks")).collect::<Vec<_>>().join("\n"));
    r.commit("Prepare the split plan");
    r
}

fn start(r: &Repo, planned: bool) -> [String; 2] {
    let files = sealed_brief(r, ID);
    let mut args = vec!["brief", ID, &files[0], &files[1]];
    if planned {
        args.extend(["--paths", PAGE]);
    }
    let brief = r.gdd(&args);
    assert_eq!(brief.code, 0, "{}", brief.out);
    assert!(brief.facts["setup_ahead"].is_null(), "{}", brief.out);
    assert!(r.log_lines(ID).last().unwrap()["alongside"].is_null());
    files
}

fn setup(r: &Repo) {
    let next = r.gdd(&["next", ID]);
    assert_eq!(next.facts["state"]["next"]["step"], "checks", "{}", next.out);
    assert!(next.has("set up") && next.has(PAGE), "{}", next.out);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    assert!(launch.facts["prompt"].as_str().unwrap().contains(PLAN));
    let config = format!("{CONFIG}gates:\n  - id: page\n    type: machine\n    looks_at: [{PAGE}]\n    command: sh {TEST}\n");
    r.commit_on(
        &format!("gdd-seal/{ID}"), None,
        &[(PLAN, &config), (TEST, "grep -qx 'new page' src/ui/page.txt || { echo 'expected new page'; exit 1; }\n")],
        "Set up the gate with the checks",
    );
}

fn approve(r: &Repo, files: &[String; 2], who: &str) {
    let approval = r.gdd(&["approve", ID, "--of", "brief", "--version", "1",
        "--who", who, "--where", "conversation", &files[0], &files[1], PLAN]);
    assert_eq!(approval.code, 0, "{}", approval.out);
    assert_eq!(approval.facts["next"], "build", "{}", approval.out);
}

fn build(r: &Repo, content: &str, from: Option<&str>) {
    r.commit_on(&format!("work/{ID}"), from, &[(PAGE, content)], "Build the page");
    let report = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
}

#[test]
fn a_split_plan_adds_its_first_gate_in_the_change_and_approves_it_with_the_brief() {
    let r = project("");
    let files = start(&r, true);
    setup(&r);
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    assert_eq!(checks.facts["next"], "ask", "{}", checks.out);
    let early = r.gdd(&["launch", ID, "build"]);
    assert_eq!(early.facts["refused"], "needs-approval", "{}", early.out);
    approve(&r, &files, "Mars");
    build(&r, "new page\n", Some(&format!("gdd-seal/{ID}")));
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(gates.facts["gates"].as_array().unwrap().iter().any(|g| g["gate"] == "page" && g["result"] == "pass"));
    assert!(r.log_lines("standing-checks").is_empty());
}

#[test]
fn a_first_gate_in_a_protected_zone_must_reject_a_planted_fault_and_pass_the_change() {
    let r = project("/src/ui/ @mars\n");
    let files = start(&r, true);
    let reading = r.report(ID, "reading", &review_text("pass", "red", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    setup(&r);
    let early = r.gdd(&["ship", ID, "--merge"]);
    assert_ne!(early.code, 0, "{}", early.out);
    let report = report_block("gdd-checks", "sealed");
    let missing = r.report(ID, "checks", &report, &[]);
    assert_eq!(missing.facts["refused"], "missing-proofs", "{}", missing.out);
    let reject = json!({"gate":"page","check":"rejects","command":format!("sh {TEST}"),"exit":1,
        "tail":"expected new page","failed":"expected new page","test":"page","wrong":"leave the old page","on":"wrong"});
    let pass = json!({"gate":"page","check":"passes","command":format!("sh {TEST}"),"exit":0,"tail":""});
    r.write("proofs.json", &json!([reject]).to_string());
    let proofs = r.path("proofs.json");
    let extra = ["--proofs", proofs.to_str().unwrap()];
    let missing = r.report(ID, "checks", &report, &extra);
    assert_eq!(missing.facts["refused"], "missing-proofs", "{}", missing.out);
    assert!(missing.has("passes proof"), "{}", missing.out);
    r.write("proofs.json", &json!([reject, pass]).to_string());
    let checks = r.report(ID, "checks", &report, &extra);
    assert_eq!(checks.code, 0, "{}", checks.out);
    approve(&r, &files, "@mars");
    build(&r, "wrong page\n", Some(&format!("gdd-seal/{ID}")));
    let failed = r.gdd(&["gates", ID]);
    assert_eq!(failed.code, 1, "{}", failed.out);
    assert!(failed.has("expected new page"), "{}", failed.out);
    let early = r.gdd(&["ship", ID, "--merge"]);
    assert_ne!(early.code, 0, "{}", early.out);
    build(&r, "new page\n", None);
    let passed = r.gdd(&["gates", ID]);
    assert_eq!(passed.code, 0, "{}", passed.out);
    let launch = r.gdd(&["launch", ID, "review"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    let ran = format!("```json\n[{{\"command\":\"sh {TEST}\",\"exit\":0,\"tail\":\"ok\"}}]\n```");
    let report = launch.with_reviewed(&review_text("pass", "red", &ran));
    let review = r.report(ID, "review", &report, &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    let shipped = r.gdd(&["ship", ID, "--merge"]);
    assert_eq!(shipped.code, 0, "{}", shipped.out);
    assert!(r.read(PLAN).contains("id: page"));
}

#[test]
fn a_gdd1_change_still_waits_for_standing_checks() {
    let r = Repo::new();
    r.write("gdd/backlog.md", &BACKLOG.replace("| done |", "| todo |"));
    let brief = r.gdd(&["brief", ID, "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    build(&r, "new page\n", Some("main"));
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.facts["refused"], "project-gates", "{}", gates.out);
    assert_eq!(gates.facts["instead"], "gdd next standing-checks");
}

#[test]
fn newly_touched_paths_go_to_the_checks_role_before_the_first_gate_run() {
    let r = project("");
    let files = start(&r, false);
    let seal = format!("gdd-seal/{ID}");
    r.commit_on(&seal, None, &[("tests/initial.sh", "true\n")], "Seal initial checks");
    let report = report_block("gdd-checks", "sealed");
    let checks = r.report(ID, "checks", &report, &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    build(&r, "new page\n", Some(&seal));
    let blocked = r.gdd(&["gates", ID]);
    assert_eq!(blocked.facts["refused"], "missing-gate", "{}", blocked.out);
    assert!(blocked.facts["instead"].as_str().unwrap().starts_with("gdd launch first-page checks"));
    setup(&r);
    let checks = r.report(ID, "checks", &report, &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    approve(&r, &files, "Mars");
    r.merge_into(&format!("work/{ID}"), &[&seal]);
    let built = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(gates.facts["gates"].as_array().unwrap().iter().any(|g| g["gate"] == "page" && g["result"] == "pass"));
}
