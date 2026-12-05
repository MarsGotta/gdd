mod common;
use common::*;

fn split_repo(protected: Option<&str>, trust: &str) -> Repo {
    let r = Repo::new();
    r.write("gdd/gates.yaml", "contract: gdd/2\ngates: []\n");
    if let Some(protected) = protected {
        r.write("gdd/protected", protected);
    }
    r.write("gdd/trust.feature", trust);
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.commit("Use the split plan");
    r
}

const TRUST: &str = r#"Feature: Trusted zones
  Rule: ui
    2026-12-05 because the UI gates caught the regressions.
    Scenario: A UI path
      Given a change that touches "src/ui/**"
      Then its color is green
"#;

fn color_is(r: &Repo, paths: &[&str], color: &str) {
    let run = r.gdd(&[&["color", "--paths"][..], paths].concat());
    assert_eq!(run.code, 0, "{}", run.out);
    assert_eq!(run.facts["color"], color, "{}", run.out);
}

#[test]
fn the_three_files_give_three_colors_and_default_to_provisional() {
    let r = split_repo(Some("/src/ui/private/ @owner\n"), TRUST);
    color_is(&r, &["src/ui/page.txt"], "green");
    color_is(&r, &["src/ui/page.txt", "src/core/app.txt"], "yellow");
    color_is(&r, &["src/core/app.txt", "src/ui/private/new.txt"], "red");

    r.write("gdd/blueprint.md", BLUEPRINT);
    let run = r.gdd(&["color", "--paths", "src/ui/page.txt"]);
    assert_ne!(run.code, 0, "{}", run.out);
    assert!(run.facts["why"].is_string() && run.facts["instead"].is_string(), "{}", run.out);
}

#[test]
fn codeowners_is_the_fallback_and_its_last_match_owns_the_path() {
    let r = split_repo(None, TRUST);
    r.write(".github/CODEOWNERS", "/src/ @owner\n/src/ui/\n/src/ui/private/ @security\n");
    color_is(&r, &["src/pay/pay.txt"], "red");
    color_is(&r, &["src/ui/page.txt"], "green");
    color_is(&r, &["src/ui/private/new.txt"], "red");

    r.write("gdd/protected", "# No protected zones\n");
    color_is(&r, &["src/pay/pay.txt"], "yellow");
}

#[test]
fn split_carries_red_owners_and_green_trust_out_of_the_blueprint() {
    let blueprint = BLUEPRINT.replace("  - id: pay\n", "  - id: pay\n    who: '@payments'\n")
        .replacen("checks:\n", "gates:\n  - id: each-round\n    checks: [tests]\nchecks:\n", 1);
    let r = Repo::with(&blueprint);
    let run = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(r.read("gdd/protected").contains("/src/pay/** @payments"));
    assert!(r.read("gdd/gates.yaml").contains("# gdd/1 stop each-round"));
    assert!(r.read("gdd/trust.feature").contains("carried over from the blueprint of"));
    assert!(!r.read("gdd/trust.feature").contains("core"));
    assert!(!r.path("gdd/blueprint.md").exists());
    color_is(&r, &["src/pay/pay.txt"], "red");
    color_is(&r, &["src/ui/page.txt"], "green");
}

#[test]
fn a_fix_revokes_trust_until_the_person_dates_the_rule_again() {
    let r = Repo::new();
    let split = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(split.code, 0, "{}", split.out);
    r.commit("Adopt the split plan");
    for run in [
        r.gdd(&["brief", "first", "--paths", "src/ui/page.txt"]),
        {
            r.commit_on("work/first", Some("main"), &[("src/ui/page.txt", "a regression\n")], "Edit page");
            r.report("first", "build", &report_block("gdd-build", "done"), &[])
        },
        r.gdd(&["gates", "first"]),
    ] {
        assert_eq!(run.code, 0, "{}", run.out);
    }
    let review = r.report("first", "review", &r.review_pass("first", "green", ""), &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge the page", "work/first"]);
    let ship = r.gdd(&["ship", "first", "--done", "main"]);
    assert_eq!(ship.code, 0, "{}", ship.out);

    r.write("gdd/briefs/repair.md", "---\ncontract: gdd/2\nid: repair\nversion: 1\nscenarios: [repair-1]\n---\n\n# Repair the shipped page\n");
    r.write("features/repair.feature", &ok_feature("repair"));
    let files = ["gdd/briefs/repair.md", "features/repair.feature"];
    let seal = r.gdd(&[&["seal", "repair"][..], &files].concat());
    assert_eq!(seal.code, 0, "{}", seal.out);
    let fix = r.gdd(&[&["brief", "repair"][..], &files, &["--paths", "src/ui/page.txt", "--fixes", "first"]].concat());
    assert_eq!(fix.code, 0, "{}", fix.out);
    let events = r.log_lines("repair");
    let brief = events.iter().find(|event| event["step"] == "brief").unwrap();
    assert_eq!(brief["trust_lost"][0]["rule"], "ui");
    assert_eq!(brief["fixes"], "first");
    color_is(&r, &["src/ui/page.txt"], "yellow");

    r.write("gdd/trust.feature", &TRUST.replace("2026-12-05", "2099-12-05"));
    r.commit("The owner trusts the UI after the new gate caught the regression");
    color_is(&r, &["src/ui/page.txt"], "green");
}

#[test]
fn the_builder_cannot_be_seated_and_the_orchestrator_cannot_raise_a_cap() {
    let r = Repo::new();
    let brief = r.gdd(&["brief", "page", "--paths", "src/ui/page.txt", "--orchestrator", "Coordinator"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on("work/page", Some("main"), &[("src/ui/page.txt", "a better page\n")], "Edit page");
    let report = report_block("gdd-build", "done").replace("caught: none", "agent: Builder\ncaught: none");
    let build = r.report("page", "build", &report, &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let seat = r.gdd(&["seat", "page", "--agent", " builder ", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(seat.facts["refused"], "seat-participant", "{}", seat.out);
    let cap = ["waiver", "page", "--gate", "rounds_per_change", "--limit", "rounds_per_change",
        "--to", "5", "--who", "coordinator", "--why", "Another attempt", "--backlog", "follow-up"];
    let waiver = r.gdd(&cap);
    assert_eq!(waiver.facts["refused"], "own-cap", "{}", waiver.out);
    assert!(waiver.facts["instead"].as_str().unwrap().contains("gdd seat page"));
}

#[test]
fn a_seated_yes_and_waiver_have_their_own_counts() {
    let r = Repo::new();
    yellow_brief(&r, "y1", "src/core/app.txt");
    let seat = r.gdd(&["seat", "y1", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(seat.code, 0, "{}", seat.out);
    let yes = r.gdd(&["approve", "y1", "--of", "brief", "--who", "Reader", "--where", "conversation", "features/y1.feature"]);
    assert_eq!(yes.code, 0, "{}", yes.out);
    let waiver = r.gdd(&["waiver", "y1", "--gate", "rounds_per_change", "--limit", "rounds_per_change",
        "--to", "5", "--who", "Reader", "--why", "Another attempt", "--backlog", "follow-up"]);
    assert_eq!(waiver.code, 0, "{}", waiver.out);
    let events = r.log_lines("y1");
    assert!(events.iter().any(|e| e["event"] == "seat" && e["action"] == "yes" && e["agent"] == "Reader"));
    assert!(events.iter().all(|e| e["event"] != "approval" && e["event"] != "waiver"));
    let next = r.gdd(&["next", "y1"]);
    assert_eq!(next.facts["state"]["next"]["step"], "checks", "{}", next.out);
    let limits = r.gdd(&["limits", "y1"]);
    assert!(limits.has("rounds 0 of 5"), "{}", limits.out);
    let metrics = r.gdd(&["metrics", "y1", "--format", "json"]);
    let metrics: serde_json::Value = serde_json::from_str(&metrics.out).unwrap();
    let row = &metrics["tables"]["changes"][0];
    assert_eq!(row["approvals"], 0);
    assert_eq!(row["waivers"], 0);
    assert_eq!(row["seat_yes"], 1);
    assert_eq!(row["seat_waivers"], 1);
    let verify = r.gdd(&["verify", "y1"]);
    assert_eq!(verify.code, 0, "{}", verify.out);
}

#[test]
fn a_touch_outside_the_brief_can_make_the_change_undelegatable() {
    let r = Repo::new();
    let split = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(split.code, 0, "{}", split.out);
    let protection = r.read("gdd/protected").replace("/src/pay/** @owner", "/src/pay/** @owner # irreversible");
    r.write("gdd/protected", &protection);
    r.commit("Adopt the split plan");
    assert_eq!(r.gdd(&["brief", "page", "--paths", "src/ui/page.txt"]).code, 0);
    let assigned = r.gdd(&["seat", "page", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(assigned.code, 0, "{}", assigned.out);
    r.commit_on("work/page", Some("main"), &[("src/pay/pay.txt", "a different payment\n")], "Edit pay");
    let seat = r.gdd(&["seat", "page", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(seat.facts["refused"], "seat-irreversible", "{}", seat.out);
    let waiver = r.gdd(&["waiver", "page", "--gate", "rounds_per_change", "--limit", "rounds_per_change",
        "--to", "5", "--who", "Reader", "--why", "Another attempt", "--backlog", "follow-up"]);
    assert_eq!(waiver.facts["refused"], "seat-irreversible", "{}", waiver.out);
}

fn approve_plan(r: &Repo, protection: &str) {
    r.context_answered();
    let approval = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Person",
        "--where", "conversation", "gdd/gates.yaml", protection, "gdd/trust.feature"]);
    assert_eq!(approval.code, 0, "{}", approval.out);
}

fn emergency_plan() -> Repo {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "emergency:\n  who: Person\n  may_leave: [slow]\ncontext: []"));
    let split = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(split.code, 0, "{}", split.out);
    r.commit("Adopt the split plan");
    approve_plan(&r, "gdd/protected");
    let brief = r.gdd(&["brief", "page", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r
}

fn defer_slow(r: &Repo, who: &str) -> Run {
    r.gdd(&["waiver", "page", "--gate", "slow", "--who", who, "--why", "Restore service", "--backlog", "pay-slow"])
}

#[test]
fn the_seat_cannot_defer_a_gate_or_waive_undoing() {
    let r = emergency_plan();
    let seat = r.gdd(&["seat", "page", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(seat.code, 0, "{}", seat.out);

    let undoing = r.gdd(&["waiver", "page", "--gate", "undoing-it", "--who", "Reader",
        "--why", "Ship now", "--backlog", "pay-undo"]);
    let deferred = defer_slow(&r, "Reader");
    for run in [deferred, undoing] {
        assert_eq!(run.facts["refused"], "seat-scope", "{}", run.out);
        assert!(run.facts["why"].is_string() && run.facts["instead"].is_string(), "{}", run.out);
    }
    assert!(r.log_lines("page").iter().all(|e| e["action"] != "waiver"));
    let from_person = defer_slow(&r, "Person");
    assert_eq!(from_person.code, 0, "{}", from_person.out);
}

#[test]
fn editing_only_trust_invalidates_the_plan_approval() {
    let r = emergency_plan();
    let before = r.gdd(&["next"]);
    assert_eq!(before.facts["blueprint"], "the blueprint is approved as it is now", "{}", before.out);

    r.write("gdd/trust.feature", &TRUST.replace("src/ui/**", "src/**"));
    let next = r.gdd(&["next"]);
    assert!(next.has("the blueprint changed after its last approval"), "{}", next.out);
    let refused = defer_slow(&r, "Person");
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    r.commit("Change only trust");
    let refused = defer_slow(&r, "Person");
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    approve_plan(&r, "gdd/protected");
    let accepted = defer_slow(&r, "Person");
    assert_eq!(accepted.code, 0, "{}", accepted.out);
}

#[test]
fn the_codeowners_fallback_is_part_of_the_approval() {
    let r = split_repo(None, TRUST);
    r.write(".github/CODEOWNERS", "/src/pay/ @owner\n");
    r.commit("Name the protected paths in CODEOWNERS");
    approve_plan(&r, ".github/CODEOWNERS");
    let approved = r.gdd(&["next"]);
    assert!(approved.has("the blueprint is approved as it is now"), "{}", approved.out);

    r.write(".github/CODEOWNERS", "/src/pay/ @new-owner\n");
    let next = r.gdd(&["next"]);
    assert!(next.has("the blueprint changed after its last approval"), "{}", next.out);

    r.write(".github/CODEOWNERS", "/src/pay/ @owner\n");
    r.write("gdd/protected", "/src/pay/ @owner\n");
    let next = r.gdd(&["next"]);
    assert!(next.has("the blueprint changed after its last approval"), "{}", next.out);
}

#[test]
fn a_committed_split_plan_with_mixed_keys_refuses_a_change() {
    let r = split_repo(None, TRUST);
    r.write("gdd/gates.yaml", "contract: gdd/2\ngates: []\ncolors:\n  green:\n    checks: [tests]\n");
    r.commit("Mix contract keys in the committed plan");
    r.write("gdd/gates.yaml", "contract: gdd/2\ngates: []\n");
    let run = r.gdd(&["brief", "page", "--paths", "src/ui/page.txt"]);
    assert_eq!(run.facts["refused"], "bad-blueprint", "{}", run.out);
    assert!(run.facts["why"].is_string() && run.facts["instead"].is_string(), "{}", run.out);
}

#[test]
fn an_owed_gate_uses_its_approved_split_plan_after_the_plan_changes() {
    let r = emergency_plan();
    let waiver = defer_slow(&r, "Person");
    assert_eq!(waiver.code, 0, "{}", waiver.out);

    r.commit_on("work/page", Some("main"), &[("src/ui/page.txt", "a better page\n")], "Edit page");
    let build = r.report("page", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd(&["gates", "page"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(gates.has("left it for afterwards"), "{}", gates.out);
    let review = r.report("page", "review", &r.review_pass("page", "green", ""), &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge the page", "work/page"]);
    let ship = r.gdd(&["ship", "page", "--done", "main"]);
    assert_eq!(ship.code, 0, "{}", ship.out);

    r.write("gdd/trust.feature", &TRUST.replace("src/ui/**", "src/**"));
    r.commit("Change the plan after shipping");
    let payment = r.gdd(&["gates", "page"]);
    assert_eq!(payment.code, 0, "{}", payment.out);
    let events = r.log_lines("page");
    let paid = events.iter().find(|event| event["owed"] == true).unwrap();
    assert_eq!(paid["gates"][0]["gate"], "slow");
    let verify = r.gdd(&["verify", "page"]);
    assert_eq!(verify.code, 0, "{}", verify.out);
    assert!(!verify.has("the approved blueprint for the owed gate slow is unavailable"), "{}", verify.out);
}
