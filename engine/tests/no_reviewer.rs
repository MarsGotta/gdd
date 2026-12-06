//! A change with nothing for a reviewer to judge ships on its machine gates. Where its color
//! says `reviewer: when-needed`, the layer writes the review step itself, and anything a
//! reviewer would have to read still sends the change to one.

mod common;
use common::*;

const PAGE: &str = "src/ui/page.txt";

/// The test blueprint with a green that asks for machine gates alone, and for a reviewer only
/// when something is left for one to judge.
fn when_needed() -> String {
    BLUEPRINT.replace(
        "    checks: [seal, tests, slow, review]\n    level: light\n",
        "    checks: [seal, tests, slow]\n    reviewer: when-needed\n    level: light\n",
    )
}

/// A change with no brief file, planned on the page and built with these files.
fn built(r: &Repo, id: &str, files: &[(&str, &str)]) {
    built_saying(r, id, files, &report_block("gdd-build", "done"));
}

/// The same, with the builder's last message as given.
fn built_saying(r: &Repo, id: &str, files: &[(&str, &str)], report: &str) {
    let b = r.gdd(&["brief", id, "--paths", PAGE, "--request", "Fix the page"]);
    assert_eq!(b.code, 0, "{}", b.out);
    r.commit_on(&format!("work/{id}"), Some("main"), files, "Fix the page");
    let done = r.report(id, "build", report, &[]);
    assert_eq!(done.code, 0, "{}", done.out);
}

/// The same, through its gates, and what `gdd launch <id> review` says then.
fn launched(r: &Repo, id: &str, files: &[(&str, &str)]) -> Run {
    built(r, id, files);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.code, 0, "{}", g.out);
    r.gdd(&["launch", id, "review"])
}

/// A reviewer was launched as on any other color, and the output says in a line what asked for it.
fn a_reviewer_for(r: &Repo, id: &str, l: &Run, asks: &str) {
    assert_eq!(l.code, 0, "{}", l.out);
    assert!(l.has(&format!("a reviewer is launched: {asks}")), "{}", l.out);
    assert!(l.facts["prompt"].as_str().is_some_and(|p| p.contains("gdd-review")), "{}", l.out);
    assert_eq!(r.log_lines(id).last().unwrap()["step"], "gates");
}

#[test]
fn a_change_with_nothing_to_judge_ships_with_no_reviewer() {
    let r = Repo::with(&when_needed());
    built(&r, "g1", &[(PAGE, "a better page\n")]);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    // The orchestrator's flow is the same: the step is the review, and its command the launch.
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "review", "{}", n.out);
    assert_eq!(n.facts["state"]["next"]["command"], "gdd launch g1 review");
    assert!(n.has("launches nobody"), "{}", n.out);
    let l = r.gdd(&["launch", "g1", "review"]);
    assert_eq!(l.code, 0, "{}", l.out);
    assert!(l.has("no reviewer was launched: every gate that applied ran"), "{}", l.out);
    assert!(l.has("it touched the paths its brief planned and no other") && l.has("its builder declared no product decision"), "{}", l.out);
    assert!(l.facts["prompt"].is_null(), "nobody to prompt: {}", l.out);
    assert_eq!(l.facts["by"], "layer");
    let lines = r.log_lines("g1");
    let review = lines.last().unwrap();
    assert_eq!(review["step"], "review");
    assert_eq!(review["by"], "layer");
    assert_eq!(review["verdict"], "pass");
    assert_eq!(review["report"]["result"], "pass");
    assert_eq!(review["report"]["skill"], "gdd");
    assert_eq!(review["color"]["on"], "touched");
    assert_eq!(review["color"]["color"], "green");
    assert_eq!(review["color"]["zones"], serde_json::json!(["ui"]));
    assert!(review["why"].as_str().unwrap().starts_with("every gate that applied ran"));
    // It ships as after a reviewer's pass, and its log reads clean.
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ship", "{}", n.out);
    // Whoever reads its description is told that no reviewer looked at it.
    let d = r.gdd(&["ship", "g1", "--describe"]);
    assert!(d.has("the layer found green on what was touched"), "{}", d.out);
    assert!(d.has("### Review\nNo reviewer was needed: every gate that applied ran"), "{}", d.out);
    assert!(d.has("The layer wrote the review step itself.") && !d.has("the reviewer found"), "{}", d.out);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    let s = r.gdd(&["ship", "g1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.code, 0, "{}", v.out);
    assert_eq!(v.facts["findings"], serde_json::json!([]), "{}", v.out);
}

#[test]
fn a_head_that_moves_after_the_layers_review_goes_through_its_gates_again() {
    let r = Repo::with(&when_needed());
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert_eq!(l.facts["by"], "layer", "{}", l.out);
    r.commit_on("work/g1", None, &[(PAGE, "a page nobody judged\n")], "One more");
    let n = r.gdd(&["next", "g1"]);
    assert_ne!(n.facts["state"]["next"]["step"], "ship", "{}", n.out);
    let s = r.gdd(&["ship", "g1", "--describe"]);
    assert!(!s.facts["refused"].is_null(), "{}", s.out);
}

#[test]
fn a_path_no_zone_covers_gets_the_reviewer() {
    let r = Repo::with(&when_needed());
    let files = [(PAGE, "a better page\n"), ("docs/notes.txt", "notes\n")];
    let l = launched(&r, "g1", &files);
    a_reviewer_for(&r, "g1", &l, "no zone covers docs/notes.txt");
}

/// The outside review had a change planned on the footer edit another file of the same green
/// zone, and ship with nobody looking: the footer kept its typo.
#[test]
fn a_change_that_did_something_else_than_its_brief_planned_gets_the_reviewer() {
    let r = Repo::with(&when_needed());
    let l = launched(&r, "g1", &[("src/ui/other.txt", "another page\n")]);
    a_reviewer_for(&r, "g1", &l, "it touched src/ui/other.txt, which its brief didn't plan");
    // More than was planned, in the same zone.
    let r = Repo::with(&when_needed());
    let l = launched(&r, "g1", &[(PAGE, "a better page\n"), ("src/ui/other.txt", "another\n")]);
    a_reviewer_for(&r, "g1", &l, "it touched src/ui/other.txt, which its brief didn't plan");
    // Less than was planned.
    let r = Repo::with(&when_needed());
    r.write("src/ui/footer.txt", "Copyrigth\n");
    r.commit("A footer");
    let b = r.gdd(&["brief", "g1", "--paths", PAGE, "src/ui/footer.txt", "--request", "Fix both"]);
    assert_eq!(b.code, 0, "{}", b.out);
    r.commit_on("work/g1", Some("main"), &[(PAGE, "a better page\n")], "Fix one");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let l = r.gdd(&["launch", "g1", "review"]);
    a_reviewer_for(&r, "g1", &l, "its brief planned src/ui/footer.txt, which it didn't touch");
    // A folder its brief planned lets a change touch the button where the footer was asked for:
    // which of its files it should touch is a reviewer's to read, however the folder is written.
    for folder in ["src/ui/", "src/ui", "./src/ui"] {
        let r = Repo::with(&when_needed());
        let b = r.gdd(&["brief", "g1", "--paths", folder, "--request", "Fix the footer"]);
        assert_eq!(b.code, 0, "{}", b.out);
        r.commit_on("work/g1", Some("main"), &[(PAGE, "a better page\n")], "Fix the page");
        assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
        assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
        let l = r.gdd(&["launch", "g1", "review"]);
        a_reviewer_for(&r, "g1", &l, "its brief planned the folder src/ui, and what the change should touch inside it is a reviewer's to read");
    }
}

/// And a builder that declared a change of policy got no reviewer either.
#[test]
fn a_builder_that_declared_a_product_decision_gets_the_reviewer() {
    let said = |decision: &str| {
        format!("```gdd-report\nskill: gdd-build 0.10.1\nresult: done\ncaught: none\ndecision: {decision}\n```\n")
    };
    let r = Repo::with(&when_needed());
    built_saying(&r, "g1", &[(PAGE, "returns within 90 days\n")], &said("returns are taken for 90 days, not 30"));
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let l = r.gdd(&["launch", "g1", "review"]);
    a_reviewer_for(&r, "g1", &l, "its builder declared a product decision, which is a reviewer's to check");
    // One that said it took none leaves nothing to check.
    let r = Repo::with(&when_needed());
    built_saying(&r, "g1", &[(PAGE, "a better page\n")], &said("none"));
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.gdd(&["launch", "g1", "review"]).facts["by"], "layer");
}

/// The same blueprint with room for a fix round and a second run of the gates.
fn when_needed_with_room() -> String {
    let roomy = when_needed()
        .replacen("      rounds_per_change: 1\n", "      rounds_per_change: 3\n", 1)
        .replacen("      runs_before_review: 1\n", "      runs_before_review: 3\n", 1);
    assert_ne!(roomy, when_needed());
    roomy
}

/// The second review brought a reviewer in with something the builder could undo, had it ask for
/// a fix, undid only that in the fix round, and the layer wrote `pass` with the finding open.
#[test]
fn once_a_reviewer_reviewed_a_change_every_later_review_is_a_reviewers() {
    let r = Repo::with(&when_needed_with_room());
    r.write("src/ui/extra.txt", "extra\n");
    r.commit("One more page");
    // A path its brief didn't plan brings the reviewer in, who finds the page unfixed.
    let l = launched(&r, "g1", &[(PAGE, "a page\n\n"), ("src/ui/extra.txt", "extra, touched\n")]);
    a_reviewer_for(&r, "g1", &l, "it touched src/ui/extra.txt, which its brief didn't plan");
    let finding = "f1 src/ui/page.txt:1 the page reads as before | request: Fix the page";
    let fix = r.report("g1", "review", &l.with_reviewed(&review_text("fix", "green", finding)), &[]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    // The fix round undoes what brought the reviewer in, and nothing else.
    r.commit_on("work/g1", None, &[("src/ui/extra.txt", "extra\n")], "Leave the other page alone");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    assert!(!r.gdd(&["next", "g1"]).has("launches nobody"));
    let again = r.gdd(&["launch", "g1", "review"]);
    a_reviewer_for(&r, "g1", &again, "a reviewer was already launched for it, and every later review of it is a reviewer's");
}

/// And a reviewer's fix that the layer refused for its shape left no step: the rule that looked
/// for one was walked round.
#[test]
fn a_reviewer_whose_report_was_refused_was_still_launched() {
    let r = Repo::with(&when_needed_with_room());
    r.write("src/ui/extra.txt", "extra\n");
    r.commit("One more page");
    let l = launched(&r, "g1", &[(PAGE, "a page\n\n"), ("src/ui/extra.txt", "extra, touched\n")]);
    a_reviewer_for(&r, "g1", &l, "it touched src/ui/extra.txt, which its brief didn't plan");
    let unbacked = r.report("g1", "review", &l.with_reviewed(&review_text("fix", "green", "f1 the page reads as before")), &[]);
    assert_eq!(unbacked.facts["refused"], "unbacked-fix", "{}", unbacked.out);
    r.commit_on("work/g1", None, &[("src/ui/extra.txt", "extra\n")], "Leave the other page alone");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert!(!r.gdd(&["next", "g1"]).has("launches nobody"));
    let again = r.gdd(&["launch", "g1", "review"]);
    assert!(again.has("a reviewer is launched: a reviewer was already launched for it"), "{}", again.out);
    assert!(again.facts["by"].is_null() && again.facts["prompt"].is_string(), "{}", again.out);
}

/// A change the layer passed took in a main branch whose approved blueprint made its zone yellow
/// and took `when-needed` out, kept its pass and its color, and shipped.
#[test]
fn another_blueprint_taken_in_from_the_main_branch_has_the_change_reviewed_again() {
    let r = Repo::with(&when_needed_with_room());
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert_eq!(l.facts["by"], "layer", "{}", l.out);
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["next"]["step"], "ship");
    let stricter = r
        .read("gdd/blueprint.md")
        .replace("  - id: ui\n    color: green\n", "  - id: ui\n    color: yellow\n")
        .replace("    reviewer: when-needed\n", "");
    r.write("gdd/blueprint.md", &stricter);
    r.commit("The pages are yellow from here on");
    r.approve_fixture_plan();
    r.merge_into("work/g1", &["main"]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    // No earlier review stands for the head that holds the new blueprint.
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "review", "{}", n.out);
    assert!(!n.has("launches nobody"), "{}", n.out);
    assert!(!r.gdd(&["ship", "g1", "--describe"]).facts["refused"].is_null());
    // Its color is computed again under it: it rose, and the change goes back to its brief.
    let launch = r.gdd(&["launch", "g1", "review"]);
    assert!(launch.facts["prompt"].as_str().is_some(), "{}", launch.out);
    let rv = r.report("g1", "review", &launch.with_reviewed(&review_text("pass", "green", "")), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    assert_eq!(r.log_lines("g1").pop().unwrap()["color"]["color"], "yellow");
    assert_eq!(rv.facts["next"], "brief", "{}", rv.out);
}

#[test]
fn a_zone_with_gates_of_its_own_gets_the_reviewer() {
    let bp = when_needed().replace(
        "  - id: ui\n    color: green\n",
        "  - id: ui\n    color: green\n    gates: gdd/gates/ui.feature\n",
    );
    let r = Repo::with(&bp);
    r.write("gdd/gates/ui.feature", "Feature: UI\n");
    r.commit("The UI's own gate");
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    a_reviewer_for(&r, "g1", &l, "zone ui has gates of its own");
}

#[test]
fn a_color_that_rose_on_what_was_touched_gets_the_reviewer() {
    let r = Repo::with(&when_needed());
    let files = [(PAGE, "a better page\n"), ("src/core/app.txt", "ok, and more\n")];
    let l = launched(&r, "g1", &files);
    a_reviewer_for(&r, "g1", &l, "what it touched is yellow, and its brief says green");
}

#[test]
fn a_check_that_reported_gets_the_reviewer() {
    let bp = when_needed()
        .replace("    checks: [seal, tests, slow]\n", "    checks: [seal, tests, slow, map]\n")
        .replace(
            "  - id: review\n",
            "  - id: map\n    type: machine\n    command: sh -c 'echo two survived'\n    runs: before review\n    state: reports\n  - id: review\n",
        );
    let r = Repo::with(&bp);
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    a_reviewer_for(&r, "g1", &l, "the gate map only reports");
}

#[test]
fn a_check_left_for_afterwards_gets_the_reviewer() {
    let emergency = "emergency:\n  who: the owner\n  may_leave: [slow]\ncontext: []";
    let r = Repo::with(&when_needed().replace("context: []", emergency));
    r.context_answered();
    let yes = ["approve", "blueprint", "--of", "blueprint", "--version", "1", "--who", "Person", "--where", "conversation", "gdd/blueprint.md"];
    assert_eq!(r.gdd(&yes).code, 0);
    built(&r, "g1", &[(PAGE, "a better page\n")]);
    let w = r.gdd(&["waiver", "g1", "--who", "Person", "--gate", "slow", "--why", "the shop is down", "--backlog", "g1-slow"]);
    assert_eq!(w.code, 0, "{}", w.out);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let l = r.gdd(&["launch", "g1", "review"]);
    a_reviewer_for(&r, "g1", &l, "the gate slow was left for afterwards");
}

#[test]
fn a_sealed_brief_gets_the_reviewer() {
    let r = Repo::with(&when_needed());
    r.write("gdd/briefs/g1.md", "---\ncontract: gdd/1\nid: g1\nversion: 1\ncolor: green\nzones: [ui]\ntouches:\n  - 'src/ui/page.txt'\nscenarios: [g1-1]\nbacklog: g1\n---\n\n# A green change\n\n## Request\n\n\"Fix the page.\"\n\n## What changes\n\nThe page.\n\n## What it won't do yet\n\nNothing else.\n");
    r.write("features/g1.feature", &ok_feature("g1"));
    let files = ["gdd/briefs/g1.md", "features/g1.feature"];
    assert_eq!(r.gdd(&["seal", "g1", files[0], files[1]]).code, 0);
    let b = r.gdd(&["brief", "g1", files[0], files[1], "--paths", PAGE]);
    assert_eq!(b.code, 0, "{}", b.out);
    r.commit_on("gdd-seal/g1", None, &[("tests/g1.sh", "true\n")], "Seal its test");
    let c = r.report("g1", "checks", &sealed_case("g1"), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let start = r.git(&["rev-parse", "gdd-seal/g1"]);
    r.commit_on("work/g1", Some(&start), &[(PAGE, "a better page\n")], "Fix the page");
    let done = r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(done.code, 0, "{}", done.out);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let l = r.gdd(&["launch", "g1", "review"]);
    a_reviewer_for(&r, "g1", &l, "it has a seal of its own");
}

#[test]
fn a_color_without_the_key_gets_the_reviewer_as_before() {
    // The blueprint of before: nothing is said of why, since nothing was asked.
    let r = Repo::new();
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert_eq!(l.code, 0, "{}", l.out);
    assert!(l.facts["prompt"].as_str().is_some(), "{}", l.out);
    assert!(!l.has("a reviewer is launched"), "{}", l.out);
    assert!(!r.gdd(&["next", "g1"]).has("launches nobody"));
    // And a color beside one that has it.
    let r = Repo::with(&when_needed());
    yellow_brief(&r, "y1", "src/core/app.txt");
    assert!(!r.gdd(&["next", "y1"]).has("launches nobody"));
}

#[test]
fn a_reviewer_key_the_layer_does_not_know_is_a_problem_and_changes_nothing() {
    let bp = when_needed().replace("reviewer: when-needed", "reviewer: sometimes");
    let r = Repo::with(&bp);
    let n = r.gdd(&["next"]);
    assert!(
        n.has("the blueprint: color green has reviewer sometimes, neither always nor when-needed: its changes always get a reviewer"),
        "{}",
        n.out
    );
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert!(l.facts["prompt"].as_str().is_some() && !l.has("a reviewer is launched"), "{}", l.out);
    // `always` is today's behaviour, said or left out.
    let r = Repo::with(&when_needed().replace("reviewer: when-needed", "reviewer: always"));
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert!(l.facts["prompt"].as_str().is_some() && !l.has("a reviewer is launched"), "{}", l.out);
    assert!(!r.gdd(&["next"]).has("has reviewer"));
}

/// The tables of `gdd metrics --all`.
fn tables(r: &Repo) -> serde_json::Value {
    let m = r.gdd(&["metrics", "--all", "--format", "json"]);
    let all: serde_json::Value = serde_json::from_str(&m.out).expect(&m.out);
    all["tables"].clone()
}

#[test]
fn a_review_the_layer_did_is_not_counted_as_a_reviewers() {
    let r = Repo::with(&when_needed());
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert_eq!(l.facts["by"], "layer", "{}", l.out);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    assert_eq!(r.gdd(&["ship", "g1", "--done", "main"]).code, 0);
    // One a reviewer did, on the same color: a path no zone covers asked for it.
    let files = [("src/ui/other.txt", "another page\n"), ("docs/notes.txt", "notes\n")];
    let l = launched(&r, "g2", &files);
    let pass = l.with_reviewed(&review_text("pass", "yellow", ""));
    let rv = r.report("g2", "review", &pass, &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    let t = tables(&r);
    let row = |id: &str| t["changes"].as_array().unwrap().iter().find(|c| c["change"] == id).unwrap().clone();
    let (layers, reviewers) = (row("g1"), row("g2"));
    assert_eq!(layers["reviews"], 0, "{layers}");
    assert_eq!(layers["reviews_by_layer"], 1, "{layers}");
    assert!(layers["review_first_try"].is_null(), "{layers}");
    assert_eq!(reviewers["reviews"], 1, "{reviewers}");
    assert_eq!(reviewers["reviews_by_layer"], 0, "{reviewers}");
    // The step is the layer's own, in no reviewer's totals.
    let step = t["steps"].as_array().unwrap().iter().find(|s| s["change"] == "g1" && s["step"] == "review").unwrap().clone();
    assert_eq!((&step["role"], &step["by"]), (&serde_json::json!("gdd"), &serde_json::json!("layer")), "{step}");
    let s = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(s.has("first try: gates 100% (2 of 2), review 100% (1 of 1)"), "{}", s.out);
    assert!(s.has("  gdd | ") && s.out.lines().any(|l| l.starts_with("  gdd | ") && l.ends_with("| 0 | 0")), "{}", s.out);
    assert!(s.has("reviews the layer did itself, with no reviewer launched: 1"), "{}", s.out);
    // A project where the layer did none says nothing of it.
    let plain = Repo::new();
    assert!(!plain.gdd(&["metrics", "--all", "--summary"]).has("the layer did itself"));
}

#[test]
fn the_layers_review_is_no_report_that_gave_no_tokens() {
    let capped = "    reviewer: when-needed\n    level: light\n    limits:\n      tokens_per_change: 500\n";
    let bp = when_needed().replace("    reviewer: when-needed\n    level: light\n    limits:\n", capped);
    let r = Repo::with(&bp);
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert_eq!(l.facts["by"], "layer", "{}", l.out);
    // Its builder gave none, and nobody else was launched.
    let lim = r.gdd(&["limits", "g1"]);
    assert!(lim.has("1 of 1 role reports gave no tokens"), "{}", lim.out);
}

#[test]
fn when_needed_beside_a_check_that_is_no_machine_check_changes_nothing_and_is_warned_of() {
    let bp = BLUEPRINT.replace(
        "    checks: [seal, tests, slow, review]\n    level: light\n",
        "    checks: [seal, tests, slow, review]\n    reviewer: when-needed\n    level: light\n",
    );
    let r = Repo::with(&bp);
    let v = r.gdd(&["verify"]);
    assert!(
        v.has("green has reviewer when-needed and asks for review, which is no machine gate: its changes always get a reviewer"),
        "{}",
        v.out
    );
    let l = launched(&r, "g1", &[(PAGE, "a better page\n")]);
    assert!(l.facts["prompt"].as_str().is_some() && !l.has("a reviewer is launched"), "{}", l.out);
}

/// A change whose id is `review` got a reviewer for ever: the journal's reader took its name for
/// the role.
#[test]
fn a_change_called_review_is_no_reviewer_launched() {
    let r = Repo::with(&when_needed());
    let l = launched(&r, "review", &[(PAGE, "a better page\n")]);
    assert_eq!(l.facts["by"], "layer", "{}", l.out);
}

#[test]
fn a_green_change_does_not_need_a_reviewer_when_no_test_is_touched() {
    let r = Repo::with(&when_needed().replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:").replace("    cases: each change\n", ""));
    let plan = r.read("gdd/blueprint.md").replace("  - id: review\n",
        "  - id: mutation\n    type: machine\n    on: [touch, schedule]\n    state: reports\n    mutates: touched-tests\n    command: 'exit 1'\n  - id: review\n");
    r.write("gdd/blueprint.md", &plan);
    r.commit("Add the recipe's mutation gate");
    let brief = r.gdd(&["brief", "g1", "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on("work/g1", Some("main"), &[(PAGE, "a better page\n")], "Tidy the page");
    let build = r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd(&["gates", "g1"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    let review = r.gdd(&["launch", "g1", "review"]);
    assert_eq!(review.facts["by"], "layer", "{}", review.out);
}
