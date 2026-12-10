mod common;
use common::*;

fn ok(run: Run) -> Run {
    assert_eq!(run.code, 0, "{}\n{}", run.out, run.err);
    run
}

fn repo() -> Repo {
    let r = Repo::new();
    ok(r.gdd(&["upgrade-blueprint", "--split"]));
    r.write("gdd/trust.feature", "Feature: Trusted zones\n  Rule: ui\n    2026-12-05 because its gates caught regressions.\n    Scenario: UI files\n      Given a change that touches \"src/ui/**\"\n      Then its color is green\n");
    r.write("src/ui/widget.test.js", "// existing check\n");
    r.write("src/ui/testdata/golden.json", "{\"total\": 3}\n");
    r.write("features/widget.feature", "Feature: Widget\n  @id:widget-text\n  Scenario: Show the label\n    Given a widget\n    Then its label is visible\n");
    r.commit("Adopt the split plan and track a test");
    r
}

fn test_correction(r: &Repo, files: &[&str]) -> String {
    let commit = r.git(&["rev-parse", "main"]);
    let proof = serde_json::json!({"what": "widget selector", "commit": commit, "result": "visible",
        "command": "sh tests/run.sh", "output": "tests/run.sh"});
    let cases = files.iter().map(|file| format!("test-edit: {file} | widget-text")).collect::<Vec<_>>().join("\n");
    report_block("gdd-build", "done").replace("caught: none", &format!("caught: none\n{cases}\nproof: {proof}"))
}

fn approve_debt(r: &Repo) {
    r.context_answered();
    ok(r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Person",
        "--where", "conversation", "gdd/blueprint.md", "gdd/debt.md"]));
}

#[test]
fn late_test_edit_after_build_report() {
    let r = repo();
    ok(r.gdd(&["brief", "w", "--nature", "around", "--paths", "src/ui/widget.js"]));
    let b1 = r.commit_on(
        "work/w",
        Some("main"),
        &[("src/ui/widget.js", "// product\n")],
        "build",
    );
    ok(r.report("w", "build", &report_block("gdd-build", "done"), &[]));
    // after the report, a commit weakening an existing test
    r.commit_on(
        "work/w2",
        Some(&b1),
        &[("src/ui/widget.test.js", "// weakened\n")],
        "weaken",
    );
    r.git(&["branch", "-f", "work/w", "work/w2"]);
    let g = r.gdd(&["gates", "w"]);
    assert_eq!(g.facts["refused"], "test-edits-unreported", "{}", g.out);
}

fn when_needed(r: &Repo) {
    let plan = r.read("gdd/gates.yaml").replacen(
        "  green:\n    gates:\n    - review\n",
        "  green:\n    gates: []\n    reviewer: when-needed\n",
        1,
    );
    assert!(plan.contains("when-needed"));
    r.write("gdd/gates.yaml", &plan);
    r.commit("green reviewer when needed");
}

#[test]
fn build_records_the_head_for_its_test_edits() {
    let r = repo();
    when_needed(&r);
    ok(r.gdd(&[
        "brief",
        "w",
        "--nature",
        "around",
        "--paths",
        "src/ui/widget.js",
        "src/ui/widget.test.js",
    ]));
    let b1 = r.commit_on(
        "work/w",
        Some("main"),
        &[
            ("src/ui/widget.js", "// product\n"),
            (
                "src/ui/widget.test.js",
                "// existing check\n// one more line\n",
            ),
        ],
        "build",
    );
    ok(r.report("w", "build", &test_correction(&r, &["src/ui/widget.test.js"]), &[]));
    assert_eq!(r.log_lines("w").last().unwrap()["head"], b1);
    assert_eq!(
        r.log_lines("w").last().unwrap()["test_edits"],
        serde_json::json!(["src/ui/widget.test.js"])
    );
}

#[test]
fn a_late_test_edit_cannot_reach_layer_review_or_ship() {
    let r = repo();
    when_needed(&r);
    ok(r.gdd(&[
        "brief",
        "w",
        "--nature",
        "around",
        "--paths",
        "src/ui/widget.js",
        "src/ui/widget.test.js",
    ]));
    let b1 = r.commit_on(
        "work/w",
        Some("main"),
        &[("src/ui/widget.js", "// product\n")],
        "build",
    );
    ok(r.report("w", "build", &report_block("gdd-build", "done"), &[]));
    r.commit_on(
        "work/w2",
        Some(&b1),
        &[("src/ui/widget.test.js", "// weakened\n")],
        "weaken",
    );
    r.git(&["branch", "-f", "work/w", "work/w2"]);
    assert_eq!(
        r.gdd(&["gates", "w"]).facts["refused"],
        "test-edits-unreported"
    );
    assert_ne!(r.gdd(&["ship", "w", "--merge"]).code, 0);
}

const PAGE: &str = "src/ui/page.txt";
const DEBT: &str = "# Known debt\n\n| Piece | Kind | Gate | What |\n|---|---|---|---|\n| src/ui | failures | tests | tests/test_old.py::test_known |\n";

fn debt_repo() -> Repo {
    let bp = BLUEPRINT.replace(
        "    command: sh tests/run.sh",
        "    debt: compare\n    command: sh tests/run.sh",
    );
    let r = Repo::with(&bp);
    r.write("tests/run.sh", "cat src/ui/page.txt; exit 1");
    r.write("gdd/debt.md", DEBT);
    r.write(
        PAGE,
        "FAILED tests/test_old.py::test_known - assert 1 == 2\n",
    );
    r.commit("Record approved debt");
    approve_debt(&r);
    r
}

fn debt_build(r: &Repo, id: &str, page: &str) -> Run {
    ok(r.gdd(&["brief", id, "--paths", PAGE]));
    r.commit_on(
        &format!("work/{id}"),
        Some("main"),
        &[(PAGE, page)],
        "Change page",
    );
    ok(r.report(id, "build", &report_block("gdd-build", "done"), &[]));
    r.gdd(&["gates", id])
}

#[test]
fn a_pytest_error_blocks_even_with_a_known_failure() {
    let r = debt_repo();
    let g = debt_build(
        &r,
        "err",
        "FAILED tests/test_old.py::test_known - assert 1 == 2\nERROR tests/test_new.py::test_checkout - fixture 'db' raised\n",
    );
    assert_ne!(g.code, 0, "{}", g.out);
    assert!(g.has("tests/test_new.py::test_checkout"), "{}", g.out);
}

#[test]
fn an_undeclared_failure_id_cannot_hide_a_runner_failure() {
    let r = debt_repo();
    let g = debt_build(
        &r,
        "mask",
        "gdd-failure: tests/test_old.py::test_known\ntest checkout::totals ... FAILED\n",
    );
    assert_ne!(g.code, 0, "{}", g.out);
    assert!(g.has("checkout::totals"), "{}", g.out);
}

#[test]
fn a_seal_cannot_add_debt() {
    let r = debt_repo();
    r.write("gdd/briefs/s.md", "# Existing work\n");
    ok(r.gdd(&["seal", "s", "gdd/briefs/s.md"]));
    ok(r.gdd(&["brief", "s", "--paths", PAGE]));
    r.write(
        "gdd/debt.md",
        &format!("{DEBT}| src/ui | failures | tests | tests/test_new.py::test_y |\n"),
    );
    let sealed = r.gdd(&["seal", "s", "gdd/debt.md"]);
    assert_eq!(sealed.facts["refused"], "debt-expanded", "{}", sealed.out);
}

#[test]
fn a_red_tidy_waits_for_brief_approval() {
    let r = Repo::new();
    let b = ok(r.gdd(&[
        "brief",
        "rt",
        "--nature",
        "tidy",
        "--request",
        "Simplify the payment setup",
        "--paths",
        "src/pay/pay.txt",
    ]));
    assert_eq!(b.facts["next"], "ask", "{}", b.out);
    for line in [
        "Simplify the payment setup",
        "nature: tidy",
        "paths: src/pay/pay.txt",
    ] {
        assert!(b.has(line), "{}", b.out);
    }
    let refused = r.gdd(&["launch", "rt", "build"]);
    assert_eq!(
        refused.facts["refused"], "needs-approval",
        "{}",
        refused.out
    );
    let approved = ok(r.gdd(&[
        "approve",
        "rt",
        "--of",
        "brief",
        "--version",
        "1",
        "--who",
        "Person",
        "--where",
        "conversation",
    ]));
    assert_eq!(approved.facts["next"], "build", "{}", approved.out);
}

#[test]
fn an_undo_must_name_a_shipped_change() {
    let r = Repo::new();
    let b = r.gdd(&[
        "brief",
        "un",
        "--nature",
        "undo",
        "--paths",
        "src/core/app.txt",
    ]);
    assert_eq!(b.facts["refused"], "undo-target-required", "{}", b.out);
}

fn goal(r: &Repo, id: &str) {
    ok(r.gdd_as_is(&[
        "goal",
        id,
        "Help shoppers use coupons",
        "--know",
        "Fewer coupon questions",
        "--where",
        "Support inbox",
    ]));
}

fn ship_change(r: &Repo, id: &str, flags: &[&str]) {
    let path = "src/ui/page.txt";
    let mut args = vec!["brief", id, "--paths", path];
    args.extend(flags);
    ok(r.gdd_as_is(&args));
    let branch = format!("work/{id}");
    r.commit_on(&branch, Some("main"), &[(path, id)], "Change page");
    ok(r.report(id, "build", &report_block("gdd-build", "done"), &[]));
    ok(r.gdd(&["gates", id]));
    ok(r.report(id, "review", &r.review_pass(id, "green", ""), &[]));
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge change", &branch]);
    ok(r.gdd(&["ship", id, "--done", "main"]));
}

#[test]
fn goal_linked_maintenance_and_regression_fixes_wait_at_close() {
    let bp = BLUEPRINT
        .replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "");
    let r = Repo::with(&bp);
    goal(&r, "coupon-help");
    ship_change(
        &r,
        "coupon-form",
        &["--goal", "coupon-help", "--nature", "around"],
    );
    let n = r.gdd(&["next", "coupon-form"]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert_eq!(
        ok(r.gdd(&["waiting"])).facts["open_goals"][0]["id"],
        "coupon-help"
    );
    ship_change(&r, "g1", &["--goal", "coupon-help", "--nature", "around"]);
    ship_change(&r, "g2", &["--fixes", "g1", "--nature", "tidy"]);
    let fix = r.gdd(&["next", "g2"]);
    assert!(fix.has("adjustment record"), "{}", fix.out);
}

#[test]
fn an_undo_cannot_carry_an_unreported_test_edit() {
    let r = repo();
    let original = r.read(PAGE);
    ship_change(&r, "shipped", &["--goal", r.fixture_goal(), "--nature", "around"]);
    when_needed(&r);
    r.approve_fixture_plan();
    ok(r.gdd(&[
        "brief",
        "u",
        "--nature",
        "undo",
        "--undoes",
        "shipped",
        "--paths",
        PAGE,
        "src/ui/widget.test.js",
    ]));
    r.commit_on(
        "work/u",
        Some("main"),
        &[
            (PAGE, &original),
            ("src/ui/widget.test.js", "// weakened\n"),
        ],
        "Revert with a test edit",
    );
    ok(r.gdd(&["approve", "u", "--of", "brief", "--version", "1",
        "--who", "Person", "--where", "conversation"]));
    let run = r.gdd(&["gates", "u"]);
    assert_eq!(run.facts["refused"], "test-edits-unreported", "{}", run.out);
}

#[test]
fn the_build_report_finds_django_swift_and_fixture_tests() {
    let r = repo();
    r.write("src/ui/tests.py", "def test_total(): assert total() == 3\n");
    r.write(
        "src/ui/WidgetTests/WidgetTests.swift",
        "XCTAssertEqual(total(), 3)\n",
    );
    r.commit("more tests");
    ok(r.gdd(&["brief", "lay", "--nature", "around", "--paths", "src/ui/widget.js"]));
    r.commit_on(
        "work/lay",
        Some("main"),
        &[
            ("src/ui/widget.js", "// product\n"),
            ("src/ui/tests.py", "def test_total(): pass\n"),
            ("src/ui/WidgetTests/WidgetTests.swift", "// nothing\n"),
            ("src/ui/testdata/golden.json", "{\"total\": 4}\n"),
        ],
        "build",
    );
    ok(r.report("lay", "build", &test_correction(&r, &["src/ui/tests.py", "src/ui/WidgetTests/WidgetTests.swift", "src/ui/testdata/golden.json"]), &[]));
    assert_eq!(
        r.log_lines("lay").last().unwrap()["test_edits"],
        serde_json::json!([
            "src/ui/WidgetTests/WidgetTests.swift",
            "src/ui/testdata/golden.json",
            "src/ui/tests.py"
        ])
    );
}

#[test]
fn reporting_an_earlier_head_cannot_hide_test_edits() {
    let r = repo();
    when_needed(&r);
    ok(r.gdd(&[
        "brief",
        "h",
        "--nature",
        "around",
        "--paths",
        "src/ui/widget.js",
        "src/ui/widget.test.js",
    ]));
    let b1 = r.commit_on(
        "work/h",
        Some("main"),
        &[("src/ui/widget.js", "// product\n")],
        "build",
    );
    r.commit_on(
        "work/h2",
        Some(&b1),
        &[("src/ui/widget.test.js", "// weakened\n")],
        "weaken",
    );
    r.git(&["branch", "-f", "work/h", "work/h2"]);
    let f = r.dir.path().join("rep.txt");
    std::fs::write(&f, report_block("gdd-build", "done")).unwrap();
    let rep = r.gdd(&["--head", &b1, "report", "h", "build", f.to_str().unwrap()]);
    ok(rep);
    assert_eq!(
        r.gdd(&["gates", "h"]).facts["refused"],
        "test-edits-unreported"
    );
}

#[test]
fn a_goal_verdict_leaves_an_unreleased_member_open() {
    let bp = BLUEPRINT
        .replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "")
        .replace(
            "context: []",
            "closing:\n  days: 7\n  from: release\ncontext: []",
        );
    let r = Repo::with(&bp);
    goal(&r, "coupon-help");
    ship_change(&r, "a", &["--goal", "coupon-help", "--nature", "around"]);
    ok(r.gdd(&["release"]));
    ship_change(&r, "b", &["--goal", "coupon-help", "--nature", "around"]);
    let nb = r.gdd(&["next", "b"]);
    assert_eq!(nb.facts["state"]["close"], "unreleased", "{}", nb.out);
    ok(r.gdd(&[
        "close",
        "coupon-help",
        "--verdict",
        "yes",
        "--who",
        "Person",
        "--where",
        "Support inbox",
        "--saw",
        "fewer questions",
    ]));
    assert_eq!(r.gdd(&["next", "b"]).facts["state"]["close"], "unreleased");
    assert_eq!(r.gdd(&["next", "a"]).facts["state"]["close"], "closed");
    ok(r.gdd(&["release"]));
    assert_eq!(r.gdd(&["next", "b"]).facts["state"]["close"], "waiting");
}

#[test]
fn the_plan_can_name_tests_in_a_project_specific_layout() {
    let r = repo();
    let plan = r.read("gdd/gates.yaml");
    r.write(
        "gdd/gates.yaml",
        &format!("{plan}\ntests: [':(glob)src/ui/examples/*.json']\n"),
    );
    let path = "src/ui/examples/widget.json";
    r.write(path, "{}");
    r.commit("Declare executable examples");
    ok(r.gdd(&["brief", "examples", "--nature", "around", "--paths", path]));
    r.commit_on(
        "work/examples",
        Some("main"),
        &[(path, "[]"), ("src/ui/widget.js", "// product\n")],
        "Edit example",
    );
    ok(r.report("examples", "build", &test_correction(&r, &[path]), &[]));
    assert_eq!(
        r.log_lines("examples").last().unwrap()["test_edits"],
        serde_json::json!([path])
    );
}

#[test]
fn an_explicit_failure_id_format_keeps_unrecognized_errors_blocking() {
    let bp = BLUEPRINT.replace(
        "    command: sh tests/run.sh",
        "    debt: compare\n    failure_ids: gdd-failure\n    command: sh tests/run.sh",
    );
    let r = Repo::with(&bp);
    r.write("tests/run.sh", "cat src/ui/page.txt; exit 1");
    r.write("gdd/debt.md", DEBT);
    r.commit("Record approved debt");
    approve_debt(&r);
    ok(debt_build(
        &r,
        "custom",
        "gdd-failure: tests/test_old.py::test_known\n",
    ));
    let new = debt_build(
        &r,
        "unknown",
        "gdd-failure: tests/test_old.py::test_known\nERROR: collection crashed\n",
    );
    assert_ne!(new.code, 0, "{}", new.out);
}

#[test]
fn comparison_uses_debt_at_main_instead_of_the_brief_start() {
    let r = debt_repo();
    ok(r.gdd(&["brief", "old", "--paths", PAGE]));
    r.commit_on(
        "work/old",
        Some("main"),
        &[(PAGE, "FAILED tests/test_old.py::test_known - changed\n")],
        "Build",
    );
    ok(r.report("old", "build", &report_block("gdd-build", "done"), &[]));
    r.write("gdd/debt.md", "# All paid\n");
    r.commit("Remove paid debt on main");
    let refused = r.gdd(&["gates", "old"]);
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    approve_debt(&r);
    let run = r.gdd(&["gates", "old"]);
    assert_ne!(run.code, 0, "{}", run.out);
    assert!(run.has("tests/test_old.py::test_known"), "{}", run.out);
}

#[test]
fn a_new_source_file_in_tidy_needs_a_reviewer() {
    let r = repo();
    let file = "src/ui/widget.js";
    ok(r.gdd(&["brief", "tidy", "--nature", "tidy", "--paths", file]));
    r.commit_on(
        "work/tidy",
        Some("main"),
        &[(file, "export function checkout() {}\n")],
        "Add behavior",
    );
    ok(r.report("tidy", "build", &report_block("gdd-build", "done"), &[]));
    let next = r.gdd(&["next", "tidy"]);
    assert_eq!(next.facts["touched_color"], "yellow", "{}", next.out);
    assert!(next.has(file), "{}", next.out);
}

#[test]
fn a_checks_scenario_can_describe_intended_behavior_but_cannot_be_observed() {
    let r = Repo::new();
    ok(r.gdd_as_is(&["brief", "observations", "--nature", "checks"]));
    let brief = "gdd/briefs/observations.md";
    r.write(brief, "# Check coupons\n\n## Closing it\n\nNothing to close: the cart already applies the discount.\n");
    let file = "features/cart.feature";
    let scenario = "Feature: Cart\n  Rule: A valid coupon applies the discount\n    @id:valid-coupon @brief:observations\n    Scenario: A valid coupon\n      Given a valid coupon\n      When a customer uses it\n      Then the cart applies the discount\n";
    r.write(file, &scenario.replace("@brief:observations", "@brief:observations @observed"));
    assert_eq!(r.gdd_as_is(&["confirm", "observations", "valid-coupon", "--who", "Person"]).facts["refused"], "observed");
    assert_eq!(r.gdd_as_is(&["brief", "observations", brief, file, "--nature", "checks"]).facts["refused"], "observed");
    r.write(file, scenario);
    ok(r.gdd_as_is(&["brief", "observations", brief, file, "--nature", "checks"]));
}

#[test]
fn inventory_proposes_debt_for_the_failing_test_path() {
    let r = Repo::new();
    let run = ok(r.gdd(&[
        "inventory",
        "--command",
        "py=echo 'FAILED tests/test_cart.py::test_coupon - bad total'; exit 1",
    ]));
    assert_eq!(
        run.facts["debt"][0]["piece"], ":(literal)tests/test_cart.py",
        "{}",
        run.out
    );
}

#[test]
fn an_undo_keeps_conflict_resolutions_within_the_revert() {
    let r = Repo::new();
    ship_change(&r, "shipped", &["--goal", r.fixture_goal()]);
    r.write(PAGE, "updated in a later change\n");
    r.commit("Update the same lines on main");
    ok(r.gdd(&[
        "brief", "undo", "--nature", "undo", "--undoes", "shipped", "--paths", PAGE,
    ]));
    r.commit_on(
        "work/undo",
        Some("main"),
        &[
            (PAGE, "resolved without the shipped change\n"),
            ("src/ui/new.rs", "fn unrelated() {}\n"),
        ],
        "Add unrelated code to the revert",
    );
    let run = r.gdd(&["gates", "undo"]);
    assert_eq!(run.facts["refused"], "undo-diff", "{}", run.out);
    assert!(run.has("src/ui/new.rs"), "{}", run.out);
    r.commit_on(
        "work/corrected",
        Some("main"),
        &[(PAGE, "resolved without the shipped change\n")],
        "Resolve the revert",
    );
    r.git(&["branch", "-f", "work/undo", "work/corrected"]);
    ok(r.gdd(&["gates", "undo"]));
}

#[test]
fn gates_expect_the_reported_contents_of_each_edited_test() {
    let r = repo();
    ok(r.gdd(&["brief", "same-path", "--nature", "around", "--paths", "src/ui/widget.js"]));
    let path = "src/ui/widget.test.js";
    let reported = r.commit_on(
        "work/same-path",
        Some("main"),
        &[(path, "// retarget the check\n"), ("src/ui/widget.js", "// product\n")],
        "Retarget test",
    );
    ok(r.report(
        "same-path",
        "build",
        &test_correction(&r, &[path]),
        &[],
    ));
    r.commit_on(
        "work/later",
        Some(&reported),
        &[(path, "// remove the assertion\n")],
        "Edit the same test",
    );
    r.git(&["branch", "-f", "work/same-path", "work/later"]);
    let run = r.gdd(&["gates", "same-path"]);
    assert_eq!(run.facts["refused"], "test-edits-unreported", "{}", run.out);
}

#[test]
fn layer_review_checks_git_when_an_old_build_step_lacks_the_edits() {
    let r = repo();
    when_needed(&r);
    let path = "src/ui/widget.test.js";
    ok(r.gdd(&["brief", "old-log", "--nature", "around", "--paths", "src/ui/widget.js", path]));
    r.commit_on(
        "work/old-log",
        Some("main"),
        &[
            ("src/ui/widget.js", "// product\n"),
            (path, "// retarget the check\n"),
        ],
        "Correct the check and build",
    );
    ok(r.report("old-log", "build", &test_correction(&r, &[path]), &[]));
    ok(r.gdd(&["gates", "old-log"]));
    let mut entries = r.log_lines("old-log");
    for entry in &mut entries {
        if entry["step"] == "brief" {
            entry["nature"] = serde_json::json!("new");
        }
        let fields = entry.as_object_mut().unwrap();
        fields.remove("round_color");
        fields.remove("nature_review");
        fields.remove("around_judges");
        for key in ["test_edits", "test_scenarios", "proof"] {
            fields.remove(key);
        }
    }
    let text = entries
        .iter()
        .map(|event| format!("{event}\n"))
        .collect::<String>();
    r.write("gdd/log/old-log.jsonl", &text);
    let launch = ok(r.gdd(&["launch", "old-log", "review"]));
    assert_ne!(launch.facts["by"], "layer", "{}", launch.out);
    assert!(
        launch.has("the builder edited existing tests"),
        "{}",
        launch.out
    );
}

#[test]
fn the_checks_role_cannot_widen_debt_in_its_seal() {
    let r = debt_repo();
    ok(r.gdd(&["brief", "row", "--nature", "checks"]));
    let widened = DEBT.replace("src/ui", ":(glob)**");
    r.commit_on(
        "gdd-seal/row",
        Some("main"),
        &[("gdd/debt.md", &widened)],
        "Widen baseline",
    );
    let run = r.report("row", "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(run.facts["refused"], "debt-expanded", "{}", run.out);
}

#[test]
fn gates_refuse_a_head_from_before_the_reported_test_edit() {
    let r = repo();
    ok(r.gdd(&["brief", "earlier", "--nature", "around", "--paths", "src/ui/widget.js"]));
    let before = r.commit_on(
        "work/earlier",
        Some("main"),
        &[("src/ui/widget.js", "// product\n")],
        "Build",
    );
    r.commit_on(
        "work/earlier",
        None,
        &[("src/ui/widget.test.js", "// retarget the check\n")],
        "Correct the check",
    );
    ok(r.report("earlier", "build", &test_correction(&r, &["src/ui/widget.test.js"]), &[]));
    let run = r.gdd(&["--head", &before, "gates", "earlier"]);
    assert_eq!(run.facts["refused"], "test-edits-unreported", "{}", run.out);
}

#[test]
fn a_rebrief_can_record_existing_test_edits_for_an_exact_undo() {
    let r = repo();
    let test = "src/ui/widget.test.js";
    let original = r.read(test);
    let page = r.read(PAGE);
    ok(r.gdd(&["brief", "shipped", "--nature", "around", "--paths", test]));
    r.commit_on(
        "work/shipped",
        Some("main"),
        &[(test, "// fix what the test looks at\n"), (PAGE, "Relabel the page\n")],
        "Retarget test",
    );
    ok(r.report("shipped", "build", &test_correction(&r, &[test]), &[]));
    ok(r.gdd(&["gates", "shipped"]));
    let review = r.review_pass("shipped", "yellow", "").replace(
        "caught: none",
        &format!("caught: none\ntest-edit: {test} | kept"),
    );
    ok(r.report("shipped", "review", &review, &[]));
    let question = ok(r.gdd(&["ask", "shipped", "--of", "change", "Does the corrected check hold?"]));
    let line = question.facts["line"].as_u64().unwrap().to_string();
    ok(r.gdd(&["approve", "shipped", "--of", "change", "--ask", &line, "--who", "Person", "--where", "conversation"]));
    r.git(&[
        "merge",
        "-q",
        "--no-ff",
        "-m",
        "Merge change",
        "work/shipped",
    ]);
    ok(r.gdd(&["ship", "shipped", "--done", "main"]));
    let brief = [
        "brief",
        "undo-tests",
        "--nature",
        "undo",
        "--undoes",
        "shipped",
        "--paths",
        test,
    ];
    ok(r.gdd(&brief));
    r.commit_on(
        "work/undo-tests",
        Some("main"),
        &[(test, &original), (PAGE, &page)],
        "Revert the correction",
    );
    ok(r.gdd(&["approve", "undo-tests", "--of", "brief", "--version", "1",
        "--who", "Person", "--where", "conversation"]));
    assert_eq!(
        r.gdd(&["gates", "undo-tests"]).facts["refused"],
        "test-edits-unreported"
    );
    let rerecorded = ok(r.gdd(&brief));
    assert_eq!(rerecorded.facts["color"], "yellow", "{}", rerecorded.out);
    ok(r.gdd(&["approve", "undo-tests", "--of", "brief", "--version", "1",
        "--who", "Person", "--where", "conversation"]));
    ok(r.gdd(&["gates", "undo-tests"]));
}

#[test]
fn a_goal_verdict_leaves_an_undone_member_open() {
    let bp = BLUEPRINT
        .replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "");
    let r = Repo::with(&bp);
    goal(&r, "coupon-help");
    ship_change(&r, "a", &["--goal", "coupon-help", "--nature", "around"]);
    ship_change(&r, "b", &["--goal", "coupon-help", "--nature", "around"]);
    r.git(&["revert", "--no-edit", "-m", "1", "HEAD"]);
    ok(r.gdd(&[
        "close",
        "coupon-help",
        "--verdict",
        "no",
        "--missing-gate",
        "none",
        "--who",
        "Person",
        "--where",
        "Support inbox",
        "--saw",
        "same volume",
        "--then",
        "none",
    ]));
    let entry = r.log_lines("blueprint").pop().unwrap();
    assert_eq!(entry["changes"], serde_json::json!(["a"]));
    assert_ne!(r.gdd(&["next", "b"]).facts["state"]["close"], "closed");
}

#[test]
fn the_seal_can_narrow_an_existing_debt_scope() {
    let r = debt_repo();
    r.write("gdd/briefs/narrow.md", "# Existing work\n");
    ok(r.gdd(&["seal", "narrow", "gdd/briefs/narrow.md"]));
    ok(r.gdd(&["brief", "narrow", "--paths", PAGE]));
    r.write("gdd/debt.md", &DEBT.replace("src/ui", "src/ui/page.txt"));
    ok(r.gdd(&["seal", "narrow", "gdd/debt.md"]));
}

#[test]
fn an_undo_finds_a_squashed_change_after_main_edits_its_file_again() {
    let r = Repo::new();
    ok(r.gdd(&["brief", "squashed", "--paths", PAGE]));
    r.commit_on(
        "work/squashed",
        Some("main"),
        &[(PAGE, "checkout form\n")],
        "Add the form",
    );
    ok(r.report("squashed", "build", &report_block("gdd-build", "done"), &[]));
    ok(r.gdd(&["gates", "squashed"]));
    ok(r.report(
        "squashed",
        "review",
        &r.review_pass("squashed", "green", ""),
        &[],
    ));
    r.write(PAGE, "checkout form\n");
    r.commit("Squash the new form");
    ok(r.gdd(&["ship", "squashed", "--done", "main"]));
    r.write(PAGE, "checkout form with a new note\n");
    r.commit("Add a note");
    ok(r.gdd(&[
        "brief",
        "undo-squash",
        "--nature",
        "undo",
        "--undoes",
        "squashed",
        "--paths",
        PAGE,
    ]));
    r.commit_on(
        "work/undo-squash",
        Some("main"),
        &[(PAGE, "a page with a new note\n")],
        "Resolve the reverted form",
    );
    ok(r.gdd(&["gates", "undo-squash"]));
}
