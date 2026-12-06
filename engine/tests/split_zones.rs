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
    let zones = r.gdd(&["zones"]);
    assert_eq!(zones.code, 0, "{}", zones.out);
    assert!(zones.has("tracked files are provisional (yellow)"), "{}", zones.out);

    r.write("gdd/blueprint.md", BLUEPRINT);
    let run = r.gdd(&["color", "--paths", "src/ui/page.txt"]);
    assert_ne!(run.code, 0, "{}", run.out);
    assert!(run.facts["why"].is_string() && run.facts["instead"].is_string(), "{}", run.out);
}

#[test]
fn codeowners_is_the_fallback_and_its_last_match_owns_the_path() {
    let r = split_repo(None, TRUST);
    r.write(".github/CODEOWNERS", "/src/ @owner\n/src/ui/\n/src/ui/private/ @security\n!/src/pay/ @ignored\n/src/[u]i/ @ignored\n\\#ignored @ignored\n");
    color_is(&r, &["src/pay/pay.txt"], "red");
    color_is(&r, &["src/ui/page.txt"], "green");
    color_is(&r, &["src/ui/private/new.txt"], "red");
    r.write("gdd/protected", "/src/***/secret.txt @owner\n");
    color_is(&r, &["src/ui/deep/secret.txt"], "red");

    r.write("gdd/protected", "# No protected zones\n");
    color_is(&r, &["src/pay/pay.txt"], "yellow");
}

#[test]
fn malformed_protection_lines_are_refused_by_color_and_zones() {
    let r = split_repo(Some(""), TRUST);
    for (line, why) in [
        ("/src/pay/", "owner"),
        ("/src/[cC]ore/ @alice", "bracket"),
        (r"\#pay @alice", "escaped"),
        ("!/src/pay/ @alice", "negation"),
    ] {
        r.write("gdd/protected", &format!("# Protected\n\n{line}\n"));
        for args in [["color", "--paths", "src/pay/pay.txt"].as_slice(), &["zones"]] {
            let run = r.gdd(args);
            assert_eq!(run.facts["reason"], "bad-split-plan", "{}", run.out);
            let message = run.facts["why"].as_str().unwrap();
            assert!(message.contains("gdd/protected:3") && message.contains(why), "{}", run.out);
            assert!(run.facts["instead"].as_str().unwrap().contains("fix the named plan file"), "{}", run.out);
        }
    }
}

#[test]
fn a_split_refuses_to_drop_the_uncovered_red_floor() {
    let bp = BLUEPRINT.replace(
        "A test project.",
        "A test project. Anything no zone covers counts as red until the person classifies it.",
    );
    let r = Repo::with(&bp);
    color_is(&r, &["other/x.txt"], "red");
    let run = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(run.facts["reason"], "bad-blueprint", "{}", run.out);
    assert!(run.facts["why"].as_str().unwrap().contains("no zone covers"), "{}", run.out);
    assert!(run.facts["instead"].as_str().unwrap().contains("catch-all"), "{}", run.out);
    assert_eq!(r.read("gdd/blueprint.md"), bp);
    assert!(!r.path("gdd/protected").exists());
    color_is(&r, &["other/x.txt"], "red");
}

#[test]
fn a_split_refuses_red_patterns_that_would_drop_an_approver() {
    for (earlier, later) in [
        ("src/**", "src/pay/**"),
        ("future/*/pay?.rs", "future/**/p*.rs"),
        ("future/***/pay?.rs", "future/a/b/pay1.rs"),
    ] {
        let bp = BLUEPRINT.replace(
            "  - id: pay\n    color: red\n    paths:\n      - ':(glob)src/pay/**'",
            &format!("  - id: src\n    color: red\n    who: '@lead'\n    paths:\n      - ':(glob){earlier}'\n  - id: pay\n    color: red\n    who: '@payments'\n    paths:\n      - ':(glob){later}'"),
        );
        let r = Repo::with(&bp);
        let run = r.gdd(&["upgrade-blueprint", "--split"]);
        assert_eq!(run.facts["reason"], "bad-blueprint", "{}", run.out);
        let why = run.facts["why"].as_str().unwrap();
        for detail in [earlier, later, "@lead", "@payments"] {
            assert!(why.contains(detail), "{}", run.out);
        }
        assert_eq!(r.read("gdd/blueprint.md"), bp);
        assert!(!r.path("gdd/protected").exists());
    }
}

#[test]
fn a_split_allows_shared_owners_and_disjoint_wildcards() {
    let bp = BLUEPRINT.replace(
        "  - id: pay\n    color: red\n    paths:\n      - ':(glob)src/pay/**'",
        "  - id: pay\n    color: red\n    who: '@payments'\n    paths:\n      - ':(glob)src/pay/*/a?.rs'\n  - id: refunds\n    color: red\n    who: '@refunds'\n    paths:\n      - ':(glob)src/pay/*/b?.rs'\n  - id: ledger\n    color: red\n    who: '@refunds'\n    paths:\n      - ':(glob)src/pay/ledger/b*.rs'",
    );
    let r = Repo::with(&bp);
    let run = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(r.read("gdd/protected").contains("/src/pay/ledger/b*.rs @refunds"));
}

#[test]
fn the_seal_protects_the_codeowners_fallback() {
    for (path, explicit) in [(".github/CODEOWNERS", false), (".GitHub/codeowners", true), (".github/CODEOWNERS", true)] {
        let r = split_repo(None, TRUST);
        r.write(".github/CODEOWNERS", "/src/pay/ @payments\n");
        let mut gates = String::from("contract: gdd/2\ngates:\n- id: tests\n  type: machine\n  command: 'true'\n");
        if explicit {
            gates.push_str("- id: seal\n  type: machine\n  command: 'git diff --exit-code <start> HEAD -- gdd features <sealed paths>'\n");
        }
        r.write("gdd/gates.yaml", &gates);
        r.commit("Protect pay through CODEOWNERS");
        color_is(&r, &["src/pay/pay.txt"], "red");
        let brief = r.gdd(&["brief", "first", "--nature", "tidy", "--paths", "src/ui/page.txt"]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        r.commit_on("work/first", Some("main"), &[("src/ui/page.txt", "edit\n"), (path, "# no owners\n")], "Edit page");
        let build = r.report("first", "build", &report_block("gdd-build", "done"), &[]);
        assert_eq!(build.code, 0, "{}", build.out);
        let run = r.gdd(&["gates", "first"]);
        assert_eq!(run.code, 1, "{}", run.out);
        assert_eq!(run.facts["gates"][0]["gate"], "seal", "{}", run.out);
        assert_eq!(run.facts["gates"][0]["result"], "fail", "{}", run.out);
        assert!(run.out.to_ascii_lowercase().contains(".github/codeowners"), "{}", run.out);
    }
}

#[test]
fn split_carries_red_owners_and_leaves_green_zones_provisional() {
    let blueprint = BLUEPRINT.replace("  - id: pay\n", "  - id: pay\n    who: '@payments'\n")
        .replacen("checks:\n", "gates:\n  - id: each-round\n    checks: [tests]\nchecks:\n", 1);
    let r = Repo::with(&blueprint);
    let run = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(r.read("gdd/protected").contains("/src/pay/** @payments"));
    assert!(r.read("gdd/gates.yaml").contains("# gdd/1 stop each-round"));
    assert!(r.read("gdd/trust.feature").contains("# Rule: ui"));
    assert!(!r.read("gdd/trust.feature").contains("core"));
    assert!(!r.path("gdd/blueprint.md").exists());
    color_is(&r, &["src/pay/pay.txt"], "red");
    color_is(&r, &["src/ui/page.txt"], "yellow");
}

#[test]
fn a_fix_revokes_trust_until_the_person_dates_the_rule_again() {
    let r = Repo::new();
    let split = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(split.code, 0, "{}", split.out);
    r.write("gdd/trust.feature", TRUST);
    r.commit("Adopt the split plan");
    for run in [
        r.gdd(&["brief", "first", "--nature", "tidy", "--paths", "src/ui/page.txt"]),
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
fn a_fix_uses_the_shipped_diff_after_the_judged_commit_is_gone() {
    fix_after_pruning(true);
}

#[test]
fn a_fix_revokes_every_rule_when_neither_diff_is_readable() {
    fix_after_pruning(false);
}

fn fix_after_pruning(keep_squash: bool) {
    let r = Repo::new();
    let split = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(split.code, 0, "{}", split.out);
    let trust = format!("{TRUST}\n{}", TRUST.split_once('\n').unwrap().1
        .replace("Rule: ui", "Rule: core").replace("src/ui/", "src/core/"));
    r.write("gdd/trust.feature", &trust);
    let main = r.commit("Adopt the split plan");
    color_is(&r, &["src/ui/page.txt", "src/core/app.txt"], "green");
    let brief = r.gdd(&["brief", "first", "--nature", "tidy", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let judged = r.commit_on("work/first", Some("main"), &[("src/ui/page.txt", "a regression\n")], "Edit page");
    let build = r.report("first", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd(&["gates", "first"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    let review = r.report("first", "review", &r.review_pass("first", "green", ""), &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    r.git(&["merge", "-q", "--squash", "work/first"]);
    r.git(&["commit", "-q", "-m", "Squash the page"]);
    let squash = r.git(&["rev-parse", "HEAD"]);
    let ship = r.gdd(&["ship", "first", "--done", "main"]);
    assert_eq!(ship.code, 0, "{}", ship.out);
    assert_eq!(r.log_lines("first").last().unwrap()["in"], squash);

    r.git(&["branch", "-D", "work/first"]);
    if !keep_squash {
        r.git(&["reset", "--hard", &main]);
    }
    r.git(&["reflog", "expire", "--expire=now", "--all"]);
    r.git(&["gc", "-q", "--prune=now"]);
    assert!(!git_ok(&r.root, &["cat-file", "-e", &judged]));
    assert_eq!(git_ok(&r.root, &["cat-file", "-e", &squash]), keep_squash);

    let files = sealed_brief(&r, "repair");
    let fix = r.gdd(&["brief", "repair", &files[0], &files[1], "--paths", "src/ui/page.txt", "--fixes", "first"]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    let events = r.log_lines("repair");
    let brief = events.iter().find(|event| event["step"] == "brief").unwrap();
    let expected = if keep_squash { vec!["ui"] } else { vec!["ui", "core"] };
    let lost: Vec<_> = brief["trust_lost"].as_array().unwrap().iter().map(|rule| rule["rule"].as_str().unwrap()).collect();
    assert_eq!(lost, expected, "{}", fix.out);
    color_is(&r, &["src/ui/page.txt"], "yellow");
    color_is(&r, &["src/core/app.txt"], if keep_squash { "green" } else { "yellow" });
    if !keep_squash {
        assert!(fix.has("every trusted rule"), "{}", fix.out);
    }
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
    r.write("gdd/trust.feature", TRUST);
    r.commit("Adopt the split plan");
    assert_eq!(r.gdd(&["brief", "page", "--nature", "tidy", "--paths", "src/ui/page.txt"]).code, 0);
    let assigned = r.gdd(&["seat", "page", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(assigned.code, 0, "{}", assigned.out);
    r.commit_on("work/page", Some("main"), &[("src/pay/pay.txt", "a different payment\n")], "Edit pay");
    let seat = r.gdd(&["seat", "page", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(seat.facts["refused"], "seat-irreversible", "{}", seat.out);
    let waiver = r.gdd(&["waiver", "page", "--gate", "rounds_per_change", "--limit", "rounds_per_change",
        "--to", "5", "--who", "Reader", "--why", "Another attempt", "--backlog", "follow-up"]);
    assert_eq!(waiver.facts["refused"], "seat-irreversible", "{}", waiver.out);
}

fn approve_plan(r: &Repo, protection: &str) -> Run {
    r.context_answered();
    let commit = r.git(&["rev-parse", "HEAD"]);
    let proof = serde_json::json!({"what":"zone coverage", "commit":commit, "result":"the gates cover the UI",
        "command":"sh tests/run.sh", "output":"gdd/trust.feature"}).to_string();
    let approval = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Person",
        "--where", "conversation", "--why", "I trust this work to the existing gates",
        "--proof", &proof, "gdd/gates.yaml", protection, "gdd/trust.feature"]);
    assert_eq!(approval.code, 0, "{}", approval.out);
    approval
}

fn emergency_plan() -> Repo {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "emergency:\n  who: Person\n  may_leave: [slow]\ncontext: []"));
    let split = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(split.code, 0, "{}", split.out);
    r.write("gdd/trust.feature", TRUST);
    r.commit("Adopt the split plan");
    approve_plan(&r, "gdd/protected");
    let brief = r.gdd(&["brief", "page", "--nature", "tidy", "--paths", "src/ui/page.txt"]);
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
    let run = r.gdd(&["brief", "page", "--nature", "tidy", "--paths", "src/ui/page.txt"]);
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


#[test]
fn trust_moves_require_the_persons_reason_and_accept_an_optional_measurement() {
    let r = split_repo(Some("/src/pay/ @owner\n"), TRUST);
    r.context_answered();
    let args = ["approve", "blueprint", "--of", "blueprint", "--who", "Person",
        "--where", "conversation", "gdd/gates.yaml", "gdd/protected", "gdd/trust.feature"];
    let missing = r.gdd(&args);
    assert_eq!(missing.facts["refused"], "trust-reason", "{}", missing.out);
    assert!(missing.has("--why"), "{}", missing.out);
    let mut why = args.to_vec();
    why.extend(["--why", "I can undo any of these edits"]);
    let agent = run_gdd(&r.root, &why, &[("GDD_AUTOMATION", "role")]);
    assert_eq!(agent.facts["refused"], "automation-guard", "{}", agent.out);
    let approve = r.gdd(&why);
    assert_eq!(approve.code, 0, "{}", approve.out);
    let moves = approve.facts["zone_moves"].as_array().unwrap();
    assert_eq!(moves.len(), 2);
    assert_eq!(moves[0]["path"], "/src/pay/");
    assert_eq!(moves[0]["owner"], "@owner");
    assert_eq!(moves[1]["rule"], "ui");
    assert_eq!(moves[1]["date"], "2026-12-05");
    assert!(moves[1]["reason"].as_str().unwrap().contains("caught the regressions"));
    assert_eq!(moves[1]["why"], "I can undo any of these edits");
    assert!(moves[1]["proof"].is_null());
    assert!(moves.iter().all(|change| change["who"] == "Person"));
    let same = r.gdd(&args);
    assert_eq!(same.code, 0, "{}", same.out);
    assert!(same.facts["zone_moves"].is_null());

    r.write("gdd/trust.feature", &TRUST.replace("2026-12-05", "2026-12-06"));
    let changed = approve_plan(&r, "gdd/protected");
    assert_eq!(changed.facts["zone_moves"][0]["date"], "2026-12-06");
    assert_eq!(changed.facts["zone_moves"][0]["proof"]["result"], "the gates cover the UI");

    r.write("gdd/trust.feature", "Feature: Trusted zones\n");
    let missing = r.gdd(&args);
    assert_eq!(missing.facts["refused"], "trust-reason", "{}", missing.out);
    let mut remove = args.to_vec();
    remove.extend(["--why", "I want to review this work again"]);
    let removal = r.gdd(&remove);
    assert_eq!(removal.code, 0, "{}", removal.out);
    assert_eq!(removal.facts["zone_moves"][0]["move"], "provisional");
    assert_eq!(removal.facts["zone_moves"][0]["rule"], "ui");
    assert_eq!(removal.facts["zone_moves"][0]["why"], "I want to review this work again");
    assert!(removal.facts["zone_moves"][0]["proof"].is_null());
}

#[test]
fn an_undo_returns_the_shipped_zone_to_provisional_and_opens_one_question() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["upgrade-blueprint", "--split"]).code, 0);
    r.write("gdd/trust.feature", TRUST);
    r.commit("Adopt split plan and grant trust");
    let path = "src/ui/page.txt";
    let original = r.read(path);
    assert_eq!(r.gdd(&["brief", "shipped-ui", "--nature", "tidy", "--paths", path]).code, 0);
    r.commit_on("work/shipped-ui", Some("main"), &[(path, "Changed\n")], "Change page");
    assert_eq!(r.report("shipped-ui", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "shipped-ui"]).code, 0);
    let pass = r.review_pass("shipped-ui", "green", "");
    assert_eq!(r.report("shipped-ui", "review", &pass, &[]).code, 0);
    let description = r.gdd(&["ship", "shipped-ui", "--describe"]);
    assert!(description.has(":(exclude)gdd/log/**"), "{}", description.out);
    assert!(description.has(":(exclude)gdd/backlog.md"), "{}", description.out);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge change", "work/shipped-ui"]);
    assert_eq!(r.gdd(&["ship", "shipped-ui", "--done", "main"]).code, 0);
    r.commit_on("work/undo-ui", Some("main"), &[(path, &original)], "Revert the product diff");
    let args = ["brief", "undo-ui", "--nature", "undo", "--undoes", "shipped-ui", "--paths", path];
    for _ in 0..2 {
        let undo = r.gdd(&args);
        assert_eq!(undo.code, 0, "{}", undo.out);
        assert_eq!(undo.facts["undo_follow_up"], "undo-check-shipped-ui");
    }
    let log = r.log_lines("undo-ui");
    assert_eq!(log[0]["undo_question"]["about"], "shipped-ui");
    assert_eq!(log[0]["trust_lost"][0]["rule"], "ui");
    assert_eq!(r.read("gdd/backlog.md").matches("Which check was missing for shipped-ui?").count(), 1);
    color_is(&r, &[path], "yellow");
}

#[test]
fn a_large_protected_list_does_not_spawn_git_per_line() {
    let r = Repo::with("---\ncontract: gdd/2\ngates: []\n---\n");
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.write("gdd/gates.yaml", "contract: gdd/2\ngates: []\n");
    let mut protection = (0..100).map(|i| format!("/src/area-{i}/** @owner\n")).collect::<String>();
    protection.push_str("/src/ui/ @mars\n");
    r.write("gdd/protected", &protection);
    r.commit("Adopt a large protected list");
    let run = run_gdd(&r.root, &["color", "--paths", "src/ui/page.txt", "--no-journal"], &[("GDD_TRACE_GIT", "1")]);
    assert_eq!(run.facts["color"], "red", "{}", run.out);
    let calls = run.err.lines().filter(|line| line.starts_with("gdd-git ")).count();
    assert!(calls < 40, "color made {calls} Git calls");
}

#[test]
fn text_without_a_path_estimate_finishes_green_in_a_trusted_zone() {
    let r = Repo::with(&BLUEPRINT.replace("checks: [brief-approval, seal, tests, slow, review]",
        "checks: [seal, tests, slow, review]"));
    assert_eq!(r.gdd(&["upgrade-blueprint", "--split"]).code, 0);
    r.write("gdd/trust.feature", TRUST);
    r.commit("Adopt the split plan");
    let brief = r.gdd(&["brief", "copy", "--nature", "text"]);
    assert_eq!(brief.facts["color"], "yellow", "{}", brief.out);
    assert_eq!(r.log_lines("copy").last().unwrap()["color"]["floor"], "green", "{}", brief.out);
    r.commit_on("work/copy", Some("main"), &[("src/ui/page.txt", "a new label\n")], "Edit a trusted file");
    let build = r.report("copy", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let color = r.gdd(&["color", "copy"]);
    assert_eq!(color.facts["color"], "green", "{}", color.out);
}

#[test]
fn a_no_way_back_declaration_starts_red_without_a_path_estimate() {
    let r = Repo::with("---\ncontract: gdd/2\ngates: []\n---\n");
    let file = brief_md(&r, "email");
    let text = "# Email\n\n## Closing it\n\nNothing to close: one delivery.\n\n## Undoing it\n\nNo way back: Email cannot be recalled.\n";
    assert!(text.contains("No way back:"), "{text}");
    r.write(&file, text);
    assert_eq!(r.gdd(&["seal", "email", &file]).code, 0);
    let brief = r.gdd(&["brief", "email", &file, "--nature", "around", "--goal", r.fixture_goal()]);
    assert_eq!(brief.facts["color"], "red", "{}", brief.out);
    let seat = r.gdd(&["seat", "email", "--agent", "Reader", "--who", "Person", "--why", "Independent review"]);
    assert_eq!(seat.facts["refused"], "seat-irreversible", "{}", seat.out);
}

#[test]
fn adding_protection_after_the_first_plan_needs_a_reason_without_a_measurement() {
    let r = split_repo(Some("/src/pay/ @owner\n"), "Feature: Trusted zones\n");
    r.context_answered();
    let args = ["approve", "blueprint", "--of", "blueprint", "--who", "Person",
        "--where", "conversation", "gdd/gates.yaml", "gdd/protected", "gdd/trust.feature"];
    let first = r.gdd(&args);
    assert_eq!(first.code, 0, "{}", first.out);
    assert_eq!(first.facts["zone_moves"][0]["move"], "protected");
    r.write("gdd/protected", "/src/pay/ @owner\n/.github/ @owner\n");
    let later = r.gdd(&args);
    assert_eq!(later.facts["refused"], "protection-reason", "{}", later.out);
    let mut args = args.to_vec();
    args.extend(["--why", "CI deploys production"]);
    let raised = r.gdd(&args);
    assert_eq!(raised.code, 0, "{}", raised.out);
    assert_eq!(raised.facts["zone_moves"][0]["reason"], "CI deploys production");
    assert!(r.log_lines("blueprint").last().unwrap()["proof"].is_null());
}
