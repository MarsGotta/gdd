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

#[test]
fn comparison_warns_about_old_failures_and_blocks_a_new_one() {
    let bp = BLUEPRINT.replace(
        "    command: sh tests/run.sh",
        "    debt: compare\n    command: 'cat src/ui/page.txt; exit 1'",
    );
    let r = Repo::with(&bp);
    r.write("gdd/debt.md", DEBT);
    r.commit("Record approved debt");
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
    let bp = BLUEPRINT.replace(
        "    command: sh tests/run.sh",
        "    debt: compare\n    command: 'if grep -qx fixed src/ui/page.txt; then exit 0; fi; cat src/ui/page.txt; exit 1'",
    );
    let r = Repo::with(&bp);
    r.write("gdd/debt.md", DEBT);
    r.commit("Record approved debt");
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
    let brief = r.gdd_as_is(&["brief", "a1", "--nature", "debt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let path = "features/coupon.feature";
    let observed = "Feature: Coupon\n  @id:valid-coupon @brief:a1 @observed\n  Scenario: A valid coupon\n    Given a valid coupon\n    When a customer uses it\n    Then the cart applies the discount\n";
    r.write(path, observed);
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
}
