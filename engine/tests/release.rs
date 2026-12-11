//! Where the main branch taking a change doesn't put it in front of anyone yet: the blueprint's
//! `closing.from` is `release`, and a change is in use from the first `gdd release` that holds
//! what it shipped. Until then it doesn't close by itself and takes no yes.

mod common;
use common::*;
use serde_json::json;

/// A project whose changes are in use from a release, or from whatever `closing` says.
fn project(closing: &str) -> Repo {
    Repo::with(&BLUEPRINT.replace("context: []", &format!("closing:\n{closing}context: []")))
}

fn from_a_release() -> Repo {
    project("  days: 7\n  from: release\n")
}

/// A command run with the clock this many days after `start`, the time a test began at.
fn later(r: &Repo, start: i64, days: i64, args: &[&str]) -> Run {
    let now = gdd::time::format(start + days * 86_400);
    r.gdd_env(args, &[("GDD_NOW", &now)])
}

/// The `changes` row of the metrics for one change.
fn metrics_row(r: &Repo, id: &str) -> serde_json::Value {
    let m = r.gdd(&["metrics", id, "--format", "json"]);
    let all: serde_json::Value = serde_json::from_str(&m.out).unwrap();
    all["tables"]["changes"][0].clone()
}

/// A green change with no brief file, merged and with its ship recorded: it promised nothing.
fn green_shipped(r: &Repo, id: &str) {
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    let page = format!("a better page, by {id}\n");
    r.commit_on(&format!("work/{id}"), Some("main"), &[("src/ui/page.txt", &page)], "Fix the page");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    assert_eq!(r.report(id, "review", &r.review_pass(id, "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", &format!("work/{id}")]);
    let s = r.gdd(&["ship", id, "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
}

/// A yellow change whose brief expects something of whoever uses it, shipped by a local merge.
fn yellow_shipped(r: &Repo, id: &str) -> Run {
    let (md, feature) = (format!("gdd/briefs/{id}.md"), format!("features/{id}.feature"));
    let closing = "## Closing it\n\nExpected: people find the status at once\nSignal: fewer messages asking whether it is up\nWhere: the support inbox\n";
    r.write_as_it_is(&md, &format!("---\ncontract: gdd/1\nid: {id}\nversion: 1\nscenarios: [{id}-1]\n---\n\n# A yellow change\n\n## Request\n\n\"Make it ok.\"\n\n{closing}"));
    r.write(&feature, &ok_feature(id));
    assert_eq!(r.gdd(&["seal", id, &md, &feature]).code, 0);
    assert_eq!(r.gdd(&["brief", id, &md, &feature, "--paths", "src/core/app.txt"]).code, 0);
    let yes = ["approve", id, "--of", "brief", "--who", "Person", "--where", "conversation", &feature];
    assert_eq!(r.gdd(&yes).code, 0);
    r.commit_on(&format!("gdd-seal/{id}"), None, &[(&format!("tests/{id}.sh"), "true\n")], "Seal its test");
    let proofs = format!("```json\n[{{\"check\":\"tests\",\"case\":\"rejects\",\"test\":\"says_ok\",\"scenario\":\"{id}-1\",\"example\":\"tests/{id}.sh:1\",\"wrong\":\"prints nothing\",\"command\":\"sh tests/run.sh\",\"exit\":1,\"tail\":\"FAILED\"}}]\n```\n");
    let sealed = format!("Sealed.\n{proofs}{}", report_block("gdd-checks", "sealed"));
    assert_eq!(r.report(id, "checks", &sealed, &[]).code, 0);
    let start = r.git(&["rev-parse", &format!("gdd-seal/{id}")]);
    r.commit_on(&format!("work/{id}"), Some(&start), &[("src/core/app.txt", "ok, built\n")], "Build");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    assert_eq!(r.report(id, "review", &r.review_pass(id, "yellow", ""), &[]).code, 0);
    let s = r.gdd(&["ship", id, "--merge"]);
    assert_eq!(s.code, 0, "{}", s.out);
    s
}

fn verdict(r: &Repo, id: &str, verdict: &str) -> Run {
    let mut args = vec!["close", id, "--verdict", verdict, "--who", "Person",
        "--where", "conversation", "--saw", "what the inbox shows"];
    if verdict != "yes" {
        args.extend(["--missing-gate", "none"]);
    }
    r.gdd(&args)
}

fn close_of(next: &Run) -> &serde_json::Value {
    &next.facts["state"]["close"]
}

#[test]
fn the_first_release_carries_the_product_question_through_close() {
    let r = from_a_release();
    r.write("gdd/constitution.md", "# Constitution\n\n## The product\n\n- **How we'll know it serves:** People finish a purchase. Stop if support calls rise.\n");
    r.commit("Agree on the product signal");
    r.write("gdd/constitution.md", "# Draft edited after the release commit\n");
    let release = r.gdd(&["release", "--where", "production"]);
    assert_eq!(release.code, 0, "{}", release.out);
    let goal = &release.facts["goal"];
    assert_eq!(goal["id"], "first-version", "{}", release.out);
    assert_eq!(goal["know"], "People finish a purchase. Stop if support calls rise.");
    assert_eq!(goal["where"], "production");
    let again = r.gdd(&["release", "--where", "production"]);
    assert!(again.facts["goal"].is_null(), "{}", again.out);
    let sitting = r.gdd(&["sitting"]);
    assert_eq!(sitting.facts["open_goals"][0]["goal"], *goal);
    assert_eq!(r.gdd(&["next"]).facts["sitting_due"]["reasons"], json!(["open_goals"]));
    let look = r.gdd(&["close", "first-version"]);
    assert_eq!(look.code, 0, "{}", look.out);
    assert!(look.has("Stop if support calls rise."), "{}", look.out);
    assert_eq!(verdict(&r, "first-version", "not-yet").code, 0);
    let closed = verdict(&r, "first-version", "yes");
    assert_eq!(closed.code, 0, "{}", closed.out);
    assert_eq!(r.gdd(&["sitting"]).facts["open_goals"], json!([]));
    assert_eq!(r.gdd(&["verify", "--all"]).code, 0);
}

#[test]
fn a_first_release_with_no_filled_product_signal_says_why() {
    let r = from_a_release();
    r.write("gdd/constitution.md", "# Constitution\n\n## The product\n\n- **How we'll know it serves:** <the signal>\n");
    r.commit("Keep the template");
    let release = r.gdd(&["release"]);
    assert_eq!(release.code, 0, "{}", release.out);
    assert!(release.has("How we'll know it serves"), "{}", release.out);
    assert!(release.facts["goal"].is_null());
    assert_eq!(r.gdd(&["sitting"]).facts["open_goals"], json!([]));
}

#[test]
fn a_change_that_promised_nothing_counts_its_days_from_the_release_that_holds_it() {
    let (r, start) = (from_a_release(), gdd::time::now());
    green_shipped(&r, "g1");
    // The main branch took it, and nobody uses it yet: however long it waits, it doesn't close.
    for days in [0, 8] {
        let n = later(&r, start, days, &["next", "g1"]);
        assert_eq!(close_of(&n), "unreleased", "{}", n.out);
        assert_eq!(n.facts["state"]["next"]["step"], "release", "{}", n.out);
        assert!(n.has("it shipped (main), line 5: no release holds it yet"), "{}", n.out);
        assert!(n.has("run: gdd release --where \"<where it is in use>\""), "{}", n.out);
    }
    let overview = r.gdd(&["next"]);
    assert!(overview.has("shipped, and no release holds it yet: g1."), "{}", overview.out);
    assert_eq!(overview.facts["unreleased"], json!(["g1"]));
    assert_eq!(overview.facts["in_use"], json!([]));
    let look = r.gdd(&["close", "g1"]);
    assert!(look.has("g1: shipped 0 minutes ago, and no release holds it yet"), "{}", look.out);
    assert!(look.has("nobody uses it, so there is nothing to look at"), "{}", look.out);
    assert!(look.has("run: gdd release"), "{}", look.out);
    assert_eq!(metrics_row(&r, "g1")["close"], "unreleased");
    let summary = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(summary.has("in use: 0 waiting for a verdict, 0 closing by themselves, and 1 shipped that no release holds yet"), "{}", summary.out);
    // Eight days after the ship, a release updates the board and leaves the change log alone.
    let before = r.read("gdd/log/g1.jsonl");
    let released = later(&r, start, 8, &["release", "--where", "production"]);
    assert_eq!(released.code, 0, "{}", released.out);
    let main = r.git(&["rev-parse", "main"]);
    let step = r.log_lines("blueprint").pop().unwrap();
    assert_eq!((&step["step"], &step["head"], &step["where"]), (&json!("release"), &json!(main), &json!("production")));
    assert!(released.has("what main holds at"), "{}", released.out);
    assert!(released.has("in use from now: g1."), "{}", released.out);
    assert_eq!(released.facts["in_use"], json!(["g1"]));
    assert_eq!(before, r.read("gdd/log/g1.jsonl"));
    assert!(r.read("gdd/backlog.md").contains("| g1 | A green change | green | 1 | | done |"));
    // Its seven days count from there.
    let n = later(&r, start, 8, &["next", "g1"]);
    assert_eq!(close_of(&n), "quiet", "{}", n.out);
    assert!(n.has("it closes by itself in 7 days"), "{}", n.out);
    assert_eq!(close_of(&later(&r, start, 14, &["next", "g1"])), "quiet");
    let closed = later(&r, start, 16, &["next", "g1"]);
    assert_eq!(close_of(&closed), "closed", "{}", closed.out);
    assert!(closed.has("closed, by itself"), "{}", closed.out);
    assert_eq!(later(&r, start, 16, &["next"]).facts["unreleased"], json!([]));
    assert_eq!(r.gdd(&["verify", "--all"]).code, 0);
}

#[test]
fn only_a_release_written_after_the_ship_that_holds_what_shipped_counts() {
    let (r, start) = (from_a_release(), gdd::time::now());
    // One written before the change shipped holds nothing of it.
    let early = r.gdd(&["release"]);
    assert_eq!(early.code, 0, "{}", early.out);
    assert!(early.has("no change that shipped waited for a release"), "{}", early.out);
    let before = r.git(&["rev-parse", "main"]);
    green_shipped(&r, "g1");
    assert_eq!(close_of(&r.gdd(&["next", "g1"])), "unreleased");
    // Nor does one written after it for a commit that doesn't hold it, as from a copy left behind.
    r.git(&["branch", "behind", &before]);
    let tomorrow = gdd::time::format(start + 86_400);
    let behind = r.gdd_env(&["release"], &[("GDD_MAIN", "behind"), ("GDD_NOW", &tomorrow)]);
    assert_eq!(behind.code, 0, "{}", behind.out);
    assert_eq!(r.log_lines("blueprint").pop().unwrap()["head"], json!(before));
    assert_eq!(close_of(&later(&r, start, 1, &["next", "g1"])), "unreleased");
    // The first one that holds it puts it in use, and a later one changes nothing.
    assert_eq!(later(&r, start, 2, &["release"]).facts["in_use"], json!(["g1"]));
    assert_eq!(later(&r, start, 5, &["release"]).facts["in_use"], json!([]));
    let n = later(&r, start, 5, &["next", "g1"]);
    assert_eq!(close_of(&n), "quiet", "{}", n.out);
    assert!(n.has("it closes by itself in 4 days"), "{}", n.out);
    assert_eq!(r.gdd(&["verify", "--all"]).code, 0);
}

#[test]
fn a_change_takes_no_yes_until_a_release_holds_it() {
    let (r, start) = (from_a_release(), gdd::time::now());
    let shipped = yellow_shipped(&r, "y1");
    assert_eq!(shipped.facts["next"], "release", "{}", shipped.out);
    assert_eq!(shipped.facts["unreleased"], json!(["y1"]), "{}", shipped.out);
    // A yes says it helped whoever uses it, and nobody does yet.
    let yes = verdict(&r, "y1", "yes");
    assert_eq!((yes.code, &yes.facts["refused"]), (1, &json!("out-of-order")), "{}", yes.out);
    assert!(yes.has("a yes while no release holds y1"), "{}", yes.out);
    assert!(yes.has("gdd release --where \"<where it is in use>\""), "{}", yes.out);
    assert!(r.log_lines("y1").iter().all(|e| e["event"] != "close"));
    // A not yet is taken, and leaves it where it was.
    let not_yet = verdict(&r, "y1", "not-yet");
    assert_eq!(not_yet.code, 0, "{}", not_yet.out);
    assert_eq!(close_of(&later(&r, start, 30, &["next", "y1"])), "unreleased");
    // Released three days after its ship, it waits for its verdict, in use from the release.
    assert_eq!(later(&r, start, 3, &["release", "--where", "the shop"]).code, 0);
    let n = later(&r, start, 5, &["next", "y1"]);
    assert_eq!(close_of(&n), "waiting", "{}", n.out);
    assert_eq!(n.facts["state"]["next"]["step"], "in-use", "{}", n.out);
    assert!(n.has("in use for 2 days 0 hours"), "{}", n.out);
    let look = later(&r, start, 5, &["close", "y1"]);
    assert!(look.has("y1: in use for 2 days 0 hours"), "{}", look.out);
    assert!(look.has("expected: people find the status at once"), "{}", look.out);
    assert!(later(&r, start, 5, &["next"]).has("in use, waiting for a verdict: y1, 2 days 0 hours"));
    // Its verdict comes nine days after its ship and six after the release: the days to it count
    // from when it was in use.
    let saw = ["--who", "Person", "--where", "conversation", "--saw", "what the inbox shows"];
    let yes = later(&r, start, 9, &[&["close", "y1", "--verdict", "yes"], &saw[..]].concat());
    assert_eq!(yes.code, 0, "{}", yes.out);
    assert_eq!(close_of(&r.gdd(&["next", "y1"])), "closed");
    assert_eq!(metrics_row(&r, "y1")["days_to_verdict"], 6);
}

#[test]
fn a_no_closes_a_change_no_release_holds() {
    let r = from_a_release();
    green_shipped(&r, "g1");
    let no = verdict(&r, "g1", "no");
    assert_eq!(no.code, 0, "{}", no.out);
    assert_eq!(close_of(&r.gdd(&["next", "g1"])), "closed");
    assert_eq!(r.gdd(&["next"]).facts["unreleased"], json!([]));
}

#[test]
fn what_counts_against_a_change_counts_from_its_ship_on() {
    let (r, start) = (from_a_release(), gdd::time::now());
    green_shipped(&r, "g1");
    // Something got through it before any release held it: the record names it all the same.
    let named = later(&r, start, 1, &["step", "blueprint", "adjust", "--change", "g1", "--crack", "the page lost its title", "--expected-gate", "none", "--caught-by", "person", "--proposal", "nothing"]);
    assert_eq!(named.code, 0, "{}", named.out);
    assert_eq!(later(&r, start, 2, &["release"]).code, 0);
    let n = later(&r, start, 20, &["next", "g1"]);
    assert_eq!(close_of(&n), "waiting", "{}", n.out);
    assert!(n.has("an adjustment record names it, so it no longer closes by itself"), "{}", n.out);
}

#[test]
fn where_the_blueprint_counts_from_the_ship_a_release_changes_nothing() {
    for closing in ["  days: 7\n", "  days: 7\n  from: ship\n"] {
        let (r, start) = (project(closing), gdd::time::now());
        assert!(!r.gdd(&["next"]).has("the blueprint: closing"), "{closing}");
        green_shipped(&r, "g1");
        let n = later(&r, start, 0, &["next", "g1"]);
        assert_eq!(close_of(&n), "quiet", "{closing}: {}", n.out);
        assert!(n.has("it closes by itself in 7 days"), "{}", n.out);
        // The step is written, read and ignored.
        let released = later(&r, start, 5, &["release"]);
        assert_eq!(released.code, 0, "{}", released.out);
        assert!(released.has("the blueprint counts a change in use from its ship, so this changes nothing"), "{}", released.out);
        assert_eq!(r.log_lines("blueprint").pop().unwrap()["step"], "release");
        assert!(later(&r, start, 5, &["next", "g1"]).has("it closes by itself in 2 days"));
        assert_eq!(close_of(&later(&r, start, 8, &["next", "g1"])), "closed");
        assert_eq!(r.gdd(&["next"]).facts["unreleased"], json!([]));
        assert_eq!(r.gdd(&["verify", "--all"]).code, 0);
    }
    // Anything else in `from` is a problem of the blueprint, and reads as the ship.
    let r = project("  days: 7\n  from: deploy\n");
    assert!(r.gdd(&["next"]).has("the blueprint: closing.from is neither ship nor release"));
    green_shipped(&r, "g1");
    assert_eq!(close_of(&r.gdd(&["next", "g1"])), "quiet");
}

#[test]
fn verify_requires_the_full_history_of_the_catalog_once() {
    let dir = tempfile::tempdir().unwrap();
    let catalog = dir.path().join("catalog");
    let shallow = dir.path().join("shallow");
    let fixture = std::process::Command::new("bash")
        .arg(repo_root().join("evals/fixtures/shop.sh"))
        .arg("catalog").arg(&catalog).env("GDD_BIN", BIN).output().unwrap();
    assert!(fixture.status.success(), "{}", String::from_utf8_lossy(&fixture.stderr));
    let release = run_gdd(&catalog, &["--no-journal", "release"], &[]);
    assert_eq!(release.code, 0, "{}", release.out);
    git(&catalog, &["commit", "-qam", "Keep the release with its change"]);
    git(&catalog, &["clone", "-q", "--depth", "1", &format!("file://{}", catalog.display()), shallow.to_str().unwrap()]);
    let verify = |args: &[&str]| run_gdd(&shallow, args, &[]);
    let clean = verify(&["--no-journal", "verify", "--all"]);
    let subset = verify(&["--no-journal", "verify", "catalog", "blueprint"]);
    assert_eq!(verify(&["--no-journal", "verify", "--all", "--no-git"]).code, 0);
    for (id, step) in [("catalog", "ship"), ("blueprint", "release")] {
        let log = shallow.join(format!("gdd/log/{id}.jsonl"));
        let mut entries: Vec<serde_json::Value> = std::fs::read_to_string(&log).unwrap().lines()
            .map(|line| serde_json::from_str(line).unwrap()).collect();
        entries.iter_mut().find(|v| v["step"] == step).unwrap()["head"] = json!("a".repeat(40));
        std::fs::write(log, entries.iter().map(|v| format!("{v}\n")).collect::<String>()).unwrap();
    }
    let wrong = verify(&["--no-journal", "verify", "--all"]);
    for result in [&clean, &subset, &wrong] {
        assert_eq!((result.code, &result.facts["errors"]), (1, &json!(1)), "{}", result.out);
        assert_eq!(result.facts["findings"].as_array().unwrap().len(), 1, "{}", result.out);
        assert!(result.has("shallow") && result.has("full history") && result.has("fetch-depth: 0"), "{}", result.out);
    }
    git(&shallow, &["fetch", "-q", "--unshallow", "origin"]);
    let full = verify(&["--no-journal", "verify", "--all"]);
    for code in ["not-merged", "release"] {
        assert!(full.facts["findings"].as_array().unwrap().iter().any(|f| f["code"] == code && f["level"] == "error"), "{}", full.out);
    }
}

#[test]
fn verify_says_when_a_release_names_no_commit_of_the_main_branch() {
    let r = from_a_release();
    r.commit_on("aside", Some("main"), &[("src/ui/page.txt", "never merged\n")], "Aside");
    assert_eq!(r.gdd_env(&["release"], &[("GDD_MAIN", "aside")]).code, 0);
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!(v.code, 1, "{}", v.out);
    let codes: Vec<&str> = v.facts["findings"].as_array().unwrap().iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&"release"), "{}", v.out);
    assert!(v.has("is no commit of main"), "{}", v.out);
    // Voided, it says nothing more.
    let void = r.gdd(&["correct", "blueprint", "--line", "1", "--void", "--who", "P", "--why", "written from the wrong branch"]);
    assert_eq!(void.code, 0, "{}", void.out);
    assert_eq!(r.gdd(&["verify", "blueprint"]).code, 0);
}

#[test]
fn a_release_is_written_by_its_own_command_and_says_where_in_a_line() {
    let r = from_a_release();
    let template = r.gdd(&["release", "--where", "<where it is in use>"]);
    assert_eq!(template.code, 2, "{}", template.out);
    assert!(r.log_lines("blueprint").is_empty());
    let by_hand = r.gdd(&["log", "blueprint", r#"{"event":"step","step":"release","head":"abc"}"#]);
    assert_eq!(by_hand.facts["refused"], "use-the-command", "{}", by_hand.out);
    assert!(by_hand.has("gdd release"), "{}", by_hand.out);
    // With no place given, the step names only the commit.
    assert_eq!(r.gdd(&["release"]).code, 0);
    let step = r.log_lines("blueprint").pop().unwrap();
    assert!(step.get("where").is_none() && step.get("report").is_none(), "{step}");
}

#[test]
fn a_refusal_never_names_the_release_as_the_way_past_it() {
    let r = from_a_release();
    green_shipped(&r, "g1");
    // Its log is closed, as that of any change that shipped: the release is no way to reopen it.
    let again = r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(again.reason(), "out-of-order", "{}", again.out);
    assert!(
        again.has("instead: g1 shipped, and no release holds it yet: anything more is a new change"),
        "{}",
        again.out
    );
}

/// The second review deployed the tag before the tip while the main branch already held a second
/// change: the release took the tip, listed both, and took a yes for the one nobody used.
#[test]
fn a_release_of_something_older_than_the_tip_says_which_commit_is_out() {
    let (r, start) = (from_a_release(), gdd::time::now());
    green_shipped(&r, "g1");
    let out = r.git(&["rev-parse", "main"]);
    green_shipped(&r, "g2");
    let released = r.gdd(&["release", "--at", &out, "--where", "production"]);
    assert_eq!(released.code, 0, "{}", released.out);
    assert_eq!(r.log_lines("blueprint").pop().unwrap()["head"], json!(out));
    assert!(released.has(&format!("what main held at {} is in use, production", &out[..12])), "{}", released.out);
    assert_eq!(released.facts["in_use"], json!(["g1"]));
    assert_eq!(close_of(&r.gdd(&["next", "g2"])), "unreleased");
    assert_eq!(verdict(&r, "g2", "yes").facts["refused"], "out-of-order");
    // A ref is taken for the commit it names, and anything the main branch doesn't hold is refused.
    r.git(&["tag", "v2", "main"]);
    assert_eq!(later(&r, start, 1, &["release", "--at", "v2"]).facts["in_use"], json!(["g2"]));
    r.commit_on("side", Some("main"), &[("src/ui/side.txt", "aside\n")], "Aside");
    let aside = r.gdd(&["release", "--at", "side"]);
    assert_eq!(aside.facts["refused"], "not-in-main", "{}", aside.out);
    assert!(aside.has("is no commit main holds: what is out is something the main branch held"), "{}", aside.out);
    let nothing = r.gdd(&["release", "--at", "no-such-ref"]);
    assert_eq!(nothing.code, 2, "{}", nothing.out);
}

/// And a release of the right commit, recorded before `ship --done`, left the change unreleased
/// for ever: whichever of the two is written first, it is in use from that release.
#[test]
fn a_release_written_before_the_ship_step_still_holds_the_change() {
    let (r, start) = (from_a_release(), gdd::time::now());
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a better page\n")], "Fix the page");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    // It went out with the merge, and the ship is recorded two days later.
    assert_eq!(later(&r, start, 0, &["release"]).code, 0);
    assert_eq!(later(&r, start, 2, &["ship", "g1", "--done", "main"]).code, 0);
    let n = later(&r, start, 3, &["next", "g1"]);
    assert_eq!(close_of(&n), "quiet", "{}", n.out);
    // Its days count from the release that put it in use, not from when the ship was recorded.
    assert_eq!(close_of(&later(&r, start, 6, &["next", "g1"])), "quiet");
    assert_eq!(close_of(&later(&r, start, 8, &["next", "g1"])), "closed");
}

/// A revert before the first release still read as in use, since the commit stayed an ancestor.
#[test]
fn a_release_does_not_put_in_use_what_it_already_reverted() {
    let r = from_a_release();
    green_shipped(&r, "g1");
    let merge = r.git(&["rev-parse", "main"]);
    r.git(&["revert", "--no-edit", "-m", "1", &merge]);
    green_shipped(&r, "g2");
    let released = r.gdd(&["release"]);
    assert_eq!(released.facts["in_use"], json!(["g2"]), "{}", released.out);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(close_of(&n), "unreleased", "{}", n.out);
    assert!(n.has("what it shipped was reverted before any release held it: nobody used it"), "{}", n.out);
    assert!(!n.has("gdd release"), "no release will hold it: {}", n.out);
    assert_eq!(verdict(&r, "g1", "yes").facts["refused"], "out-of-order");
    let overview = r.gdd(&["next"]);
    assert!(overview.has("shipped, and reverted before any release held it: g1"), "{}", overview.out);
    assert!(!overview.has("no release holds it yet: g1"), "{}", overview.out);
    // Their no closes it.
    assert_eq!(verdict(&r, "g1", "no").code, 0);
    assert_eq!(close_of(&r.gdd(&["next", "g1"])), "closed");
}

/// A release, like the orchestrator's own records, answers nothing: a question that waits for
/// the person in the blueprint's log goes on waiting after it.
#[test]
fn a_release_and_the_orchestrators_own_steps_end_no_question_of_the_blueprints_log() {
    let r = from_a_release();
    r.proposed();
    let waits = |r: &Repo| r.gdd(&["next"]).facts["waiting"].as_array().map_or(0, Vec::len);
    let message = r.approval_message(40);
    let ask = r.gdd(&["ask", "blueprint", "--of", "blueprint", "Approve the blueprint as it is?", "--message", &message]);
    assert_eq!(ask.code, 0, "{}", ask.out);
    assert_eq!(waits(&r), 1);
    assert_eq!(r.gdd(&["release", "--where", "production"]).code, 0);
    assert_eq!(waits(&r), 1, "a release answers nothing");
    let explore = ["step", "blueprint", "explore", "--zone", "ui", "--charter", "Explore the pages to discover what loads slowly", "--found", "0"];
    assert_eq!(r.gdd(&explore).code, 0);
    assert_eq!(waits(&r), 1, "nor does a session of exploring");
    let prepare = r.gdd(&["step", "blueprint", "prepare", "--result", "proposed"]);
    assert_eq!(prepare.code, 0, "{}", prepare.out);
    assert_eq!(waits(&r), 1, "nor a step of preparing");
    // Their approval does.
    let yes = ["approve", "blueprint", "--of", "blueprint", "--version", "1", "--who", "Person", "--where", "conversation", "gdd/blueprint.md"];
    assert_eq!(r.gdd(&yes).code, 0);
    assert_eq!(waits(&r), 0);
}

/// Two releases written in the same second are two: the second, at an older commit, claimed the
/// change the first had put in use. And what is in use is what the last release holds.
#[test]
fn a_release_of_an_older_commit_rolls_back_what_it_does_not_hold() {
    let (r, start) = (from_a_release(), gdd::time::now());
    green_shipped(&r, "g1");
    let older = r.git(&["rev-parse", "main"]);
    green_shipped(&r, "g2");
    let now = gdd::time::format(start);
    let at = |args: &[&str]| r.gdd_env(args, &[("GDD_NOW", &now)]);
    assert_eq!(at(&["release"]).facts["in_use"], json!(["g1", "g2"]));
    // In the same second, a rollback to the older commit: it puts nothing in use.
    let back = at(&["release", "--at", &older]);
    assert_eq!(back.facts["in_use"], json!([]), "{}", back.out);
    // g1 is still in use, and g2 is not: rolled back, in those words.
    assert_eq!(close_of(&at(&["next", "g1"])), "quiet");
    let n = at(&["next", "g2"]);
    assert_eq!(close_of(&n), "unreleased", "{}", n.out);
    assert!(n.has("the last release doesn't hold it, so it was rolled back and nobody uses it"), "{}", n.out);
    assert!(!n.has("no release holds it yet"), "{}", n.out);
    assert_eq!(verdict(&r, "g2", "yes").facts["refused"], "out-of-order");
    let overview = at(&["next"]);
    assert!(overview.has("shipped, and rolled back by the last release, which doesn't hold it: g2"), "{}", overview.out);
    assert_eq!(overview.facts["rolled_back"], json!(["g2"]));
    // Its days don't go by while it is out, and start again from the release that holds it again.
    assert_eq!(close_of(&later(&r, start, 9, &["next", "g2"])), "unreleased");
    assert_eq!(later(&r, start, 9, &["release"]).facts["in_use"], json!(["g2"]));
    assert_eq!(close_of(&later(&r, start, 15, &["next", "g2"])), "quiet");
    assert_eq!(close_of(&later(&r, start, 17, &["next", "g2"])), "closed");
}

/// `--where` names a place, and what is in use at each is what its last release holds: a change is
/// in use while the last release of one place holds it, rolled back only once none does, and its
/// days count from the first release, of any place, that held it. `gdd next` and `gdd close` say
/// where it is in use.
#[test]
fn a_change_is_in_use_while_the_last_release_of_one_place_holds_it() {
    let (r, start) = (from_a_release(), gdd::time::now());
    let before = r.git(&["rev-parse", "main"]);
    green_shipped(&r, "g1");
    let at = |days: i64, args: &[&str]| later(&r, start, days, args);
    assert_eq!(at(0, &["release", "--where", "site-a"]).facts["in_use"], json!(["g1"]));
    // The older version released at another place takes it out of use nowhere: site A runs it.
    assert_eq!(at(1, &["release", "--where", "site-b", "--at", &before]).code, 0);
    let n = at(1, &["next", "g1"]);
    assert_eq!(close_of(&n), "quiet", "{}", n.out);
    let where_ = "in use at site-a; the last release at site-b doesn't hold it";
    assert!(n.has(where_), "{}", n.out);
    assert_eq!((&n.facts["in_use_at"], &n.facts["not_in_use_at"]), (&json!(["site-a"]), &json!(["site-b"])), "{}", n.out);
    assert!(at(1, &["close", "g1"]).has(where_));
    // Site B takes the new version: its days still count from site A's release.
    assert_eq!(at(2, &["release", "--where", "site-b"]).facts["in_use"], json!([]));
    assert!(at(2, &["next", "g1"]).has("in use at site-a, site-b"));
    assert_eq!(close_of(&at(8, &["next", "g1"])), "closed");
    // Rolled back only once the last release of no place holds it.
    assert_eq!(at(3, &["release", "--where", "site-a", "--at", &before]).code, 0);
    assert_eq!(close_of(&at(3, &["next", "g1"])), "quiet");
    assert_eq!(at(4, &["release", "--where", "site-b", "--at", &before]).code, 0);
    let n = at(4, &["next", "g1"]);
    assert_eq!(close_of(&n), "unreleased", "{}", n.out);
    assert!(n.has("so it was rolled back") && n.has("the last release at site-a, site-b doesn't hold it"), "{}", n.out);
    assert_eq!(at(5, &["release", "--where", "site-b"]).facts["in_use"], json!(["g1"]));
}

/// A revert that was itself reverted is no revert: the main branch brought the content back, a
/// release that holds it puts the change in use, and a yes is taken.
#[test]
fn a_revert_that_was_reverted_in_turn_takes_nothing_out_of_use() {
    let r = from_a_release();
    green_shipped(&r, "g1");
    let merge = r.git(&["rev-parse", "main"]);
    r.git(&["revert", "--no-edit", "-m", "1", &merge]);
    let revert = r.git(&["rev-parse", "main"]);
    // A release in between holds the revert and not the restore: nobody uses it.
    assert_eq!(r.gdd(&["release"]).facts["in_use"], json!([]));
    r.git(&["revert", "--no-edit", &revert]);
    let released = r.gdd(&["release"]);
    assert_eq!(released.facts["in_use"], json!(["g1"]), "{}", released.out);
    assert_eq!(verdict(&r, "g1", "yes").code, 0);
}

/// Published, reverted, restored and reverted again: what the release holds has it out.
#[test]
fn a_change_reverted_again_after_it_was_restored_is_out() {
    let r = from_a_release();
    green_shipped(&r, "g1");
    let merge = r.git(&["rev-parse", "main"]);
    r.git(&["revert", "--no-edit", "-m", "1", &merge]);
    r.git(&["revert", "--no-edit", "HEAD"]);
    assert_eq!(r.gdd(&["release"]).facts["in_use"], json!(["g1"]));
    r.git(&["revert", "--no-edit", "HEAD"]);
    let again = r.gdd(&["release"]);
    assert_eq!(again.facts["in_use"], json!([]), "{}", again.out);
    assert_eq!(close_of(&r.gdd(&["next", "g1"])), "unreleased");
    assert_eq!(verdict(&r, "g1", "yes").facts["refused"], "out-of-order");
}

#[test]
fn a_backlog_item_only_says_done_when_its_change_is_in_use() {
    let r = from_a_release();
    let state = || {
        let board = r.gdd(&["backlog", "list"]);
        board.facts["items"].as_array().unwrap().iter()
            .find(|i| i["id"] == "g1").unwrap()["state"].clone()
    };
    let done = || r.gdd(&["backlog", "done", "g1"]);
    assert_eq!(done().code, 1, "an item with no log was marked done");
    assert_eq!(state(), "todo");
    let before = r.git(&["rev-parse", "main"]);
    green_shipped(&r, "g1");
    assert_eq!(state(), "integrated");
    assert_eq!(done().code, 1);
    assert_eq!(r.gdd(&["release", "--at", &before]).code, 0);
    assert_eq!(state(), "integrated");
    assert_eq!(r.gdd(&["release", "--where", "site-a"]).code, 0);
    assert_eq!(state(), "done");
    assert_eq!(done().code, 0);
    assert_eq!(r.gdd(&["release", "--where", "site-a", "--at", &before]).code, 0);
    assert_eq!(state(), "integrated");
}

#[test]
fn a_no_before_first_use_is_a_withdrawal_even_after_a_later_release() {
    let r = from_a_release();
    let before = r.git(&["rev-parse", "main"]);
    green_shipped(&r, "g1");
    assert_eq!(verdict(&r, "g1", "no").code, 0);
    let summary = || r.gdd(&["metrics", "--all", "--summary"]);
    let first = summary();
    assert!(first.has("0 no") && first.has("1 withdrawn before use"), "{}", first.out);
    assert_eq!(metrics_row(&r, "g1")["verdict"], "no");
    assert_eq!(metrics_row(&r, "g1")["withdrawn_before_use"], true);
    assert_eq!(r.gdd(&["release"]).code, 0);
    assert!(metrics_row(&r, "g1")["days_to_verdict"].is_null());

    // The next change reached people before the rollback: the person's no counts as a verdict.
    green_shipped(&r, "g2");
    assert_eq!(r.gdd(&["release"]).code, 0);
    assert_eq!(r.gdd(&["release", "--at", &before]).code, 0);
    assert_eq!(verdict(&r, "g2", "no").code, 0);
    let both = summary();
    assert!(both.has("1 no") && both.has("1 withdrawn before use"), "{}", both.out);
    // Older logs kept only the person's words. Their no keeps its historical meaning.
    let mut old = r.log_lines("g1");
    old.last_mut().unwrap().as_object_mut().unwrap().remove("before_use");
    let lines: String = old.iter().map(|event| format!("{event}\n")).collect();
    r.write("gdd/log/g1.jsonl", &lines);
    assert!(summary().has("2 no"));

}

#[test]
fn backlog_done_recovers_an_item_after_its_release() {
    let r = from_a_release();
    green_shipped(&r, "g1");
    let stale = r.read("gdd/backlog.md").replace("| integrated |", "| todo |");
    r.write("gdd/backlog.md", &stale);
    assert_eq!(r.gdd(&["backlog", "briefed", "y1", "--brief", "g1"]).code, 0);
    let done = || r.gdd(&["backlog", "done", "g1"]);
    assert_eq!(done().code, 1);
    assert_eq!(r.gdd(&["release"]).code, 0);
    assert_eq!(r.gdd(&["backlog", "done", "y1"]).code, 1);
    assert_eq!(done().code, 0);
    assert!(r.read("gdd/backlog.md").contains("| g1 | A green change | green | 1 | | done |"));
}

#[test]
fn external_completion_keeps_the_person_and_reason_without_a_change_log() {
    let r = from_a_release();
    let before = r.read("gdd/backlog.md");
    let done = || r.gdd(&["backlog", "done", "g1"]);
    let refused = done();
    assert!(refused.has("gdd backlog done g1 --who"), "{}", refused.out);
    assert!(refused.has("--why"), "{}", refused.out);
    for flags in [vec!["--who", "Sam"], vec!["--why", "Already in use"], vec!["--who", " ", "--why", "Already in use"]] {
        let mut args = vec!["backlog", "done", "g1"];
        args.extend(flags);
        assert_ne!(r.gdd(&args).code, 0);
        assert_eq!(r.read("gdd/backlog.md"), before);
    }

    let record = ["backlog", "done", "g1", "--who", "Sam", "--why", "People use the version we delivered last week"];
    let closed = r.gdd(&record);
    assert_eq!(closed.code, 0, "{}", closed.out);
    assert!(r.log_lines("g1").is_empty());
    let board = r.read("gdd/backlog.md");
    let row = board.lines().find(|row| row.starts_with("| g1 |")).unwrap();
    for expected in ["A green change", "outside GDD", "Sam", record[6], "| done |"] {
        assert!(row.contains(expected), "{row}");
    }
    assert_eq!(r.gdd(&record).code, 0);
    assert_eq!(done().code, 0);
    assert_eq!(r.read("gdd/backlog.md"), board);
}

#[test]
fn external_completion_cannot_replace_a_recorded_change_or_its_release() {
    let r = from_a_release();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    assert_eq!(r.gdd(&["backlog", "briefed", "y1", "--brief", "g1"]).code, 0);
    for item in ["g1", "y1"] {
        let done = r.gdd(&["backlog", "done", item, "--who", "Sam", "--why", "Already in use"]);
        assert_eq!(done.facts["refused"], "out-of-order", "{}", done.out);
        assert!(done.has("gdd next g1"), "{}", done.out);
    }
    let r = from_a_release();
    green_shipped(&r, "g1");
    let done = r.gdd(&["backlog", "done", "g1", "--who", "Sam", "--why", "Already in use"]);
    assert_eq!(done.facts["refused"], "out-of-order", "{}", done.out);
    assert!(r.read("gdd/backlog.md").contains("| integrated |"));
}

#[test]
fn external_completion_reads_the_item_named_in_the_recorded_brief() {
    let r = from_a_release();
    let brief = "gdd/briefs/rename.md";
    let feature = "features/rename.feature";
    r.write(brief, "---\nbacklog: g1\n---\n# Change the name\n");
    r.write(feature, "Feature: Names\nRule: Show the new name\n@brief:rename @id:name\nScenario: Open it\nWhen I open it\nThen I see the new name\n");
    for args in [
        vec!["seal", "rename", brief, feature],
        vec!["brief", "rename", brief, feature, "--paths", "src/core/app.txt"],
    ] {
        let run = r.gdd(&args);
        assert_eq!(run.code, 0, "{}", run.out);
    }
    r.write(brief, "---\nbacklog: y1\n---\n# A later draft\n");
    let before = r.read("gdd/backlog.md");
    let done = |item| r.gdd(&["backlog", "done", item, "--who", "Sam", "--why", "Already in use"]);
    let linked = done("g1");
    assert_eq!(linked.facts["refused"], "out-of-order", "{}", linked.out);
    assert!(linked.has("gdd next rename"));
    assert_eq!(r.read("gdd/backlog.md"), before);
    let unlinked = done("y1");
    assert_eq!(unlinked.code, 0, "{}", unlinked.out);
    assert!(r.read("gdd/backlog.md").contains("Done outside GDD by Sam"));
}
