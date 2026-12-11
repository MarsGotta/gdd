mod common;
use common::*;

fn question(proof: &str) -> String {
    format!(
        "```gdd-report\nskill: gdd-build\nquestion: Which label should the search field expose?\n{proof}\n```"
    )
}

fn proof(r: &Repo) -> String {
    let commit = r.git(&["rev-parse", "main"]);
    format!("proof: {}", serde_json::json!({"what": "accessibility label", "commit": commit,
        "result": "found two labels", "command": "sh tests/a11y.sh", "output": r.measurement_output()}))
}

fn brief(r: &Repo, id: &str) {
    let run = r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]);
    assert_eq!(run.code, 0, "{}", run.out);
}

#[test]
fn a_role_can_ask_without_spending_a_stop_and_gets_the_answer_in_its_next_prompt() {
    let r = Repo::new();
    brief(&r, "label");
    let report = r.report("label", "build", &question(&proof(&r)), &[]);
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
    assert!(build.has("one line describing what you measured and what it showed"), "{}", build.out);
    assert!(
        build.has("Use Search as the accessible name."),
        "{}",
        build.out
    );
    let verified = r.gdd(&["verify", "label"]);
    assert_eq!(verified.code, 0, "{}", verified.out);
}

#[test]
fn a_new_question_keeps_a_plain_measurement_and_warns_when_it_is_missing() {
    let r = Repo::new();
    for (id, proof, warning) in [
        ("plain-proof", "proof: The accessibility tree shows two labels.", false),
        ("omitted-proof", "", true),
    ] {
        brief(&r, id);
        let run = r.report(id, "build", &question(proof), &[]);
        assert_eq!(run.code, 0, "{}", run.out);
        let entries = r.log_lines(id);
        let asked = entries.last().unwrap();
        assert_eq!(asked["event"], "question");
        assert_eq!(asked["proof"].as_str(), Some(proof.trim_start_matches("proof: ")));
        assert_eq!(asked["proof_warning"].is_string(), warning);
    }
}

#[test]
fn a_red_question_keeps_a_partial_json_measurement() {
    let r = Repo::new();
    let id = "red-proof";
    stock_checks_ready(&r, id, "red", "src/pay/pay.txt", "");
    let text = question(r#"proof: {"what":"Accessibility tree","result":"two labels"}"#).replace("gdd-build", "gdd-checks");
    let asked = r.report(id, "checks", &text, &[]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    let entries = r.log_lines(id);
    let recorded = entries.last().unwrap();
    assert_eq!(recorded["measurement"]["result"], "two labels");
    assert_eq!(recorded["proof_warning"], "red measurement is missing commit, command, output");
}

#[test]
fn a_role_question_without_proof_is_refused() {
    let r = Repo::new();
    brief(&r, "proof");
    r.legacy_flow("proof");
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
        &question(&proof(&r)),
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
fn a_question_needs_every_measurement_field() {
    let r = Repo::new();
    brief(&r, "measurement");
    r.legacy_flow("measurement");
    for proof in ["proof: I think so".to_owned(), proof(&r).replace("output", "file")] {
        let run = r.report("measurement", "build", &question(&proof), &[]);
        assert_eq!(run.facts["refused"], "measurement", "{}", run.out);
        assert!(run.facts["instead"].as_str().unwrap().contains("output"));
    }
}

#[test]
fn the_build_report_keeps_its_round_when_it_also_asks() {
    let r = Repo::new();
    brief(&r, "label");
    r.commit_on("work/label", Some("main"), &[("src/ui/page.txt", "built\n")], "Build");
    let proof = proof(&r);
    let report = r.report("label", "build",
        &format!("```gdd-report\nskill: gdd-build\nresult: done\nquestion: Which label should I use?\n{proof}\ncaught: none\n```"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let entries = r.log_lines("label");
    let build = entries.last().unwrap();
    assert_eq!(build["step"], "build");
    assert_eq!(build["report"]["round"], 1);
    assert_eq!(build["role_question"]["measurement"], proof.trim_start_matches("proof: "));
    let next = r.gdd(&["next", "label"]);
    assert_eq!(next.facts["state"]["next"]["step"], "gates", "{}", next.out);
    assert_eq!(next.facts["questions"][0]["role"], "build");
    assert_eq!(r.gdd(&["gates", "label"]).code, 0);
}

#[test]
fn a_protected_path_in_any_proof_field_sends_the_question_to_the_person() {
    let r = Repo::new();
    brief(&r, "hidden-path");
    let commit = r.git(&["rev-parse", "main"]);
    let proof = format!("proof: {}", serde_json::json!({"what": "accessibility label", "commit": commit,
        "result": "found two labels", "command": "sh tests/a11y.sh", "output": "src/pay/pay.txt"}));
    let report = r.report("hidden-path", "build", &question(&proof), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    let line = report.facts["line"].as_u64().unwrap().to_string();
    let answer = r.gdd(&["answer", "hidden-path", "--question", &line, "Use Search.", "--by", "orchestrator"]);
    assert_eq!(answer.facts["refused"], "question-needs-person", "{}", answer.out);
}

#[test]
fn a_measurement_needs_a_commit_and_output_that_exist() {
    let r = Repo::new();
    let brief = r.gdd(&["brief", "evidence", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.legacy_flow("evidence");
    let real = r.git(&["rev-parse", "HEAD"]);
    let blob = r.git(&["rev-parse", "HEAD:tests/run.sh"]);
    for (commit, output, reason) in [
        ("0000000000000000000000000000000000000000", "tests/run.sh", "commit"),
        (&blob, "tests/run.sh", "commit"),
        (&real, "missing-output.txt", "output"),
    ] {
        let proof = serde_json::json!({"what":"test run","commit":commit,
            "result":"pass","command":"sh tests/run.sh","output":output}).to_string();
        let asked = r.report("evidence", "build", &question(&format!("proof: {proof}")), &[]);
        assert_eq!(asked.facts["refused"], "measurement", "{}", asked.out);
        assert!(asked.facts["why"].as_str().unwrap().contains(reason), "{}", asked.out);
        assert!(asked.facts["instead"].as_str().unwrap().contains("proof:"), "{}", asked.out);
    }
}
