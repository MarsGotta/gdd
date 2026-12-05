//! What the layer computes for a brief while the orchestrator writes it: a draft of its front
//! matter and Gates table, and a word when the file says otherwise than the step (decision 217).
mod common;
use common::*;

/// The test blueprint, with gates and context for the red zone `pay`.
fn with_pay_gates() -> Repo {
    let bp = BLUEPRINT
        .replace(
            "  - id: pay\n    color: red\n    paths:\n      - ':(glob)src/pay/**'",
            "  - id: pay\n    color: red\n    gates: gdd/gates/pay.feature\n    paths:\n      - ':(glob)src/pay/**'",
        )
        .replace(
            "context: []",
            "context:\n  - file: gdd/context/pay.md\n    for: [pay]\n  - file: gdd/context/twice.md\n    for: ['pay/Nobody pays twice']",
        );
    let r = Repo::with(&bp);
    r.write(
        "gdd/gates/pay.feature",
        "@zone:pay\nFeature: Pay gates\n\n  Rule: Nobody pays twice\n\n    @check:review @check:tests\n    Scenario: A second charge\n      Given a change that charges twice\n      When the gate runs\n      Then it fails\n\n  Rule: Prices are in cents | exact\n\n    @check:slow\n    Scenario: A price in euros\n      Given a change that stores euros\n      When the gate runs\n      Then it fails\n",
    );
    r.write("gdd/context/pay.md", "---\nsource: the team\ndate: 2026-12-05\n---\nHow paying works.\n");
    r.write("gdd/context/twice.md", "---\nsource: the team\ndate: 2026-12-05\n---\nWhy twice is wrong.\n");
    r.commit("Gates and context for pay");
    r
}

#[test]
fn a_draft_gives_the_front_matter_and_the_gates_table_and_writes_nothing() {
    let r = with_pay_gates();
    r.write(
        "features/pay.feature",
        "Feature: Pay\n  Rule: A refund goes back to the card\n    @brief:r1 @id:pay-1\n    Scenario: Refund\n      Given a payment\n      When it is refunded\n      Then the card gets it back\n    @brief:other @id:pay-2\n    Scenario: Not this change's\n      Given a payment\n      When it is paid\n      Then it is paid\n",
    );
    let d = r.gdd(&["color", "r1", "--paths", "src/pay/pay.txt", "src/pay/new.txt", "--draft"]);
    assert_eq!(d.code, 0, "{}", d.out);
    assert_eq!(
        d.facts["draft"]["front_matter"],
        "---\ncontract: gdd/1\nid: r1\nversion: 1\ncolor: red\nzones: [pay]\ntouches:\n  - 'src/pay/pay.txt'\n  - 'src/pay/new.txt'\nscenarios: [pay-1]\nbacklog: r1\n---\n",
        "{}",
        d.out
    );
    assert_eq!(
        d.facts["draft"]["gates"],
        "| Scope | Gates | Context |\n|---|---|---|\n| its own scenarios | seal, tests | gdd/context/pay.md |\n| pay/Nobody pays twice | review, tests | gdd/context/pay.md, gdd/context/twice.md |\n| pay/Prices are in cents \\| exact | none | gdd/context/pay.md |\n",
        "{}",
        d.out
    );
    // Ready to paste: both blocks are on the screen as they are in the facts.
    assert!(d.out.contains("scenarios: [pay-1]\nbacklog: r1\n---\n"), "{}", d.out);
    assert!(d.out.contains("| its own scenarios | seal, tests | gdd/context/pay.md |\n"), "{}", d.out);
    assert!(!r.path("gdd/briefs/r1.md").exists());
    assert!(!r.path("gdd/log/r1.jsonl").exists());
}

#[test]
fn a_draft_after_a_brief_takes_the_next_version_and_the_files_item() {
    let r = Repo::new();
    yellow_brief(&r, "y1", "src/core/app.txt");
    let d = r.gdd(&["color", "y1", "--paths", "src/core/app.txt", "--draft"]);
    assert_eq!(d.code, 0, "{}", d.out);
    let front = d.facts["draft"]["front_matter"].as_str().unwrap();
    assert!(front.contains("\nversion: 2\ncolor: yellow\nzones: [core]\n"), "{front}");
    assert!(front.contains("\nscenarios: [y1-1]\nbacklog: y1\n"), "{front}");
}

#[test]
fn a_draft_with_no_tagged_scenario_leaves_their_place_to_fill() {
    let r = Repo::new();
    let d = r.gdd(&["color", "y2", "--paths", "src/core/app.txt", "--draft"]);
    assert_eq!(d.code, 0, "{}", d.out);
    let front = d.facts["draft"]["front_matter"].as_str().unwrap();
    // An empty list would owe no scenario at all (decision 202).
    assert!(front.contains("\nscenarios: [<ids of the scenarios it adds or changes>]\nbacklog: <item id>\n"), "{front}");
}

#[test]
fn a_draft_needs_the_change_and_its_paths() {
    let r = Repo::new();
    for args in [&["color", "--paths", "src/core/app.txt", "--draft"][..], &["color", "y1", "--draft"]] {
        let d = r.gdd(args);
        assert_eq!(d.code, 2, "{}", d.out);
        assert!(d.out.contains("--draft drafts the brief of a change"), "{}", d.out);
    }
}

#[test]
fn a_brief_whose_file_says_other_paths_color_or_zones_is_told_so() {
    let r = Repo::new();
    r.write(
        "gdd/briefs/y2.md",
        "---\ncontract: gdd/1\nid: y2\nversion: 1\ncolor: green\nzones: [ui]\ntouches:\n  - 'src/ui/page.txt'\nscenarios: [y2-1]\nbacklog: y2\n---\n\n# Y2\n",
    );
    r.write("features/y2.feature", &ok_feature("y2"));
    assert_eq!(r.gdd(&["seal", "y2", "gdd/briefs/y2.md", "features/y2.feature"]).code, 0);
    let b = r.gdd(&["brief", "y2", "gdd/briefs/y2.md", "features/y2.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    // A line each, and the step is written all the same. A file colored lower than the step
    // is corrected: a color never goes down.
    let said: Vec<&str> = b.out.lines().filter(|l| l.starts_with("to do: ") && l.contains("brief file")).collect();
    assert_eq!(said.len(), 5, "{}", b.out);
    assert!(said[0].contains("touches: src/ui/page.txt, which --paths doesn't name"), "{}", said[0]);
    assert!(said[1].contains("--paths names src/core/app.txt, which the brief file's touches don't"), "{}", said[1]);
    assert!(said[2].contains("color: green, lower than the step's yellow") && said[2].contains("correct the file"), "{}", said[2]);
    assert!(said[3].contains("zones: ui, which its paths don't reach"), "{}", said[3]);
    assert!(said[4].contains("zones: core, which the brief file doesn't name"), "{}", said[4]);
    assert_eq!(r.log_lines("y2").last().unwrap()["step"], "brief");
}

/// A file colored above the step may hold a color judgment raised and the step left out: the
/// layer never sends anyone to lower it, and a zone the file names is reached or taken out.
#[test]
fn a_brief_whose_file_says_a_higher_color_is_told_to_raise_the_step_or_correct_the_file() {
    let r = Repo::new();
    r.write(
        "gdd/briefs/y3.md",
        "---\ncontract: gdd/1\nid: y3\nversion: 1\ncolor: red\nzones: [core, pay]\ntouches:\n  - 'src/core/app.txt'\nscenarios: [y3-1]\nbacklog: y3\n---\n\n# Y3\n\n## Color\n\nRed: judgment raised it, it moves money.\n",
    );
    r.write("features/y3.feature", &ok_feature("y3"));
    assert_eq!(r.gdd(&["seal", "y3", "gdd/briefs/y3.md", "features/y3.feature"]).code, 0);
    let b = r.gdd(&["brief", "y3", "gdd/briefs/y3.md", "features/y3.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    let said: Vec<&str> = b.out.lines().filter(|l| l.starts_with("to do: ") && l.contains("brief file")).collect();
    assert_eq!(said.len(), 2, "{}", b.out);
    assert!(said[0].contains("color: red, higher than the step's yellow"), "{}", said[0]);
    assert!(said[0].contains("gdd brief y3 again with --color red --why"), "{}", said[0]);
    assert!(said[1].contains("zones: pay, which its paths don't reach") && said[1].contains("add the path"), "{}", said[1]);
}

#[test]
fn a_brief_whose_file_agrees_with_the_step_says_nothing_of_it() {
    let r = Repo::new();
    r.write(
        "gdd/briefs/y1.md",
        "---\ncontract: gdd/1\nid: y1\nversion: 1\ncolor: yellow\nzones: [core]\ntouches:\n  - './src/core/app.txt'\nscenarios: [y1-1]\nbacklog: y1\n---\n\n# Y1\n",
    );
    r.write("features/y1.feature", &ok_feature("y1"));
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/y1.feature"]).code, 0);
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert!(!b.out.lines().any(|l| l.starts_with("to do: ") && l.contains("brief file")), "{}", b.out);
}

/// The scenarios of `features/ok.feature` at the base, which tests already cite.
const OK_AT_BASE: &str = "Feature: Ok\n  Rule: The app reports its status\n    @id:ok-1\n    Scenario: It says ok\n      Given the app\n      When I read its status\n      Then it says ok\n    @id:ok-2\n    Scenario: It says it twice\n      Given the app\n      When I read its status twice\n      Then it says ok twice\n";

#[test]
fn a_version_that_changes_or_takes_out_a_scenario_names_the_tests_that_cite_it() {
    let r = Repo::new();
    r.write("features/ok.feature", OK_AT_BASE);
    r.write("tests/ok-test.sh", "# gdd:ok-1\ngrep -q ok src/core/app.txt\n");
    r.write("tests/twice.sh", "# checks gdd:ok-2, twice\n");
    r.write("tests/tenth.sh", "# gdd:ok-10 begins the same and is another scenario\n");
    r.write("src/core/app.txt", "ok, as gdd:ok-1 says\n");
    r.commit("Scenarios and the tests that cite them");
    r.write("gdd/briefs/y1.md", "---\ncontract: gdd/1\nid: y1\nversion: 1\ncolor: yellow\nzones: [core]\ntouches:\n  - 'src/core/app.txt'\nscenarios: [ok-1]\nbacklog: y1\n---\n\n# Y1\n");
    r.write(
        "features/ok.feature",
        "Feature: Ok\n  Rule: The app reports its status\n    @brief:y1 @id:ok-1\n    Scenario: It says fine\n      Given the app\n      When I read its status\n      Then it says fine\n",
    );
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/ok.feature"]).code, 0);
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/ok.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    let said: Vec<&str> = b.out.lines().filter(|l| l.starts_with("to do: tests outside its paths cite scenarios this version changes or takes out")).collect();
    assert_eq!(said.len(), 1, "{}", b.out);
    assert!(said[0].contains("tests/ok-test.sh (gdd:ok-1)") && said[0].contains("tests/twice.sh (gdd:ok-2)"), "{}", said[0]);
    assert!(!said[0].contains("tenth") && !said[0].contains("src/core/app.txt ("), "{}", said[0]);
}

#[test]
fn a_version_that_keeps_its_scenarios_and_adds_one_names_no_test() {
    let r = Repo::new();
    r.write("features/ok.feature", OK_AT_BASE);
    r.write("tests/ok-test.sh", "# gdd:ok-1 gdd:ok-2 gdd:ok-3\n");
    r.commit("Scenarios and the tests that cite them");
    r.write("gdd/briefs/y1.md", "---\ncontract: gdd/1\nid: y1\nversion: 1\ncolor: yellow\nzones: [core]\ntouches:\n  - 'src/core/app.txt'\nscenarios: [ok-1, ok-3]\nbacklog: y1\n---\n\n# Y1\n");
    // A tag the version gives a scenario it keeps is no change to what its tests expect.
    let kept = OK_AT_BASE.replace("    @id:ok-1\n", "    @brief:y1 @preserve @id:ok-1\n");
    r.write(
        "features/ok.feature",
        &format!("{kept}    @brief:y1 @id:ok-3\n    Scenario: It says ok thrice\n      Given the app\n      When I read its status three times\n      Then it says ok three times\n"),
    );
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/ok.feature"]).code, 0);
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/ok.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert!(!b.out.contains("cite scenarios"), "{}", b.out);
}
