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

#[test]
fn inventory_reads_the_junit_report_named_for_a_candidate() {
    let bp = common::BLUEPRINT.replace("    command: sh tests/run.sh",
        "    junit: results.xml\n    command: sh tests/run.sh");
    let r = Repo::with(&bp);
    let inventory = r.gdd(&["inventory", "--command", "tests=printf '%s' '<testsuite name=\"suite\"><testcase name=\" bad \"><error/></testcase></testsuite>' > results.xml"]);
    assert_eq!(inventory.code, 0, "{}", inventory.out);
    assert_eq!(inventory.facts["gates"][0]["passes"], false);
    assert_eq!(inventory.facts["gates"][0]["same_twice"], true);
    assert_eq!(inventory.facts["gates"][0]["junit"], "results.xml");
    assert_eq!(inventory.facts["debt"][0]["what"], "suite::bad");
}

#[test]
fn inventory_proposes_ci_steps_and_only_measures_explicit_or_project_commands() {
    let r = Repo::new();
    let marker = r.path("workflow-ran");
    r.write(".github/workflows/checks.yml", &format!(r#"
on: [push]
jobs:
  checks:
    steps:
      - uses: actions/checkout@v4
      - name: Integration checks
        run: touch '{}'
      - name: Publish
        env:
          TOKEN: ${{{{ secrets.TOKEN }}}}
        run: ": publish"
"#, marker.display()));
    r.write(".github/workflows/startup.yaml", r#"
on: [push]
jobs:
  integration:
    steps:
      - name: Lint
        run: ': lint'
      - run: ': startup'
      - name: Verify
        run: ': verify'
"#);
    r.write(".gitlab-ci.yml", r#"
.hidden:
  script: ': ignore-template'
unit:
  script:
    - ': unit'
    - >-
      : smoke
"#);
    r.write("Makefile", "test:
	@true
");
    r.commit("Record the local CI definitions");

    let run = r.gdd(&["inventory"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(!marker.exists(), "a workflow ran during inventory");
    assert!(run.has("gdd inventory --command"), "{}", run.out);
    let gates = run.facts["gates"].as_array().unwrap();
    let proposal = |name| gates.iter().find(|gate| gate["source"]["name"] == name).unwrap();
    let actions = proposal("Integration checks");
    assert_eq!(actions["scope"], "together");
    assert_eq!(actions["source"]["step"], 2);
    assert_eq!(actions["measured"], false);
    assert!(actions["seconds"].is_null());
    assert_eq!(proposal("Publish")["command"], ": publish");
    assert!(gates.iter().any(|gate| gate["command"] == ": smoke" && gate["scope"] == "whole"));
    assert!(gates.iter().any(|gate| gate["id"] == "make-test" && gate["passes"] == true));
    assert_eq!(gates.len(), 8, "{}", run.out);
    assert_eq!(proposal("Lint")["scope"], "form");
    assert_eq!(proposal("integration")["scope"], "whole");
    assert_eq!(proposal("Verify")["scope"], "together");

    let selected = format!("{}={}", actions["id"].as_str().unwrap(), actions["command"].as_str().unwrap());
    let run = r.gdd(&["inventory", "--command", &selected]);
    assert_eq!(run.facts["gates"][0]["passes"], true, "{}", run.out);
    assert!(marker.exists(), "the explicit command was skipped");
}

#[test]
fn inventory_guesses_scopes_and_totals_the_pyramid() {
    let r = Repo::new();
    let run = r.gdd(&["inventory",
        "--command", "format=: lint",
        "--command", "contract=: unit",
        "--command", "joint=: integration",
        "--command", "startup=: smoke",
    ]);
    assert_eq!(run.code, 0, "{}", run.out);
    let gates = run.facts["gates"].as_array().unwrap();
    let scopes = ["form", "piece", "together", "whole"];
    for (gate, scope) in gates.iter().zip(scopes) {
        assert_eq!(gate["scope"], scope);
        assert_eq!(gate["scope_guess"], true);
        assert!(gate["scope_reason"].as_str().is_some_and(|why| !why.is_empty()));
        assert_eq!(run.facts["pyramid"][scope]["candidates"], 1);
        assert_eq!(run.facts["pyramid"][scope]["seconds"], gate["seconds"]);
    }
    assert_eq!(r.log_lines("blueprint").last().unwrap()["pyramid"], run.facts["pyramid"]);
}
