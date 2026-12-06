mod common;
use common::*;

fn question(proof: &str) -> String {
    format!(
        "```gdd-report\nskill: gdd-build\nquestion: Which label should the search field expose?\n{proof}\n```"
    )
}

fn brief(r: &Repo, id: &str) {
    let run = r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]);
    assert_eq!(run.code, 0, "{}", run.out);
}

#[test]
fn a_role_can_ask_without_spending_a_stop_and_gets_the_answer_in_its_next_prompt() {
    let r = Repo::new();
    brief(&r, "label");
    let report = r.report("label", "build", &question("proof: On brief v1, the accessibility check found two labels. Repeat with sh tests/a11y.sh."), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let next = r.gdd(&["next", "label"]);
    assert!(next.out.starts_with("Question "), "{}", next.out);
    assert_eq!(next.facts["state"]["next"]["step"], "build");
    assert_eq!(next.facts["questions"][0]["role"], "build");
    let project = r.gdd(&["next"]);
    assert_eq!(
        project.facts["questions"][0]["id"], "label",
        "{}",
        project.out
    );
    let line = next.facts["questions"][0]["line"]
        .as_u64()
        .unwrap()
        .to_string();
    let changes_goal = r.gdd(&[
        "answer",
        "label",
        "--question",
        &line,
        "Replace search.",
        "--by",
        "orchestrator",
        "--changes-goal",
    ]);
    assert_eq!(
        changes_goal.facts["refused"], "question-needs-person",
        "{}",
        changes_goal.out
    );
    let answer = r.gdd(&[
        "answer",
        "label",
        "--question",
        &line,
        "Use Search as the accessible name.",
        "--by",
        "orchestrator",
    ]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    let next = r.gdd(&["next", "label"]);
    assert!(!next.has("Which label should"), "{}", next.out);
    let build = r.gdd(&["launch", "label", "build"]);
    assert_eq!(build.code, 0, "{}", build.out);
    assert!(
        build.has("Use Search as the accessible name."),
        "{}",
        build.out
    );
    let verified = r.gdd(&["verify", "label"]);
    assert_eq!(verified.code, 0, "{}", verified.out);
}

#[test]
fn a_role_question_without_proof_is_refused() {
    let r = Repo::new();
    brief(&r, "proof");
    let report = r.report("proof", "build", &question(""), &[]);
    assert_eq!(
        report.facts["refused"], "question-without-proof",
        "{}",
        report.out
    );
    assert!(report.facts["why"].is_string() && report.facts["instead"].is_string());
}

#[test]
fn the_orchestrator_cannot_answer_for_a_protected_zone() {
    let r = Repo::new();
    brief(&r, "payments");
    r.commit_on(
        "work/payments",
        Some("main"),
        &[("src/pay/pay.txt", "a protected file\n")],
        "Touch payments",
    );
    let report = r.report(
        "payments",
        "build",
        &question(
            "proof: Checked the label on v1 and found two choices. Repeat with sh tests/a11y.sh.",
        ),
        &[],
    );
    assert_eq!(report.code, 0, "{}", report.out);
    let line = report.facts["line"].as_u64().unwrap().to_string();
    let args = [
        "answer",
        "payments",
        "--question",
        &line,
        "Use Search.",
        "--by",
    ];
    let answer = r.gdd(&[&args[..], &["orchestrator"]].concat());
    assert_eq!(
        answer.facts["refused"], "question-needs-person",
        "{}",
        answer.out
    );
    let answer = r.gdd(&[&args[..], &["person"]].concat());
    assert_eq!(answer.code, 0, "{}", answer.out);
}

#[test]
fn the_build_report_keeps_its_round_when_it_also_asks() {
    let r = Repo::new();
    brief(&r, "label");
    r.commit_on("work/label", Some("main"), &[("src/ui/page.txt", "built\n")], "Build");
    let report = r.report("label", "build",
        "```gdd-report\nskill: gdd-build\nresult: done\nquestion: Which label should I use?\nproof: The accessibility check found two labels at v1. Repeat with sh tests/a11y.sh.\ncaught: none\n```", &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let next = r.gdd(&["next", "label"]);
    assert_eq!(next.facts["state"]["next"]["step"], "gates", "{}", next.out);
    assert_eq!(next.facts["questions"][0]["role"], "build");
    assert_eq!(r.gdd(&["gates", "label"]).code, 0);
}
