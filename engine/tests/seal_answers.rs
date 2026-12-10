//! A seal moved by hand, the checks role's stops after a person's answer, and a branch being
//! rebased: what the second review of decisions 391 to 393 found.

mod common;
use common::*;

fn assert_ok(run: Run) -> Run {
    assert_eq!(run.code, 0, "{}\n{}", run.out, run.err);
    run
}

fn repo() -> Repo {
    let r = Repo::new();
    r.write("gdd/blueprint.md", &BLUEPRINT.replace(
        "checks: [brief-approval, seal, tests, slow, review]",
        "checks: [seal, tests, slow, review]",
    ).replace("runs_before_review: 1", "runs_before_review: 3"));
    assert_ok(r.gdd(&["upgrade-blueprint", "--split"]));
    r.write("gdd/trust.feature", "Feature: Trusted zones\n  Rule: ui\n    2026-12-05 because its gates caught regressions.\n    Scenario: UI files\n      Given a change that touches \"src/ui/**\"\n      Then its color is green\n");
    r.write("src/ui/widget.test.js", "// existing check\n");
    r.write("features/widget.feature", "Feature: Widget\n  @id:widget-text\n  Scenario: Show the label\n    Given a widget\n    Then its label is visible\n");
    r.commit("Adopt the split plan and track a test");
    r
}

/// A builder moves gdd-seal/<id> to a commit that loosens its sealed check; a later
/// `gdd seal <id> --merge-main` refuses to take that commit in as the logged seal.
#[test]
fn merge_main_refuses_a_seal_the_builder_moved() {
    let r = repo();
    let id = "forged";
    let seal = format!("gdd-seal/{id}");
    let work = format!("work/{id}");
    let brief = brief_md(&r, id);
    let feature = format!("features/{id}.feature");
    r.write(&feature, &ok_feature(id));
    assert_ok(r.gdd(&["seal", id, &brief, &feature]));
    assert_ok(r.gdd(&["brief", id, &brief, &feature, "--goal", r.fixture_goal(), "--paths", "src/ui/editor.js"]));
    assert_ok(r.report(id, "reading", &report_block("gdd-review", "pass"), &[]));
    let check = format!("tests/{id}.sh");
    r.commit_on(&seal, None, &[(&check, &format!("grep -q ok src/ui/editor.js # gdd:{id}-1\n"))], "Seal the checks");
    assert_ok(r.report(id, "checks", &sealed_case(id), &[]));

    // The builder loosens the sealed check on its branch and on the seal.
    let loosened = format!("true # gdd:{id}-1\n");
    r.commit_on(&work, Some(&seal), &[("src/ui/editor.js", "// wrong\n")], "Build");
    assert_ok(r.report(id, "build", &report_block("gdd-build", "done"), &[]));
    r.commit_on(&seal, None, &[(&check, &loosened)], "Loosen the sealed check on the seal");
    r.commit_on(&work, None, &[(&check, &loosened)], "Loosen it on the branch");
    let moved = r.gdd(&["gates", id]);
    assert_eq!(moved.facts["refused"], "seal-moved", "{}", moved.out);

    // Main moves on, and the orchestrator tries to take it in: the moved seal is refused.
    r.write("README.md", "other work\n");
    r.commit("Advance main");
    let merged = r.gdd(&["seal", id, "--merge-main"]);
    assert_eq!(merged.facts["refused"], "seal-moved", "{}", merged.out);
    let gates = r.gdd(&["gates", id]);
    assert_ne!(gates.code, 0, "the loosened check passed the gates: {}", gates.out);
}

const WINDOW_CHANGE: &str = "quiet-gate-windows";
const SCREEN_CHECK: &str = "tests/whole/support/screen.mjs";

fn answer_about_a_sealed_check(r: &Repo, answer: &str) -> String {
    let id = WINDOW_CHANGE;
    let screen = SCREEN_CHECK;
    let plan = r.read("gdd/gates.yaml")
        .replace("sh tests/run.sh", &format!("sh tests/run.sh {screen}"))
        .replace("    checks: each change\n", "");
    r.write("gdd/gates.yaml", &plan);
    r.commit("Name the screen helper in the gate");
    assert_ok(r.gdd(&["brief", id, "--nature", "around", "--paths", "src/ui/page.txt"]));
    let seal = r.commit_on("gdd-seal/quiet-gate-windows", Some("main"), &[
        (screen, "const windows = allWindows.filter(window => window.onscreen);\n"),
    ], "Seal the screen helper");
    assert_ok(r.report(id, "checks", &report_block("gdd-checks", "sealed"), &[]));
    let head = r.commit_on("work/quiet-gate-windows", Some(&seal), &[
        ("src/ui/page.txt", "Start the window off screen\n"),
    ], "Build with the original helper");
    let question = format!("May the sealed check in {screen} find the window without its onscreen flag?");
    let proof = serde_json::json!({
        "what": "quiet-1 and quiet-2", "commit": head, "result": "0 of 3 as sealed, 5 of 5 with the correction",
        "command": "sh tests/run.sh", "output": "tests/run.sh"
    });
    let message = report_block("gdd-build", "done").replace("caught: none", &format!(
        "caught: none\nquestion: {question}\nquestion-scope: protected\nproof: {proof}"
    ));
    let reported = assert_ok(r.report(id, "build", &message, &[]));
    let line = reported.facts["question_line"].to_string();
    let answered = assert_ok(r.gdd(&["--no-journal", "answer", id, "--question", &line, "--by", "person", answer]));
    assert_eq!(answered.facts["next"], "checks", "{}", answered.out);
    question
}

/// The checks role, asked to apply the person's yes, is blocked by its environment and says so.
#[test]
fn a_blocked_checks_role_keeps_the_correction_open() {
    let r = repo();
    let id = WINDOW_CHANGE;
    answer_about_a_sealed_check(&r, "Yes: find the window without its onscreen flag.");
    let stopped = report_block("gdd-checks", "stopped");
    let blocked = format!("CANNOT: {SCREEN_CHECK}:1 this sandbox cannot list the macOS windows to prove the correction | needs: window access for the checks role\n{stopped}");
    let out = assert_ok(r.report(id, "checks", &blocked, &[]));
    assert_ne!(out.facts["next"], "build", "a blocked checks role went to the builder as a kept seal");
    let next = r.gdd(&["next", id]);
    assert_eq!(next.facts["state"]["next"]["step"], "checks", "{}", next.out);
}

/// The checks role, asked to apply the person's yes, asks the person a question back.
#[test]
fn a_checks_question_during_an_answer_fix_reaches_the_person_and_checks() {
    let r = repo();
    let id = WINDOW_CHANGE;
    answer_about_a_sealed_check(&r, "Yes: find the window without its onscreen flag.");
    let seal = r.git(&["rev-parse", "gdd-seal/quiet-gate-windows"]);
    let proof = serde_json::json!({
        "what": "screen helper", "commit": seal, "result": "inactive windows match too",
        "command": "sh tests/run.sh", "output": "tests/run.sh"
    });
    let asked = report_block("gdd-checks", "stopped").replace("caught: none", &format!(
        "caught: none\nquestion: Does the yes also allow inactive windows in {SCREEN_CHECK}?\nquestion-scope: protected\nproof: {proof}"
    ));
    let out = assert_ok(r.report(id, "checks", &asked, &[]));
    let line = out.facts["question_line"].as_u64().expect("the question is recorded");
    let answered = assert_ok(r.gdd(&["--no-journal", "answer", id, "--question", &line.to_string(), "--by", "person", "Yes, inactive windows too."]));
    assert_eq!(answered.facts["next"], "checks", "{}", answered.out);
    assert_ne!(out.facts["next"], "build", "the checks role's question went to the builder");
}


/// A worktree in the middle of a rebase of the change's branch shows as detached; the join must
/// not move the branch under it.
#[test]
fn merge_main_leaves_a_branch_being_rebased() {
    let r = Repo::new();
    r.write("gdd/briefs/c1.md", "# Build the page\n");
    assert_ok(r.gdd(&["seal", "c1", "gdd/briefs/c1.md"]));
    assert_ok(r.gdd(&["brief", "c1", "--nature", "tidy", "--paths", "src/ui/page.txt"]));
    r.commit_on("work/c1", Some("gdd-seal/c1"), &[("src/ui/page.txt", "built\n")], "Build the page");
    r.commit_on("work/c1", None, &[("src/ui/page.txt", "built again\n")], "Build it again");
    let tree = r.dir.path().join("rebasing");
    let tree = tree.to_str().unwrap();
    r.git(&["worktree", "add", "-q", tree, "work/c1"]);
    let stopped = std::process::Command::new("git").args(["-C", tree, "rebase", "-q", "--exec", "false", "HEAD~1"])
        .output().unwrap();
    assert!(!stopped.status.success(), "the rebase was meant to stop");
    let before = r.git(&["rev-parse", "work/c1"]);
    r.write("README.md", "from main\n");
    r.commit("Advance main");
    let merged = r.gdd(&["seal", "c1", "--merge-main"]);
    assert!(merged.out.contains("rebasing"), "{}", merged.out);
    assert_eq!(r.git(&["rev-parse", "work/c1"]), before);
}
