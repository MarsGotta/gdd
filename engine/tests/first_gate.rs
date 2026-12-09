mod common;
use common::*;
use serde_json::{Value, json};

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

fn approve_plan_without_context(r: &Repo) {
    let research = r.gdd(&["step", "blueprint", "research", "--none", "No references supplied"]);
    assert_eq!(research.code, 0, "{}", research.out);
    let plan = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Mars",
        "--where", "conversation", PLAN, "gdd/protected"]);
    assert_eq!(plan.code, 0, "{}", plan.out);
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
    let reference = if r.log_lines(ID).iter().any(|entry| entry["nature"] == "tidy") {
        format!("irreversible:{PAGE}")
    } else {
        format!("scenario:{ID}-1")
    };
    let before = r.read(PLAN).replace("gates: []\n", "gates:\n");
    let config = format!("{before}  - id: page\n    type: machine\n    scope: piece\n    why: {reference}\n    looks_at: [{PAGE}]\n    command: sh {TEST}\n");
    r.commit_on(
        &format!("gdd-seal/{ID}"), None,
        &[(PLAN, &config), (TEST, "grep -qx 'new page' src/ui/page.txt || { echo 'expected new page'; exit 1; }\n")],
        "Set up the gate with the checks",
    );
}

fn reject_proof() -> serde_json::Value {
    json!({"gate":"page","check":"rejects","command":format!("sh {TEST}"),"exit":1,
        "tail":"expected new page","failed":"expected new page","test":"page","wrong":"leave the old page",
        "scenario":format!("{ID}-1"),"example":format!("{TEST}:1")})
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
fn a_named_gate_tool_is_protected_and_its_edit_fails_the_seal() {
    const TOOL: &str = "tests/gate tool.sh";
    for cmd in [
        format!("    command: sh './{TOOL}' && true"),
        format!("    command: 'true'\n    run_whole: sh './{TOOL}'"),
        format!("    command: some-tool --config='./{TOOL}'"),
    ] {
        let r = Repo::with(&BLUEPRINT.replace("    command: sh tests/run.sh", &cmd));
        r.write(TOOL, "exit 1\n");
        r.commit("Add the gate tool");
        let b = r.gdd(&["brief", ID, "--paths", PAGE]);
        assert_eq!(b.code, 0, "{}", b.out);
        r.write(TOOL, "exit 0\n");
        let seal = r.gdd(&["seal", ID, TOOL]);
        assert_eq!(seal.facts["refused"], "needs-approval", "{}", seal.out);
        r.write(TOOL, "exit 1\n");
        r.commit_on(&format!("work/{ID}"), Some("main"), &[(PAGE, "new page\n"), (TOOL, "exit 0\n")],
            "Change the page and its gate tool");
        let report = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
        assert_eq!(report.code, 0, "{}", report.out);
        let color = r.gdd(&["color", ID]);
        assert_eq!(color.facts["floor"], "red", "{}", color.out);
        assert!(color.has("judges a gate") && color.has(TOOL), "{}", color.out);
        let gates = r.gdd(&["gates", ID]);
        assert_eq!(gates.facts["gates"][0]["gate"], "seal", "{}", gates.out);
        assert_eq!(gates.facts["gates"][0]["result"], "fail", "{}", gates.out);
    }
}

#[test]
fn a_split_plan_adds_its_first_gate_in_the_change_and_approves_it_with_the_brief() {
    let r = project("");
    approve_plan_without_context(&r);
    let files = start(&r, true);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    setup(&r);
    r.write("proofs.json", &json!([reject_proof()]).to_string());
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    assert_eq!(checks.facts["next"], "ask", "{}", checks.out);
    let question = r.gdd(&["next", ID]);
    assert!(question.has("gates: page looks at what it touches"), "{}", question.out);
    let early = r.gdd(&["launch", ID, "build"]);
    assert_eq!(early.facts["refused"], "needs-approval", "{}", early.out);
    let approve_gate = || r.gdd(&["approve", ID, "--of", "brief", "--version", "1",
        "--who", "Mars", "--where", "conversation", &files[0], &files[1], PLAN]);
    let unasked = approve_gate();
    assert_eq!(unasked.facts["refused"], "context-unasked", "{}", unasked.out);
    assert!(unasked.has(&format!("gdd ask {ID} --of context")), "{}", unasked.out);
    let ask = r.gdd(&["ask", ID, "--of", "brief", "Do you approve the brief and gate?"]);
    assert_eq!(ask.facts["refused"], "context-unasked", "{}", ask.out);
    let context = r.gdd(&["ask", ID, "--of", "context", "Is there a design for the gate to read?"]);
    assert_eq!(context.code, 0, "{}", context.out);
    let waiting = approve_gate();
    assert_eq!(waiting.facts["refused"], "needs-person", "{}", waiting.out);
    assert!(waiting.has(&format!("gdd answer {ID}")), "{}", waiting.out);
    assert_eq!(r.gdd(&["answer", ID, "There is no design yet."]).code, 0);
    assert_eq!(r.gdd(&["next"]).facts["context_answer"], "There is no design yet.");
    approve(&r, &files, "Mars");
    build(&r, "new page\n", Some(&format!("gdd-seal/{ID}")));
    let listed = r.gdd(&["gates", ID, "--list"]);
    assert_eq!(listed.code, 0, "{}", listed.out);
    let plan: Vec<serde_json::Value> = serde_json::from_str(&listed.out).unwrap();
    let seal = plan.iter().find(|gate| gate["id"] == "seal").unwrap();
    assert!(seal["command"].as_str().unwrap().contains(&format!(":(literal){TEST}")), "{}", listed.out);
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(!gates.has("an edit nobody committed"), "{}", gates.out);
    assert!(gates.facts["gates"].as_array().unwrap().iter().any(|g| g["gate"] == "page" && g["result"] == "pass"));
    assert!(r.log_lines("standing-checks").is_empty());
}

#[test]
fn a_first_gate_in_a_protected_zone_must_reject_a_planted_fault_and_pass_the_change() {
    protected_first_gate(true);
}

#[test]
fn the_first_new_change_without_the_floor_is_refused_at_ship() {
    protected_first_gate(false);
}

fn protected_first_gate(floor: bool) {
    let r = project("/src/ui/ @mars\n");
    if floor {
        r.write(PLAN, &format!("{CONFIG}gates:\n  - {{id: boundaries, type: machine, command: 'true', scope: form, why: floor}}\n  - {{id: startup, type: machine, command: 'sh tests/start.sh', scope: whole, why: floor}}\n"));
        r.write("tests/start.sh", &format!("test -s {PAGE}\n"));
        r.commit("Prepare the form and start gates");
    }
    // Older plans recorded this answer in Prepare. Approving the new gate reuses it.
    r.context_answered();
    // This fixture supplies evidence as well, so failures isolate the ship's approval.
    let proof = json!({"what":"protected paths","commit":r.git(&["rev-parse", "HEAD"]),
        "result":"the paths match","command":"gdd zones","output":"gdd/protected"}).to_string();
    let plan = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "@mars",
        "--where", "conversation", "--proof", &proof, PLAN, "gdd/protected"]);
    assert_eq!(plan.code, 0, "{}", plan.out);
    r.git(&["add", "-f", "gdd/log/blueprint.jsonl", "gdd/log/blueprint.engine.jsonl"]);
    r.commit("Approve the plan before adding a gate");
    let files = start(&r, true);
    let approval = r.gdd(&["approve", ID, "--of", "brief", "--version", "1",
        "--who", "@mars", "--where", "conversation", &files[0], &files[1]]);
    assert_eq!(approval.facts["next"], "checks", "{}", approval.out);
    setup(&r);
    let early = r.gdd(&["ship", ID, "--merge"]);
    assert_ne!(early.code, 0, "{}", early.out);
    let report = report_block("gdd-checks", "sealed");
    let missing = r.report(ID, "checks", &report, &[]);
    assert_eq!(missing.facts["refused"], "missing-proofs", "{}", missing.out);
    // A run on the base that names the expectation it failed on: no throwaway product, no pass.
    let mut unnamed = reject_proof();
    unnamed.as_object_mut().unwrap().remove("failed");
    r.write("proofs.json", &json!([unnamed]).to_string());
    let proofs = r.path("proofs.json");
    let extra = ["--proofs", proofs.to_str().unwrap()];
    let missing = r.report(ID, "checks", &report, &extra);
    assert_eq!(missing.facts["refused"], "missing-proofs", "{}", missing.out);
    assert!(missing.has("the one for page page has none"), "{}", missing.out);
    r.write("proofs.json", &json!([reject_proof()]).to_string());
    let checks = r.report(ID, "checks", &report, &extra);
    assert_eq!(checks.code, 0, "{}", checks.out);
    let question = r.gdd(&["ask", ID, "--of", "brief", "Do you approve the gate with the brief?"]);
    assert_eq!(question.code, 0, "{}", question.out);
    approve(&r, &files, "mars");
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
    // The reviewer breaks the real build for the new gate and its test before it passes.
    let unplanted = r.report(ID, "review", &report, &[]);
    assert_eq!(unplanted.facts["refused"], "unbacked-pass", "{}", unplanted.out);
    assert!(unplanted.has("no planted fault for page under page"), "{}", unplanted.out);
    let review = r.report(ID, "review", &report, &["--proofs", &planted_faults(&r, ID)]);
    assert_eq!(review.code, 0, "{}", review.out);
    let question = r.gdd(&["ask", ID, "--of", "change", "Does the new page pass your review?"]);
    assert_eq!(question.code, 0, "{}", question.out);
    let line = question.facts["line"].as_u64().unwrap().to_string();
    let approval = r.gdd(&["approve", ID, "--of", "change", "--ask", &line, "--who", "@mars", "--where", "conversation"]);
    assert_eq!(approval.code, 0, "{}", approval.out);
    if !floor {
        for args in [vec!["ship", ID, "--bookkeeping"], vec!["ship", ID, "--merge"], vec!["ship", ID, "--done", "main"]] {
            let refused = r.gdd(&args);
            assert_eq!(refused.facts["refused"], "missing-floor", "{}", refused.out);
            assert!(refused.has("gdd launch first-page checks"), "{}", refused.out);
        }
        return;
    }
    let shipped = r.gdd(&["ship", ID, "--merge"]);
    assert_eq!(shipped.code, 0, "{}", shipped.out);
    assert!(r.read(PLAN).contains("id: page"));
    let approval = r.log_lines("blueprint").pop().unwrap();
    let source = &approval["brief_approval"];
    assert_eq!(source["change"], ID);
    assert_eq!(approval["who"], "mars");
    let brief = &r.log_lines(ID)[source["line"].as_u64().unwrap() as usize - 1];
    assert_eq!(brief["of"], "brief");
    assert_eq!(approval["files"][PLAN], brief["files"][PLAN]);
    let next = r.gdd(&["brief", "another-change", "--nature", "tidy"]);
    assert_eq!(next.code, 0, "{}", next.out);
    let verify = r.gdd(&["verify"]);
    assert_eq!(verify.code, 0, "{}", verify.out);
    let journal = r.read("gdd/log/blueprint.engine.jsonl");
    let mut calls = journal.lines().map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap());
    assert!(calls.any(|call| call["plan_approval"] == approval));
    r.write(PLAN, &format!("{}\nlimits: {{rounds_per_change: 999}}\n", r.read(PLAN)));
    let blocked = r.gdd(&["brief", "unapproved-plan", "--nature", "tidy"]);
    assert_eq!(blocked.facts["refused"], "needs-approval", "{}", blocked.out);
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
fn newly_touched_paths_do_not_force_a_new_gate() {
    let r = project("");
    let brief = r.gdd(&["brief", ID, "--nature", "tidy"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    build(&r, "new page\n", Some("main"));
    let judged = r.gdd(&["gates", ID]);
    assert_eq!(judged.code, 0, "{}", judged.out);
    assert_eq!(judged.facts["result"], "crossed no gate", "{}", judged.out);
    assert_eq!(judged.facts["next"], "review", "{}", judged.out);
}

#[test]
fn the_first_checks_launch_names_the_gate_gap_and_rejects_an_unknown_gate() {
    let r = project("");
    approve_plan_without_context(&r);
    start(&r, false);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    let early = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(early.facts["refused"], "before-checks-unasked", "{}", early.out);
    assert!(early.has(&format!("gdd ask {ID} --of before-checks")), "{}", early.out);
    assert_eq!(r.gdd(&["ask", ID, "--of", "before-checks", "What should the gate read?"]).code, 0);
    let waiting = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(waiting.facts["refused"], "needs-person", "{}", waiting.out);
    assert!(waiting.has(&format!("gdd answer {ID}")), "{}", waiting.out);
    let answer = "Use the catalogue design in gdd/context/catalogue.md.";
    assert_eq!(r.gdd(&["answer", ID, answer]).code, 0);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    r.commit_on(&format!("gdd-seal/{ID}"), None, &[(TEST, "exit 1\n")], "Seal the check");
    r.write("proofs.json", &json!([{
        "gate":"missing","check":"rejects","scenario":format!("{ID}-1"),"test":"page",
        "wrong":"leave the old page","example":format!("{TEST}:1"),"command":format!("sh {TEST}"),"exit":1,"tail":"expected page"
    }]).to_string());
    let refused = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(refused.facts["refused"], "bad-proofs", "{}", refused.out);
    assert!(refused.has("missing"), "{}", refused.out);
    assert!(launch.facts["prompt"].as_str().unwrap().contains(answer), "{}", launch.out);
    assert!(launch.has("add a touch gate"), "{}", launch.out);
}

#[test]
fn earlier_gate_context_is_reused_before_checks() {
    for log in ["blueprint", ID] {
        let r = project("");
        approve_plan_without_context(&r);
        let words = "Use the reference already in the plan.";
        let asked = r.gdd(&["ask", log, "--of", "context", "What should the gate read?"]);
        assert_eq!(asked.code, 0, "{}", asked.out);
        let answer = r.gdd(&["answer", log, words]);
        assert_eq!(answer.code, 0, "{}", answer.out);
        start(&r, true);
        let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
        assert_eq!(reading.code, 0, "{}", reading.out);
        let next = r.gdd(&["next", ID]);
        assert_eq!(next.facts["state"]["next"]["step"], "checks", "{log}: {}", next.out);
        let launch = r.gdd(&["launch", ID, "checks"]);
        assert_eq!(launch.code, 0, "{log}: {}", launch.out);
        assert!(launch.facts["prompt"].as_str().unwrap().contains(words));
    }
}

#[test]
fn approval_of_the_red_brief_covers_its_assumed_rule() {
    let r = project("/src/ui/ @mars\n");
    r.write(PLAN, &format!("{CONFIG}gates:\n  - {{id: form, type: machine, command: 'true', scope: form, why: floor}}\n  - {{id: start, type: machine, command: 'true', scope: whole, why: floor}}\n"));
    r.commit("Prepare the floor");
    approve_plan_without_context(&r);
    let brief = brief_md(&r, ID);
    let feature = format!("features/{ID}.feature");
    r.write(&feature, &ok_feature(ID).replace("  Rule: The app reports its status", "  @assumed\n  Rule: Allow at most the stock"));
    let sealed = r.gdd(&["seal", ID, &brief, &feature]);
    assert_eq!(sealed.code, 0, "{}", sealed.out);
    let recorded = r.gdd(&["brief", ID, &brief, &feature, "--paths", PAGE]);
    assert_eq!(recorded.code, 0, "{}", recorded.out);
    assert!(recorded.has("yours: Allow at most the stock"), "{}", recorded.out);
    let approval = r.gdd(&["approve", ID, "--of", "brief", "--who", "mars", "--where", "conversation", &brief, &feature]);
    assert_eq!(approval.code, 0, "{}", approval.out);
    assert_eq!(approval.facts["next"], "checks", "{}", approval.out);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    let repeat = r.gdd(&["ask", ID, "--of", "before-checks", "Do you accept the proposed limit?"]);
    assert_eq!(repeat.facts["refused"], "no-question", "{}", repeat.out);
}

#[test]
fn one_yellow_brief_question_covers_proposed_values_and_new_gate_context() {
    let r = project("");
    approve_plan_without_context(&r);
    let brief = brief_md(&r, ID);
    let feature = format!("features/{ID}.feature");
    let proposed = ok_feature(ID)
        .replace("  Rule: The app reports its status", "  @assumed\n  Rule: Allow at most the stock")
        .replace("Then it says ok", "Then it refuses a quantity above the limit")
        + "  @assumed\n  Rule: Sort products alphabetically\n";
    let write_version = |number: i32, text: &str| {
        if number > 1 {
            r.write(&brief, &r.read(&brief).replace(
                &format!("version: {}", number - 1), &format!("version: {number}"),
            ));
        }
        r.write(&feature, text);
        let sealed = r.gdd(&["seal", ID, &brief, &feature]);
        assert_eq!(sealed.code, 0, "{}", sealed.out);
        let recorded = r.gdd(&["brief", ID, &brief, &feature, "--paths", PAGE]);
        assert_eq!(recorded.code, 0, "{}", recorded.out);
        // One reading per brief: a later version of the same request after a pass is not read again.
        assert_eq!(recorded.has("gdd launch first-page reading"), number == 1, "{}", recorded.out);
        if number == 1 {
            let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
            assert_eq!(reading.code, 0, "{}", reading.out);
        }
    };
    write_version(1, &proposed);
    let next = r.gdd(&["next", ID]);
    assert!(next.has("Allow at most the stock") && next.has("Sort products alphabetically"), "{}", next.out);
    assert!(next.has("what the new gate should read"), "{}", next.out);
    let project_next = r.gdd(&["next"]);
    assert!(project_next.has("--of before-checks"), "{}", project_next.out);
    assert!(next.has("--of before-checks"), "{}", next.out);
    let question = "I propose a limit of the stock and alphabetical order. Is that fine, and what should the gate read?";
    let ask = || r.gdd(&["ask", ID, "--of", "before-checks", question]);
    assert_eq!(ask().code, 0);
    assert_eq!(ask().facts["refused"], "needs-person");
    let answer = "No: at most 99. Read gdd/context/catalogue.md.";
    assert_eq!(r.gdd(&["answer", ID, answer]).code, 0);
    let next = r.gdd(&["next", ID]);
    assert_eq!(next.facts["state"]["next"]["step"], "brief", "{}", next.out);
    assert_eq!(next.facts["state"]["next"]["blocked"], "before-checks-new-version", "{}", next.out);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.facts["refused"], "before-checks-new-version", "{}", launch.out);
    assert_eq!(ask().facts["refused"], "before-checks-new-version");

    // The correction removes the tag. The gate can still use the context they just supplied.
    let corrected = proposed.replacen("  @assumed\n", "", 1).replace("the stock", "99");
    write_version(2, &corrected);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    assert!(launch.facts["prompt"].as_str().unwrap().contains(answer));

    // An amended proposal needs another answer, even with gate context on record.
    write_version(3, &corrected.replace("alphabetically", "by price"));
    let next = r.gdd(&["next", ID]);
    assert!(next.has("Sort products by price") && next.has("--of before-checks"), "{}", next.out);
    assert!(!next.has("what the new gate should read"), "{}", next.out);
    let asked = r.gdd(&["ask", ID, "--of", "before-checks", "Is sorting by price fine?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(asked.has(&format!("gdd answer {ID} --yes")), "{}", asked.out);
    let answered = r.gdd(&["answer", ID, "--yes", "De acuerdo."]);
    assert_eq!(answered.code, 0, "{}", answered.out);
    assert_eq!(r.log_lines(ID).last().unwrap()["yes"], true);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
}

#[test]
fn a_new_brief_without_paths_still_needs_proof_for_its_scenario() {
    let r = project("");
    r.write(PLAN, &format!("{CONFIG}gates:\n  - id: tests\n    type: machine\n    command: sh {TEST}\n    looks_at: [':(glob)tests/**']\n    checks: each change\n"));
    r.commit("Install a touch gate for tests");
    start(&r, false);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    r.commit_on(&format!("gdd-seal/{ID}"), None, &[(TEST, "true\n")], "Seal a test with no proof");
    let refused = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(refused.facts["refused"], "missing-proofs", "{}", refused.out);
}

#[test]
fn uncovered_red_product_paths_wait_for_a_gate() {
    let r = project("/src/ui/ @mars\n");
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    build(&r, "new page\n", Some("main"));
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.facts["refused"], "gate-coverage", "{}", gates.out);
    assert!(gates.has(PAGE), "{}", gates.out);
}

#[test]
fn the_repository_s_plumbing_needs_no_touch_gate_on_red() {
    // Vivarium: the first builder added target/ and node_modules/ to .gitignore, no gate watched it,
    // and the layer asked for a touch gate and another checks round for it.
    let r = project("/src/ui/ @mars\n");
    r.write(PLAN, &format!("{CONFIG}gates:\n  - id: page\n    type: machine\n    command: 'true'\n    looks_at: [':(glob)src/ui/**']\n"));
    r.commit("Install a touch gate for the page");
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on(&format!("work/{ID}"), Some("main"), &[(PAGE, "new page\n"), (".gitignore", "target/\nnode_modules/\n"), (".editorconfig", "root = true\n")], "Build the page");
    let report = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_ne!(gates.facts["refused"], "gate-coverage", "{}", gates.out);
    // A .gitignore below the root is the product's, and on red it still waits for a gate.
    r.commit_on(&format!("work/{ID}"), None, &[("lib/.gitignore", "build/\n")], "Ignore a product folder");
    let report = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let nested = r.gdd(&["gates", ID]);
    assert_eq!(nested.facts["refused"], "gate-coverage", "{}", nested.out);
    assert!(nested.has("lib/.gitignore"), "{}", nested.out);
}

#[test]
fn a_gate_watching_only_the_sealed_tests_runs_on_the_first_judged_pass() {
    let r = project("");
    r.write(PLAN, &format!("{CONFIG}gates:\n  - id: tests\n    type: machine\n    command: sh {TEST}\n    looks_at: [':(glob)tests/**']\n"));
    r.commit("Install a touch gate for tests");
    start(&r, false);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    let seal = format!("gdd-seal/{ID}");
    r.commit_on(&seal, None, &[(TEST, "grep -qx 'new page' src/ui/page.txt\n")], "Seal the check");
    let mut reject = reject_proof();
    reject["gate"] = json!("tests");
    r.write("proofs.json", &json!([reject]).to_string());
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    build(&r, "new page\n", Some(&seal));
    let judged = r.gdd(&["gates", ID]);
    assert_eq!(judged.code, 0, "{}", judged.out);
    assert_eq!(judged.facts["gates"][1]["gate"], "tests", "{}", judged.out);
    assert_eq!(judged.facts["gates"][1]["result"], "pass", "{}", judged.out);
}

#[test]
fn an_unwatched_ci_edit_goes_to_the_person_without_a_product_gate() {
    let r = project("/src/ui/ @mars\n");
    let path = ".github/workflows/ci.yml";
    let brief = r.gdd(&["brief", ID, "--nature", "around", "--paths", path]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on(&format!("work/{ID}"), Some("main"), &[(path, "name: CI\n")], "Edit CI");
    let report = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let judged = r.gdd(&["gates", ID]);
    assert_eq!(judged.code, 0, "{}", judged.out);
    assert_eq!(judged.facts["result"], "crossed no gate", "{}", judged.out);
    assert_eq!(judged.facts["next"], "review", "{}", judged.out);
    let launch = r.gdd(&["launch", ID, "review"]);
    let ran = r#"```json
[{"command":"git diff --check main HEAD","exit":0,"tail":""}]
```"#;
    let review = r.report(ID, "review", &launch.with_reviewed(&review_text("pass", "red", ran)), &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    assert_eq!(review.facts["next"], "ask", "{}", review.out);
}

#[test]
fn the_checks_role_can_close_a_red_gate_gap_found_after_build() {
    let r = project("/src/ui/ @mars\n");
    approve_plan_without_context(&r);
    let file = brief_md(&r, ID);
    let sealed = r.gdd(&["seal", ID, &file]);
    assert_eq!(sealed.code, 0, "{}", sealed.out);
    let brief = r.gdd(&["brief", ID, &file, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let seal = format!("gdd-seal/{ID}");
    build(&r, "new page\n", Some(&seal));
    let next = r.gdd(&["next", ID]);
    assert_eq!(next.facts["state"]["next"]["blocked"], "before-checks-unasked", "{}", next.out);
    assert!(next.has(&format!("gdd ask {ID} --of before-checks")), "{}", next.out);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.facts["refused"], "before-checks-unasked", "{}", launch.out);
    assert_eq!(r.gdd(&["ask", ID, "--of", "before-checks", "What should the new gate read?"]).code, 0);
    assert_eq!(r.gdd(&["answer", ID, "Read the page's pricing rules."]).code, 0);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    assert!(launch.facts["prompt"].as_str().unwrap().contains("Read the page's pricing rules."));
    setup(&r);
    let pass = json!({"gate":"page","check":"passes","command":format!("sh {TEST}"),"exit":0,"tail":""});
    r.write("proofs.json", &json!([reject_proof(), pass]).to_string());
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    let draft = format!("{}\n", r.git(&["show", &format!("{seal}:{PLAN}")]));
    let original = r.read(PLAN);
    r.write(PLAN, &draft);
    let next = r.gdd(&["next", ID]);
    assert_eq!(next.code, 0, "{}", next.out);
    assert_eq!(next.facts["state"]["next"]["step"], "ask", "{}", next.out);
    assert!(next.has("approve") && next.has(PLAN), "{}", next.out);
    let other = r.gdd(&["brief", "different-change", "--nature", "tidy"]);
    assert_eq!(other.facts["refused"], "needs-approval", "{}", other.out);
    r.write("gdd/protected", "/src/ui/ @mars\n/src/pay/ @mars\n");
    let extra = r.gdd(&["next", ID]);
    assert_eq!(extra.facts["refused"], "needs-approval", "{}", extra.out);
    r.write("gdd/protected", "/src/ui/ @mars\n");
    r.write(PLAN, &original);
    let other = r.gdd(&["next", "different-change"]);
    assert_eq!(other.code, 0, "{}", other.out);
    let approval = r.gdd(&["approve", ID, "--of", "brief", "--version", "1",
        "--who", "@mars", "--where", "conversation", &file, PLAN]);
    assert_eq!(approval.code, 0, "{}", approval.out);
    std::fs::remove_file(r.path(&file)).unwrap();
    r.git(&["switch", &format!("work/{ID}")]);
    r.git(&["merge", "--no-edit", &seal]);
    let build = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(gates.facts["gates"][1]["result"], "pass", "{}", gates.out);
}

#[test]
fn a_new_gate_may_go_before_the_reviewer_but_the_approved_ones_stay_as_they_were() {
    let r = project("");
    let review = "  - id: review\n    type: reviewer\n";
    r.write(PLAN, &format!("{CONFIG}gates:\n{review}"));
    r.commit("Prepare the existing reviewer gate");
    start(&r, false);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    // Before the reviewer is where a machine gate reads naturally: in 0.54 a role told only to
    // append moved it to the end and dropped the install it had set with it.
    let new = format!("  - id: page\n    type: machine\n    scope: piece\n    why: scenario:{ID}-1\n    command: sh {TEST}\n");
    r.commit_on(&format!("gdd-seal/{ID}"), None,
        &[(PLAN, &format!("{CONFIG}gates:\n{new}{review}install: npm ci\n")), (TEST, "true\n")],
        "Insert the first machine gate before the reviewer");
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_ne!(checks.facts["refused"], "invalid-gate-addition", "{}", checks.out);
    // A gate already approved is never changed by a checks round.
    let changed = review.replace("reviewer\n", "reviewer\n    level: light\n");
    r.commit_on(&format!("gdd-seal/{ID}"), None,
        &[(PLAN, &format!("{CONFIG}gates:\n{new}{changed}install: npm ci\n"))],
        "Change the approved reviewer gate");
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(checks.facts["refused"], "invalid-gate-addition", "{}", checks.out);
    assert!(checks.has("set its `install`"), "{}", checks.out);
    assert!(checks.has("leaving the gates already there as they are"), "{}", checks.out);
}

#[test]
fn a_new_gate_at_the_seal_needs_scope_and_a_scenario_in_its_own_brief() {
    let r = project("");
    start(&r, true);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    for (fields, wanted) in [("", "scope"), ("    scope: piece\n    why: scenario:another-99\n", "another-99")] {
        let config = format!("{CONFIG}gates:\n  - id: page\n    type: machine\n{fields}    command: sh {TEST}\n");
        r.commit_on(&format!("gdd-seal/{ID}"), None, &[(PLAN, &config), (TEST, "exit 1\n")],
            "Try to add a machine gate");
        let run = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
        assert_eq!(run.facts["refused"], "invalid-gate-addition", "{}", run.out);
        assert!(run.facts["why"].as_str().unwrap().contains(wanted), "{}", run.out);
        assert!(run.facts["instead"].as_str().unwrap().contains("gdd-seal"), "{}", run.out);
    }
}

#[test]
fn plan_approval_checks_a_new_gate_before_accepting_it() {
    let r = project("");
    r.context_answered();
    let approve = || r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Mars",
        "--where", "conversation", PLAN, "gdd/protected"]);
    let old = approve();
    assert_eq!(old.code, 0, "{}", old.out);
    for (fields, wanted) in [
        ("", Some("scope")),
        ("    scope: [piece, whole]\n    why: escaped:no-such-item\n", Some("no-such-item")),
        ("    scope: piece\n    why: norm:gdd/context/standard.md\n", Some("standard.md")),
    ] {
        r.write(PLAN, &format!("{CONFIG}gates:\n  - id: check\n    type: machine\n{fields}    command: 'true'\n"));
        let run = approve();
        assert_eq!(run.facts["refused"], "invalid-gate-addition", "{}", run.out);
        assert!(run.facts["why"].as_str().unwrap().contains(wanted.unwrap()), "{}", run.out);
    }
    r.write("gdd/context/standard.md", "Project standard\n");
    let run = approve();
    assert_eq!(run.code, 0, "{}", run.out);
    // A norm can also be a copy of what Prepare read, kept in gdd/sources/.
    r.write(PLAN, &format!("{CONFIG}gates:\n  - id: check\n    type: machine\n    scope: piece\n    why: norm:gdd/context/standard.md\n    command: 'true'\n  - id: law\n    type: machine\n    scope: piece\n    why: norm:gdd/sources/law.md\n    command: 'true'\n"));
    assert!(approve().facts["why"].as_str().unwrap().contains("law.md"));
    r.write("gdd/sources/law.md", "A regulation Prepare read\n");
    let run = approve();
    assert_eq!(run.code, 0, "{}", run.out);
    // Or the recipe Prepare wrote for the project's area.
    r.write(PLAN, &format!("{CONFIG}gates:\n  - id: check\n    type: machine\n    scope: piece\n    why: norm:gdd/context/standard.md\n    command: 'true'\n  - id: law\n    type: machine\n    scope: piece\n    why: norm:gdd/sources/law.md\n    command: 'true'\n  - id: release\n    type: machine\n    scope: piece\n    why: norm:gdd/recipes/desktop.md\n    command: 'true'\n"));
    assert!(approve().facts["why"].as_str().unwrap().contains("desktop.md"));
    r.write("gdd/recipes/desktop.md", "How releases are signed\n");
    let run = approve();
    assert_eq!(run.code, 0, "{}", run.out);
}

#[test]
fn next_and_color_warn_once_about_legacy_gate_metadata_and_an_unnamed_configuration() {
    let bp = "---\ncontract: gdd/2\ngates:\n  - {id: bare, type: machine, command: 'true'}\n  - {id: named, type: machine, command: 'sh tests/run.sh'}\n---\n";
    let r = Repo::with(bp);
    r.approve_fixture_plan();
    for args in [vec!["next"], vec!["color", "--paths", PAGE]] {
        let run = r.gdd(&args);
        assert_eq!(run.code, 0, "{}", run.out);
        assert_eq!(run.out.lines().filter(|line| line.starts_with("Warning.")).count(), 2, "{}", run.out);
        assert_eq!(run.facts["unscoped_gates"], json!(["bare", "named"]));
        assert_eq!(run.facts["unprotected_gates"], json!(["bare"]));
        assert!(run.has("name the tool's configuration"), "{}", run.out);
    }
}

#[test]
fn the_build_handoff_names_the_plans_guarantee() {
    for guarantee in ["rule", "platform", "engine"] {
        let r = Repo::with(&BLUEPRINT.replace("guarantee: rule", &format!("guarantee: {guarantee}")));
        let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        r.commit_on(&format!("work/{ID}"), Some("main"), &[(PAGE, "new page")], "Build the page");
        let built = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
        assert_eq!(built.code, 0, "{}", built.out);
        let wording = if guarantee == "rule" {
            "in a fresh copy within the builder's reach"
        } else {
            "out of the builder's reach"
        };
        assert!(built.has(wording), "{}", built.out);
    }
}

fn launch_checks(r: &Repo) -> Run {
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    let next = r.gdd(&["next", ID]);
    if next.facts["state"]["next"]["blocked"] == "before-checks-unasked" {
        assert_eq!(r.gdd(&["ask", ID, "--of", "before-checks", "What should the gates read?"]).code, 0);
        assert_eq!(r.gdd(&["answer", ID, "Nothing yet."]).code, 0);
    }
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    launch
}

#[test]
fn a_new_change_without_the_floor_launches_its_checks_higher_and_asks_to_reuse_first() {
    let r = project("");
    approve_plan_without_context(&r);
    start(&r, true);
    let launch = launch_checks(&r);
    assert_eq!(launch.facts["level"], "deep", "{}", launch.out);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("no complete floor yet") && prompt.contains("Look first at what the project already has"), "{prompt}");

    // A plan that has its floor keeps the usual level and says nothing of it.
    let r = project("");
    let floor = "  - {id: form, type: machine, command: 'true', scope: form, why: floor}\n  - {id: start, type: machine, command: 'true', scope: whole, why: floor}\n";
    r.write(PLAN, &format!("{CONFIG}gates:\n{floor}"));
    r.commit("Prepare the floor");
    approve_plan_without_context(&r);
    start(&r, true);
    let launch = launch_checks(&r);
    assert!(!r.log_lines(ID).iter().any(|entry| entry["of"] == "before-checks"));
    assert_eq!(launch.facts["level"], "standard", "{}", launch.out);
    assert!(!launch.facts["prompt"].as_str().unwrap().contains("no complete floor"), "{}", launch.out);
}

#[test]
fn the_checks_role_sets_install_with_its_gates_and_the_approval_shows_it() {
    let r = project("");
    approve_plan_without_context(&r);
    let files = start(&r, true);
    launch_checks(&r);
    let plan = r.read(PLAN);
    // An install with no gate is no addition of gates.
    r.commit_on(&format!("gdd-seal/{ID}"), None,
        &[(PLAN, &format!("{plan}install: npm ci\n"))], "Set the install alone");
    let alone = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(alone.facts["refused"], "invalid-gate-addition", "{}", alone.out);
    let gate = format!("  - id: page\n    type: machine\n    scope: piece\n    why: scenario:{ID}-1\n    looks_at: [{PAGE}]\n    command: sh {TEST}\n");
    r.commit_on(&format!("gdd-seal/{ID}"), None,
        &[(PLAN, &format!("{}{gate}install: npm ci\n", plan.replace("gates: []\n", "gates:\n"))),
          (TEST, "grep -qx 'new page' src/ui/page.txt || { echo 'expected new page'; exit 1; }\n")],
        "Set up the gate and what a fresh copy needs");
    r.write("proofs.json", &json!([reject_proof()]).to_string());
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    let question = r.gdd(&["next", ID]);
    assert!(checks.has("install: npm ci.") || question.has("install: npm ci."), "{}\n{}", checks.out, question.out);
    // A later round that adds a gate and takes the install back: the approval stops naming it.
    let more = gate.replace("id: page", "id: page-again");
    r.commit_on(&format!("gdd-seal/{ID}"), None,
        &[(PLAN, &format!("{}{gate}{more}", plan.replace("gates: []\n", "gates:\n")))], "Add a gate, drop the install");
    let again = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(again.code, 0, "{}", again.out);
    let question = r.gdd(&["next", ID]);
    assert!(!again.has("install:") && !question.has("install:"), "{}\n{}", again.out, question.out);
    approve(&r, &files, "Mars");
}

#[test]
fn a_gate_brought_to_the_main_branch_through_adjust_judges_the_change_that_added_it() {
    let r = project("");
    r.write(PLAN, &format!("{CONFIG}gates:\n  - {{id: boundaries, type: machine, command: 'true', scope: form, why: floor}}\n  - {{id: startup, type: machine, command: 'true', scope: whole, why: floor}}\n"));
    r.commit("Prepare the floor");
    approve_plan_without_context(&r);
    let files = start(&r, true);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    setup(&r);
    r.write("proofs.json", &json!([reject_proof()]).to_string());
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    assert_eq!(r.gdd(&["ask", ID, "--of", "context", "Is there a design for the gate to read?"]).code, 0);
    assert_eq!(r.gdd(&["answer", ID, "There is no design yet."]).code, 0);
    approve(&r, &files, "Mars");
    let seal = format!("gdd-seal/{ID}");
    let branch = format!("work/{ID}");
    build(&r, "new page\n", Some(&seal));
    let built = r.git(&["rev-parse", &branch]);
    assert!(r.git(&["ls-tree", "main", "--", &files[1]]).is_empty());
    // The person approves a plan edit on the main branch through Adjust, and the seal takes it in.
    let adjust = |plan: &str| {
        r.write(PLAN, plan);
        r.git(&["add", PLAN]);
        r.git(&["commit", "-q", "-m", "Adjust the plan"]);
        let approved = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Mars",
            "--where", "conversation", PLAN, "gdd/protected"]);
        assert_eq!(approved.code, 0, "{}", approved.out);
        let merged = r.gdd(&["seal", ID, "--merge-main"]);
        assert_eq!(merged.code, 0, "{}", merged.out);
    };
    adjust(&r.read(PLAN).replacen("levels:", "install: 'true'\nlevels:", 1));
    adjust(&r.read(PLAN).replace("deep: model-c", "deep: model-d"));
    // As in quiet-gate-windows, main changed after the build and the approved gate cites a
    // scenario only this change holds. Neither Adjust nor a second brief approval is needed.
    assert_eq!(r.git(&["merge-base", &branch, &seal]), r.git(&["rev-parse", &seal]));
    assert_eq!(r.git(&["merge-base", &branch, &built]), built);
    assert_eq!(r.log_lines(ID).iter().filter(|e| e["event"] == "approval").count(), 1);
    let merged = r.gdd(&["gates", ID]);
    assert_eq!(merged.code, 0, "{}", merged.out);
    assert!(merged.facts["gates"].as_array().unwrap().iter().any(|g| g["gate"] == "page" && g["result"] == "pass"));
    // The person approves on the main branch the plan with the change's gate, as the seal holds it.
    adjust(&format!("{}\n", r.git(&["show", &format!("{seal}:{PLAN}")])));
    let report = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(gates.facts["gates"].as_array().unwrap().iter().any(|g| g["gate"] == "page" && g["result"] == "pass"));
    // It ships, and the next change starts under the plan the person approved on the main branch.
    let review = r.report(ID, "review", &r.review_pass(ID, "yellow", ""), &["--proofs", &planted_faults(&r, ID)]);
    assert_eq!(review.code, 0, "{}", review.out);
    let shipped = r.gdd(&["ship", ID, "--merge"]);
    assert_eq!(shipped.code, 0, "{}", shipped.out);
    let after = r.gdd(&["brief", "another-change", "--nature", "tidy"]);
    assert_eq!(after.code, 0, "{}", after.out);
}

/// A plan with its floor and no gate marked `checks: each change`: the gates that run the
/// scenario tests are the touch gates that look at them.
fn floor_project(protection: &str) -> Repo {
    let r = project(protection);
    r.write(PLAN, &format!("{CONFIG}gates:\n  - {{id: form, type: machine, command: 'true', scope: form, why: floor}}\n  - {{id: start, type: machine, command: 'true', scope: whole, why: floor}}\n"));
    r.commit("Prepare the floor");
    approve_plan_without_context(&r);
    r
}

#[test]
fn the_checks_launch_says_what_its_color_takes_as_a_rejecting_run() {
    // Red: in one project the role proved its tests on the base without the product, and the
    // layer refused its report after 41 minutes. The prompt says it before the role starts.
    let r = floor_project("/src/ui/ @mars\n");
    let files = sealed_brief(&r, ID);
    let recorded = r.gdd(&["brief", ID, &files[0], &files[1], "--paths", PAGE]);
    assert_eq!(recorded.facts["color"], "red", "{}", recorded.out);
    let approval = r.gdd(&["approve", ID, "--of", "brief", "--who", "mars", "--where", "conversation", &files[0], &files[1]]);
    assert_eq!(approval.facts["next"], "checks", "{}", approval.out);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("On red the layer takes as a rejecting entry the test's failing run on <base>, without the product"), "{prompt}");
    assert!(prompt.contains("the reviewer breaks the real build for each test"), "{prompt}");
    // And it is what the report is held to: a run on the base that names its failure takes.
    r.commit_on(&format!("gdd-seal/{ID}"), None, &[(TEST, "exit 1\n")], "Seal the check");
    let mut on_base = reject_proof();
    on_base["gate"] = json!("form");
    on_base.as_object_mut().unwrap().remove("failed");
    r.write("proofs.json", &json!([on_base]).to_string());
    let file = r.path("proofs.json");
    let proofs = ["--proofs", file.to_str().unwrap()];
    let refused = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &proofs);
    assert_eq!(refused.facts["refused"], "missing-proofs", "{}", refused.out);
    assert!(refused.has("A test that never started rejected nothing"), "{}", refused.out);
    on_base["failed"] = json!("expected new page");
    r.write("proofs.json", &json!([on_base]).to_string());
    let taken = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &proofs);
    assert_eq!(taken.facts["refused"], Value::Null, "{}", taken.out);

    // Below red a run on the base takes.
    let r = floor_project("");
    start(&r, true);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    let launch = r.gdd(&["launch", ID, "checks"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("On yellow the layer takes as a rejecting entry the test's failing run, wherever it ran"), "{prompt}");
    assert!(!prompt.contains("On red"), "{prompt}");
}

#[test]
fn a_yes_before_checks_gives_the_checks_role_the_context_of_the_question_it_accepted() {
    // With a context answered at Prepare, the question asks nothing of it, and it named the design
    // anyway; without one, it asks for the new gate's. Either way the person only said yes.
    for earlier in [Some("Nothing to read yet: there is no design."), None] {
        let r = project("");
        approve_plan_without_context(&r);
        if let Some(words) = earlier {
            assert_eq!(r.gdd(&["ask", "blueprint", "--of", "context", "What should the gates read?"]).code, 0);
            assert_eq!(r.gdd(&["answer", "blueprint", words]).code, 0);
        }
        let brief = brief_md(&r, ID);
        let feature = format!("features/{ID}.feature");
        r.write(&feature, &ok_feature(ID).replace("  Rule: The app reports its status", "  @assumed\n  Rule: Allow at most the stock"));
        assert_eq!(r.gdd(&["seal", ID, &brief, &feature]).code, 0);
        let recorded = r.gdd(&["brief", ID, &brief, &feature, "--paths", PAGE]);
        assert_eq!(recorded.code, 0, "{}", recorded.out);
        let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
        assert_eq!(reading.code, 0, "{}", reading.out);
        let question = "I propose at most the stock, and the gate reads the design sheets in docs/design/. Is that fine?";
        let asked = r.gdd(&["ask", ID, "--of", "before-checks", question]);
        assert_eq!(asked.code, 0, "{}", asked.out);
        assert_eq!(r.gdd(&["answer", ID, "--yes", "Sí, adelante."]).code, 0);
        let launch = r.gdd(&["launch", ID, "checks"]);
        assert_eq!(launch.code, 0, "{}", launch.out);
        let prompt = launch.facts["prompt"].as_str().unwrap();
        assert!(prompt.contains(question), "{earlier:?}: {prompt}");
        if let Some(words) = earlier {
            assert!(prompt.contains(words), "{prompt}");
        }
    }
}

/// A gate the checks role sealed and never reported, taken into <start> by a merge of the main
/// branch, is still its addition: its report records it, and taking it back out is no change
/// (decision 377).
#[test]
fn a_gate_sealed_before_a_merge_of_main_is_still_the_roles_addition() {
    let r = project("");
    let review = "  - id: review\n    type: reviewer\n";
    r.write(PLAN, &format!("{CONFIG}gates:\n{review}"));
    r.commit("Prepare the existing reviewer gate");
    start(&r, false);
    let reading = r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    let new = format!("  - id: page\n    type: machine\n    scope: piece\n    why: scenario:{ID}-1\n    command: sh {TEST}\n");
    r.commit_on(&format!("gdd-seal/{ID}"), None,
        &[(PLAN, &format!("{CONFIG}gates:\n{new}{review}")), (TEST, "true\n")],
        "The role seals its gate and runs out of time");
    r.write("README.md", "Something else on the main branch\n");
    r.commit("Another change on the main branch");
    let merged = r.gdd(&["seal", ID, "--merge-main"]);
    assert_eq!(merged.code, 0, "{}", merged.out);
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
    // Past the gate check: what it still lacks is its proofs, not a gate it may add.
    assert_eq!(checks.facts["refused"], "missing-proofs", "{}", checks.out);
    // Taken back out, it is no change either.
    let r2 = project("");
    r2.write(PLAN, &format!("{CONFIG}gates:\n{review}"));
    r2.commit("Prepare the existing reviewer gate");
    start(&r2, false);
    assert_eq!(r2.report(ID, "reading", &review_text("pass", "yellow", ""), &[]).code, 0);
    r2.commit_on(&format!("gdd-seal/{ID}"), None,
        &[(PLAN, &format!("{CONFIG}gates:\n{new}{review}")), (TEST, "true\n")], "Seal a gate");
    r2.write("README.md", "Something else on the main branch\n");
    r2.commit("Another change on the main branch");
    assert_eq!(r2.gdd(&["seal", ID, "--merge-main"]).code, 0);
    r2.commit_on(&format!("gdd-seal/{ID}"), None, &[(PLAN, &format!("{CONFIG}gates:\n{review}"))], "Take the gate back out");
    let back = r2.report(ID, "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(back.facts["refused"], "missing-proofs", "{}", back.out);
}

#[test]
fn a_gate_edited_after_brief_approval_returns_to_the_change() {
    let r = project("");
    r.write(PLAN, &format!("{CONFIG}gates:\n  - {{id: boundaries, type: machine, command: 'true', scope: form, why: floor}}\n  - {{id: startup, type: machine, command: 'true', scope: whole, why: floor}}\n"));
    r.commit("Prepare the floor");
    approve_plan_without_context(&r);
    let files = start(&r, true);
    assert_eq!(r.report(ID, "reading", &review_text("pass", "yellow", ""), &[]).code, 0);
    setup(&r);
    r.write("proofs.json", &json!([reject_proof()]).to_string());
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    assert_eq!(r.gdd(&["ask", ID, "--of", "context", "Is there a design for the gate to read?"]).code, 0);
    assert_eq!(r.gdd(&["answer", ID, "There is no design yet."]).code, 0);
    approve(&r, &files, "Mars");
    r.write(PLAN, &r.read(PLAN).replacen("levels:", "install: 'true'\nlevels:", 1));
    r.git(&["add", PLAN]);
    r.git(&["commit", "-q", "-m", "Adjust the plan"]);
    assert_eq!(r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Mars", "--where", "conversation", PLAN, "gdd/protected"]).code, 0);
    assert_eq!(r.gdd(&["seal", ID, "--merge-main"]).code, 0);
    // A later merge records an edit to the brief's own gate that nobody approved.
    let seal = format!("gdd-seal/{ID}");
    let plan = r.git(&["show", &format!("{seal}:{PLAN}")]);
    r.commit_on(&seal, None, &[(PLAN, &format!("{}\n", plan.replace(&format!("command: sh {TEST}"), "command: 'true'")))], "An edit nobody approved");
    r.write("README.md", "Other work on main\n");
    r.commit("Advance main again");
    assert_eq!(r.gdd(&["seal", ID, "--merge-main"]).code, 0);
    build(&r, "new page\n", Some(&seal));
    let refused = r.gdd(&["gates", ID]);
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    assert!(refused.facts["instead"].as_str().unwrap().contains(&format!("gdd brief {ID}")), "{}", refused.out);

    let main = r.git(&["rev-parse", "main"]);
    r.commit_on(&seal, None, &[(PLAN, &format!("{plan}\n"))], "Restore the approved gate on the seal");
    r.write(&files[0], &r.read(&files[0]).replace("version: 1", "version: 2"));
    let sealed = r.gdd(&["seal", ID, &files[0]]);
    assert_eq!(sealed.code, 0, "{}", sealed.out);
    let brief = r.gdd(&["brief", ID, &files[0], &files[1], "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let next = r.gdd(&["next", ID]);
    assert!(next.has(&format!("gdd launch {ID} checks")), "{}", next.out);
    let test = r.git(&["show", &format!("{seal}:{TEST}")]);
    r.commit_on(&seal, None, &[(TEST, &format!("# Checks for the revised brief\n{test}\n"))], "Recheck the sealed scenario");
    let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"), &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    let merged = r.gdd(&["seal", ID, "--merge-main"]);
    assert_eq!(merged.code, 0, "{}", merged.out);
    let built = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(r.git(&["rev-parse", "main"]), main);
}
