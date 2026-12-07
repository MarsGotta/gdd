mod common;
use common::*;
use serde_json::json;

const DOC: &str = "docs/copy.md";
const CI: &str = ".github/workflows/ci.yml";
const PAY: &str = "src/pay/rates.txt";
const TIDY: &str = "config/settings.toml";

fn project(protected: Option<&str>, gate_paths: &str) -> Repo {
    let r = Repo::new();
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.write("gdd/gates.yaml", &format!(
        "contract: gdd/2\nlevels:\n  fake:\n    light: model-a\n    standard: model-b\n    deep: model-c\ngates:\n  - id: tests\n    type: machine\n    command: true && true\n{gate_paths}"
    ));
    if let Some(paths) = protected {
        r.write("gdd/protected", paths);
    }
    r.write("gdd/trust.feature", "Feature: Trust\n  Rule: Copy\n    On 2026-12-05 the preview checked links.\n    Scenario: Copy\n      Given a change that touches \"docs/**\"\n      Then its color is green\n");
    r.write("gdd/backlog.md", "# Backlog\n");
    r.commit("Prepare the split plan");
    r
}

fn step(r: &Repo, id: &str, want: &str) -> Run {
    let next = r.gdd(&["next", id]);
    assert_eq!(next.facts["state"]["next"]["step"], want, "{}", next.out);
    next
}

fn build(r: &Repo, id: &str, from: &str, file: &str) -> Run {
    r.commit_on(
        &format!("work/{id}"),
        Some(from),
        &[(file, "changed\n")],
        "Build the change",
    );
    let report = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    report
}

#[test]
fn a_new_brief_without_paths_is_provisional_and_needs_its_checks() {
    let r = project(Some(""), "    looks_at: [src/]\n");
    let files = sealed_brief(&r, "page");
    let brief = r.gdd(&[
        "brief",
        "page",
        &files[0],
        &files[1],
        "--nature",
        "new",
        "--goal",
        r.fixture_goal(),
    ]);
    assert_eq!(brief.facts["color"], "yellow", "{}", brief.out);
    step(&r, "page", "reading");
    let reading = r.report("page", "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.code, 0, "{}", reading.out);
    let question = step(&r, "page", "ask");
    assert!(question.has("--of before-checks"), "{}", question.out);
    let asked = r.gdd(&["ask", "page", "--of", "before-checks", "What should the first gates read?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert_eq!(r.gdd(&["answer", "page", "Nothing yet."]).code, 0);
    step(&r, "page", "checks");
    assert_ne!(r.gdd(&["launch", "page", "build"]).code, 0);
}

#[test]
fn an_unwatched_trusted_edit_is_reviewed_and_counted() {
    let r = project(Some(""), "    looks_at: [src/]\n");
    let brief = r.gdd(&["brief", "copy", "--nature", "text", "--paths", DOC]);
    assert_eq!(brief.facts["color"], "green", "{}", brief.out);
    build(&r, "copy", "main", DOC);
    step(&r, "copy", "gates");
    let run = r.gdd(&["gates", "copy"]);
    assert_eq!(run.facts["crossed_no_gate"], true, "{}", run.out);
    assert_eq!(run.facts["result"], "crossed no gate", "{}", run.out);
    assert_eq!(run.facts["unwatched"], json!([DOC]), "{}", run.out);
    let review = r.gdd_env(&["launch", "copy", "review"], &[("GDD_ENV", "fake")]);
    assert!(
        review.facts["prompt"].as_str().unwrap().contains(DOC),
        "{}",
        review.out
    );
    for args in [&["metrics", "--summary"][..], &["sitting"][..]] {
        let report = r.gdd(args);
        assert!(
            report.has("1 change") && report.has("crossed no gate") && report.has(DOC),
            "{}",
            report.out
        );
    }
}

#[test]
fn ci_and_tidy_changes_use_the_existing_row_and_warn_on_actual_overlap() {
    let r = project(
        Some("/.github/workflows/ @mars\n"),
        "    looks_at: [src/]\n",
    );
    for id in ["one", "two"] {
        let brief = r.gdd(&["brief", id, "--nature", "tidy"]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        let report = build(&r, id, "main", TIDY);
        if id == "two" {
            assert!(
                report.has("open change one") && report.has(TIDY),
                "{}",
                report.out
            );
            let next = r.gdd(&["next", id]);
            assert!(next.has("open change one") && next.has(TIDY), "{}", next.out);
        }
        let gates = r.gdd(&["gates", id]);
        assert_eq!(gates.code, 0, "{}", gates.out);
    }
    assert_eq!(r.gdd(&["brief", "ci", "--nature", "around"]).code, 0);
    build(&r, "ci", "main", CI);
    step(&r, "ci", "gates");
    let run = r.gdd(&["gates", "ci"]);
    assert_eq!(run.facts["crossed_no_gate"], true, "{}", run.out);
    let pass = r.review_pass(
        "ci",
        "red",
        r#"```json
[{"command":"git diff --check","exit":0,"tail":""}]
```"#,
    );
    let review = r.report("ci", "review", &pass, &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    assert_eq!(review.facts["next"], "ask", "{}", review.out);
}

#[test]
fn a_missing_protected_list_warns_once_and_names_the_default_paths() {
    let r = project(None, "");
    for args in [vec!["next"], vec!["color", "--paths", CI]] {
        let result = r.gdd(&args);
        assert_eq!(
            result.out.matches("protection list").count(),
            1,
            "{}",
            result.out
        );
        for words in ["gdd/protected", "CI", "migrations", "deploy", "secrets"] {
            assert!(result.has(words), "{}", result.out);
        }
    }
}

#[test]
fn a_green_review_uses_touched_paths_without_requiring_the_estimate_to_match() {
    let r = project(Some(""), "");
    assert_eq!(
        r.gdd(&["brief", "copy", "--nature", "text", "--paths", DOC])
            .code,
        0
    );
    build(&r, "copy", "main", "docs/other.md");
    assert_eq!(r.gdd(&["gates", "copy"]).code, 0);
    let review = r.gdd(&["launch", "copy", "review", "--run"]);
    assert_eq!(review.facts["by"], "layer", "{}", review.out);
}

fn checked_new_change(r: &Repo, id: &str, paths: &[&str]) -> [String; 2] {
    let config = r.read("gdd/gates.yaml")
        .replace("command: true && true", "command: sh tests/rates.sh")
        .replace("looks_at: [src/]", "looks_at: [src/, tests/rates.sh]");
    r.write("gdd/gates.yaml", &config);
    r.commit("Use the rates check when rates or their test change");
    let files = sealed_brief(r, id);
    let mut args = vec![
        "brief",
        id,
        &files[0],
        &files[1],
        "--nature",
        "new",
        "--goal",
        r.fixture_goal(),
    ];
    if !paths.is_empty() {
        args.push("--paths");
        args.extend(paths);
    }
    let brief = r.gdd(&args);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let reading = r.report(
        id,
        "reading",
        &review_text("pass", brief.facts["color"].as_str().unwrap(), ""),
        &[],
    );
    assert_eq!(reading.code, 0, "{}", reading.out);
    r.commit_on(
        &format!("gdd-seal/{id}"),
        None,
        &[("tests/rates.sh", "grep -qx changed src/pay/rates.txt || { echo 'expected changed rates'; exit 1; }\n")],
        "Seal the checks",
    );
    let proofs = json!([{"gate":"tests", "check":"rejects", "command":"sh tests/rates.sh", "exit":1,
        "test":"rates", "wrong":"leave the old rates", "tail":"expected changed rates",
        "scenario":format!("{id}-1"), "example":"tests/rates.sh:1"}]);
    r.write("proofs.json", &proofs.to_string());
    let checks = r.report(id, "checks", &report_block("gdd-checks", "sealed"),
        &["--proofs", r.path("proofs.json").to_str().unwrap()]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    files
}

fn approve_scenarios(r: &Repo, id: &str, files: &[String; 2]) -> Run {
    r.gdd(&[
        "approve",
        id,
        "--of",
        "brief",
        "--version",
        "1",
        "--who",
        "@mars",
        "--where",
        "conversation",
        &files[0],
        &files[1],
    ])
}

fn review_red(r: &Repo, id: &str) -> Run {
    let pass = r.review_pass(
        id,
        "red",
        r#"```json
[{"command":"git diff --check","exit":0,"tail":""}]
```"#,
    );
    r.report(id, "review", &pass, &[])
}

#[test]
fn a_rise_with_confirmed_scenarios_uses_the_same_build_and_adds_person_review() {
    let r = project(Some("/src/pay/ @mars\n"), "    looks_at: [src/]\n");
    let files = checked_new_change(&r, "rates", &[]);
    let approval = approve_scenarios(&r, "rates", &files);
    assert_eq!(approval.code, 0, "{}", approval.out);
    let built = build(&r, "rates", "gdd-seal/rates", PAY);
    assert_eq!(built.facts["rose"], true, "{}", built.out);
    let next = step(&r, "rates", "gates");
    let color = r.gdd(&["color", "rates"]);
    assert_eq!(color.facts["color"], "red", "{}", color.out);
    assert_eq!(
        color.facts["next_command"],
        next.facts["state"]["next"]["command"]
    );
    let gates = r.named(next.facts["state"]["next"]["command"].as_str().unwrap());
    assert_eq!(gates.code, 0, "{}", gates.out);
    let launch = r.gdd(&["launch", "rates", "review"]);
    assert!(
        launch.facts["prompt"]
            .as_str()
            .unwrap()
            .contains("color is red"),
        "{}",
        launch.out
    );
    let review = review_red(&r, "rates");
    assert_eq!(review.code, 0, "{}", review.out);
    assert_eq!(review.facts["next"], "ask", "{}", review.out);
    assert!(review.has("--of change"), "{}", review.out);
    assert_eq!(
        r.log_lines("rates")
            .iter()
            .filter(|v| v["step"] == "build")
            .count(),
        1
    );
}

#[test]
fn a_rise_with_unconfirmed_scenarios_requests_only_confirmation_then_judges() {
    let r = project(Some("/src/pay/ @mars\n"), "    looks_at: [src/]\n");
    let files = checked_new_change(&r, "rates", &[]);
    build(&r, "rates", "gdd-seal/rates", PAY);
    let next = step(&r, "rates", "ask");
    assert!(next.has("gates: tests looks at what it touches"), "{}", next.out);
    let refused = r.gdd(&["gates", "rates"]);
    assert_eq!(
        refused.facts["refused"], "needs-approval",
        "{}",
        refused.out
    );
    assert_eq!(
        refused.facts["instead"],
        next.facts["state"]["next"]["command"]
    );
    assert!(
        refused.facts["instead"]
            .as_str()
            .unwrap()
            .contains("--of brief")
    );
    let approval = approve_scenarios(&r, "rates", &files);
    assert_eq!(approval.facts["next"], "gates", "{}", approval.out);
    let gates = r.named(approval.facts["next_command"].as_str().unwrap());
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(
        r.log_lines("rates")
            .iter()
            .filter(|v| v["step"] == "build")
            .count(),
        1
    );
}

#[test]
fn a_rise_requests_missing_hidden_examples_without_scheduling_a_rebuild() {
    let r = project(Some(""), "    looks_at: [src/]\n");
    let examples = tempfile::tempdir().unwrap();
    git(examples.path(), &["init", "-q"]);
    std::fs::write(examples.path().join("rates-hidden.txt"), "a private rates example\n").unwrap();
    git(examples.path(), &["add", "rates-hidden.txt"]);
    git(examples.path(), &["commit", "-qm", "Write the judge-only example"]);
    let hidden = git(examples.path(), &["rev-parse", "HEAD"]);
    let location = json!(examples.path());
    let config = r.read("gdd/gates.yaml");
    r.write(
        "gdd/gates.yaml",
        &format!("{config}guarantee: platform\nhidden: {location}\n"),
    );
    r.commit("The plan supports private examples");
    checked_new_change(&r, "rates", &[DOC]);
    build(&r, "rates", "gdd-seal/rates", PAY);
    let next = step(&r, "rates", "checks");
    assert!(next.has("missing hidden examples"), "{}", next.out);
    let report = report_block("gdd-checks", "sealed").replace(
        "caught: none",
        &format!("caught: none\nhidden: {hidden}"),
    );
    let checks = r.report("rates", "checks", &report, &[]);
    assert_eq!(checks.facts["next"], "gates", "{}", checks.out);
    assert_eq!(r.gdd(&["gates", "rates"]).code, 0);
}

#[test]
fn a_plan_can_still_require_the_person_to_approve_a_yellow_brief() {
    let r = project(Some(""), "");
    let config = r.read("gdd/gates.yaml");
    r.write(
        "gdd/gates.yaml",
        &format!("{config}colors:\n  yellow:\n    gates: [brief-approval]\n"),
    );
    r.commit("Require approval on yellow");
    let files = sealed_brief(&r, "page");
    let brief = r.gdd(&["brief", "page", &files[0], &files[1]]);
    assert_eq!(brief.facts["next"], "reading", "{}", brief.out);
    let reading = r.report("page", "reading", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(reading.facts["next"], "ask", "{}", reading.out);
    assert!(reading.has("--of brief"), "{}", reading.out);
}

#[test]
fn estimating_a_trusted_path_does_not_skip_the_scenarios_of_a_new_change() {
    let r = project(Some(""), "");
    let run = r.gdd(&["brief", "copy", "--paths", DOC]);
    assert_eq!(run.facts["refused"], "no-brief", "{}", run.out);
    assert!(run.has("its scenarios"), "{}", run.out);
}

#[test]
fn split_plan_diagnostics_name_the_file_to_edit() {
    let r = project(Some(""), "");
    let broken = r.read("gdd/gates.yaml").replace(
        "command: true && true",
        "command: true && true\n    on: someday",
    );
    r.write("gdd/gates.yaml", &broken);
    r.commit("Add an invalid trigger");
    let run = r.gdd(&["gates", "--whole"]);
    assert_ne!(run.code, 0, "{}", run.out);
    assert!(run.has("gdd/gates.yaml"), "{}", run.out);
    assert!(!run.has("gdd/blueprint.md"), "{}", run.out);
}

#[test]
fn the_round_excludes_protected_files_brought_in_from_main() {
    let r = project(Some("/src/pay/ @mars\n"), "");
    let brief = r.gdd(&["brief", "copy", "--nature", "text", "--paths", DOC]);
    assert_eq!(brief.facts["color"], "green", "{}", brief.out);
    r.write(PAY, "changed on main\n");
    r.commit("Update rates in another change");
    build(&r, "copy", "main", DOC);
    let next = step(&r, "copy", "gates");
    assert_eq!(next.facts["touched"], json!([DOC]), "{}", next.out);
    assert_eq!(next.facts["touched_color"], "green", "{}", next.out);
    let color = r.gdd(&["color", "copy"]);
    assert_eq!(color.facts["color"], "green", "{}", color.out);
    assert_eq!(color.facts["paths"], json!([DOC]), "{}", color.out);
}
