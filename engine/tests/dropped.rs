//! An item of the backlog a person decided not to build: `gdd backlog drop` keeps their reason in
//! the item, and nothing takes it for work to do from there on.

mod common;
use common::*;
use serde_json::json;

fn drop_item(r: &Repo, id: &str, more: &[&str]) -> Run {
    r.gdd(&[&["backlog", "drop", id, "--who", "Person", "--why", "we sell no gift cards any more"], more].concat())
}

fn state_of(r: &Repo, id: &str) -> Option<String> {
    let listed = r.gdd(&["backlog", "list"]);
    let items = listed.facts["items"].as_array().unwrap().clone();
    let item = items.into_iter().find(|i| i["id"] == id)?;
    item["state"].as_str().map(str::to_string)
}

#[test]
fn a_dropped_item_keeps_why_and_is_no_work_to_do() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["next"]).facts["backlog_next"], "g1");
    let d = drop_item(&r, "g1", &[]);
    assert_eq!(d.code, 0, "{}", d.out);
    assert!(d.has("dropped g1 in the backlog: A green change. Dropped by Person: we sell no gift cards any more"), "{}", d.out);
    let row = "| g1 | A green change. Dropped by Person: we sell no gift cards any more | green | 1 | | dropped |\n";
    assert!(r.read("gdd/backlog.md").contains(row), "{}", r.read("gdd/backlog.md"));
    // It is listed with its state, and what comes next is the item after it.
    assert!(r.gdd(&["backlog", "list"]).has("dropped  g1 "));
    assert_eq!(r.gdd(&["next"]).facts["backlog_next"], "y1");
    // With `--what`, what it was is said again, and a second reason takes the place of the first.
    let again = r.gdd(&["backlog", "drop", "g1", "--who", "Ana", "--why", "the supplier closed", "--what", "Gift cards."]);
    assert_eq!(again.code, 0, "{}", again.out);
    assert!(r.read("gdd/backlog.md").contains("| g1 | Gift cards. Dropped by Ana: the supplier closed | green | 1 | | dropped |\n"));
    // With every item of the product dropped, the backlog has nothing to do.
    assert_eq!(drop_item(&r, "y1", &[]).code, 0);
    assert_eq!(drop_item(&r, "r1", &[]).code, 0);
    let n = r.gdd(&["next"]);
    assert!(n.has("the backlog has nothing to do") && n.facts["backlog_next"].is_null(), "{}", n.out);
}

#[test]
fn what_was_never_in_the_backlog_is_added_as_dropped_with_what_it_was() {
    let r = Repo::new();
    let bare = drop_item(&r, "gift-cards", &[]);
    assert_eq!(bare.facts["refused"], "no-item", "{}", bare.out);
    assert!(bare.has("gdd backlog drop gift-cards --who <person> --why \"<their words>\" --what \"<what it was>\""), "{}", bare.out);
    let d = drop_item(&r, "gift-cards", &["--what", "Gift cards at the checkout"]);
    assert_eq!(d.code, 0, "{}", d.out);
    assert!(d.has("added gift-cards to the backlog as dropped"), "{}", d.out);
    let row = "| gift-cards | Gift cards at the checkout. Dropped by Person: we sell no gift cards any more | | | | dropped |\n";
    assert!(r.read("gdd/backlog.md").contains(row), "{}", r.read("gdd/backlog.md"));
    assert_eq!(state_of(&r, "gift-cards").as_deref(), Some("dropped"));
    assert_eq!(r.gdd(&["next"]).facts["backlog_next"], "g1");
    // Their words are one line, and never a template left as it came.
    for why in ["", "<their words>", "one\ntwo"] {
        let wrong = r.gdd(&["backlog", "drop", "g1", "--who", "Person", "--why", why]);
        assert_eq!(wrong.code, 2, "{why:?}: {}", wrong.out);
    }
    assert_eq!(state_of(&r, "g1").as_deref(), Some("todo"));
}

#[test]
fn what_is_built_or_being_built_is_never_dropped() {
    let r = Repo::new();
    // Built: the project's gates of the fixture are done.
    let built = drop_item(&r, "standing-checks", &[]);
    assert_eq!(built.facts["refused"], "out-of-order", "{}", built.out);
    assert!(built.has("standing-checks is done"), "{}", built.out);
    // Nor are the project's gates before they hold: every change's gates wait for them.
    let pending = Repo::new();
    pending.write("gdd/backlog.md", &BACKLOG.replace("| red | 0 | | done |", "| red | 0 | | todo |"));
    let held = drop_item(&pending, "standing-checks", &[]);
    assert_eq!(held.facts["refused"], "out-of-order", "{}", held.out);
    assert!(held.has("it is set up, never dropped"), "{}", held.out);
    // Being built: its change is stopped first, with their words.
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    let under_way = drop_item(&r, "g1", &[]);
    assert_eq!(under_way.facts["refused"], "out-of-order", "{}", under_way.out);
    assert!(under_way.has("the change g1 is under way"), "{}", under_way.out);
    assert!(under_way.has("gdd brief g1 --stop \"<their words>\""), "{}", under_way.out);
    assert_eq!(state_of(&r, "g1").as_deref(), Some("todo"));
    assert_eq!(r.gdd(&["brief", "g1", "--stop", "we sell no gift cards any more"]).code, 0);
    assert_eq!(drop_item(&r, "g1", &[]).code, 0);
    assert_eq!(state_of(&r, "g1").as_deref(), Some("dropped"));
}

/// Dropping the gate a change waited for settles nothing of the risk it brings: the change goes
/// back to a new version of its brief, which says what it waits for now, or, where it isn't red,
/// that it goes on without it (gdd-brief's references/new-risk.md).
#[test]
fn a_gate_the_person_dropped_releases_nothing_a_change_waited_for() {
    let r = Repo::new();
    let gate = ["backlog", "add", "gates-ui", "--setup", "--what", "The pages' own gate", "--color", "green"];
    assert_eq!(r.gdd(&gate).code, 0);
    let waits = ["brief", "g1", "--paths", "src/ui/page.txt", "--waits-for", "gates-ui"];
    assert_eq!(r.gdd(&waits).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a better page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &["--seconds", "120"]).code, 0);
    let mut entries = r.log_lines("g1");
    for (event, at) in entries.iter_mut().zip(["2026-01-01T10:00:00Z", "2026-01-01T10:02:00Z"]) {
        event["ts"] = at.into();
    }
    r.write_as_it_is("gdd/log/g1.jsonl", &entries.iter().map(|event| format!("{event}\n")).collect::<String>());
    assert_eq!(r.gdd(&["limits", "g1"]).facts["minutes"], 2);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["refused"], "waits-for");
    assert_eq!(drop_item(&r, "gates-ui", &[]).code, 0);
    let dropped = "gates-ui, the gate g1 waited for, was dropped by Person, in their words: we sell no gift cards any more";
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "waits-for", "{}", g.out);
    assert!(g.has(dropped), "{}", g.out);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "brief", "{}", n.out);
    assert!(n.has(dropped) && n.has("it goes back to a new version of its brief"), "{}", n.out);
    let way = n.facts["state"]["next"]["command"].as_str().unwrap().to_string();
    assert!(way.contains("--waits-for <that item>") && way.contains("gdd brief g1 --stop"), "{way}");
    assert!(way.contains("--waits-for none") && way.contains("What it won't do yet"), "{way}");
    // Not red, it may go on without the gate, in a new version of its brief.
    let on = r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt", "--waits-for", "none"]);
    assert_eq!(on.code, 0, "{}", on.out);
    assert_eq!(r.gdd(&["limits", "g1"]).facts["minutes"], 2);
    assert_ne!(r.gdd(&["next", "g1"]).facts["state"]["next"]["step"], "brief");
    // And no new change is told to wait for it, or that it goes ahead of it.
    let wrong = r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt", "--waits-for", "gates-ui"]);
    assert_eq!(wrong.code, 2, "{}", wrong.out);
    let b = r.gdd(&["brief", "g2", "--paths", "src/ui/other.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(b.facts["setup_ahead"], json!([]), "{}", b.out);
}

/// What is red never goes without its gate: once the gate it waited for is dropped, its way on is
/// another gate or stopping it, and `--waits-for none` is refused with that same way on, as it is
/// while the gate is still to come.
#[test]
fn what_is_red_never_goes_without_the_gate_it_waited_for() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["backlog", "add", "gates-pay", "--setup", "--what", "The payments' own gate", "--color", "red"]).code, 0);
    let files = ["gdd/briefs/r1.md", "features/r1.feature"];
    r.write(files[0], "---\ncontract: gdd/1\nid: r1\nversion: 1\n---\n\n# Pay\n");
    r.write(files[1], &ok_feature("r1"));
    assert_eq!(r.gdd(&[&["seal", "r1"][..], &files].concat()).code, 0);
    let brief = |more: &[&str]| r.gdd(&[&["brief", "r1"][..], more, &["--paths", "src/pay/pay.txt"]].concat());
    assert_eq!(brief(&[&files[..], &["--waits-for", "gates-pay"]].concat()).code, 0);
    let without = brief(&["--waits-for", "none"]);
    assert_eq!(without.facts["refused"], "out-of-order", "{}", without.out);
    assert!(without.has("r1 is red, and what is red never goes without its gate"), "{}", without.out);
    assert_eq!(drop_item(&r, "gates-pay", &[]).code, 0);
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "brief", "{}", n.out);
    assert!(n.has("gates-pay, the gate r1 waited for, was dropped by Person"), "{}", n.out);
    let way = n.facts["state"]["next"]["command"].as_str().unwrap().to_string();
    assert!(way.contains("--waits-for <that item>") && way.contains("gdd brief r1 --stop"), "{way}");
    assert!(!way.contains("--waits-for none"), "{way}");
    let without = brief(&["--waits-for", "none"]);
    assert_eq!(without.facts["refused"], "out-of-order", "{}", without.out);
    assert!(without.has(&format!("instead: {way}")), "{}", without.out);
    // Another gate takes its place, and the change waits for that one.
    assert_eq!(r.gdd(&["backlog", "add", "gates-pay-2", "--setup", "--what", "Another gate for the payments", "--color", "red"]).code, 0);
    assert_eq!(brief(&["--waits-for", "gates-pay-2"]).code, 0);
    assert_eq!(r.gdd(&["next", "r1"]).facts["state"]["next"]["step"], "reading");
}

#[test]
fn a_proposal_the_person_dropped_is_not_made_again() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "adjust:\n  silent_runs: 1\ncontext: []"));
    let shipped = |id: &str| {
        assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0, "{id}");
        let page = format!("a better page, by {id}\n");
        r.commit_on(&format!("work/{id}"), Some("main"), &[("src/ui/page.txt", &page)], "Build");
        assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
        assert_eq!(r.gdd(&["gates", id]).code, 0);
        assert_eq!(r.report(id, "review", &r.review_pass(id, "green", ""), &[]).code, 0);
        r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", &format!("work/{id}")]);
        r.gdd(&["ship", id, "--done", "main"])
    };
    let first = shipped("g1");
    assert!(first.has("added adjust-silent-tests to the backlog"), "{}", first.out);
    let kept = ["backlog", "drop", "adjust-silent-tests", "--who", "Person", "--why", "it is cheap, and we keep it"];
    assert_eq!(r.gdd(&kept).code, 0);
    // The figure is crossed again at the next ship, and the person already said no.
    let second = shipped("g2");
    assert_eq!(second.code, 0, "{}", second.out);
    assert!(!second.has("adjust-silent-tests"), "{}", second.out);
    assert!(!r.read("gdd/backlog.md").contains("adjust-silent-tests-2"));
}

/// The second review dropped an item, asked for its next step by its id, was told to brief it,
/// and built it: taking up the routine again is not a person changing their mind.
#[test]
fn a_dropped_item_does_not_come_back_by_its_id() {
    let r = Repo::new();
    assert_eq!(drop_item(&r, "g1", &[]).code, 0);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.code, 0, "{}", n.out);
    assert_eq!(n.facts["state"]["next"]["step"], "dropped", "{}", n.out);
    assert!(n.has("g1 was dropped, by Person, in their words: we sell no gift cards any more"), "{}", n.out);
    assert!(!n.has("gdd brief"), "it names no brief: {}", n.out);
    assert!(n.has("gdd backlog add <new item>"), "{}", n.out);
    // Following the old routine is refused, with the way on.
    let b = r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    assert_eq!(b.facts["refused"], "out-of-order", "{}", b.out);
    assert!(b.has("g1 was dropped, by Person, in their words: we sell no gift cards any more"), "{}", b.out);
    assert!(b.has("if the person takes it up again, it is a new item, with an id of its own: gdd backlog add <new item>"), "{}", b.out);
    assert!(!r.path("gdd/log/g1.jsonl").is_file(), "nothing was logged");
    // An item nobody dropped is briefed as before.
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "brief", "{}", n.out);
    // And one that was briefed, stopped and then dropped stays dropped.
    yellow_brief(&r, "y1", "src/core/app.txt");
    let stop = r.gdd(&["brief", "y1", "--stop", "not now"]);
    assert_eq!(stop.code, 0, "{}", stop.out);
    assert_eq!(drop_item(&r, "y1", &[]).code, 0);
    assert_eq!(r.gdd(&["next", "y1"]).facts["state"]["next"]["step"], "dropped");
    let again = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(again.facts["refused"], "out-of-order", "{}", again.out);
}

/// The second review dropped a proposal before the layer made it, and the layer never made it.
#[test]
fn a_drop_says_who_and_nobody_drops_a_proposal_before_it_is_made() {
    let r = Repo::new();
    // Who dropped it is theirs to say, and kept with their reason.
    let nobody = r.gdd(&["backlog", "drop", "g1", "--why", "we sell no gift cards any more"]);
    assert_eq!(nobody.code, 2, "{}", nobody.out);
    for who in ["", "<person>"] {
        assert_eq!(r.gdd(&["backlog", "drop", "g1", "--who", who, "--why", "no"]).code, 2, "{who:?}");
    }
    assert_eq!(state_of(&r, "g1").as_deref(), Some("todo"));
    // What the layer proposes or holds itself can't be added as dropped before it is there.
    for own in ["adjust-flaky-slow", "adjust-silent-tests", "explore-ui", "standing-checks-lint", "gates-ui"] {
        let early = drop_item(&r, own, &["--what", "A proposal"]);
        assert_eq!(early.facts["refused"], "out-of-order", "{own}: {}", early.out);
        assert!(early.has("nobody drops a proposal before it is made"), "{own}: {}", early.out);
        assert!(state_of(&r, own).is_none(), "{own}");
    }
    // An item of the product that was never there still is.
    assert_eq!(drop_item(&r, "gift-cards", &["--what", "Gift cards"]).code, 0);
}

/// The second pass added a proposal by hand and dropped it, so the layer never made it; and a
/// change whose brief named a dropped item as its own was briefed with no word.
#[test]
fn nobody_adds_what_the_layer_proposes_and_no_brief_builds_a_dropped_item_under_another_id() {
    let r = Repo::new();
    for own in ["adjust-flaky-slow", "explore-ui"] {
        let add = r.gdd(&["backlog", "add", own, "--what", "A proposal", "--color", "green"]);
        assert_eq!(add.facts["refused"], "out-of-order", "{own}: {}", add.out);
        assert!(add.has("is an item the layer proposes itself"), "{}", add.out);
        assert!(state_of(&r, own).is_none());
    }
    // y1 was dropped, and another change's brief names it as its item of the backlog.
    let d = drop_item(&r, "y1", &[]);
    // Setting its state doesn't take it up again either.
    for back in [&["backlog", "done", "y1"][..], &["backlog", "briefed", "y1", "--brief", "gdd/briefs/y1.md"]] {
        let set = r.gdd(back);
        assert_eq!(set.facts["refused"], "out-of-order", "{back:?}: {}", set.out);
        assert!(set.has("y1 was dropped, by Person"), "{}", set.out);
        assert_eq!(state_of(&r, "y1").as_deref(), Some("dropped"));
    }
    assert!(d.has("it is a new item, with an id of its own") && !d.has("a new brief does"), "{}", d.out);
    r.write("gdd/briefs/y9.md", "---\ncontract: gdd/1\nid: y9\nversion: 1\nbacklog: y1\n---\n\n# The same, under another id\n");
    r.write("features/y9.feature", &ok_feature("y9"));
    let files = ["gdd/briefs/y9.md", "features/y9.feature"];
    assert_eq!(r.gdd(&[&["seal", "y9"][..], &files].concat()).code, 0);
    let b = r.gdd(&[&["brief", "y9"][..], &files, &["--paths", "src/core/app.txt"]].concat());
    assert_eq!(b.facts["refused"], "out-of-order", "{}", b.out);
    assert!(b.has("the brief of y9 names y1 as its item of the backlog, and y1 was dropped, by Person"), "{}", b.out);
    assert!(r.log_lines("y9").iter().all(|e| e["step"] != "brief"));
}
