mod common;

use common::Repo;

#[test]
fn inventory_measures_two_commands_without_changing_the_blueprint() {
    let repo = Repo::new();
    let before = repo.read("gdd/blueprint.md");
    let head = repo.git(&["rev-parse", "HEAD"]);
    let run = repo.gdd(&[
        "inventory",
        "--command",
        "good=test -f gdd/blueprint.md",
        "--command",
        "bad=echo 'old assertion'; exit 1",
    ]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert_eq!(run.facts["head"], head);
    assert_eq!(run.facts["gates"].as_array().unwrap().len(), 2);
    assert_eq!(run.facts["gates"][0]["passes"], true);
    assert_eq!(run.facts["gates"][1]["same_twice"], true);
    assert_eq!(run.facts["gates"][1]["state"], "reports");
    assert!(run.facts["gates"][0]["seconds"].is_number());
    assert_eq!(run.facts["debt"].as_array().unwrap().len(), 1);
    assert_eq!(run.facts["debt"][0]["what"], "old assertion");
    assert_eq!(repo.read("gdd/blueprint.md"), before);
    let log = repo.log_lines("blueprint");
    assert_eq!(log.last().unwrap()["step"], "inventory");
    assert_eq!(log.last().unwrap()["debt"], run.facts["debt"]);
    let verified = repo.gdd(&["verify", "blueprint"]);
    assert_eq!(verified.code, 0, "{}", verified.out);
}

#[test]
fn inventory_groups_coverage_and_all_three_debt_classes_by_piece() {
    let bp = common::BLUEPRINT.replace("    command: sh tests/run.sh",
        "    when: [src/ui/**]\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    r.write("gdd/debt.md", "# Debt\n\n| Piece | Kind | Gate | What |\n|---|---|---|---|\n| src/ui | scenarios | | Focus a link |\n| src/ui | checks | | Check keyboard focus |\n\n| Gate | Command | Baseline | Measured at | Zone | Backlog |\n|---|---|---|---|---|---|\n| tests | sh tests/run.sh | 3 failures | 2026-12-05 | src/ui | repair |\n");
    r.write("src/ui/widget.py", "# existing test subject\n");
    r.commit("Record the inventory inputs");
    let inventory = r.gdd(&["inventory", "--command",
        "tests=printf 'FAILED src/ui/widget.py::test_focus - missing focus\\n'; exit 1"]);
    assert_eq!(inventory.code, 0, "{}", inventory.out);
    assert_eq!(inventory.facts["baselines"][0]["baseline"], "3 failures");
    let pieces = inventory.facts["pieces"].as_array().unwrap();
    let ui = pieces.iter().find(|row| row["piece"] == "src/ui").unwrap();
    assert!(ui["gates"].as_array().unwrap().iter().any(|gate| gate == "tests"));
    assert_eq!(ui["missing_scenarios"][0], "Focus a link");
    assert_eq!(ui["missing_checks"][0], "Check keyboard focus");
    assert!(pieces.iter().any(|row| row["failures"][0]["what"] == "src/ui/widget.py::test_focus"));
}

#[test]
fn inventory_keeps_summary_lines_out_of_failure_debt() {
    let r = Repo::new();
    let run = r.gdd(&["inventory", "--command",
        "test=printf 'FAILED (failures=1)\\n4 passed\\n'; exit 1"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.facts["debt"].as_array().unwrap().is_empty(), "{}", run.out);
    assert_eq!(run.facts["gates"][0]["state"], "reports");
}

#[test]
fn inventory_without_a_plan_or_candidates_has_no_empty_piece() {
    let r = Repo::new();
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.commit("Start with product alone");
    let inventory = r.gdd(&["inventory"]);
    assert_eq!(inventory.code, 0, "{}", inventory.out);
    assert_eq!(inventory.facts["pieces"], serde_json::json!([]));
}

#[test]
fn inventory_without_a_plan_omits_unspecified_pieces_and_places_unittest_failures() {
    let r = Repo::new();
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.write("tests/test_cart.py", "# existing unittest module\n");
    r.commit("Start with existing tests and no plan");
    let good = r.gdd(&["inventory", "--command", "good=true"]);
    assert_eq!(good.facts["pieces"], serde_json::json!([]), "{}", good.out);
    let fail = r.gdd(&["inventory", "--command",
        "unit=printf 'FAIL: test_discount (test_cart.CartTest.test_discount)\nFAILED (failures=1)\n'; exit 1"]);
    assert_eq!(fail.code, 0, "{}", fail.out);
    assert_eq!(fail.facts["debt"][0]["piece"], ":(literal)tests/test_cart.py", "{}", fail.out);
    assert_eq!(fail.facts["pieces"][0]["failures"][0]["what"], "test_cart.CartTest.test_discount");
    assert!(!fail.has("failed without a path"), "{}", fail.out);
}
