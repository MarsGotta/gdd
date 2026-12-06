mod common;
use common::*;

const PAGE: &str = "src/ui/page.txt";
const DEBT: &str = "# Known debt\n\n| Piece | Kind | Gate | What |\n|---|---|---|---|\n| src/ui | failures | tests | old assertion |\n";

fn build(r: &Repo, id: &str, page: &str) {
    let brief = r.gdd(&["brief", id, "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on(
        &format!("work/{id}"),
        Some("main"),
        &[(PAGE, page)],
        "Change page",
    );
    let report = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
}

// Read product data through the gate's checked-in runner.
fn comparison(script: &str) -> Repo {
    let bp = BLUEPRINT.replace("    command: sh tests/run.sh",
        "    debt: compare\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    r.write("tests/run.sh", script);
    r.commit("Install the comparison gate");
    r
}

fn approve_debt(r: &Repo) {
    r.context_answered();
    let approval = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Person",
        "--where", "conversation", "gdd/blueprint.md", "gdd/debt.md"]);
    assert_eq!(approval.code, 0, "{}", approval.out);
}

#[test]
fn comparison_warns_about_old_failures_and_blocks_a_new_one() {
    let r = comparison("cat src/ui/page.txt; exit 1");
    r.write("gdd/debt.md", DEBT);
    r.commit("Record approved debt");
    approve_debt(&r);
    build(&r, "old", "old assertion\n");
    let old = r.gdd(&["gates", "old"]);
    assert_eq!(old.code, 0, "{}", old.out);
    assert!(old.has("old assertion"), "{}", old.out);
    assert_eq!(old.facts["gates"][1]["result"], "reported");

    build(&r, "new", "old assertion\nnew assertion\n");
    let new = r.gdd(&["gates", "new"]);
    assert_eq!(new.code, 1, "{}", new.out);
    assert!(new.has("new assertion"), "{}", new.out);
}

#[test]
fn a_failure_that_disappeared_blocks_if_it_comes_back() {
    let r = comparison("if grep -qx fixed src/ui/page.txt; then exit 0; fi; cat src/ui/page.txt; exit 1");
    r.write("gdd/debt.md", DEBT);
    r.commit("Record approved debt");
    approve_debt(&r);
    build(&r, "fixed", "fixed\n");
    let fixed = r.gdd(&["gates", "fixed"]);
    assert_eq!(fixed.code, 0, "{}", fixed.out);
    let entries = r.log_lines("fixed");
    assert_eq!(
        entries.last().unwrap()["debt_paid"][0]["what"],
        "old assertion"
    );
    build(&r, "regression", "old assertion\n");
    let regression = r.gdd(&["gates", "regression"]);
    assert_eq!(regression.code, 1, "{}", regression.out);
}

#[test]
fn an_observed_scenario_cannot_enter_the_seal_until_confirmed() {
    let r = Repo::new();
    let path = "features/coupon.feature";
    let observed = "Feature: Coupon\n  @id:valid-coupon @brief:a1 @observed\n  Scenario: A valid coupon\n    Given a valid coupon\n    When a customer uses it\n    Then the cart applies the discount\n";
    r.write(path, observed);
    for refused in [
        r.gdd_as_is(&["brief", "a1", "--nature", "debt", path]),
        r.gdd_as_is(&["seal", "a1", path]),
        r.gdd_as_is(&["confirm", "a1", "valid-coupon", "--who", "Person"]),
    ] {
        assert_eq!(refused.facts["reason"], "observed", "{}", refused.out);
        assert!(refused.facts["instead"].as_str().unwrap().contains("gdd brief a1 --nature debt"), "{}", refused.out);
        assert!(refused.facts["instead"].as_str().unwrap().contains("gdd confirm a1"), "{}", refused.out);
    }
    let brief = r.gdd_as_is(&["brief", "a1", "--nature", "debt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let seal = r.gdd_as_is(&["seal", "a1", path]);
    assert_eq!(seal.facts["reason"], "observed", "{}", seal.out);
    r.write(path, &observed.replace(" @observed", ""));
    let unconfirmed = r.gdd_as_is(&["seal", "a1", path]);
    assert_eq!(
        unconfirmed.facts["reason"], "observed",
        "{}",
        unconfirmed.out
    );
    r.write(path, observed);
    let confirm = r.gdd_as_is(&["confirm", "a1", "valid-coupon", "--who", "Person"]);
    assert_eq!(confirm.code, 0, "{}", confirm.out);
    assert!(r.read(path).contains("@id:valid-coupon @brief:a1"));
    assert!(!r.read(path).contains("@observed"));
    let seal = r.gdd_as_is(&["seal", "a1", path]);
    assert_eq!(seal.code, 0, "{}", seal.out);
    r.commit_on("gdd-seal/a1", None, &[("tests/coupon.sh", "grep -q . src/ui/page.txt
")], "Seal the coupon check");
    let checks = r.report("a1", "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    let gates = r.gdd(&["gates", "a1"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(r.git(&["show", "gdd-seal/a1:features/coupon.feature"]).contains("@id:valid-coupon"));
}

#[test]
fn unittest_failure_seen_on_base_is_recorded_and_shown_once() {
    let r = comparison("cat src/ui/page.txt; exit 1");
    let failure = "test_label (test_widget.WidgetTests.test_label) ... FAIL\nFAIL: test_label (test_widget.WidgetTests.test_label)\nFAILED (failures=1)\n";
    r.write(PAGE, failure);
    let base = r.commit("The baseline already fails");
    build(&r, "old-label", &format!("{failure}\n"));
    let gates = r.gdd(&["gates", "old-label"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    let events = r.log_lines("old-label");
    let debt = &events.last().unwrap()["debt_found"][0];
    assert_eq!(debt["base"], base);
    assert_eq!(debt["what"], "test_widget.WidgetTests.test_label");
    assert_eq!(debt["gate"], "tests");
    let next = r.gdd(&["next", "old-label"]);
    assert_eq!(next.facts["debt"].as_array().unwrap().len(), 1, "{}", next.out);
    let next_brief = r.gdd(&["brief", "another-label", "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(next_brief.facts["debt"].as_array().unwrap().len(), 1, "{}", next_brief.out);
}

#[test]
fn an_unapproved_row_cannot_excuse_a_new_failure() {
    let r = comparison("cat src/ui/page.txt; exit 1");
    r.write(PAGE, "different output on base\n");
    r.commit("Set the comparison baseline");
    build(&r, "regression", "old assertion\n");
    r.write("gdd/debt.md", DEBT);
    r.commit("Add an unapproved debt row");
    let gates = r.gdd(&["gates", "regression"]);
    assert_eq!(gates.facts["refused"], "needs-approval", "{}", gates.out);
}

#[test]
fn a_handwritten_debt_record_cannot_excuse_a_new_failure() {
    let r = comparison("cat src/ui/page.txt; exit 1");
    build(&r, "regression", "new assertion\n");
    let event = serde_json::json!({
        "contract": "gdd/2", "ts": "2026-12-06T09:00:00Z", "brief": "other",
        "event": "step", "step": "gates",
        "debt_found": [{"piece": "src/ui", "kind": "failures", "gate": "tests", "what": "new assertion"}],
    });
    r.write("gdd/log/other.jsonl", &format!("{event}\n"));

    let gates = r.gdd(&["gates", "regression"]);
    assert_eq!(gates.facts["gates"][1]["result"], "fail", "{}", gates.out);
    assert!(gates.has("found a new or unrecognized failure. new assertion"), "{}", gates.out);
}

#[test]
fn a_handwritten_debt_payment_cannot_remove_a_known_failure() {
    let r = comparison("cat src/ui/page.txt; exit 1");
    r.write("gdd/debt.md", DEBT);
    r.commit("Record approved debt");
    approve_debt(&r);
    build(&r, "known", "old assertion\n");
    let event = serde_json::json!({
        "contract": "gdd/2", "ts": "2026-12-06T09:00:00Z", "brief": "other",
        "event": "step", "step": "gates",
        "debt_paid": [{"piece": "src/ui", "kind": "failures", "gate": "tests", "what": "old assertion"}],
    });
    r.write("gdd/log/other.jsonl", &format!("{event}\n"));

    let gates = r.gdd(&["gates", "known"]);
    assert_eq!(gates.facts["gates"][1]["result"], "reported", "{}", gates.out);
}

#[test]
fn comparison_uses_the_recorded_start_when_the_builder_branches_from_an_old_failure() {
    let r = comparison("if grep -qx fixed src/ui/page.txt; then exit 0; fi; cat src/ui/page.txt; exit 1");
    r.write(PAGE, "fixed\n");
    r.commit("Start with a passing gate");
    let brief = r.gdd(&["brief", "regression", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.write(PAGE, "old assertion\n");
    let old_failure = r.commit("A failure on main after the brief");
    r.write(PAGE, "fixed\n");
    r.commit("Fix the failure on main");

    r.commit_on("work/regression", Some(&old_failure), &[(PAGE, "old assertion\n\n")], "Edit the old page");
    let build = r.report("regression", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd(&["gates", "regression"]);
    assert_eq!(gates.facts["gates"][1]["result"], "fail", "{}", gates.out);
    assert!(gates.has("found a new or unrecognized failure. old assertion"), "{}", gates.out);
}

#[test]
fn comparison_moves_to_the_layers_recorded_merge_of_main() {
    let r = comparison("if grep -qx fixed src/ui/page.txt; then exit 0; fi; cat src/ui/page.txt; exit 1");
    r.write(PAGE, "fixed\n");
    r.commit("Start with a passing gate");
    let brief = r.gdd(&["brief", "merge-debt", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.write(PAGE, "old assertion\n");
    r.commit("A failure on main after the brief");
    let seal = r.gdd(&["seal", "merge-debt", "--merge-main"]);
    assert_eq!(seal.code, 0, "{}", seal.out);
    let baseline = seal.facts["commit"].as_str().unwrap();

    r.commit_on("work/merge-debt", Some(baseline), &[(PAGE, "old assertion\n\n")], "Edit the page");
    let build = r.report("merge-debt", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd(&["gates", "merge-debt"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(gates.facts["debt_found"][0]["base"], baseline, "{}", gates.out);
}

#[test]
fn a_role_cannot_confirm_an_observed_scenario() {
    let r = Repo::new();
    assert_eq!(r.gdd_as_is(&["brief", "observe", "--nature", "debt"]).code, 0);
    let path = "features/widget.feature";
    r.write(path, "Feature: Widget\n  @id:label @brief:observe @observed\n  Scenario: Show a label\n    Given a widget\n    Then the label is visible\n");
    let result = r.gdd_env(&["confirm", "observe", "label", "--who", "Person"], &[("GDD_AUTOMATION", "role")]);
    assert_eq!(result.facts["refused"], "automation-guard", "{}", result.out);
    let seat = r.gdd(&["seat", "observe", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(seat.code, 0, "{}", seat.out);
    let refused = r.gdd(&["confirm", "observe", "label", "--who", "Reader"]);
    assert_eq!(refused.facts["refused"], "needs-person", "{}", refused.out);
    assert!(r.read(path).contains("@observed"));
}

#[test]
fn base_reproduction_runs_the_gates_that_produce_its_inputs() {
    let bp = BLUEPRINT.replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "")
        .replace("  - id: tests\n", "  - id: prepare-input\n    type: machine\n    command: touch .ready\n  - id: tests\n    after: [prepare-input]\n")
        .replace("    command: sh tests/run.sh",
            "    debt: compare\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    r.write("tests/run.sh", "test -f .ready || exit 2; cat src/ui/page.txt; exit 1");
    r.write(PAGE, "old assertion\n");
    let base = r.commit("The gate fails when its input is ready");
    let brief = r.gdd(&["brief", "base-input", "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on("work/base-input", Some("main"), &[(PAGE, "old assertion\n\n")], "Edit the page");
    assert_eq!(r.report("base-input", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let gates = r.gdd(&["gates", "base-input"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(gates.facts["debt_found"][0]["base"], base);
    assert_eq!(gates.facts["debt_found"][0]["what"], "old assertion");
}

#[test]
fn the_builder_gets_debt_for_planned_and_touched_pieces() {
    let r = Repo::new();
    r.write("gdd/debt.md", &format!("{DEBT}| src/core | scenarios | | existing filters |\n| src/pay | checks | | unrelated debt |\n"));
    r.commit("Record the debt in each piece");
    approve_debt(&r);
    let id = "debt-prompt";
    assert_eq!(r.gdd(&["brief", id, "--nature", "tidy", "--paths", PAGE]).code, 0);
    let first = r.gdd(&["launch", id, "build"]);
    let prompt = first.facts["prompt"].as_str().expect(&first.out);
    assert!(prompt.contains("old assertion") && !prompt.contains("existing filters"), "{prompt}");
    r.commit_on("work/debt-prompt", Some("main"), &[("src/core/app.txt", "change\n")], "Touch the core piece");
    let next = r.gdd(&["launch", id, "build"]);
    let prompt = next.facts["prompt"].as_str().expect(&next.out);
    assert!(prompt.contains("old assertion") && prompt.contains("existing filters"), "{prompt}");
    assert!(!prompt.contains("unrelated debt"), "{prompt}");
}

#[test]
fn a_junit_gate_compares_cases_in_the_head_and_base_reports() {
    let bp = BLUEPRINT.replace("    command: sh tests/run.sh",
        "    debt: compare\n    junit: result.xml\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    r.write("tests/run.sh", "cp src/ui/page.txt result.xml; exit 1");
    let old = r#"<?xml version="1.0"?><testsuites><testsuite><testcase time="0" name="cart &gt; pays" classname="cart.tests"><failure message="a > b"><![CDATA[<error/>]]></failure></testcase><testcase name="pending"><skipped/></testcase></testsuite></testsuites>"#;
    r.write(PAGE, old);
    r.commit("Keep the existing report failure on base");
    build(&r, "old-xml", &format!("{old}\n"));
    let result = r.gdd(&["gates", "old-xml"]);
    assert_eq!(result.code, 0, "{}", result.out);
    assert_eq!(result.facts["debt_found"][0]["what"], "cart.tests::cart > pays");
    assert_eq!(result.facts["gates"][1]["failure_ids"], serde_json::json!(["cart.tests::cart > pays"]));

    let new = old.replace("</testsuite>", "<testcase name='disconnect &#x26; retry' classname='cart.tests'><error /></testcase></testsuite>");
    build(&r, "new-xml", &new);
    let result = r.gdd(&["gates", "new-xml"]);
    assert_eq!(result.code, 1, "{}", result.out);
    assert!(result.has("cart.tests::disconnect & retry"), "{}", result.out);
}

#[test]
fn a_missing_stale_or_broken_junit_report_cannot_pass_even_on_exit_zero() {
    let bp = BLUEPRINT.replace("    command: sh tests/run.sh",
        "    debt: compare\n    junit: result.xml\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    r.write("tests/run.sh", "case $(cat src/ui/page.txt) in stale) :;; broken) echo '<testsuite>' > result.xml;; *) rm -f result.xml;; esac");
    r.write("result.xml", "<testsuite/>");
    r.commit("Install a runner that can leave a bad report");
    for id in ["stale", "broken", "missing"] {
        build(&r, id, id);
        let result = r.gdd(&["gates", id]);
        assert_eq!(result.code, 1, "{}", result.out);
        assert!(result.has("JUnit report result.xml"), "{}", result.out);
    }
}

#[test]
fn junit_cannot_cover_other_console_failures_or_a_policy_failure() {
    let bp = BLUEPRINT.replace("    command: sh tests/run.sh",
        "    debt: compare\n    junit: result.xml\n    fails_on: [gateway unavailable]\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    r.write("tests/run.sh", r#"
report='<testsuite><testcase classname="cart" name="pays"><failure/></testcase></testsuite>'
case $(cat src/ui/page.txt) in
  unmatched) printf 'FAILED cart::pays\nFAILED cart::refunds\n';;
  unknown) printf 'FAILED cart::pays\nERROR worker stopped unexpectedly\n';;
  policy) printf 'FAILED cart::pays\ngateway unavailable\n';;
  empty) report='<testsuite/>';;
  *) printf 'FAILED cart::pays\n';;
esac
printf '%s\n' "$report" > result.xml
exit 1
"#);
    r.write(PAGE, "old\n");
    r.commit("Start with one failure in the report and the console");
    build(&r, "matched", "matched\n");
    let matched = r.gdd(&["gates", "matched"]);
    assert_eq!(matched.code, 0, "{}", matched.out);
    assert_eq!(matched.facts["debt_found"][0]["what"], "cart::pays");

    for (id, description) in [
        ("unmatched", "cart::refunds"),
        ("unknown", "ERROR worker stopped unexpectedly"),
        ("policy", "fails_on"),
        ("empty", "no failed or errored cases"),
    ] {
        build(&r, id, id);
        let result = r.gdd(&["gates", id]);
        assert_eq!(result.code, 1, "{id}. {}", result.out);
        assert!(result.has(description), "{id}. {}", result.out);
    }
}

#[test]
fn junit_reconciles_file_and_class_names_and_matching_counts() {
    let bp = BLUEPRINT.replace("    command: sh tests/run.sh",
        "    debt: compare\n    junit: result.xml\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    r.write("tests/run.sh", r#"
echo '<testsuite><testcase classname="tests.test_cart.Cart" name="test_pays[a::b &amp; c]"><failure/></testcase><testcase classname="tests.test_cart.Cart" name="test_waits"><error/></testcase></testsuite>' > result.xml
echo 'FAILED tests/test_cart.py::Cart::test_pays[a::b & c] - AssertionError'
echo 'ERROR tests/test_cart.py::Cart::test_waits - Connection refused'
case "$(cat src/ui/page.txt)" in
    extra) echo 'FAILED tests/test_cart.py::Cart::test_refunds - AssertionError';;
esac
case "$(cat src/ui/page.txt)" in
    extra-count) echo '=== 1 failed, 1 passed, 2 errors in 0.03s ===';;
    wrong-count) echo '2 failed in 0.03s';;
    short-count) echo '1 failed in 0.03s';;
    *) echo '1 failed, 1 passed, 1 error in 0.03s';;
esac
exit 1
"#);
    r.commit("Record the runner's two spellings");
    build(&r, "same-test", "changed");
    let same = r.gdd(&["gates", "same-test"]);
    assert_eq!(same.code, 0, "{}", same.out);
    assert_eq!(same.facts["debt_found"][0]["what"], "tests.test_cart.Cart::test_pays[a::b & c]");

    build(&r, "extra-test", "extra");
    let extra = r.gdd(&["gates", "extra-test"]);
    assert_eq!(extra.code, 1, "{}", extra.out);
    assert!(extra.has("new or unrecognized failure. tests/test_cart.py::Cart::test_refunds"), "{}", extra.out);

    for (id, summary) in [
        ("extra-count", "=== 1 failed, 1 passed, 2 errors in 0.03s ==="),
        ("wrong-count", "2 failed in 0.03s"),
        ("short-count", "1 failed in 0.03s"),
    ] {
        build(&r, id, id);
        let run = r.gdd(&["gates", id]);
        assert_eq!(run.code, 1, "{id}. {}", run.out);
        assert!(run.has(&format!("new or unrecognized failure. {summary}")), "{}", run.out);
    }
}

#[test]
fn comparison_fills_touched_with_the_failed_file_on_base() {
    for junit in [false, true] {
        let report = if junit { "    junit: result.xml\n" } else { "" };
        let bp = BLUEPRINT.replace("    command: sh tests/run.sh",
            &format!("    debt: compare\n{report}    command: sh tests/run.sh <touched>"));
        let r = Repo::with(&bp);
        r.write("tests/cart check.txt", "Example
");
        let failure = if junit {
            r#"echo '<testsuite><testcase classname="cart" name="pays" file="tests/cart check.txt"><failure/></testcase></testsuite>' > result.xml"#
        } else {
            "echo 'FAILED tests/cart check.txt::pays - expected a price'"
        };
        r.write("tests/run.sh", &format!(r#"
if [ "$(cat src/ui/page.txt)" = old ]; then
    [ "$#" = 1 ] && [ "$1" = 'tests/cart check.txt' ] || exit 2
else
    [ "$1" = src/ui/page.txt ] || exit 2
fi
{failure}
exit 1
"#));
        r.write(PAGE, "old");
        r.commit("Keep a failing test in a known file");
        build(&r, "same-failure", "changed");
        let run = r.gdd(&["gates", "same-failure"]);
        assert_eq!(run.code, 0, "{}", run.out);
        let receipt = &run.facts["debt_found"][0];
        assert_eq!(receipt["what"], if junit { "cart::pays" } else { "tests/cart check.txt::pays" });
        assert_eq!(receipt["command"], "sh tests/run.sh 'tests/cart check.txt'");
    }
}
