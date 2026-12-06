mod common;
use common::*;

fn goal(r: &Repo, id: &str) {
    let run = r.gdd_as_is(&[
        "goal",
        id,
        "Help shoppers use coupons",
        "--know",
        "Fewer coupon questions",
        "--where",
        "Support inbox",
    ]);
    assert_eq!(run.code, 0, "{}", run.out);
}

fn ship(r: &Repo, id: &str, flags: &[&str]) {
    let path = "src/ui/page.txt";
    let mut args = vec!["brief", id, "--paths", path];
    args.extend(flags);
    let b = r.gdd_as_is(&args);
    assert_eq!(b.code, 0, "{}", b.out);
    let branch = format!("work/{id}");
    r.commit_on(&branch, Some("main"), &[(path, id)], "Change page");
    let runner = r.gdd(&["launch", id, "build", "--level", "light"]);
    assert_eq!(runner.code, 0, "{}", runner.out);

    assert_eq!(
        r.report(id, "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    assert_eq!(
        r.report(id, "review", &r.review_pass(id, "green", ""), &[])
            .code,
        0
    );
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge change", &branch]);
    let shipped = r.gdd(&["ship", id, "--done", "main"]);
    assert_eq!(shipped.code, 0, "{}", shipped.out);
}

#[test]
fn one_verdict_closes_two_shipped_changes() {
    let bp = BLUEPRINT
        .replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "");
    let r = Repo::with(&bp);
    goal(&r, "coupon-help");
    ship(&r, "coupon-form", &["--goal", "coupon-help", "--nature", "around"]);
    ship(&r, "coupon-errors", &["--goal", "coupon-help", "--nature", "around", "--orchestrator", "Cart coordinator"]);
    let next = r.gdd(&["next", "coupon-form"]);
    assert_eq!(
        next.facts["state"]["next"]["step"], "in-use",
        "{}",
        next.out
    );
    let look = r.gdd(&["close", "coupon-help"]);
    assert_eq!(look.code, 0, "{}", look.out);
    assert_eq!(look.facts["changes"].as_array().unwrap().len(), 2);
    assert!(look.has("Support inbox"), "{}", look.out);
    for run in [r.gdd(&["next", "upcoming"]), r.gdd(&["brief", "upcoming", "--nature", "tidy"])] {
        assert_eq!(run.facts["open_goals"].as_array().unwrap().len(), 1, "{}", run.out);
        assert_eq!(run.facts["open_goals"][0]["id"], "coupon-help");
        assert_eq!(run.out.lines().filter(|line| line.starts_with("Goal coupon-help has been")).count(), 1);
    }
    assert!(look.has("which gate was missing"), "{}", look.out);
    for who in ["MODEL-A.", "Fake", "cart coordinator"] {
        let own = r.gdd(&["close", "coupon-help", "--verdict", "yes", "--who", who,
            "--where", "Support inbox", "--saw", "Two fewer coupon questions"]);
        assert_eq!(own.facts["refused"], "own-decision", "{}", own.out);
    }
    let verdict = r.gdd(&[
        "close",
        "coupon-help",
        "--verdict",
        "yes",
        "--who",
        "Person",
        "--where",
        "Support inbox",
        "--saw",
        "Two fewer coupon questions",
        "--missing-gate", "Expired coupon coverage",
    ]);
    assert_eq!(verdict.code, 0, "{}", verdict.out);
    let records = r.log_lines("blueprint");
    let closed = records.last().unwrap();
    assert_eq!(closed["goal_id"], "coupon-help");
    assert_eq!(closed["missing_gate"], "Expired coupon coverage");
    assert_eq!(closed["changes"].as_array().unwrap().len(), 2);
    for id in ["coupon-form", "coupon-errors"] {
        let next = r.gdd(&["next", id]);
        assert_eq!(next.facts["state"]["close"], "closed", "{}", next.out);
        assert!(r.log_lines(id).iter().all(|e| e["event"] != "close"));
    }
    assert_eq!(
        r.gdd(&["waiting"]).facts["open_goals"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let verify = r.gdd(&["verify", "blueprint"]);
    assert_eq!(verify.code, 0, "{}", verify.out);
    let metrics = r.gdd(&["metrics", "coupon-form", "--format", "json"]);
    let tables: serde_json::Value = serde_json::from_str(&metrics.out).unwrap();
    assert_eq!(tables["tables"]["changes"][0]["close"], "closed");
}

#[test]
fn tidy_is_done_at_ship_and_the_open_goal_cap_only_warns() {
    let r = Repo::with(&BLUEPRINT.replace(
        "context: []",
        "open_goals: 1\nclosing:\n  days: 7\ncontext: []",
    ));
    ship(&r, "tidy-page", &["--nature", "tidy"]);
    let tidy = r.gdd(&["next", "tidy-page"]);
    assert_eq!(tidy.facts["state"]["close"], "closed", "{}", tidy.out);
    for (goal_id, change_id) in [("goal-one", "page-one"), ("goal-two", "page-two")] {
        goal(&r, goal_id);
        ship(&r, change_id, &["--goal", goal_id]);
    }
    for cmd in ["next", "waiting"] {
        let run = r.gdd(&[cmd]);
        assert_eq!(run.code, 0, "{}", run.out);
        assert_eq!(run.facts["open_goals"].as_array().unwrap().len(), 2);
        assert_eq!(run.facts["open_goals"][0]["id"], "goal-one");
        assert!(run.has("open_goals cap is 1"), "{}", run.out);
    }
}

#[test]
fn negative_goal_verdicts_name_the_missing_gate_and_keep_one_open_follow_up() {
    let r = Repo::new();
    goal(&r, "coupon-help");
    ship(&r, "coupon-form", &["--goal", "coupon-help", "--nature", "around"]);
    let close = |verdict, extra: &[&str]| {
        let mut args = vec!["close", "coupon-help", "--verdict", verdict, "--who", "Person",
            "--where", "Support inbox", "--saw", "No change in coupon questions"];
        args.extend(extra);
        r.gdd(&args)
    };
    for verdict in ["not-yet", "no"] {
        let missing = close(verdict, &[]);
        assert_eq!(missing.facts["refused"], "missing-gate", "{}", missing.out);
        assert!(missing.facts["instead"].as_str().unwrap().contains("--missing-gate"));
    }
    let first = close("not-yet", &["--missing-gate", "none"]);
    let second = close("not-yet", &["--missing-gate", "Expired coupons"]);
    assert_eq!(first.code, 0, "{}", first.out);
    assert_eq!(second.code, 0, "{}", second.out);
    assert!(first.facts["follow_up"].is_string());
    assert_eq!(first.facts["follow_up"], second.facts["follow_up"]);
    assert_eq!(r.read("gdd/backlog.md").matches("goal-follow-up-").count(), 1);
}

#[test]
fn an_unreleased_goal_asks_for_release_before_evidence() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "closing:\n  from: release\ncontext: []"));
    goal(&r, "coupon-help");
    let unshipped = r.gdd(&["close", "coupon-help"]);
    assert_eq!(unshipped.facts["refused"], "out-of-order", "{}", unshipped.out);
    assert!(unshipped.has("is out of use") && unshipped.has("gdd release"), "{}", unshipped.out);
    ship(&r, "coupon-form", &["--goal", "coupon-help", "--nature", "around"]);

    let early = r.gdd(&["close", "coupon-help"]);
    assert_eq!(early.code, 0, "{}", early.out);
    assert!(early.has("out of use") && early.has("gdd release"), "{}", early.out);
    assert!(!early.has("Gather") && !early.has("Look for") && !early.has("whether the goal helped"), "{}", early.out);

    assert_eq!(r.gdd(&["release"]).code, 0);
    let in_use = r.gdd(&["close", "coupon-help"]);
    assert_eq!(in_use.code, 0, "{}", in_use.out);
    assert!(in_use.has("Gather") && in_use.has("whether the goal helped"), "{}", in_use.out);
}
