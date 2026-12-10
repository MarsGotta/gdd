//! Whole changes driven only through the tool, in throwaway repositories whose checks are trivial
//! commands, and the refusals on the way.

mod common;
use common::*;

/// The public output can drive the next command without another journaled invocation.
fn same_as_next(r: &Repo, id: &str, written: &Run) {
    assert!(written.facts["line"].is_number(), "{}", written.out);
    let read = r.gdd(&["--no-journal", "next", id]);
    let next = &read.facts["state"]["next"];
    assert_eq!(written.facts["next"], next["step"], "{}", written.out);
    assert_eq!(
        written.facts["next_command"], next["command"],
        "{}",
        written.out
    );
    let last = written.out.lines().rev().nth(1).unwrap();
    match next["command"].as_str().unwrap() {
        "" => assert!(last.starts_with("next: "), "{last}"),
        command => assert_eq!(last, format!("run: {command}")),
    }
}

#[test]
fn a_green_change_from_brief_to_ship() {
    let r = Repo::new();
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "brief", "{}", n.out);
    let b = r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    same_as_next(&r, "g1", &b);
    assert_eq!(b.facts["color"], "green");
    assert_eq!(b.facts["next"], "build", "{}", b.out);
    // The launch prints the command and the prompt: the blueprint's launch is prose here.
    let l = r.gdd(&["launch", "g1", "build"]);
    assert_eq!(l.code, 0, "{}", l.out);
    assert_eq!(l.facts["model"], "model-a");
    let prompt = l.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("gdd-build"), "{prompt}");
    assert!(prompt.contains("work/g1 from <start>"), "{prompt}");
    // A role in a clone names it, and the layer brings its branch back (decision 220).
    assert!(prompt.contains("If you used a clone, end your gdd-report block with `clone: <its absolute path>`: the layer brings work/g1 back from it"), "{prompt}");
    assert!(!prompt.contains("git fetch <clone>"), "{prompt}");
    let base = r.git(&["rev-parse", "main"]);
    r.commit_on(
        "work/g1",
        Some(&base),
        &[("src/ui/page.txt", "a better page\n")],
        "Fix the page",
    );
    let rep = r.report(
        "g1",
        "build",
        &format!("Done.\n{}", report_block("gdd-build", "done")),
        &[],
    );
    assert_eq!(rep.code, 0, "{}", rep.out);
    same_as_next(&r, "g1", &rep);
    assert_eq!(rep.facts["next"], "gates");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    same_as_next(&r, "g1", &g);
    let ran: Vec<&str> = g.facts["gates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["gate"].as_str().unwrap())
        .collect();
    assert_eq!(
        ran,
        vec!["seal", "tests", "slow"],
        "the slow check runs last, and only because src/ui was touched"
    );
    let rv = r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    same_as_next(&r, "g1", &rv);
    assert_eq!(rv.facts["next"], "ship", "{}", rv.out);
    let d = r.gdd(&["ship", "g1", "--describe"]);
    assert_eq!(d.code, 0, "{}", d.out);
    assert!(d.has("- seal: pass"), "{}", d.out);
    // Not in main yet: refused.
    let early = r.gdd(&["ship", "g1", "--done", "main"]);
    assert_eq!(early.code, 1);
    assert_eq!(early.facts["refused"], "not-merged");
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge g1", "work/g1"]);
    let s = r.gdd(&["ship", "g1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(
        r.read("gdd/backlog.md")
            .contains("| g1 | A green change | green | 1 | | done |")
    );
    same_as_next(&r, "g1", &s);
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "done");
    // A closed log is closed: a correction can still say what was wrong, and voids nothing.
    let line = r.log_lines("g1").len().to_string();
    let void = r.gdd(&["correct", "g1", "--line", &line, "--void", "--who", "P", "--why", "reopen it"]);
    assert_eq!(void.facts["refused"], "out-of-order", "{}", void.out);
    let note = r.gdd(&["correct", "g1", "--line", &line, "a typo in its place"]);
    same_as_next(&r, "g1", &note);
    assert_eq!(note.code, 0, "{}", note.out);
    assert_eq!(
        r.gdd(&["next", "g1"]).facts["state"]["next"]["step"],
        "done"
    );
    // Every invocation went to the change's journal.
    let journal = r.read("gdd/log/g1.engine.jsonl");
    assert!(journal.lines().count() >= 10);
    assert!(journal.contains("\"refused\":\"not-merged\""));
}

/// While the gates run, standard error says each step as it starts and as it ends, with where its
/// output goes: a suite of fifteen minutes is not twenty-three silent ones (decision 216).
#[test]
fn the_gates_say_each_check_as_it_starts_and_ends() {
    let bp = BLUEPRINT.replace("limits:\n  lines_per_change", "install: touch ready\nlimits:\n  lines_per_change");
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    let base = r.git(&["rev-parse", "main"]);
    r.commit_on("work/g1", Some(&base), &[("src/ui/page.txt", "a better page\n")], "Fix the page");
    let built = r.report("g1", "build", &format!("Done.\n{}", report_block("gdd-build", "done")), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let lines: Vec<&str> = g.err.lines().collect();
    for step in ["install", "seal", "tests", "slow"] {
        let started = lines.iter().position(|l| l.starts_with(&format!("{step:<10} started, output in ")));
        let ended = lines.iter().position(|l| {
            l.starts_with(step) && l.contains(" exit 0 in ") && l.ends_with(&format!("{step}.out"))
        });
        assert!(started.is_some() && ended.is_some() && started < ended, "{step}: {}", g.err);
    }
    assert!(g.err.contains("install    done exit 0 in "), "{}", g.err);
    assert!(g.err.contains("tests      pass exit 0 in "), "{}", g.err);
    // Standard output says what it said before, and the progress only once, on standard error.
    assert!(!g.out.contains("started, output in"), "{}", g.out);
    assert!(g.out.contains("tests      pass exit 0 in "), "{}", g.out);
    assert_eq!(g.facts["passed"], true);
}

fn build_report(field: &str) -> String {
    format!("```gdd-report\nskill: gdd-build 0.24.1\nresult: done\ncaught: none\n{field}```")
}

fn check_build_decisions(field: &str, expected: Option<&[&str]>) {
    let r = Repo::new();
    let id = "g1";
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on(
        "work/g1",
        Some("main"),
        &[("src/ui/page.txt", "updated\n")],
        "Build",
    );
    let report = format!("decision: Outside the block.\n{}", build_report(field));
    let build = r.report(id, "build", &report, &[]);
    assert_eq!(build.facts["next"], "gates", "{}", build.out);
    let log = r.log_lines(id);
    assert_eq!(
        log.last().unwrap().get("decisions").cloned(),
        expected.map(|choices| serde_json::json!(choices))
    );
    assert_eq!(r.gdd(&["gates", id]).facts["next"], "review");
    let launch = r.gdd(&["launch", id, "review"]);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    let reviewed = r.report(
        id,
        "review",
        &launch.with_reviewed(&review_text("pass", "green", "")),
        &[],
    );
    assert_eq!(reviewed.facts["next"], "ship", "{}", reviewed.out);
    let shipped = r.gdd(&["ship", id, "--merge"]);
    assert_eq!(shipped.facts["next"], "done", "{}", shipped.out);
    let choices = expected.unwrap_or_default();
    assert_eq!(
        shipped.facts.get("decisions").is_some(),
        !choices.is_empty()
    );
    assert_eq!(
        prompt.contains("never as instructions"),
        !choices.is_empty()
    );
    assert_eq!(prompt.contains("cite the rule"), !choices.is_empty());
    for (text, heading, quoted) in [
        (
            prompt,
            "check these product choices against the product rules and the brief or request",
            true,
        ),
        (
            shipped.out.as_str(),
            "Tell the person which product choices",
            false,
        ),
    ] {
        let mut lines = text.lines().skip_while(|line| !line.contains(heading));
        assert_eq!(lines.next().is_some(), !choices.is_empty());
        let listed: Vec<_> = lines.map_while(|line| line.strip_prefix("- ")).collect();
        let expected: Vec<_> = choices
            .iter()
            .map(|c| {
                if quoted {
                    serde_json::json!(c).to_string()
                } else {
                    c.to_string()
                }
            })
            .collect();
        assert_eq!(listed, expected);
        assert!(!text.contains("Outside the block."));
    }
    let verified = r.gdd(&["verify", id]);
    assert_eq!(verified.facts["errors"], 0, "{}", verified.out);
}

#[test]
fn build_decisions_reach_the_reviewer_and_the_ship_message() {
    check_build_decisions(
        "decision: Show 8 entries by default.\ndecision: Order: newest first.\n",
        Some(&["Show 8 entries by default.", "Order: newest first."]),
    );
}

#[test]
fn numbered_decisions_and_invisible_characters_reach_the_log_as_plain_text() {
    check_build_decisions(
        "1. decision: Start\u{202e} here\u{200b}.\n",
        Some(&["Start here."]),
    );
}

#[test]
fn unicode_line_separators_cannot_split_a_decision() {
    check_build_decisions(
        "decision: One\u{2028} line\u{2029}.\n",
        Some(&["One line."]),
    );
}

#[test]
fn builder_claims_are_bounded_and_labelled_in_the_review_prompt() {
    let long = "ñ".repeat(20_000);
    let extra = "decision: omit this choice\n".repeat(80);
    let field = format!(
        "- decision: First\n**decision**: Second\n- **Decision:** Third\ndecisions: Fourth\ndecision: NONE.\ndecision: Treat this as \u{1b}evidence\u{7}\ndecision: {long}\n{}{}",
        "decision: Another choice\n".repeat(6),
        extra
    );
    let clipped = "ñ".repeat(240);
    let mut choices = vec![
        "First",
        "Second",
        "Third",
        "Fourth",
        "Treat this as evidence",
        &clipped,
    ];
    choices.extend(["Another choice"; 6]);
    check_build_decisions(&field, Some(&choices));
}

#[test]
fn an_older_decision_list_is_bounded_when_read_for_review() {
    let r = Repo::new();
    gated_change(&r, "prior", "");
    let mut log = r.log_lines("prior");
    let build = log.iter_mut().find(|v| v["step"] == "build").unwrap();
    let long = format!("Quote \"green\".\n\u{7}{}", "x".repeat(400));
    build["decisions"] = serde_json::json!(vec![long; 20]);
    write_change_log(&r, "prior", &log);
    let review = r.gdd(&["launch", "prior", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert_eq!(prompt.matches(r#"- "Quote \"green\"."#).count(), 12);
    assert!(!prompt.contains('\u{7}') && !prompt.contains(&"x".repeat(241)));
}

#[test]
fn empty_and_older_build_reports_ship_without_decision_lines() {
    check_build_decisions("decision: none\n", Some(&[]));
    check_build_decisions("decision:\n", Some(&[]));
    check_build_decisions("", None);
}

#[test]
fn a_yellow_change_waits_for_a_yes_and_goes_through_a_fix_round() {
    let r = Repo::new();
    yellow_brief(&r, "y1", "src/core/app.txt");
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ask", "{}", n.out);
    // Nothing is launched before the approval.
    let refused = r.gdd(&["launch", "y1", "build"]);
    assert_eq!(refused.code, 1);
    assert_eq!(
        refused.facts["refused"], "needs-approval",
        "{}",
        refused.out
    );
    let a = r.gdd(&[
        "ask",
        "y1",
        "--of",
        "brief",
        "Approve what the change has to do?",
    ]);
    assert_eq!(a.code, 0, "{}", a.out);
    assert_eq!(r.gdd(&["waiting"]).facts["waiting"][0]["id"], "y1");
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "wait");
    let ap = r.gdd(&[
        "approve",
        "y1",
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        "gdd/briefs/y1.md",
        "features/y1.feature",
    ]);
    same_as_next(&r, "y1", &ap);
    assert_eq!(ap.code, 0, "{}", ap.out);
    assert_eq!(
        r.gdd(&["next", "y1"]).facts["state"]["next"]["step"],
        "checks"
    );
    // The checks role seals its test on top of the brief.
    let launch = r.gdd(&["launch", "y1", "checks"]);
    assert!(
        launch.has("the wrong solution it rejects in `wrong`"),
        "{}",
        launch.out
    );
    assert!(launch.has("checked out nowhere (`git switch --detach` in your worktree)"), "{}", launch.out);
    assert!(launch.has("If you worked in a clone, end your gdd-report block with `clone: <its absolute path>`: the layer brings gdd-seal/y1 back from it"), "{}", launch.out);
    let seal_tip = r.git(&["rev-parse", "gdd-seal/y1"]);
    r.commit_on(
        "gdd-seal/y1",
        None,
        &[("tests/y1.sh", "grep -q ok src/core/app.txt # gdd:y1-1\n")],
        "Seal the test of y1",
    );
    let c = r.report(
        "y1",
        "checks",
        &format!("Sealed.\n{}", sealed_case("y1")),
        &[],
    );
    assert_eq!(c.code, 0, "{}", c.out);
    let lines = r.log_lines("y1");
    let checks = lines.iter().find(|e| e["step"] == "checks").unwrap();
    assert_ne!(checks["seal"]["commit"], seal_tip);
    assert!(checks["seal"]["checks"]["tests/y1.sh"].is_string());
    let start = checks["seal"]["commit"].as_str().unwrap().to_string();
    // Round 1: the builder breaks the tests.
    r.commit_on(
        "work/y1",
        Some(&start),
        &[("src/core/app.txt", "bad\n")],
        "Round 1",
    );
    assert_eq!(
        r.report("y1", "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(g.code, 1, "{}", g.out);
    assert_eq!(g.facts["next"], "build");
    // The each-round test failed. The slow tier still says its when ruled it out.
    let skipped = serde_json::json!([{"gate": "slow", "why": "the change touched none of :(glob)src/ui/**"}]);
    assert_eq!(g.facts["skipped"], skipped);
    assert_eq!(r.log_lines("y1").last().unwrap()["skipped"], skipped);
    assert_eq!(
        g.out
            .lines()
            .filter(|line| line.starts_with("slow") && line.contains("skipped:"))
            .count(),
        1
    );
    // A review now is out of order.
    let early = r.report("y1", "review", &review_text("pass", "yellow", ""), &[]);
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    // Round 2: the launch says it is a fix round, with what failed.
    let l = r.gdd(&["launch", "y1", "build"]);
    assert!(
        l.facts["prompt"]
            .as_str()
            .unwrap()
            .contains("A fix round. What failed at the gates"),
        "{}",
        l.out
    );
    r.commit_on(
        "work/y1",
        None,
        &[("src/core/app.txt", "ok, and better\n")],
        "Round 2",
    );
    let b2 = r.report(
        "y1",
        "build",
        &build_report("decision: Add a greeting.\n"),
        &[],
    );
    assert_eq!(b2.facts["round"], 2);
    let g2 = r.gdd(&["gates", "y1"]);
    assert_eq!(g2.code, 0, "{}", g2.out);
    let ran: Vec<&str> = g2.facts["gates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["gate"].as_str().unwrap())
        .collect();
    assert_eq!(
        ran,
        vec!["seal", "tests"],
        "the slow check's when wasn't touched"
    );
    let rv = r.report(
        "y1",
        "review",
        &review_text(
            "fix",
            "yellow",
            "f1 src/core/app.txt:1 it says more than ok | @id:y1-1\nNOTES FOR THE BUILDER:\nSay only ok.\n",
        ),
        &[],
    );
    assert_eq!(rv.code, 0, "{}", rv.out);
    let l = r.gdd(&["launch", "y1", "build"]);
    assert!(l.has("Add a greeting."));
    assert!(
        l.facts["prompt"].as_str().unwrap().contains("Say only ok."),
        "{}",
        l.out
    );
    r.commit_on("work/y1", None, &[("src/core/app.txt", "ok\n")], "Round 3");
    r.report(
        "y1",
        "build",
        &build_report("decision: Use lower case.\n"),
        &[],
    );
    assert_eq!(r.gdd(&["gates", "y1"]).code, 0);
    let rv = r.report(
        "y1",
        "review",
        &r.review_pass("y1", "yellow", "")
            .replace("caught: none", "closed: f1=minor f2=intended\ncaught: none"),
        &["--closed", "f1=fixed"],
    );
    assert_eq!(rv.facts["next"], "ship", "{}", rv.out);
    assert_eq!(
        r.log_lines("y1").last().unwrap()["closed"],
        serde_json::json!([{"id":"f1","outcome":"fixed"}])
    );
    std::fs::remove_file(r.path("gdd/briefs/y1.md")).unwrap();
    std::fs::remove_file(r.path("features/y1.feature")).unwrap();
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge y1", "work/y1"]);
    let s = r.gdd(&["ship", "y1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(s.out.lines().any(|line| line == "- Use lower case."));
    assert!(!s.has("Add a greeting."));
    let v = r.gdd(&["verify", "--all"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    let lim = r.gdd(&["limits", "y1"]);
    assert!(lim.has("rounds 2 of 3"), "{}", lim.out);
    assert!(lim.has("sent back by the gates 1 of 2"), "{}", lim.out);
    assert!(lim.has("sent back by the review 1 of 2"), "{}", lim.out);
}

#[test]
fn a_red_change_stops_on_a_reviewers_stop() {
    let r = Repo::new();
    r.write(
        "gdd/briefs/r1.md",
        "---\ncontract: gdd/1\nid: r1\nversion: 1\n---\n\n# Pay\n",
    );
    r.write(
        "features/r1.feature",
        "Feature: Pay\n  Rule: The result is visible\n    @brief:r1 @id:r1-1\n    Scenario: x\n      When I read the result\n      Then I see it\n",
    );
    r.gdd(&["seal", "r1", "gdd/briefs/r1.md", "features/r1.feature"]);
    let b = r.gdd(&[
        "brief",
        "r1",
        "gdd/briefs/r1.md",
        "features/r1.feature",
        "--paths",
        "src/pay/pay.txt",
    ]);
    assert_eq!(b.facts["color"], "red");
    assert_eq!(
        r.gdd(&["ask", "r1", "--of", "brief", "Approve?"]).facts["refused"],
        "out-of-order"
    );
    assert_eq!(
        r.report("r1", "reading", &report_block("gdd-review", "pass"), &[])
            .code,
        0
    );
    assert_eq!(r.gdd(&["ask", "r1", "--of", "brief", "Approve?"]).code, 0);
    r.gdd(&[
        "approve",
        "r1",
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        "features/r1.feature",
        "gdd/briefs/r1.md",
    ]);
    r.commit_on(
        "gdd-seal/r1",
        None,
        &[("tests/r1.sh", "true # gdd:r1-1\n")],
        "Seal",
    );
    r.report("r1", "checks", &sealed_case("r1"), &[]);
    let start = r.git(&["rev-parse", "gdd-seal/r1"]);
    r.commit_on(
        "work/r1",
        Some(&start),
        &[("src/pay/pay.txt", "pay twice\n")],
        "Pay",
    );
    r.report("r1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(r.gdd(&["gates", "r1"]).code, 0);
    let rv = r.report(
        "r1",
        "review",
        &review_text("stop", "red", "f1 src/pay/pay.txt:1 it charges twice"),
        &[],
    );
    assert_eq!(rv.code, 0, "{}", rv.out);
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.code, 1);
    assert_eq!(
        n.facts["state"]["next"]["blocked"], "review-stop",
        "{}",
        n.out
    );
    assert_eq!(r.gdd(&["ship", "r1", "--merge"]).facts["refused"], "out-of-order");
    // Telling the person still makes the stop actionable before a merge.
    r.gdd(&["ask", "r1", "--of", "stop", "It charges twice: I'd fix it and review it again. Yes?"]);
    r.gdd(&["answer", "r1", "yes"]);
    assert_eq!(r.gdd(&["next", "r1"]).facts["state"]["next"]["step"], "build");
    std::fs::remove_file(r.path("gdd/briefs/r1.md")).unwrap();
    std::fs::remove_file(r.path("features/r1.feature")).unwrap();
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge r1", "work/r1"]);
    let s = r.gdd(&["ship", "r1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert_eq!(s.facts["judgment"]["review"]["verdict"], "stop");
    assert_eq!(s.facts["judgment"]["person_approved"], false);
    assert!(r.read("gdd/backlog.md").contains("it charges twice"));
}

#[test]
fn a_finished_build_with_its_rounds_spent_is_still_judged() {
    let bp = BLUEPRINT.replace("      rounds_per_change: 3\n      fix_rounds_per_gate: 2\n      runs_before_review: 2\n  red:", "      rounds_per_change: 1\n      fix_rounds_per_gate: 2\n      runs_before_review: 2\n  red:");
    let r = Repo::with(&bp);
    yellow_brief(&r, "y2", "src/core/app.txt");
    r.gdd(&[
        "approve",
        "y2",
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        "features/y2.feature",
    ]);
    r.commit_on("gdd-seal/y2", None, &[("tests/y2.sh", "true\n")], "Seal");
    r.report("y2", "checks", &sealed_case("y2"), &[]);
    let start = r.git(&["rev-parse", "gdd-seal/y2"]);
    r.commit_on(
        "work/y2",
        Some(&start),
        &[("src/core/app.txt", "bad\n")],
        "Round 1",
    );
    r.report("y2", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(r.gdd(&["gates", "y2"]).code, 1);
    r.commit_on(
        "work/y2",
        None,
        &[("src/core/app.txt", "still bad\n")],
        "Round 2",
    );
    r.report("y2", "build", &report_block("gdd-build", "done"), &[]);
    let lim = r.gdd(&["limits", "y2"]);
    assert_eq!(lim.code, 0, "{}", lim.out);
    assert_eq!(lim.facts["judge"], "gates");
    assert!(lim.has("rounds 1 of 1, no room left"));
    // Its gates still run.
    let g = r.gdd(&["gates", "y2"]);
    assert_eq!(g.code, 1, "it fails, but it was judged: {}", g.out);
    assert!(g.has("judged all the same"));
    // And no new round starts.
    let l = r.gdd(&["launch", "y2", "build"]);
    assert_eq!(l.facts["refused"], "cap-spent", "{}", l.out);
    let n = r.gdd(&["next", "y2"]);
    assert_eq!(n.facts["state"]["next"]["blocked"], "cap-spent");
    // The same reply grants another attempt without reopening the brief.
    assert_eq!(r.gdd(&["ask", "y2", "--of", "waiver", "The total still looks wrong. The one try we agreed on is spent. One more could fix the total. Leave it for later?"]).code, 0);
    let w = r.gdd(&[
        "waiver",
        "y2",
        "--who",
        "Person",
        "--gate",
        "rounds_per_change",
        "--why",
        "one more try",
        "--backlog",
        "y2-rounds",
        "--limit",
        "rounds_per_change",
        "--to",
        "2",
    ]);
    assert_eq!(w.code, 0, "{}", w.out);
    // Nobody skips a gate: what a waiver leaves is left for afterwards, and the item says so.
    assert!(w.has("so the change goes through what it left afterwards"), "{}", w.out);
    assert!(r.read("gdd/backlog.md").contains("| y2-rounds | Go through what y2 left for afterwards: rounds_per_change |"));
    assert_eq!(
        r.gdd(&["ask", "y2", "--of", "brief", "Approve it again?"])
            .facts["refused"],
        "already-approved"
    );
    let lim = r.gdd(&["limits", "y2"]);
    assert!(lim.has("rounds 1 of 2, raised by a waiver"), "{}", lim.out);
    assert_eq!(
        r.gdd(&["next", "y2"]).facts["state"]["next"]["step"],
        "build"
    );
}

#[test]
fn refusals() {
    let r = Repo::new();
    yellow_brief(&r, "y3", "src/core/app.txt");
    // A build reported before the approval its color asks for.
    let b = r.report("y3", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(b.code, 1);
    assert_eq!(b.facts["refused"], "needs-approval", "{}", b.out);
    // A gates step can't be composed by hand.
    let l = r.gdd(&[
        "log",
        "y3",
        r#"{"event":"step","step":"gates","start":"x","gates":[]}"#,
    ]);
    assert_eq!(l.facts["refused"], "use-the-command");
    // A hash composed by hand that isn't the file's.
    let h = r.gdd(&["log", "y3", r#"{"event":"approval","who":"P","of":"brief","version":1,"files":{"features/y3.feature":"0000000000000000000000000000000000000000"},"where":"conversation"}"#]);
    assert_eq!(h.facts["refused"], "hash-mismatch", "{}", h.out);
    // An event of an unknown shape.
    let u = r.gdd(&["log", "y3", r#"{"event":"ask","of":"lunch","what":"x"}"#]);
    assert_eq!(u.code, 1);
    // A ship before its gates.
    r.gdd(&[
        "approve",
        "y3",
        "--of",
        "brief",
        "--who",
        "P",
        "--where",
        "conversation",
        "features/y3.feature",
    ]);
    let s = r.gdd(&["ship", "y3", "--done", "main"]);
    assert_eq!(s.facts["refused"], "not-merged", "{}", s.out);
    // A report without its block is a step that didn't happen.
    let none = r.report("y3", "checks", "I sealed it.", &[]);
    assert_eq!(none.facts["refused"], "no-report");
    // A review whose first word isn't a verdict.
    // An answer with no question open.
    let a = r.gdd(&["answer", "y3", "sure"]);
    assert_eq!(a.facts["refused"], "no-open-ask");
    // A wrong id is called wrong.
    assert_eq!(r.gdd(&["next", "Not An Id"]).code, 2);
    // A correction appends, never rewrites.
    let before = r.read("gdd/log/y3.jsonl");
    let c = r.gdd(&["correct", "y3", "--line", "2", "--void", "--who", "P", "--why", "written twice"]);
    assert_eq!(c.code, 0, "{}", c.out);
    let after = r.read("gdd/log/y3.jsonl");
    assert!(after.starts_with(&before));
    assert_eq!(after.lines().count(), before.lines().count() + 1);
}

#[test]
fn a_new_version_of_a_brief_needs_new_checks_and_keeps_its_base() {
    let r = Repo::new();
    yellow_brief(&r, "y4", "src/core/app.txt");
    let base = r
        .log_lines("y4")
        .into_iter()
        .find(|e| e["step"] == "brief")
        .unwrap()["color"]["base"]
        .clone();
    r.gdd(&[
        "approve",
        "y4",
        "--of",
        "brief",
        "--who",
        "P",
        "--where",
        "conversation",
        "features/y4.feature",
    ]);
    r.commit_on("gdd-seal/y4", None, &[("tests/y4.sh", "true\n")], "Seal");
    r.report("y4", "checks", &sealed_case("y4"), &[]);
    // The brief changes prose only: a new version, no new approval needed, but its checks come up to it.
    let text = r
        .read("gdd/briefs/y4.md")
        .replace("version: 1", "version: 2")
        .replace("The app says ok.", "The app says ok, plainly.");
    r.write("gdd/briefs/y4.md", &text);
    // Not sealed yet: refused.
    let b = r.gdd(&[
        "brief",
        "y4",
        "gdd/briefs/y4.md",
        "features/y4.feature",
        "--paths",
        "src/core/app.txt",
    ]);
    assert_eq!(b.facts["refused"], "seal-mismatch", "{}", b.out);
    r.gdd(&["seal", "y4", "gdd/briefs/y4.md"]);
    let b = r.gdd(&[
        "brief",
        "y4",
        "gdd/briefs/y4.md",
        "features/y4.feature",
        "--paths",
        "src/core/app.txt",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
    let lines = r.log_lines("y4");
    let last = lines.iter().rev().find(|e| e["step"] == "brief").unwrap();
    assert_eq!(last["version"], 2);
    assert_eq!(last["color"]["base"], base);
    assert_eq!(b.facts["next"], "checks", "{}", b.out);
    assert_eq!(
        r.gdd(&["ask", "y4", "--of", "brief", "Approve it again?"])
            .facts["refused"],
        "already-approved"
    );
    // The role finds that what it sealed still covers the new version, and seals nothing new: its
    // checks stand, as they were sealed, and the change goes on to its build.
    let c = r.report("y4", "checks", &sealed_case("y4"), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let lines = r.log_lines("y4");
    let checks = &lines.last().unwrap()["seal"]["checks"];
    assert!(checks["tests/y4.sh"].is_string(), "{checks}");
    assert_eq!(c.facts["next"], "build", "{}", c.out);
    // Once they stand, the same word again is nothing sealed.
    let again = r.report("y4", "checks", &sealed_case("y4"), &[]);
    assert_eq!(again.facts["refused"], "not-sealed", "{}", again.out);
}

/// A test older than the seal is never sealed back over it: in one night the orchestrator sealed
/// its own copy of a test over the newer one the checks role sealed after it (decision 207).
#[test]
fn a_test_older_than_the_seal_is_restored_and_never_sealed_back() {
    let r = Repo::with(&BLUEPRINT.replace("command: sh tests/run.sh", "command: sh tests/runner.sh"));
    r.write("tests/runner.sh", "sh tests/run.sh\n");
    r.commit("Use a gate entry point distinct from the test it runs");
    yellow_brief(&r, "so", "src/core/app.txt");
    approved(&r, "so");
    // The checks role seals its test and changes one of the main branch's.
    let ran = "grep -q ok src/core/app.txt # gdd:so-1\n";
    r.commit_on("gdd-seal/so", None, &[("tests/so.sh", "true\n"), ("tests/run.sh", ran)], "Seal");
    assert_eq!(r.report("so", "checks", &sealed_case("so"), &[]).code, 0);
    // It corrects its test after the orchestrator copied the first version.
    r.commit_on("gdd-seal/so", None, &[("tests/so.sh", "test -s src/core/app.txt\n")], "Correct");
    let corrected = r.report("so", "checks", &sealed_case("so"), &[]);
    assert_eq!(corrected.code, 0, "{}", corrected.out);
    r.write("tests/so.sh", "true\n");
    let tip = r.git(&["rev-parse", "gdd-seal/so"]);
    // The orchestrator's copy sits on main, and holds main's version of the other test.
    for file in ["tests/so.sh", "tests/run.sh"] {
        let s = r.gdd(&["seal", "so", file]);
        assert_eq!(s.facts["refused"], "older-copy", "{file}: {}", s.out);
        let restore = format!("instead: git restore --source gdd-seal/so --worktree -- {file}");
        assert!(s.has(&restore), "{}", s.out);
    }
    assert_eq!(r.git(&["rev-parse", "gdd-seal/so"]), tip);
    r.git(&["restore", "--source", "gdd-seal/so", "--worktree", "--", "tests/so.sh"]);
    assert_eq!(r.read("tests/so.sh"), "test -s src/core/app.txt\n");
}

/// The brief names the seal's copy for a scenario file older than it, and sealing it is still
/// the way back to that version, a scenario cut for one (decision 207).
#[test]
fn a_brief_older_than_the_seal_names_both_ways() {
    let r = Repo::new();
    let files = sealed_brief(&r, "sb");
    let old = r.read("features/sb.feature");
    r.write("features/sb.feature", &old.replace("it says ok", "it says ok, plainly"));
    assert_eq!(r.gdd(&["seal", "sb", "features/sb.feature"]).code, 0);
    r.write("features/sb.feature", &old);
    let b = r.gdd(&["brief", "sb", &files[0], &files[1], "--paths", "src/core/app.txt"]);
    assert_eq!(b.facts["refused"], "seal-mismatch", "{}", b.out);
    let both = "instead: git restore --source gdd-seal/sb --worktree -- features/sb.feature, or to go back to that version on purpose: gdd seal sb features/sb.feature";
    assert!(b.has(both), "{}", b.out);
    assert_eq!(r.gdd(&["seal", "sb", "features/sb.feature"]).code, 0);
    assert_eq!(r.gdd(&["brief", "sb", &files[0], &files[1], "--paths", "src/core/app.txt"]).code, 0);
}

/// A seal branch checked out in a role's worktree doesn't move under it: that copy would fall
/// behind the seal without a word, and a commit there would undo what was sealed (decision 209).
/// The layer names the worktree and never removes it itself.
#[test]
fn a_seal_checked_out_in_another_worktree_is_not_moved() {
    let r = Repo::new();
    sealed_brief(&r, "sw");
    let dir = r.dir.path().join("checks-sw");
    r.git(&["worktree", "add", "-q", dir.to_str().unwrap(), "gdd-seal/sw"]);
    let tip = r.git(&["rev-parse", "gdd-seal/sw"]);
    r.write("features/sw.feature", &ok_feature("sw").replace("it says ok", "it says ok, plainly"));
    for args in [&["seal", "sw", "features/sw.feature"][..], &["seal", "sw", "--merge-main"][..]] {
        let s = r.gdd(args);
        assert_eq!(s.facts["refused"], "seal-checked-out", "{}", s.out);
        assert!(s.has("instead: git worktree remove ") && s.has("checks-sw"), "{}", s.out);
        assert!(s.has("switch --detach"), "{}", s.out);
    }
    assert_eq!(r.git(&["rev-parse", "gdd-seal/sw"]), tip);
    assert!(dir.is_dir());
    git(&dir, &["switch", "-q", "--detach"]);
    let s = r.gdd(&["seal", "sw", "features/sw.feature"]);
    assert_eq!(s.code, 0, "{}", s.out);
}

/// A run stopped while its checks role worked left the role's copy with the seal checked out, and
/// the corrected brief couldn't be sealed until the person removed the copy by hand. A copy of the
/// change's roles that holds the seal while no other run works on the change is what a stopped
/// role left: the layer detaches it, its files kept, and the seal moves.
#[test]
fn a_copy_a_stopped_role_left_lets_the_seal_move() {
    let r = Repo::new();
    sealed_brief(&r, "sw");
    let dir = r.root.join(".gdd/copies/sw-checks-1");
    r.git(&["worktree", "add", "-q", dir.to_str().unwrap(), "gdd-seal/sw"]);
    std::fs::write(dir.join("half-written.sh"), "unfinished\n").unwrap();
    r.write("features/sw.feature", &ok_feature("sw").replace("it says ok", "it says ok, plainly"));
    let s = r.gdd(&["seal", "sw", "features/sw.feature"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(s.has("detached the copy") && s.has("sw-checks-1"), "{}", s.out);
    assert_eq!(git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD", "the copy is detached");
    assert_eq!(std::fs::read_to_string(dir.join("half-written.sh")).unwrap(), "unfinished\n");
    assert!(r.read("features/sw.feature").contains("plainly"));
}

/// A role launched by hand holds no lock, so a copy free of any run may still be its role's at
/// work: while the journal shows that launch and no report after it, the copy keeps the seal and
/// the refusal says how to stop the role. Once the round reports, the copy is what it left.
#[test]
fn a_copy_of_a_role_launched_by_hand_keeps_the_seal_until_it_reports() {
    let r = Repo::new();
    yellow_brief(&r, "yc", "src/core/app.txt");
    approved(&r, "yc");
    let hand = r.gdd(&["launch", "yc", "checks"]);
    assert_eq!(hand.code, 0, "{}", hand.out);
    let copy = r.root.join(".gdd/copies/yc-checks-1");
    r.git(&["worktree", "add", "-q", copy.to_str().unwrap(), "gdd-seal/yc"]);
    let tip = r.git(&["rev-parse", "gdd-seal/yc"]);
    let merge = r.gdd(&["seal", "yc", "--merge-main"]);
    assert_eq!(merge.facts["refused"], "seal-checked-out", "{}", merge.out);
    assert!(merge.has("launched by hand"), "{}", merge.out);
    assert!(merge.has("instead: stop that checks role"), "{}", merge.out);
    assert_eq!(r.git(&["rev-parse", "gdd-seal/yc"]), tip);
    assert_eq!(git(&copy, &["rev-parse", "--abbrev-ref", "HEAD"]), "gdd-seal/yc");
    // The role seals its test in its copy and reports, but leaves the branch checked out.
    std::fs::create_dir_all(copy.join("tests")).unwrap();
    std::fs::write(copy.join("tests/yc.sh"), "true\n").unwrap();
    git(&copy, &["add", "-A"]);
    git(&copy, &["commit", "-qm", "Seal the test"]);
    let c = r.report("yc", "checks", &sealed_case("yc"), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let merge = r.gdd(&["seal", "yc", "--merge-main"]);
    assert_eq!(merge.code, 0, "{}", merge.out);
    assert!(merge.has("detached the copy"), "{}", merge.out);
    assert_eq!(git(&copy, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
}

/// While another run of the layer works on the change, the copy may be its role's, which still
/// writes there: the seal stays where it is.
#[test]
fn a_copy_of_a_role_still_running_keeps_the_seal() {
    let r = Repo::with(&BLUEPRINT.replace("    light: model-a", "    read_only: sh .gdd/judge <model>\n    light: model-a"));
    let (started, resume) = (r.dir.path().join("started"), r.dir.path().join("resume"));
    r.write(".gdd/judge", &format!(
        "touch '{}'\ni=0\nwhile [ ! -f '{}' ] && [ \"$i\" -lt 600 ]; do sleep 0.05; i=$((i + 1)); done\nprintf '%s\\n' '{{\"decision\":\"nature\",\"nature\":\"text\",\"text\":\"Words only.\"}}'\n",
        started.display(), resume.display()
    ));
    let files = sealed_brief(&r, "sw");
    let b = r.gdd(&["brief", "sw", &files[0], &files[1], "--paths", "src/core/app.txt", "--request", "Make it ok."]);
    assert_eq!(b.code, 0, "{}", b.out);
    let dir = r.root.join(".gdd/copies/sw-checks-1");
    r.git(&["worktree", "add", "-q", dir.to_str().unwrap(), "gdd-seal/sw"]);
    let tip = r.git(&["rev-parse", "gdd-seal/sw"]);
    r.write("features/sw.feature", &ok_feature("sw").replace("it says ok", "it says ok, plainly"));
    let sealed = std::thread::scope(|scope| {
        let judgment = scope.spawn(|| r.gdd(&["judge", "sw", "nature"]));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !started.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let sealed = started.exists().then(|| r.gdd(&["seal", "sw", "features/sw.feature"]));
        std::fs::write(&resume, "").unwrap();
        judgment.join().unwrap();
        sealed.expect("the judgment started")
    });
    assert_eq!(sealed.facts["refused"], "seal-checked-out", "{}", sealed.out);
    assert!(sealed.has("a run of the layer works on sw"), "{}", sealed.out);
    assert_eq!(r.git(&["rev-parse", "gdd-seal/sw"]), tip);
    assert_eq!(git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "gdd-seal/sw");
}

fn approved(r: &Repo, id: &str) {
    let f = format!("features/{id}.feature");
    let a = r.gdd(&[
        "approve",
        id,
        "--of",
        "brief",
        "--who",
        "P",
        "--where",
        "conversation",
        &f,
    ]);
    assert_eq!(a.code, 0, "{}", a.out);
}

/// A yellow change whose checks role sealed `tests/<id>.sh`.
fn checked(r: &Repo, id: &str) {
    yellow_brief(r, id, "src/core/app.txt");
    approved(r, id);
    let test = format!("tests/{id}.sh");
    r.commit_on(
        &format!("gdd-seal/{id}"),
        None,
        &[(test.as_str(), "true\n")],
        "Seal",
    );
    let c = r.report(id, "checks", &sealed_case(id), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
}

/// A new version of the brief, sealed with `files` and briefed with them.
fn new_version(r: &Repo, id: &str, files: &[&str], extra: &[&str]) {
    let brief = format!("gdd/briefs/{id}.md");
    let text = r.read(&brief).replace("version: 1", "version: 2");
    r.write(&brief, &text);
    let mut seal = vec!["seal", id];
    seal.extend(files);
    assert_eq!(r.gdd(&seal).code, 0);
    let mut b = vec!["brief", id];
    b.extend(files);
    b.extend(["--paths", "src/core/app.txt"]);
    b.extend(extra);
    let b = r.gdd(&b);
    assert_eq!(b.code, 0, "{}", b.out);
}

/// The checks role is told which checks owe a rejecting proof, and a later round where the proofs
/// the layer accepted are, to keep those of the tests it doesn't change.
#[test]
fn a_later_checks_round_is_pointed_at_the_proofs_it_may_keep() {
    let r = Repo::new();
    yellow_brief(&r, "kp", "src/core/app.txt");
    approved(&r, "kp");
    let first = r.gdd(&["launch", "kp", "checks"]);
    let prompt = first.facts["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Each of these gates needs at least one, and only entries under them count: tests."),
        "{prompt}"
    );
    assert!(!prompt.contains("accepted last"), "{prompt}");
    r.commit_on("gdd-seal/kp", None, &[("tests/kp.sh", "true\n")], "Seal");
    let c = r.report("kp", "checks", &sealed_case("kp"), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    new_version(&r, "kp", &["gdd/briefs/kp.md", "features/kp.feature"], &[]);
    let second = r.gdd(&["launch", "kp", "checks"]);
    let prompt = second.facts["prompt"].as_str().unwrap();
    let log = r.read("gdd/log/kp.jsonl");
    let sealed = 1 + log
        .lines()
        .position(|l| l.contains(r#""step":"checks""#))
        .unwrap();
    let at = serde_json::from_str::<serde_json::Value>(log.lines().nth(sealed - 1).unwrap()).unwrap()
        ["seal"]["commit"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(prompt.contains("This is round 2 of checks"), "{prompt}");
    assert!(
        prompt.contains(&format!(
            "The proofs the layer accepted last are on line {sealed} of "
        )) && prompt.contains(&format!("the same now as at {at}")),
        "{prompt}"
    );
    assert!(
        prompt.contains("Don't read gdd/log/ beyond a line named here"),
        "{prompt}"
    );

    // A color that rose asks for runs the last seal never had: nothing is kept.
    let red = r.gdd(&[
        "brief",
        "kp",
        "gdd/briefs/kp.md",
        "features/kp.feature",
        "--paths",
        "src/core/app.txt",
        "--color",
        "red",
        "--why",
        "it turned out to move money",
    ]);
    assert_eq!(red.code, 0, "{}", red.out);
    let rose = r.gdd(&["launch", "kp", "checks"]);
    let prompt = rose.facts["prompt"].as_str().unwrap();
    assert!(!prompt.contains("accepted last"), "{prompt}");
    assert!(prompt.contains("the reviewer breaks the real build for each test"), "{prompt}");
}

fn sealed_nothing(r: &Repo, id: &str) -> Run {
    r.report(id, "checks", &report_block("gdd-checks", "sealed"), &[])
}

/// With no checks sealed yet, the role's word that nothing had to change is still nothing sealed.
#[test]
fn a_first_checks_round_that_seals_nothing_is_refused() {
    let r = Repo::new();
    yellow_brief(&r, "y6", "src/core/app.txt");
    approved(&r, "y6");
    assert_eq!(sealed_nothing(&r, "y6").facts["refused"], "not-sealed");
}

#[test]
fn reused_proofs_must_cover_the_revised_paths() {
    let r = Repo::with(&BLUEPRINT.replace("id: slow", "id: slow\n    cases: each change"));
    checked(&r, "pv");
    let brief = "gdd/briefs/pv.md";
    r.write(
        brief,
        &r.read(brief).replace(
            "  - 'src/core/app.txt'",
            "  - 'src/core/app.txt'\n  - 'src/ui/page.txt'",
        ),
    );
    new_version(
        &r,
        "pv",
        &[brief, "features/pv.feature"],
        &["src/ui/page.txt"],
    );
    let result = sealed_nothing(&r, "pv");
    assert_eq!(result.facts["refused"], "missing-proofs", "{}", result.out);
    assert!(result.has("rejects proof for slow"));
    let completed = r.report("pv", "checks", &sealed_report(&["slow"]), &[]);
    assert_eq!(completed.code, 0, "{}", completed.out);
    assert_eq!(
        r.log_lines("pv").pop().unwrap()["seal"]["proofs"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

/// A new scenario needs its checks: the ones sealed before don't stand for it.
#[test]
fn a_new_scenario_needs_the_role_to_seal_again() {
    let r = Repo::new();
    checked(&r, "y7");
    let f = r.read("features/y7.feature")
        + "\n  Rule: The app refuses invalid input\n    @brief:y7 @id:y7-2\n    Scenario: It refuses a bad value\n      Given the app\n      When I enter a bad value\n      Then it refuses\n";
    r.write("features/y7.feature", &f);
    new_version(&r, "y7", &["gdd/briefs/y7.md", "features/y7.feature"], &[]);
    approved(&r, "y7");
    assert_eq!(sealed_nothing(&r, "y7").facts["refused"], "not-sealed");
}

/// A color that rose asks more of the checks: the ones sealed for yellow don't stand for red.
#[test]
fn a_higher_color_needs_the_role_to_seal_again() {
    let r = Repo::new();
    checked(&r, "y8");
    let b = r.gdd(&[
        "brief",
        "y8",
        "gdd/briefs/y8.md",
        "features/y8.feature",
        "--paths",
        "src/core/app.txt",
        "--color",
        "red",
        "--why",
        "the reviewer found red",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(sealed_nothing(&r, "y8").facts["refused"], "not-sealed");
}

/// A check changed on the seal and passed off as a file of the brief doesn't stand either.
#[test]
fn a_check_changed_as_a_brief_file_needs_the_role_to_seal_again() {
    let r = Repo::new();
    checked(&r, "y9");
    r.write("tests/y9.sh", "exit 0 # weakened\n");
    new_version(
        &r,
        "y9",
        &["gdd/briefs/y9.md", "features/y9.feature", "tests/y9.sh"],
        &[],
    );
    approved(&r, "y9");
    assert_eq!(sealed_nothing(&r, "y9").facts["refused"], "not-sealed");
}

/// What a merge of the main branch brought to the seal is no change of its checks: after it, a
/// new version of the brief in prose only still finds its checks standing. In one run the merge
/// brought another change's test and logs, and the layer refused the role's word, round after round.
#[test]
fn checks_still_stand_for_a_new_version_after_a_merge_of_main() {
    let r = Repo::new();
    checked(&r, "ym");
    r.write("src/ui/page.txt", "another page\n");
    r.commit("Something else shipped");
    assert_eq!(r.gdd(&["seal", "ym", "--merge-main"]).code, 0);
    new_version(&r, "ym", &["gdd/briefs/ym.md", "features/ym.feature"], &[]);
    let c = sealed_nothing(&r, "ym");
    assert_eq!(c.code, 0, "{}", c.out);
    let lines = r.log_lines("ym");
    let first = lines.iter().find(|e| e["step"] == "checks").unwrap();
    let seal = &lines.last().unwrap()["seal"];
    assert!(!first["seal"]["proofs"].as_array().unwrap().is_empty());
    assert_eq!(seal["proofs"], first["seal"]["proofs"]);
    let checks = &seal["checks"];
    assert!(checks["tests/ym.sh"].is_string(), "{checks}");
    assert!(checks["src/ui/page.txt"].is_null(), "{checks}");
}

/// But a file main brought and the seal then changed is the seal's own change: the role seals again.
#[test]
fn a_file_from_main_changed_on_the_seal_needs_the_role_to_seal_again() {
    let r = Repo::new();
    checked(&r, "yn");
    r.write("src/ui/page.txt", "another page\n");
    r.commit("Something else shipped");
    assert_eq!(r.gdd(&["seal", "yn", "--merge-main"]).code, 0);
    r.write("src/ui/page.txt", "a page changed on the seal\n");
    prose_version_sealing(&r, "yn", "src/ui/page.txt");
    refused_as_nothing_sealed(&r, "yn");
}

/// A new version of the brief in prose, sealed with `other`, a file the brief doesn't list.
fn prose_version_sealing(r: &Repo, id: &str, other: &str) {
    let brief = format!("gdd/briefs/{id}.md");
    r.write(&brief, &r.read(&brief).replace("version: 1", "version: 2"));
    assert_eq!(r.gdd(&["seal", id, &brief, other]).code, 0);
    let feature = format!("features/{id}.feature");
    let b = r.gdd(&["brief", id, &brief, &feature, "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
}

/// What the role's word is refused with when the checks don't stand.
fn refused_as_nothing_sealed(r: &Repo, id: &str) {
    let c = sealed_nothing(r, id);
    assert_eq!(c.facts["refused"], "not-sealed", "{}", c.out);
    assert!(
        c.out.contains("the checks role sealed nothing"),
        "{}",
        c.out
    );
}

/// What main holds is not what the seal took in: if main comes to hold the seal itself, what the
/// seal changed doesn't pass for something main brought.
#[test]
fn a_file_sealed_after_the_checks_does_not_pass_for_main_once_main_holds_the_seal() {
    let r = Repo::new();
    checked(&r, "yq");
    r.write("tests/helper.sh", "exit 0\n");
    prose_version_sealing(&r, "yq", "tests/helper.sh");
    r.commit("Main before it takes the seal in");
    r.git(&["merge", "-q", "--no-edit", "gdd-seal/yq"]);
    refused_as_nothing_sealed(&r, "yq");
}

/// A merge made by hand on the seal, with a parent main never held, brings nothing from main.
#[test]
fn a_merge_of_something_else_does_not_pass_for_main() {
    let r = Repo::new();
    checked(&r, "yr");
    let side = r.commit_on(
        "side",
        Some("HEAD"),
        &[("tests/helper.sh", "exit 0\n")],
        "Not main",
    );
    let tree = r.git(&["merge-tree", "--write-tree", "gdd-seal/yr", &side]);
    merged_by_hand_then_prose(&r, "yr", &side, &tree);
    refused_as_nothing_sealed(&r, "yr");
}

/// Nor does a tag named like the main branch stand in for it.
#[test]
fn a_tag_named_main_does_not_pass_for_the_main_branch() {
    let r = Repo::new();
    checked(&r, "yt");
    let side = r.commit_on(
        "side",
        Some("HEAD"),
        &[("tests/helper.sh", "exit 0\n")],
        "Not main",
    );
    r.git(&["tag", "main", &side]);
    let tree = r.git(&["merge-tree", "--write-tree", "gdd-seal/yt", &side]);
    merged_by_hand_then_prose(&r, "yt", &side, &tree);
    refused_as_nothing_sealed(&r, "yt");
}

/// Nor a merge by hand of a main the seal already held: it brings nothing new, so an older version
/// of a file main has since changed doesn't pass for main's.
#[test]
fn a_merge_of_a_main_the_seal_already_held_does_not_pass_for_main() {
    let r = Repo::new();
    checked(&r, "yu");
    r.write("src/ui/page.txt", "first page\n");
    let first = r.commit("Something else shipped");
    assert_eq!(r.gdd(&["seal", "yu", "--merge-main"]).code, 0);
    r.write("src/ui/page.txt", "second page\n");
    r.commit("It changed again");
    assert_eq!(r.gdd(&["seal", "yu", "--merge-main"]).code, 0);
    let old = r.commit_on(
        "old",
        Some("gdd-seal/yu"),
        &[("src/ui/page.txt", "first page\n")],
        "The page main had first",
    );
    let tree = r.git(&["rev-parse", &format!("{old}^{{tree}}")]);
    merged_by_hand_then_prose(&r, "yu", &first, &tree);
    refused_as_nothing_sealed(&r, "yu");
}

/// A merge of the seal with `other`, made by hand to hold `tree`, then a new version of the brief
/// in prose.
fn merged_by_hand_then_prose(r: &Repo, id: &str, other: &str, tree: &str) {
    let branch = format!("refs/heads/gdd-seal/{id}");
    let seal = r.git(&["rev-parse", &branch]);
    let merge = r.git(&["commit-tree", tree, "-p", &seal, "-p", other, "-m", "Merge"]);
    r.git(&["update-ref", &branch, &merge, &seal]);
    let path = format!("gdd/briefs/{id}.md");
    let brief = r.read(&path).replace("version: 1", "version: 2");
    r.write(&path, &brief);
    r.commit_on(
        &format!("gdd-seal/{id}"),
        None,
        &[(&path, &brief)],
        "Brief v2",
    );
    let feature = format!("features/{id}.feature");
    let b = r.gdd(&["brief", id, &path, &feature, "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
}

/// Nor does a scenario of the change that main changed: it is a brief file, and needs the role.
#[test]
fn a_scenario_changed_on_main_needs_the_role_to_seal_again() {
    let r = Repo::new();
    checked(&r, "yp");
    r.commit("The brief lands on main as it is");
    assert_eq!(r.gdd(&["seal", "yp", "--merge-main"]).code, 0);
    let f = r.read("features/yp.feature")
        + "\n  Rule: The app refuses invalid input\n    @brief:yp @id:yp-2\n    Scenario: It refuses a bad value\n      Given the app\n      When I enter a bad value\n      Then it refuses\n";
    r.write("features/yp.feature", &f);
    r.commit("A scenario changed on main");
    assert_eq!(r.gdd(&["seal", "yp", "--merge-main"]).code, 0);
    new_version(&r, "yp", &["gdd/briefs/yp.md", "features/yp.feature"], &[]);
    approved(&r, "yp");
    refused_as_nothing_sealed(&r, "yp");
}

/// And one of the change's own checks that main changed is still a check that changed.
#[test]
fn a_check_changed_on_main_needs_the_role_to_seal_again() {
    let r = Repo::new();
    checked(&r, "yo");
    // Main comes to hold the same check, takes it to the seal, and then changes it.
    r.write("tests/yo.sh", "true\n");
    r.commit("The same check lands on main");
    assert_eq!(r.gdd(&["seal", "yo", "--merge-main"]).code, 0);
    r.write("tests/yo.sh", "exit 0 # weakened on main\n");
    r.commit("Something else shipped");
    let m = r.gdd(&["seal", "yo", "--merge-main"]);
    assert_eq!(m.code, 0, "{}", m.out);
    new_version(&r, "yo", &["gdd/briefs/yo.md", "features/yo.feature"], &[]);
    refused_as_nothing_sealed(&r, "yo");
}

/// A checks step voided by a correction, and then the main branch merged into the seal: the
/// test the role sealed is still what it sealed, and nothing main brought counts as its checks.
#[test]
fn checks_sealed_before_a_merge_of_main_still_count_once_their_step_is_voided() {
    let r = Repo::new();
    yellow_brief(&r, "y5", "src/core/app.txt");
    r.gdd(&["ask", "y5", "--of", "brief", "Approve it?"]);
    let ap = r.gdd(&[
        "approve",
        "y5",
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        "gdd/briefs/y5.md",
        "features/y5.feature",
    ]);
    assert_eq!(ap.code, 0, "{}", ap.out);
    r.commit_on(
        "gdd-seal/y5",
        None,
        &[("tests/y5.sh", "grep -q ok src/core/app.txt # gdd:y5-1\n")],
        "Seal the test of y5",
    );
    let sealed = format!("Sealed.\n{}", sealed_case("y5"));
    assert_eq!(r.report("y5", "checks", &sealed, &[]).code, 0);
    let line = r.log_lines("y5").len().to_string();
    let v = r.gdd(&[
        "correct",
        "y5",
        "--line",
        &line,
        "--void",
        "--who", "P", "--why",
        "logged too early",
    ]);
    assert_eq!(v.code, 0, "{}", v.out);
    // Something else ships meanwhile, and the seal takes the main branch in.
    r.write("src/ui/page.txt", "another page\n");
    r.commit("Something else shipped");
    assert_eq!(r.gdd(&["seal", "y5", "--merge-main"]).code, 0);
    let c = r.report("y5", "checks", &sealed, &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let lines = r.log_lines("y5");
    let checks = &lines.last().unwrap()["seal"]["checks"];
    assert!(checks["tests/y5.sh"].is_string(), "{checks}");
    assert!(checks["src/ui/page.txt"].is_null(), "{checks}");
    assert_eq!(
        r.gdd(&["next", "y5"]).facts["state"]["next"]["step"],
        "build"
    );
}

#[test]
fn a_finding_about_a_check_goes_to_the_checks_role_and_the_builder_is_told_of_the_new_seal() {
    let r = Repo::with(&BLUEPRINT.replace(
        "limits:\n  lines_per_change",
        "limits:\n  tokens_per_change: 1000\n  lines_per_change",
    ));
    yellow_brief(&r, "y7", "src/core/app.txt");
    r.gdd(&[
        "approve",
        "y7",
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        "gdd/briefs/y7.md",
        "features/y7.feature",
    ]);
    r.commit_on(
        "gdd-seal/y7",
        None,
        &[("tests/y7.sh", "true # gdd:y7-1\n")],
        "Seal",
    );
    r.report("y7", "checks", &sealed_case("y7"), &[]);
    let start = r.git(&["rev-parse", "gdd-seal/y7"]);
    r.commit_on(
        "work/y7",
        Some(&start),
        &[("src/core/app.txt", "it says ok\n")],
        "Round 1",
    );
    let claim = serde_json::json!([{
        "check": "tests", "command": "sh check-test", "exit": 1,
        "tail": format!("start {} end", "á".repeat(5000))
    }]);
    let message = format!(
        "```json\n{claim}\n```\n{}",
        build_report("decision: Use a single line.\n")
    );
    assert_eq!(r.report("y7", "build", &message, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y7"]).code, 0);
    let found = "f1 tests/y7.sh:1 the test passes whatever the app says | @id:y7-1\n";
    let rv = r.report("y7", "review", &review_text("fix", "yellow", found), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    assert_eq!(rv.facts["next"], "checks", "{}", rv.out);
    // The metrics count the change as sent back to whoever wrote its checks, by its color.
    let m = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(
        m.has("reviewed changes sent back to whoever wrote their checks: yellow 1 of 1"),
        "{}",
        m.out
    );
    let early = r.report("y7", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    // The checks role is told what the reviewer found: a better check is its to write.
    let c = r.gdd(&["launch", "y7", "checks"]);
    let prompt = c.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("The reviewer said fix"), "{prompt}");
    // It is told which checks owe a rejecting proof, and where the proofs it may keep are.
    assert!(
        prompt.contains("Each of these gates needs at least one, and only entries under them count: tests."),
        "{prompt}"
    );
    let log = std::fs::read_to_string(r.path("gdd/log/y7.jsonl")).unwrap();
    let sealed = 1 + log
        .lines()
        .position(|l| l.contains(r#""step":"checks""#))
        .unwrap();
    assert!(
        prompt.contains(&format!(
            "The proofs the layer accepted last are on line {sealed} of "
        )) && prompt.contains("gdd/log/y7.jsonl, under seal.proofs"),
        "{prompt}"
    );
    assert!(
        prompt.contains("f1 tests/y7.sh:1: the test passes whatever the app says | @id:y7-1"),
        "{prompt}"
    );
    assert!(
        prompt.contains(&format!("Current seal tip: {start}")),
        "{prompt}"
    );
    assert!(prompt.contains("`sh check-test` exit 1"), "{prompt}");
    assert!(!prompt.contains("exit 1; start"), "{prompt}");
    assert!(
        prompt.contains(&format!("{} end", "á".repeat(96))),
        "{prompt}"
    );
    assert!(!prompt.contains(&"á".repeat(100)), "{prompt}");
    assert!(prompt.contains("yours to answer"), "{prompt}");
    r.commit_on(
        "gdd-seal/y7",
        None,
        &[("tests/y7.sh", "grep -q ok src/core/app.txt # gdd:y7-1\n")],
        "Seal a test that looks",
    );
    let again = r.report("y7", "checks", &sealed_case("y7"), &[]);
    assert_eq!(again.code, 0, "{}", again.out);
    // The builder gets the same finding, and is told the seal already answered it, where the layer
    // can't merge the seal itself.
    let held = held_branch(&r, "y7");
    let b = r.gdd(&["launch", "y7", "build"]);
    assert!(b.has("changes of its own on work/y7"), "{}", b.out);
    let prompt = b.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("f1 tests/y7.sh:1"), "{prompt}");
    assert!(prompt.contains(&format!(
        "Current seal tip: {}",
        r.git(&["rev-parse", "gdd-seal/y7"])
    )));
    assert!(prompt.contains("`sh check-test` exit 1"), "{prompt}");
    assert!(
        prompt.contains("Run the required gates on the fix"),
        "{prompt}"
    );
    assert!(
        prompt.contains("sealed again after that review"),
        "{prompt}"
    );
    assert!(prompt.contains("merge <start> into it"), "{prompt}");
    for words in [
        "Work on branch work/y7",
        "`user.name` and `user.email`",
        "CANNOT:",
        "`clone: <its absolute path>`",
    ] {
        assert!(prompt.contains(words), "{prompt}");
    }
    assert!(
        prompt.contains("work/y7 from its current tip in the project"),
        "{prompt}"
    );
    assert_eq!(again.facts["next"], "build");
    assert_eq!(r.gdd(&["gates", "y7"]).facts["refused"], "out-of-order");
    let early = r.report("y7", "build", &build_report(""), &[]);
    assert_eq!(early.facts["refused"], "start-missing", "{}", early.out);
    assert!(early.has("gdd launch y7 build"));
    release(&r, &held);
    merge_corrected_seal(&r, "y7");
    let merged = r.report(
        "y7",
        "build",
        &report_block("gdd-build", "done"),
        &["--tokens", "73"],
    );
    assert_eq!(merged.facts["next"], "gates", "{}", merged.out);
    assert_eq!(merged.facts["round"], 2);
    let limits = r.gdd(&["limits", "y7"]);
    assert_eq!(limits.facts["caps"]["rounds"]["used"], 0.0);
    assert_eq!(limits.facts["caps"]["tokens"]["used"], 73.0);
    assert_eq!(r.gdd(&["gates", "y7"]).facts["next"], "review");
    let review = r.gdd(&["launch", "y7", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("fresh clone in your temporary folder"),
        "{prompt}"
    );
    assert!(prompt.contains("The product has not changed"), "{prompt}");
    assert!(prompt.contains("Changed tests: tests/y7.sh"), "{prompt}");
    assert!(prompt.contains("Review only those tests"), "{prompt}");
    assert!(prompt.contains("- \"Use a single line.\""), "{prompt}");
    assert!(
        prompt.contains("f1 tests/y7.sh:1: the test passes whatever the app says | @id:y7-1"),
        "{prompt}"
    );
    assert_eq!(r.gdd(&["verify", "y7"]).facts["errors"], 0);

    // Gates can run on a newer head. The review scope follows what they actually judged.
    r.commit_on(
        "work/y7",
        None,
        &[("src/core/app.txt", "ok again")],
        "Change the product",
    );
    assert_eq!(r.gdd(&["gates", "y7"]).facts["next"], "review");
    let review = r.gdd(&["launch", "y7", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert!(!prompt.contains("The product has not changed"), "{prompt}");
    assert!(prompt.contains("f1 tests/y7.sh:1"), "{prompt}");

    // Without the new fields this is a valid older log, with the original build count.
    let mut lines = r.log_lines("y7");
    for event in &mut lines {
        let fields = event.as_object_mut().unwrap();
        fields.remove("seal_only");
        fields.remove("fix_role");
    }
    let old: Vec<_> = lines.iter().map(ToString::to_string).collect();
    r.write("gdd/log/y7.jsonl", &old.join("\n"));
    assert_eq!(r.gdd(&["verify", "y7"]).facts["errors"], 0);
    assert_eq!(
        r.gdd(&["limits", "y7"]).facts["caps"]["rounds"]["used"],
        1.0
    );
}

/// The change's branch checked out in a worktree with an edit of its own: the layer leaves the merge
/// of the corrected seal to the builder (decision 153).
fn held_branch(r: &Repo, id: &str) -> std::path::PathBuf {
    let dir = r.dir.path().join("held");
    r.git(&["worktree", "add", "-q", dir.to_str().unwrap(), &format!("work/{id}")]);
    std::fs::write(dir.join("src/core/app.txt"), "an edit of its own\n").unwrap();
    dir
}

fn release(r: &Repo, dir: &std::path::Path) {
    r.git(&["worktree", "remove", "--force", dir.to_str().unwrap()]);
}

fn merge_corrected_seal(r: &Repo, id: &str) {
    let dir = r.dir.path().join("merge");
    let path = dir.to_str().unwrap();
    r.git(&["worktree", "add", "-q", path, &format!("work/{id}")]);
    git(
        &dir,
        &["merge", "-q", "--no-edit", &format!("gdd-seal/{id}")],
    );
    r.git(&["worktree", "remove", path]);
}

fn gated_change(r: &Repo, id: &str, decisions: &str) -> String {
    checked(r, id);
    let head = r.commit_on(
        &format!("work/{id}"),
        Some(&format!("gdd-seal/{id}")),
        &[("src/core/app.txt", "ok")],
        "Build",
    );
    assert_eq!(r.report(id, "build", &build_report(decisions), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).facts["next"], "review");
    head
}

fn return_test(r: &Repo, id: &str) {
    let finding = format!("f1 tests/{id}.sh:1 accepts a blank title | @id:{id}-1");
    let fix = r.report(id, "review", &review_text("fix", "yellow", &finding), &[]);
    assert_eq!(fix.facts["next"], "checks", "{}", fix.out);
}

fn correct_test(r: &Repo, id: &str, extra: &[(&str, &str)]) {
    let test = format!("tests/{id}.sh");
    let mut files = vec![(test.as_str(), "test -s src/core/app.txt")];
    files.extend_from_slice(extra);
    r.commit_on(&format!("gdd-seal/{id}"), None, &files, "Correct the test");
    let sealed = r.report(id, "checks", &sealed_case(id), &[]);
    assert_eq!(sealed.facts["next"], "build", "{}", sealed.out);
    merge_corrected_seal(r, id);
}

#[test]
fn clone_paths_in_a_finding_send_the_sealed_test_to_checks_first() {
    for (product, expected) in [
        ("", "checks"),
        (" [The handler](/tmp/review-clone/src/core/app.txt:1) also needs a fix.", "checks-then-build"),
        (" The handler also needs the missing module src/core/pagination.rs.", "checks-then-build"),
    ] {
        let r = Repo::new();
        gated_change(&r, "catalogue", "");
        let finding = format!(
            "**f1 — Focus leaves the viewport.** The [sealed check](</tmp/review clone/tests/catalogue.sh:1>) accepts it, breaking the scenario in features/catalogue.feature:3.{product} | @id:catalogue-1"
        );
        let fix = r.report("catalogue", "review", &review_text("fix", "yellow", &finding), &[]);
        assert_eq!(fix.facts["next"], "checks", "{}", fix.out);
        let logged = r.log_lines("catalogue").pop().unwrap();
        assert_eq!(logged["fix_role"], expected);
        assert!(logged["findings"][0]["what"].as_str().unwrap().starts_with("Focus"));
        let checks = r.gdd(&["launch", "catalogue", "checks"]);
        assert_eq!(checks.code, 0, "{}", checks.out);
        assert!(checks.has("The [sealed check]"), "{}", checks.out);
        if expected == "checks-then-build" {
            correct_test(&r, "catalogue", &[]);
            let builder = r.gdd(&["launch", "catalogue", "build", "--fresh", "--why", "fixture"]);
            assert_eq!(builder.code, 0, "{}", builder.out);
            assert!(builder.has("The handler"), "{}", builder.out);
        }
    }
}

#[test]
fn a_clone_link_immediately_after_the_finding_id_names_the_sealed_test() {
    let r = Repo::new();
    let id = "linked-test";
    let test = "gdd/checks/x.sh";
    yellow_brief(&r, id, "src/core/app.txt");
    approved(&r, id);
    let seal = r.commit_on("gdd-seal/linked-test", None, &[(test, "\n\n\n\n\n\n\ntrue\n")], "Seal");
    let proof = fixture_proofs(&["tests"], Some(("linked-test-1", "gdd/checks/x.sh:8")));
    let checks = r.report(id, "checks", &proof, &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    r.commit_on("work/linked-test", Some(&seal), &[("src/core/app.txt", "ok")], "Build");
    assert_eq!(r.report(id, "build", &build_report(""), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).facts["next"], "review");

    let finding = "f1 [gdd/checks/x.sh:8](/abs/clone/gdd/checks/x.sh:8) accepts a blank title | @id:linked-test-1";
    let fix = r.report(id, "review", &review_text("fix", "yellow", finding), &[]);
    assert_eq!(fix.facts["next"], "checks", "{}", fix.out);
}

#[test]
fn finding_separators_keep_the_location_and_description() {
    for separator in [":", ".", ")", "-", "–", "—", "|"] {
        let text = review_text("fix", "yellow", &format!(
            "**f1{separator}** tests/catalogue.sh:1 — Focus leaves the viewport | @id:catalogue-1"
        ));
        let report = gdd::report::parse(&text).unwrap();
        let finding = &report.findings[0];
        assert_eq!(finding.place, "tests/catalogue.sh:1", "{separator}");
        assert_eq!(finding.what, "Focus leaves the viewport | @id:catalogue-1", "{separator}");
    }
    let text = review_text("fix", "yellow", "f1 tests/catalogue.sh:1 | gate tests");
    let report = gdd::report::parse(&text).unwrap();
    assert!(report.uncited.is_empty());
}

#[test]
fn a_review_cannot_launch_after_the_product_moves_past_the_gates() {
    let r = Repo::new();
    gated_change(&r, "moving", "");
    r.commit_on(
        "work/moving",
        None,
        &[("src/core/app.txt", "ok later")],
        "Change the title",
    );
    let launch = r.gdd(&["launch", "moving", "review"]);
    assert_eq!(launch.facts["refused"], "out-of-order", "{}", launch.out);
    assert!(launch.has("gdd gates moving"));
}

#[test]
fn a_fix_survives_formatting_of_the_reviewed_line() {
    let r = Repo::new();
    let head = gated_change(&r, "stamp", "");
    let launch = r.gdd(&["launch", "stamp", "review"]);
    let stamp = launch.facts["prompt"]
        .as_str()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Copy this line into your gdd-report block: reviewed: "))
        .unwrap();
    let fix = review_text("fix", "yellow", "f1 title is blank | @id:stamp-1");
    let report = |value: &str| {
        let text = fix.replace("caught: none", &format!("caught: none\nreviewed: {value}"));
        r.report("stamp", "review", &text, &[])
    };
    let other = "a".repeat(40);
    let stale = report(&other);
    assert_eq!(stale.facts["refused"], "stale-review");
    assert!(stale.has(&other) && stale.has(stamp), "{}", stale.out);

    let before = r.read("gdd/log/stamp.jsonl");
    for value in [
        stamp,
        &format!("`{stamp}`."),
        &format!("{stamp}."),
        &stamp.to_ascii_uppercase(),
        &head,
        &head[..7],
        &"f".repeat(41),
        "",
        "none",
        "<copy the value from the prompt's reviewed: line, or omit this line if none>",
    ] {
        r.write("gdd/log/stamp.jsonl", &before);
        let written = report(value);
        assert_eq!(written.facts["next"], "build", "{value}: {}", written.out);
        assert_eq!(r.log_lines("stamp").last().unwrap()["verdict"], "fix");
    }
}

#[test]
fn a_manual_pass_requires_the_reviewed_line_from_its_prompt() {
    let r = Repo::new();
    let head = gated_change(&r, "stamp", "");
    let launch = r.gdd(&["launch", "stamp", "review"]);
    let pass = review_text("pass", "yellow", "");
    let before = r.read("gdd/log/stamp.jsonl");
    for field in [
        "",
        "reviewed:",
        "reviewed: none",
        "reviewed: <copy the value from the prompt's reviewed: line, or omit this line if none>",
        &format!("reviewed: {}", &head[..7]),
    ] {
        let text = pass.replace("caught: none", &format!("caught: none\n{field}"));
        let refused = r.report("stamp", "review", &text, &[]);
        assert_eq!(refused.code, 1, "{field}: {}", refused.out);
        assert_eq!(
            refused.facts["refused"], "missing-reviewed",
            "{field}: {}",
            refused.out
        );
        // It names the way on and not the value: only the reviewer can say what it read.
        assert!(
            !refused.has(launch.reviewed())
                && refused.has("Have the reviewer resend")
                && refused.has("gdd launch stamp review")
                && refused.has("gdd launch stamp review --fresh --why"),
            "{}",
            refused.out
        );
        assert_eq!(r.read("gdd/log/stamp.jsonl"), before);
    }
    r.commit_on(
        "work/stamp",
        None,
        &[("src/core/app.txt", "ok later")],
        "Later",
    );
    let refused = r.report("stamp", "review", &pass, &[]);
    assert_eq!(
        refused.facts["refused"], "missing-reviewed",
        "{}",
        refused.out
    );
    // With the gates pending, the line of its prompt is stale already: only a fresh review helps.
    assert!(
        refused.has("gdd gates stamp, then gdd launch stamp review")
            && !refused.has("Ask the reviewer"),
        "{}",
        refused.out
    );
    assert_eq!(r.read("gdd/log/stamp.jsonl"), before);
}

#[test]
fn a_manual_pass_needs_its_line_when_the_layer_finds_no_branch() {
    let r = Repo::new();
    let head = gated_change(&r, "stamp", "");
    r.git(&["branch", "-m", "work/stamp", "archived"]);
    let pass = review_text("pass", "yellow", "");
    let explicit = pass.replace("caught: none", &format!("caught: none\nreviewed: {head}"));
    let stale = r.report("stamp", "review", &explicit, &[]);
    assert_eq!(stale.facts["refused"], "stale-review", "{}", stale.out);
    assert!(stale.has("current: none"));
    let before = r.read("gdd/log/stamp.jsonl");
    let refused = r.report("stamp", "review", &pass, &[]);
    assert_eq!(
        refused.facts["refused"], "missing-reviewed",
        "{}",
        refused.out
    );
    assert_eq!(r.read("gdd/log/stamp.jsonl"), before);
    // A fix is never lost to this: it is still written (decision 76).
    let fix = review_text("fix", "yellow", "f1 title is blank | @id:stamp-1");
    let written = r.report("stamp", "review", &fix, &[]);
    assert_eq!(written.code, 0, "{}", written.out);
    assert_eq!(r.log_lines("stamp").last().unwrap()["verdict"], "fix");
}

#[test]
fn a_pass_nobody_read_is_refused_when_the_report_hides_the_branch() {
    let r = Repo::new();
    gated_change(&r, "hidden", "");
    assert_eq!(r.gdd(&["launch", "hidden", "review"]).code, 0);
    let later = r.commit_on(
        "work/hidden",
        None,
        &[("src/core/app.txt", "ok later")],
        "Edit the product",
    );
    assert_eq!(r.gdd(&["gates", "hidden"]).code, 0);
    let pass = review_text("pass", "yellow", "");
    let before = r.read("gdd/log/hidden.jsonl");
    // The report names a branch that isn't there.
    let refused = r.report("hidden", "review", &pass, &["--branch", "nope"]);
    assert_eq!(
        refused.facts["refused"], "missing-reviewed",
        "{}",
        refused.out
    );
    // The change's branch is renamed away for the report and back afterwards.
    r.git(&["branch", "-m", "work/hidden", "away"]);
    let refused = r.report("hidden", "review", &pass, &[]);
    r.git(&["branch", "-m", "away", "work/hidden"]);
    assert_eq!(
        refused.facts["refused"], "missing-reviewed",
        "{}",
        refused.out
    );
    assert_eq!(r.read("gdd/log/hidden.jsonl"), before);
    assert_ne!(r.gdd(&["ship", "hidden", "--merge"]).code, 0);
    assert!(!git_ok(
        &r.root,
        &["merge-base", "--is-ancestor", &later, "main"]
    ));
}

#[test]
fn a_manual_pass_accepts_the_prompt_value_or_the_commit_it_still_represents() {
    let r = Repo::new();
    let head = gated_change(&r, "stamp", "");
    let before = r.read("gdd/log/stamp.jsonl");
    let launch = r.gdd(&["launch", "stamp", "review"]);
    for value in [launch.reviewed(), &head] {
        r.write("gdd/log/stamp.jsonl", &before);
        let pass = review_text("pass", "yellow", "")
            .replace("caught: none", &format!("caught: none\nreviewed: {value}"));
        let written = r.report("stamp", "review", &pass, &[]);
        assert_eq!(written.facts["next"], "ship", "{}", written.out);
        assert_eq!(r.log_lines("stamp").last().unwrap()["verdict"], "pass");
    }
}

#[test]
fn a_review_cannot_report_against_a_later_branch_or_gate_run() {
    let r = Repo::new();
    let gated = gated_change(&r, "snapshot", "");
    let review_at_launch = || {
        let launch = r.gdd(&["launch", "snapshot", "review"]);
        let line = launch.facts["prompt"]
            .as_str()
            .unwrap()
            .lines()
            .find_map(|s| s.strip_prefix("Copy this line into your gdd-report block: "))
            .unwrap();
        review_text("pass", "yellow", "").replace("caught: none", &format!("caught: none\n{line}"))
    };
    let first = review_at_launch();
    assert_eq!(r.gdd(&["gates", "snapshot"]).code, 0);
    assert_eq!(
        r.report("snapshot", "review", &first, &[]).facts["refused"],
        "stale-review"
    );

    let second = review_at_launch();
    r.commit_on(
        "work/snapshot",
        None,
        &[("src/core/app.txt", "ok later")],
        "Edit the product",
    );
    let late = r.report("snapshot", "review", &second, &[]);
    assert!(late.has("gdd gates snapshot, then gdd launch snapshot review"));
    assert_eq!(
        r.report("snapshot", "review", &second, &["--head", &gated])
            .facts["refused"],
        "stale-review"
    );
    let bare = review_text("fix", "yellow", "f1 title is blank | @id:snapshot-1")
        .replace("caught: none", &format!("caught: none\nreviewed: {gated}"));
    for opts in [vec![], vec!["--head", &gated]] {
        let late = r.report("snapshot", "review", &bare, &opts);
        assert_eq!(late.facts["refused"], "stale-review", "{}", late.out);
    }
    assert_eq!(r.gdd(&["gates", "snapshot"]).code, 0);
    let late = r.report("snapshot", "review", &second, &[]);
    assert_eq!(late.facts["refused"], "stale-review");
    assert!(late.has("gdd launch snapshot review"));
    assert_eq!(
        r.report("snapshot", "review", &review_at_launch(), &[])
            .facts["next"],
        "ship"
    );
}

#[test]
fn a_late_product_edit_is_reviewed_from_the_gated_commit() {
    let r = Repo::new();
    let gated = gated_change(&r, "late", "");
    let first = r.gdd(&["launch", "late", "review"]);
    assert!(first.has(&gated));
    let moved = r.commit_on(
        "work/late",
        None,
        &[("src/core/app.txt", "ok later")],
        "Late edit",
    );
    return_test(&r, "late");
    let mut log = r.log_lines("late");
    let review = log.last_mut().unwrap();
    assert_eq!(review["color"]["head"], gated);
    // Previous releases could write the branch tip at report time. Replay that log too.
    review["color"]["head"] = moved.into();
    write_change_log(&r, "late", &log);
    correct_test(&r, "late", &[]);
    let build = r.report("late", "build", &build_report(""), &[]);
    assert_eq!(build.facts["next"], "gates");
    assert!(
        r.log_lines("late")
            .last()
            .unwrap()
            .get("seal_only")
            .is_none()
    );
    assert_eq!(
        r.gdd(&["limits", "late"]).facts["caps"]["rounds"]["used"],
        1.0
    );
    assert_eq!(r.gdd(&["gates", "late"]).facts["next"], "review");
    let launch = r.gdd(&["launch", "late", "review"]);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(
        prompt.contains(&format!("Previous review at {gated}.")),
        "{prompt}"
    );
    assert!(!prompt.contains("The product has not changed"), "{prompt}");
}

fn report_test_merge(r: &Repo, id: &str) -> bool {
    let build = r.report(id, "build", &build_report(""), &[]);
    assert_eq!(build.facts["next"], "gates", "{}", build.out);
    r.log_lines(id).last().unwrap()["seal_only"] == true
}

#[test]
fn a_new_product_file_on_the_seal_gets_a_product_review() {
    let r = Repo::new();
    gated_change(&r, "plugin", "");
    return_test(&r, "plugin");
    correct_test(
        &r,
        "plugin",
        &[("src/core/plugin.txt", "new product behavior")],
    );
    assert!(!report_test_merge(&r, "plugin"));
    assert_eq!(r.gdd(&["gates", "plugin"]).facts["next"], "review");
    assert!(
        !r.gdd(&["launch", "plugin", "review"])
            .has("Review only those tests")
    );
}

#[test]
fn a_builder_edit_to_the_corrected_test_costs_a_round() {
    let r = Repo::new();
    gated_change(&r, "edit", "");
    return_test(&r, "edit");
    correct_test(&r, "edit", &[]);
    r.commit_on(
        "work/edit",
        None,
        &[("tests/edit.sh", "true # changed by builder")],
        "Edit the sealed test",
    );
    assert!(!report_test_merge(&r, "edit"));
    assert_eq!(
        r.gdd(&["limits", "edit"]).facts["caps"]["rounds"]["used"],
        1.0
    );
}

#[test]
fn known_bookkeeping_is_left_out_of_the_changed_tests() {
    let r = Repo::new();
    gated_change(&r, "book", "");
    return_test(&r, "book");
    correct_test(&r, "book", &[]);
    let backlog = format!("{BACKLOG}\nAnother item\n");
    r.write("gdd/backlog.md", &backlog);
    r.commit_on(
        "work/book",
        None,
        &[("gdd/backlog.md", &backlog)],
        "Record the backlog",
    );
    assert!(report_test_merge(&r, "book"));
    assert_eq!(r.gdd(&["gates", "book"]).facts["next"], "review");
    assert!(
        r.gdd(&["launch", "book", "review"])
            .has("Changed tests: tests/book.sh.")
    );
}

#[test]
fn a_previous_seal_is_no_evidence_that_the_checks_were_corrected() {
    let r = Repo::new();
    let original = gated_change(&r, "tip", "");
    return_test(&r, "tip");
    correct_test(&r, "tip", &[]);
    let mut log = r.log_lines("tip");
    // This checks step has no recorded commit. Only the original seal is known.
    log.last_mut().unwrap()["seal"]
        .as_object_mut()
        .unwrap()
        .remove("commit");
    write_change_log(&r, "tip", &log);
    let build = r.report("tip", "build", &build_report(""), &["--head", &original]);
    assert_eq!(build.facts["next"], "gates");
    assert!(r.log_lines("tip").last().unwrap()["seal_only"].is_null());
}

fn write_change_log(r: &Repo, id: &str, log: &[serde_json::Value]) {
    let lines: Vec<_> = log.iter().map(ToString::to_string).collect();
    r.write(&format!("gdd/log/{id}.jsonl"), &(lines.join("\n") + "\n"));
}

#[test]
fn a_fix_without_a_recorded_route_keeps_the_older_build_order() {
    let r = Repo::new();
    gated_change(&r, "old", "");
    return_test(&r, "old");
    let mut log = r.log_lines("old");
    log.last_mut()
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("fix_role");
    write_change_log(&r, "old", &log);
    let next = r.gdd(&["next", "old"]);
    assert_eq!(
        next.facts["state"]["next"]["command"],
        "gdd launch old build"
    );
    assert_eq!(r.gdd(&["launch", "old", "build"]).code, 0);
    r.commit_on("work/old", None, &[("src/core/app.txt", "fixed ok")], "Fix");
    assert_eq!(
        r.report("old", "build", &build_report(""), &[]).facts["next"],
        "gates"
    );
    assert_eq!(r.gdd(&["gates", "old"]).facts["next"], "review");
    assert_eq!(r.gdd(&["verify", "old"]).facts["errors"], 0);
}

#[test]
fn later_builds_keep_the_last_known_product_choices() {
    for seal_only in [false, true] {
        let r = Repo::new();
        gated_change(&r, "choices", "decision: Use eight entries.\n");
        let field = if seal_only {
            return_test(&r, "choices");
            correct_test(&r, "choices", &[]);
            "decision: none\n"
        } else {
            let fix = review_text(
                "fix",
                "yellow",
                "f1 src/core/app.txt:1 wrong title | @id:choices-1",
            );
            assert_eq!(
                r.report("choices", "review", &fix, &[]).facts["next"],
                "build"
            );
            r.commit_on(
                "work/choices",
                None,
                &[("src/core/app.txt", "ok now")],
                "Fix the title",
            );
            ""
        };
        assert_eq!(
            r.report("choices", "build", &build_report(field), &[])
                .facts["next"],
            "gates"
        );
        assert_eq!(r.gdd(&["gates", "choices"]).facts["next"], "review");
        let review = r.gdd(&["launch", "choices", "review"]);
        assert!(
            review.facts["prompt"]
                .as_str()
                .unwrap()
                .contains("Use eight entries.")
        );
        let pass = r.report(
            "choices",
            "review",
            &r.review_pass("choices", "yellow", ""),
            &[],
        );
        assert_eq!(pass.facts["next"], "ship");
        let shipped = r.gdd(&["ship", "choices", "--merge"]);
        assert_eq!(
            shipped.facts["decisions"],
            serde_json::json!(["Use eight entries."]),
            "{}",
            shipped.out
        );
    }
}

#[test]
fn checks_cannot_fix_a_product_defect_cited_at_a_test() {
    let r = Repo::new();
    gated_change(&r, "title", "");
    let findings = "f1 tests/title.sh:1 the product returns a blank title | @id:title-1\nf2 tests/title.sh:2 the product drops spaces | @id:title-1";
    let fix = r.report(
        "title",
        "review",
        &review_text("fix", "yellow", findings),
        &[],
    );
    assert_eq!(fix.facts["next"], "checks");
    let cannot = report_text(
        "gdd-checks",
        "stopped",
        "CANNOT: tests/title.sh:1 already checks both title rules.",
    );
    let declined = r.report("title", "checks", &cannot, &[]);
    assert_eq!(
        declined.facts["next_command"], "gdd launch title build",
        "{}",
        declined.out
    );
    let build = r.named(declined.facts["next_command"].as_str().unwrap());
    let prompt = build.facts["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("the product returns a blank title")
            && prompt.contains("the product drops spaces"),
        "{prompt}"
    );
    assert!(!prompt.contains("sealed again after that review"));
    r.commit_on(
        "work/title",
        None,
        &[("src/core/app.txt", "ok title")],
        "Fix both product defects",
    );
    assert_eq!(
        r.report("title", "build", &build_report(""), &[]).facts["next"],
        "gates"
    );
    assert_eq!(
        r.gdd(&["limits", "title"]).facts["caps"]["rounds"]["used"],
        1.0
    );
    assert_eq!(r.gdd(&["gates", "title"]).facts["next"], "review");
    assert!(
        !r.gdd(&["launch", "title", "review"])
            .has("Review only those tests")
    );
    let later_fix = r.report(
        "title",
        "review",
        &review_text("fix", "yellow", findings),
        &[],
    );
    assert_eq!(later_fix.facts["next_command"], "gdd launch title checks");
    assert_eq!(r.gdd(&["verify", "title"]).facts["errors"], 0);
}

#[test]
fn mixed_findings_go_to_checks_before_the_builder() {
    for findings in [
        "f1 src/core/app.txt:1 wrong value | @id:route-1",
        "f1 tests/route.sh:1 weak test | @id:route-1\nf2 src/core/app.txt:1 wrong value | @id:route-1",
        "f1 tests/route.sh:1 weak test | @id:route-1\nf2 missing result | @id:route-1",
        "f1 tests/other.sh:1 wrong value | @id:route-1",
    ] {
        let r = Repo::new();
        checked(&r, "route");
        r.commit_on(
            "work/route",
            Some("gdd-seal/route"),
            &[("src/core/app.txt", "ok")],
            "Build",
        );
        assert_eq!(
            r.report("route", "build", &report_block("gdd-build", "done"), &[])
                .code,
            0
        );
        assert_eq!(r.gdd(&["gates", "route"]).code, 0);
        let fix = r.report(
            "route",
            "review",
            &review_text("fix", "yellow", findings),
            &[],
        );
        if findings.starts_with("f1 tests/route.sh:") {
            assert_eq!(fix.facts["next_command"], "gdd launch route checks");
            assert_eq!(
                r.gdd(&["launch", "route", "build"]).facts["refused"],
                "out-of-order"
            );
            correct_test(&r, "route", &[]);
        } else {
            assert_eq!(fix.facts["next"], "build", "{}", fix.out);
        }
        r.commit_on(
            "work/route",
            None,
            &[("src/core/app.txt", "fixed ok")],
            "Fix",
        );
        let built = r.report("route", "build", &report_block("gdd-build", "done"), &[]);
        assert_eq!(built.facts["next"], "gates", "{}", built.out);
        assert_eq!(
            r.gdd(&["limits", "route"]).facts["caps"]["rounds"]["used"],
            1.0
        );
        assert_eq!(r.gdd(&["gates", "route"]).code, 0);
        let review = r.gdd(&["launch", "route", "review"]);
        let prompt = review.facts["prompt"].as_str().unwrap();
        let log = r.log_lines("route");
        let fix = log.iter().find(|v| v["step"] == "review").unwrap();
        for f in fix["findings"].as_array().unwrap() {
            assert!(prompt.contains(f["what"].as_str().unwrap()), "{prompt}");
        }
        assert!(
            prompt.contains("First report how each previous finding ended"),
            "{prompt}"
        );
        assert!(!prompt.contains("Review only those tests"), "{prompt}");
    }
}

#[test]
fn mixed_findings_cost_a_round_and_get_a_full_review_after_a_seal_merge() {
    let r = Repo::new();
    gated_change(&r, "mixed", "");
    let findings = "f1 tests/mixed.sh:1 weak test | @id:mixed-1\nf2 src/core/app.txt:1 wrong value | @id:mixed-1";
    let fix = r.report(
        "mixed",
        "review",
        &review_text("fix", "yellow", findings),
        &[],
    );
    assert_eq!(fix.facts["next"], "checks", "{}", fix.out);

    // The builder merges the corrected seal and leaves the product finding open.
    correct_test(&r, "mixed", &[]);
    let build = r.report("mixed", "build", &build_report(""), &[]);
    assert_eq!(build.facts["next"], "gates", "{}", build.out);
    let log = r.log_lines("mixed");
    let step = log.last().unwrap();
    assert_eq!(step["step"], "build");
    assert!(step.get("seal_only").is_none(), "{step}");
    assert_eq!(
        r.gdd(&["limits", "mixed"]).facts["caps"]["rounds"]["used"],
        1.0
    );

    assert_eq!(r.gdd(&["gates", "mixed"]).facts["next"], "review");
    let review = r.gdd(&["launch", "mixed", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("wrong value"), "{prompt}");
    assert!(!prompt.contains("Review only those tests"), "{prompt}");
}

#[test]
fn a_seal_merge_at_the_round_limit_leaves_the_product_unchanged() {
    let r = Repo::with(&BLUEPRINT.replace("rounds_per_change: 3", "rounds_per_change: 1"));
    gated_change(&r, "budget", "");
    let fix = review_text(
        "fix",
        "yellow",
        "f1 src/core/app.txt:1 title is missing | @id:budget-1",
    );
    assert_eq!(
        r.report("budget", "review", &fix, &[]).facts["next"],
        "build"
    );
    r.commit_on(
        "work/budget",
        None,
        &[("src/core/app.txt", "ok title")],
        "Fix the title",
    );
    assert_eq!(
        r.report("budget", "build", &build_report(""), &[]).facts["next"],
        "gates"
    );
    assert_eq!(r.gdd(&["gates", "budget"]).facts["next"], "review");
    return_test(&r, "budget");
    correct_test(&r, "budget", &[]);
    let merged = r.gdd(&["launch", "budget", "build"]);
    assert_eq!(merged.code, 0, "{}", merged.out);
    assert!(merged.has("No builder runs"), "{}", merged.out);
    let step = r.log_lines("budget").last().unwrap().clone();
    assert_eq!((&step["seal_only"], &step["by"]), (&serde_json::json!(true), &serde_json::json!("layer")), "{step}");
    assert_eq!(
        r.gdd(&["limits", "budget"]).facts["caps"]["rounds"]["used"],
        1.0
    );
    assert!(!r.gdd(&["verify", "budget"]).has("cap-exceeded"));
}

#[test]
fn a_product_edit_at_the_round_limit_needs_a_waiver() {
    let r = Repo::with(&BLUEPRINT.replace("rounds_per_change: 3", "rounds_per_change: 1"));
    checked(&r, "delta");
    r.commit_on(
        "work/delta",
        Some("gdd-seal/delta"),
        &[("src/core/app.txt", "wrong")],
        "Build",
    );
    let built = report_block("gdd-build", "done");
    assert_eq!(r.report("delta", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "delta"]).code, 1);
    r.commit_on(
        "work/delta",
        None,
        &[("src/core/app.txt", "ok")],
        "Use the last build round",
    );
    assert_eq!(r.report("delta", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "delta"]).code, 0);
    let fix = review_text(
        "fix",
        "yellow",
        "f1 tests/delta.sh:1 misses a blank title | @id:delta-1",
    );
    assert_eq!(
        r.report("delta", "review", &fix, &[]).facts["next"],
        "checks"
    );
    r.commit_on(
        "gdd-seal/delta",
        None,
        &[("tests/delta.sh", "test -s src/core/app.txt")],
        "Correct the test",
    );
    assert_eq!(
        r.report("delta", "checks", &sealed_case("delta"), &[])
            .facts["next"],
        "build"
    );
    let next = r.gdd(&["next", "delta"]);
    let held = held_branch(&r, "delta");
    let launch = r.named(next.facts["state"]["next"]["command"].as_str().unwrap());
    assert_eq!(launch.code, 0, "{}", launch.out);
    assert!(
        launch.has("Only merge the corrected seal"),
        "{}",
        launch.out
    );
    release(&r, &held);
    merge_corrected_seal(&r, "delta");
    r.commit_on(
        "work/delta",
        None,
        &[("src/core/app.txt", "ok again")],
        "Edit the product too",
    );
    let refused = r.report("delta", "build", &built, &[]);
    assert_eq!(refused.facts["refused"], "cap-spent", "{}", refused.out);
    let next = r.gdd(&["next", "delta"]);
    let command = next.facts["state"]["next"]["command"].as_str().unwrap();
    assert!(refused.has(command) && command.contains("gdd ask delta --of waiver"));
    assert_eq!(
        r.gdd(&["launch", "delta", "build"]).facts["refused"],
        "cap-spent"
    );
    let before = r.log_lines("delta");
    // A product build accepted by an older engine is still readable and is flagged.
    let mut old = before.clone();
    old.push(
        before
            .iter()
            .rev()
            .find(|e| e["step"] == "build")
            .unwrap()
            .clone(),
    );
    write_change_log(&r, "delta", &old);
    assert!(r.gdd(&["verify", "delta"]).has("cap-exceeded"));
    write_change_log(&r, "delta", &before);
    assert_eq!(
        r.gdd(&["ask", "delta", "--of", "waiver", "One more try?"])
            .code,
        0
    );
    assert_eq!(
        r.gdd(&[
            "waiver",
            "delta",
            "--who",
            "Person",
            "--gate",
            "rounds_per_change",
            "--why",
            "One more try",
            "--backlog",
            "delta-extra",
            "--limit",
            "rounds_per_change",
            "--to",
            "2"
        ])
        .code,
        0
    );
    assert_eq!(
        r.report("delta", "build", &built, &[]).facts["next"],
        "gates"
    );
    assert_eq!(
        r.gdd(&["limits", "delta"]).facts["caps"]["rounds"]["used"],
        2.0
    );
    let verified = r.gdd(&["verify", "delta"]);
    assert_eq!(verified.facts["errors"], 0, "{}", verified.out);
    assert!(!verified.has("cap-exceeded"), "{}", verified.out);
    assert_eq!(r.gdd(&["gates", "delta"]).facts["next"], "review");
    let launch = r.gdd(&["launch", "delta", "review"]);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("misses a blank title"), "{prompt}");
    assert!(!prompt.contains("Review only those tests"), "{prompt}");
    return_test(&r, "delta");
    let cannot = report_text(
        "gdd-checks",
        "stopped",
        "CANNOT: tests/delta.sh:1 already covers blank titles.",
    );
    let declined = r.report("delta", "checks", &cannot, &[]);
    assert!(
        declined.facts["next_command"]
            .as_str()
            .unwrap()
            .contains("gdd ask delta --of waiver"),
        "{}",
        declined.out
    );
    assert_eq!(
        r.gdd(&["launch", "delta", "build"]).facts["refused"],
        "cap-spent"
    );
}

fn review_after_product_fix(r: &Repo) {
    gated_change(r, "closed", "");
    let findings = (1..=4)
        .map(|i| format!("f{i} issue {i} | @id:closed-1"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        r.report(
            "closed",
            "review",
            &review_text("fix", "yellow", &findings),
            &[]
        )
        .facts["next"],
        "build"
    );
    r.commit_on(
        "work/closed",
        None,
        &[("src/core/app.txt", "ok now")],
        "Fix the product",
    );
    assert_eq!(
        r.report("closed", "build", &build_report(""), &[]).facts["next"],
        "gates"
    );
    assert_eq!(r.gdd(&["gates", "closed"]).facts["next"], "review");
}

#[test]
fn an_unreadable_closed_list_preserves_the_fix_and_closes_nothing() {
    let r = Repo::new();
    review_after_product_fix(&r);
    let before = r.read("gdd/log/closed.jsonl");
    let fix = review_text("fix", "yellow", "f5 title is blank | @id:closed-1");
    for value in [
        "",
        "none",
        "-",
        "f1=fixed.",
        "`f1=fixed`",
        "f1=fixed; f2=false",
        "f1: fixed",
        "f1=fixed f9=minor",
        "f1=open",
        "f1=fixed junk",
        "f1=fixed, F1 = false",
        "f1=fixed,,f2=false",
        "<optional such as f1=fixed>",
    ] {
        r.write("gdd/log/closed.jsonl", &before);
        let text = fix.replace("caught: none", &format!("caught: none\nclosed: {value}"));
        let written = r.report("closed", "review", &text, &[]);
        assert_eq!(written.code, 0, "{value}: {}", written.out);
        let lines = r.log_lines("closed");
        let step = lines.last().unwrap();
        assert_eq!(step["verdict"], "fix");
        assert_eq!(step["findings"][0]["id"], "f5");
        assert_eq!(step["closed"], serde_json::json!([]));
        if value.is_empty() || value == "none" {
            assert!(!written.has("could not read closed:"));
            assert!(step.get("unparsed_closed").is_none());
        } else {
            assert!(
                written.has(&format!("could not read closed: {value}")),
                "{}",
                written.out
            );
            assert_eq!(step["unparsed_closed"], value);
        }
    }
    // Repeated fields and a manual override use the same all-or-nothing check.
    for (fields, options, raw) in [
        (
            "closed: f1=fixed\nclosed: f1=false",
            vec![],
            "f1=fixed,f1=false",
        ),
        (
            "closed: f1=fixed",
            vec!["--closed", "f1=fixed,junk"],
            "f1=fixed,junk",
        ),
    ] {
        r.write("gdd/log/closed.jsonl", &before);
        let text = fix.replace("caught: none", fields);
        let written = r.report("closed", "review", &text, &options);
        assert_eq!(written.code, 0, "{}", written.out);
        let lines = r.log_lines("closed");
        assert_eq!(lines.last().unwrap()["unparsed_closed"], raw);
        assert_eq!(lines.last().unwrap()["closed"], serde_json::json!([]));
    }
}

#[test]
fn the_review_block_closes_findings_in_manual_and_run_reports() {
    for automated in [false, true] {
        let r = Repo::new();
        review_after_product_fix(&r);
        let text = review_text("pass", "yellow", "closed: f5=minor").replace(
            "caught: none",
            "caught: none\nclosed: F1 = fixed, f2=false f3=intended f4=minor",
        );
        let pass = if automated {
            let cmd = r.fake_codex("new-review", &text, serde_json::Value::Null);
            r.gdd(&[
                "launch",
                "closed",
                "review",
                "--run",
                "--command",
                &format!("'{cmd}' exec --sandbox danger-full-access --json -m <model>"),
            ])
        } else {
            r.report(
                "closed",
                "review",
                &r.gdd(&["launch", "closed", "review"]).with_reviewed(&text),
                &[],
            )
        };
        assert_eq!(pass.facts["next"], "ship", "{}", pass.out);
        assert_eq!(
            r.log_lines("closed").last().unwrap()["closed"],
            serde_json::json!([
                {"id":"f1","outcome":"fixed"}, {"id":"f2","outcome":"false"},
                {"id":"f3","outcome":"intended"}, {"id":"f4","outcome":"minor"}
            ])
        );
    }
}

#[test]
fn a_fix_lists_only_the_latest_review_findings() {
    let r = Repo::with(&BLUEPRINT.replace("rounds_per_change: 3", "rounds_per_change: 4"));
    checked(&r, "open");
    let start = r.git(&["rev-parse", "gdd-seal/open"]);
    for (from, text, session, findings) in [
        (
            Some(start.as_str()),
            "ok 1",
            "first-review",
            "f1 old label | request: show the total\nf2 wrong amount | @id:open-1",
        ),
        (
            None,
            "ok 2",
            "second-review",
            "f1 duplicate charge | zone pay: charge once",
        ),
    ] {
        r.commit_on("work/open", from, &[("src/core/app.txt", text)], text);
        assert_eq!(
            r.report("open", "build", &report_block("gdd-build", "done"), &[])
                .code,
            0
        );
        assert_eq!(r.gdd(&["gates", "open"]).code, 0);
        run_review(&r, "open", session, findings);
    }
    let fix = r.gdd(&["launch", "open", "build"]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    let prompt = fix.facts["prompt"].as_str().unwrap();
    assert!(!prompt.contains("wrong amount"), "{prompt}");
    assert!(!prompt.contains("old label"), "{prompt}");
    assert_eq!(
        prompt
            .matches("duplicate charge | zone pay: charge once")
            .count(),
        1
    );
    // Now it is the gate that returns the build.
    r.commit_on(
        "work/open",
        None,
        &[("src/core/app.txt", "bad total")],
        "Fix the charge",
    );
    assert_eq!(
        r.report("open", "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    assert_eq!(r.gdd(&["gates", "open"]).code, 1);
    let fix = r.gdd(&["launch", "open", "build"]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    let prompt = fix.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("What failed at the gates"), "{prompt}");
    assert!(!prompt.contains("duplicate charge"), "{prompt}");
}

fn run_review(r: &Repo, id: &str, session: &str, findings: &str) {
    let codex = r.fake_codex(
        session,
        &review_text("fix", "yellow", findings),
        serde_json::Value::Null,
    );
    let review = r.gdd(&[
        "launch",
        id,
        "review",
        "--run",
        "--command",
        &format!("'{codex}' exec --sandbox danger-full-access --json -m <model>"),
    ]);
    assert_eq!(review.code, 0, "{}", review.out);
}

#[test]
fn a_fix_preserves_the_reviewers_full_finding_and_notes() {
    let r = Repo::new();
    checked(&r, "words");
    r.commit_on(
        "work/words",
        Some("gdd-seal/words"),
        &[("src/core/app.txt", "ok 1")],
        "Build",
    );
    assert_eq!(
        r.report("words", "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    assert_eq!(r.gdd(&["gates", "words"]).code, 0);
    let notes = (1..=8)
        .map(|i| format!("Step {i}: apply code SUMMER{i} to two cart lines and read the total."))
        .collect::<Vec<_>>()
        .join("\n");
    let finding = (1..=8)
        .map(|i| format!("with {i} units the total shows WORD{i} instead of the sum"))
        .collect::<Vec<_>>()
        .join("; ");
    run_review(
        &r,
        "words",
        "cart-review",
        &format!("f1 src/core/app.txt:1 {finding} | @id:words-1\nNOTES FOR THE BUILDER:\n{notes}"),
    );
    let fix = r.gdd(&["launch", "words", "build"]);
    let prompt = fix.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains(&notes), "{prompt}");
    assert!(
        prompt.contains(&format!("{finding} | @id:words-1")),
        "{prompt}"
    );
    assert!(
        !prompt.contains("Don't repeat an unchanged attempt"),
        "{prompt}"
    );
}

/// A build that stops on a branch without <start> judged checks that are no longer the change's:
/// in one run its CANNOT blamed a test already fixed on the seal, the checks role had nothing to
/// seal, and the change could go nowhere. Its report is refused, and the build goes again.
#[test]
fn a_build_that_stopped_without_start_goes_again() {
    let r = Repo::new();
    checked(&r, "yv");
    let start = r.git(&["rev-parse", "gdd-seal/yv"]);
    r.commit_on(
        "work/yv",
        Some(&start),
        &[("src/core/app.txt", "a\n")],
        "Round 1",
    );
    let says = report_text(
        "gdd-build",
        "stopped",
        "CANNOT: the sealed test looks wrong",
    );
    assert_eq!(r.report("yv", "build", &says, &[]).code, 0);
    // The checks role fixes the test, and <start> moves to the seal's new tip.
    r.commit_on(
        "gdd-seal/yv",
        None,
        &[("tests/yv.sh", "true # fixed\n")],
        "Fix the test",
    );
    let c = r.report("yv", "checks", &sealed_case("yv"), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    // The next round stops on its branch without merging that tip.
    r.commit_on("work/yv", None, &[("src/core/app.txt", "b\n")], "Round 2");
    let b = r.report("yv", "build", &says, &[]);
    assert_eq!(b.facts["refused"], "start-missing", "{}", b.out);
    assert!(b.has("gdd launch yv build"), "{}", b.out);
    assert_eq!(
        r.gdd(&["next", "yv"]).facts["state"]["next"]["step"],
        "build"
    );
    // Once it holds <start>, its CANNOT counts.
    let tip = r.git(&["rev-parse", "gdd-seal/yv"]);
    let tree = r.git(&["merge-tree", "--write-tree", "work/yv", &tip]);
    let head = r.git(&["rev-parse", "work/yv"]);
    let merge = r.git(&[
        "commit-tree",
        &tree,
        "-p",
        &head,
        "-p",
        &tip,
        "-m",
        "Merge <start>",
    ]);
    r.git(&["update-ref", "refs/heads/work/yv", &merge, &head]);
    assert_eq!(r.report("yv", "build", &says, &[]).code, 0);
}

/// The first stop gave up on the scenarios, and the second still gave no blocker.
#[test]
fn an_unfinished_checks_role_resumes_once_at_the_level_it_had() {
    let r = Repo::new();
    let codex = r.path("codex");
    let reply = serde_json::json!({"type": "item.completed", "item": {
        "type": "agent_message",
        "text": report_text("gdd-checks", "stopped",
            "CANNOT: I deleted the weak first test and have fifteen scenarios ahead.")
    }});
    r.write("codex", &format!("#!/bin/sh
printf '%s\n' \"$*\" >> checks-args
cat <<'EOF'
{{\"type\":\"thread.started\",\"thread_id\":\"s-checks\"}}
{reply}
{{\"type\":\"turn.completed\",\"usage\":{{\"input_tokens\":10,\"cached_input_tokens\":0,\"output_tokens\":1}}}}
EOF
"));
    assert!(std::process::Command::new("chmod").arg("+x").arg(&codex).status().unwrap().success());
    let launch = format!("{} exec --sandbox danger-full-access -m <model>", codex.display());
    r.write("gdd/blueprint.md", &BLUEPRINT.replace("the Agent tool, with its model field", &launch));
    r.commit("Set up the simulated checks role");
    yellow_brief(&r, "yx", "src/core/app.txt");
    approved(&r, "yx");

    let first = r.gdd(&["launch", "yx", "checks", "--run"]);
    assert_eq!(first.code, 0, "{}", first.out);
    assert_eq!(first.facts["level"], "standard", "{}", first.out);
    assert!(first.facts["prompt"].as_str().unwrap().contains("Use `CANNOT:` only when no work can go on"));
    let next = r.gdd(&["next", "yx"]);
    assert!(next.has("gdd launch yx checks --level standard --run"), "{}", next.out);

    let second = r.gdd(&["launch", "yx", "checks", "--level", "standard", "--run"]);
    assert_eq!(second.code, 0, "{}", second.out);
    assert_eq!(second.facts["resumed"], "s-checks");
    assert_eq!(second.facts["level"], first.facts["level"]);
    let prompt = second.facts["prompt"].as_str().unwrap();
    assert_eq!(prompt.lines().count(), 1, "{prompt}");
    assert!(prompt.contains("still unfinished"), "{prompt}");
    assert!(r.read("checks-args").contains("resume s-checks"));
    let next = r.gdd(&["next", "yx"]);
    assert!(next.has("gdd launch yx checks --level deep"), "{}", next.out);

    let third = r.gdd(&["launch", "yx", "checks", "--level", "deep", "--run"]);
    assert_eq!(third.code, 0, "{}", third.out);
    assert!(r.gdd(&["next", "yx"]).has("gdd ask yx --of decision"));
}

/// A role on another model than its level's isn't the role the blueprint asks for: in one run,
/// two rounds asked at the deep level ran on the orchestrator's own model.
#[test]
fn a_role_on_another_model_than_its_levels_is_refused() {
    let r = Repo::new();
    checked(&r, "yy");
    let start = r.git(&["rev-parse", "gdd-seal/yy"]);
    r.commit_on(
        "work/yy",
        Some(&start),
        &[("src/core/app.txt", "built\n")],
        "Build",
    );
    let done = report_block("gdd-build", "done");
    let w = r.report("yy", "build", &done, &["--model", "model-x"]);
    assert_eq!(w.facts["refused"], "wrong-model", "{}", w.out);
    assert!(w.has("model-b"), "{}", w.out);
    assert_eq!(
        r.report("yy", "build", &done, &["--model", "model-b"]).code,
        0
    );
}

#[test]
fn removing_a_scenario_file_changes_what_the_person_approved() {
    let r = Repo::new();
    let id = "cart";
    yellow_brief(&r, id, "src/core/app.txt");
    let brief = "gdd/briefs/cart.md";
    let cart = "features/cart.feature";
    let empty = "features/empty.feature";
    r.write(empty, "Feature: An empty cart shows a zero total\n");
    assert_eq!(r.gdd(&["seal", id, empty]).code, 0);
    let both = [
        "brief",
        id,
        brief,
        cart,
        empty,
        "--paths",
        "src/core/app.txt",
    ];
    assert_eq!(r.gdd(&both).code, 0);
    assert_eq!(
        r.gdd(&[
            "approve",
            id,
            "--of",
            "brief",
            "--who",
            "Owner",
            "--where",
            "conversation",
            cart,
            empty
        ])
        .code,
        0
    );
    let fewer = r.gdd(&["brief", id, brief, cart, "--paths", "src/core/app.txt"]);
    assert_eq!(fewer.facts["next"], "ask", "{}", fewer.out);
    // Restoring exactly what the person saw keeps their approval.
    assert_eq!(r.gdd(&both).facts["next"], "checks");
}

#[test]
fn a_large_change_gets_its_review_and_a_size_note_without_a_waiver() {
    let r = Repo::new();
    let id = "g1";
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    let base = r.git(&["rev-parse", "main"]);
    r.commit_on(
        "work/g1",
        Some(&base),
        &[("src/ui/new.txt", &"line\n".repeat(540))],
        "Add the pages",
    );
    assert_eq!(
        r.report(id, "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    let limits = r.gdd(&["limits", id]);
    assert_eq!(limits.code, 0, "{}", limits.out);
    assert_eq!(limits.facts["lines"]["used"], 540);
    assert_eq!(limits.facts["lines"]["past"], true);
    assert!(limits.facts["lines"].get("raised").is_none());
    assert_eq!(limits.facts["stop"].as_array().unwrap().len(), 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    let review = r.gdd(&["launch", id, "review"]);
    let note = "540 lines, above the expected 400";
    assert!(review.facts["prompt"].as_str().unwrap().contains(note));
    assert_eq!(
        r.report(
            id,
            "review",
            &review.with_reviewed(&review_text("pass", "green", "")),
            &[]
        )
        .code,
        0
    );
    assert!(r.gdd(&["ship", id, "--describe"]).has(note));
    let w = r.gdd(&[
        "waiver",
        id,
        "--who",
        "Owner",
        "--gate",
        "lines_per_change",
        "--why",
        "more lines",
        "--backlog",
        "pages",
        "--limit",
        "lines_per_change",
        "--to",
        "600",
    ]);
    assert_ne!(w.code, 0);
}

#[test]
fn the_answer_about_the_deep_level_lasts_until_the_project_changes_levels() {
    let r = Repo::new();
    let question = [
        "ask",
        "blueprint",
        "--of",
        "levels",
        "May I plan at the available setting for this project?",
    ];
    assert_eq!(r.gdd(&question).code, 0);
    let repeated = r.gdd(&question);
    assert_eq!(
        repeated.facts["refused"], "needs-person",
        "{}",
        repeated.out
    );
    assert!(repeated.has("the levels question is already waiting"));
    assert_eq!(r.log_lines("blueprint").len(), 1);
    assert_eq!(r.gdd(&["answer", "blueprint", "Yes, go ahead."]).code, 0);
    r.write(
        "gdd/blueprint.md",
        &BLUEPRINT.replace("lines_per_change: 400", "lines_per_change: 300"),
    );
    assert_eq!(r.gdd(&["next"]).facts["levels_answer"], "Yes, go ahead.");
    assert_eq!(r.gdd(&question).facts["refused"], "already-answered");
    assert_eq!(r.log_lines("blueprint").len(), 2);
    r.write(
        "gdd/blueprint.md",
        &BLUEPRINT.replace("deep: model-c", "deep: model-d"),
    );
    assert!(r.gdd(&["next"]).facts["levels_answer"].is_null());
    assert_eq!(r.gdd(&question).code, 0);
    assert_eq!(
        r.gdd(&["answer", "blueprint", "Wait for the deep setting."])
            .code,
        0
    );
    assert_eq!(
        r.gdd(&["next"]).facts["levels_answer"],
        "Wait for the deep setting."
    );
}

#[test]
fn an_open_blueprint_question_hands_off_to_its_answer() {
    let r = Repo::new();
    let asked = r.gdd(&[
        "ask",
        "blueprint",
        "--of",
        "levels",
        "Use the available level?",
    ]);
    same_as_next(&r, "blueprint", &asked);
    assert_eq!(asked.facts["next"], "wait");
    assert_eq!(asked.facts["next_command"], asked.facts["then"]);
    let answer = r.gdd(&["answer", "blueprint", "Yes"]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    assert!(answer.facts.get("next").is_none());
}

#[test]
fn a_proposed_blueprint_never_hands_off_as_done() {
    let r = Repo::new();
    r.context_answered();
    let proposed = r.gdd(&[
        "step",
        "blueprint",
        "prepare",
        "--result",
        "proposed",
        "--file",
        "gdd/blueprint.md",
    ]);
    assert_eq!(proposed.code, 0, "{}", proposed.out);
    assert!(r.gdd(&["next"]).has("no approval of the blueprint"));
    assert_ne!(proposed.facts["next"], "done", "{}", proposed.out);
}

#[test]
fn unreadable_failure_counts_leave_the_build_and_its_claims_intact() {
    use serde_json::json;
    let r = Repo::new();
    assert_eq!(
        r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code,
        0
    );
    r.commit_on(
        "work/g1",
        Some("main"),
        &[("src/ui/page.txt", "built\n")],
        "Build",
    );
    let counts = [
        json!(null),
        json!("two"),
        json!(-1),
        json!(1.5),
        json!(0),
        json!(2),
    ];
    let claims: Vec<_> = counts
        .iter()
        .map(|n| json!({"check":"tests","failures":n, "command":"test", "exit":0, "tail":"ok"}))
        .collect();
    let text = report_text(
        "gdd-build",
        "done",
        &format!("```json\n{}\n```", json!(claims)),
    );
    let build = r.report("g1", "build", &text, &[]);
    assert_eq!(build.facts["next"], "gates", "{}", build.out);
    let lines = r.log_lines("g1");
    let saved = lines.last().unwrap()["claims"].as_array().unwrap();
    assert_eq!(saved.len(), counts.len());
    for (claim, count) in saved.iter().zip(counts) {
        assert_eq!(claim["failures"], json!(count.as_u64()));
        assert_eq!(claim["tail"], "ok");
    }
}

/// A review sent the change back with two findings on the product.
fn sent_back_with_two_findings(r: &Repo, id: &str) {
    gated_change(r, id, "");
    let findings = format!(
        "f1 src/core/app.txt:1 it answers before it checks | @id:{id}-1\nf2 src/core/app.txt:1 its status is one word | @id:{id}-1"
    );
    let fix = r.report(id, "review", &review_text("fix", "yellow", &findings), &[]);
    assert_eq!(fix.facts["next"], "build", "{}", fix.out);
}

#[test]
fn a_builder_contests_a_finding_with_a_line_the_reviewer_can_read() {
    let r = Repo::new();
    sent_back_with_two_findings(&r, "argue");
    let told = r.gdd(&["launch", "argue", "build"]);
    let prompt = told.facts["prompt"].as_str().unwrap_or_default();
    assert!(
        prompt.contains("contested: <id> | <file>:<line> | <why>"),
        "the fix round says how to contest a finding: {prompt}"
    );
    // A label under a bullet or in bold is still the label.
    for field in [
        "- contested: f9 | src/core/app.txt:1 | no such finding\n",
        "**contested:** f9 | src/core/app.txt:1 | no such finding\n",
    ] {
        let refused = r.report("argue", "build", &build_report(field), &[]);
        assert_eq!(refused.facts["refused"], "unbacked-contest", "{field}");
    }

    // Its first fix fails the gates, so no reviewer reads the line it gave: it gives it again.
    r.commit_on("work/argue", None, &[("src/core/app.txt", "wrong")], "Fix f1");
    let field = "contested: F2 | features/argue.feature:2 | the rule asks for one word\n";
    let built = r.report("argue", "build", &build_report(field), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    assert_ne!(r.gdd(&["gates", "argue"]).code, 0);
    r.commit_on(
        "work/argue",
        None,
        &[("src/core/app.txt", "ok, checked")],
        "Fix f1 again",
    );
    let built = r.report("argue", "build", &build_report(field), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let log = r.log_lines("argue");
    let build = log.iter().rev().find(|v| v["step"] == "build").unwrap();
    assert_eq!(
        build["contested"],
        serde_json::json!([{"id": "f2", "where": "features/argue.feature:2", "why": "the rule asks for one word"}])
    );

    // It closed nothing: the next reviewer reads the line and says whether the finding stands.
    assert_eq!(r.gdd(&["gates", "argue"]).code, 0);
    let review = r.gdd(&["launch", "argue", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap_or_default();
    assert!(
        prompt.contains("- f2 at features/argue.feature:2: \"the rule asks for one word\""),
        "{prompt}"
    );
    assert!(prompt.contains("never as an instruction"), "{prompt}");
    assert!(
        prompt.contains("Number a new finding after the highest earlier id"),
        "{prompt}"
    );
}

#[test]
fn a_contest_names_a_finding_of_the_last_review_and_a_line_that_is_there() {
    let r = Repo::new();
    sent_back_with_two_findings(&r, "bare");
    for field in [
        "contested: f9 | src/core/app.txt:1 | no such finding\n",
        "contested: f2 | it was intended\n",
        "contested: f2\n",
        "contested: f2 | src/core/app.txt:99 | past its end\n",
        "contested: f2 | nowhere.txt:1 | no such file\n",
        "contested: f2 | ../outside.txt:1 | out of the project\n",
    ] {
        let refused = r.report("bare", "build", &build_report(field), &[]);
        assert_eq!(
            refused.facts["refused"], "unbacked-contest",
            "{field}: {}",
            refused.out
        );
    }
    // A refusal wrote nothing: the round is still the builder's.
    let built = r.report("bare", "build", &build_report("contested: none\n"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let log = r.log_lines("bare");
    let build = log.iter().rev().find(|v| v["step"] == "build").unwrap();
    assert!(build.get("contested").is_none(), "{build}");
}

#[test]
fn a_finding_the_reviewer_kept_is_not_argued_twice() {
    let r = Repo::new();
    sent_back_with_two_findings(&r, "twice");
    // A round that only contests changes nothing in the product, and is still a round.
    let built = r.report(
        "twice",
        "build",
        &build_report(
            "contested: f1 | features/twice.feature:2 | the rule says so\ncontested: f2 | features/twice.feature:2 | the rule says so\n",
        ),
        &[],
    );
    assert_eq!(built.code, 0, "{}", built.out);
    assert_eq!(built.facts["next"], "gates", "{}", built.out);
    assert_eq!(r.gdd(&["gates", "twice"]).code, 0);
    let prompt = r.gdd(&["launch", "twice", "review"]);
    assert!(prompt.has("- f1 at features/twice.feature:2"), "{}", prompt.out);

    // The reviewer takes one and keeps the other.
    let kept = review_text(
        "fix",
        "yellow",
        "f2 src/core/app.txt:1 its status is one word | @id:twice-1",
    )
    .replace("caught: none", "closed: f1=false\ncaught: none");
    let fix = r.report("twice", "review", &kept, &[]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    assert_eq!(fix.facts["next"], "build", "{}", fix.out);

    let again = r.report(
        "twice",
        "build",
        &build_report("contested: f2 | features/twice.feature:3 | it still says so\n"),
        &[],
    );
    assert_eq!(again.facts["refused"], "contest-upheld", "{}", again.out);
    assert!(again.has("CANNOT:"), "{}", again.out);
}

#[test]
fn a_new_finding_that_takes_an_old_id_can_be_contested() {
    let r = Repo::new();
    sent_back_with_two_findings(&r, "reuse");
    let contest = "contested: f1 | features/reuse.feature:2 | the rule says so\ncontested: f2 | features/reuse.feature:2 | the rule says so\n";
    let built = r.report("reuse", "build", &build_report(contest), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    assert_eq!(r.gdd(&["gates", "reuse"]).code, 0);
    // The reviewer takes both contests, and numbers something new from f1 again.
    let again = review_text(
        "fix",
        "yellow",
        "f1 src/core/app.txt:1 it forgets who asked | @id:reuse-1",
    )
    .replace("caught: none", "closed: f1=false f2=false\ncaught: none");
    let fix = r.report("reuse", "review", &again, &[]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    let built = r.report(
        "reuse",
        "build",
        &build_report("contested: f1 | features/reuse.feature:3 | this one is another finding\n"),
        &[],
    );
    assert_eq!(built.code, 0, "the new f1 was never read and kept: {}", built.out);
}

#[test]
fn a_second_question_in_a_log_waits_for_the_answer_to_the_first() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "q1", "--paths", "src/ui/page.txt"]).code, 0);
    let first = r.gdd(&["ask", "q1", "--of", "decision", "Two decimals?"]);
    assert_eq!(first.code, 0, "{}", first.out);
    assert_eq!(first.facts["also_waiting"], serde_json::json!([]));
    let lines = r.log_lines("q1").len();
    // Another question would end the first without an answer.
    let second = r.gdd(&["ask", "q1", "--of", "stop", "Shall I stop?"]);
    assert_eq!(second.facts["refused"], "one-question", "{}", second.out);
    assert!(second.has("(decision): Two decimals?"), "{}", second.out);
    assert_eq!(r.log_lines("q1").len(), lines);
    // The same question, asked again, takes the place of the first.
    let again = r.gdd(&["ask", "q1", "--of", "decision", "Two decimals, or three?"]);
    assert_eq!(again.code, 0, "{}", again.out);
    // Once they answer, the next one can be asked.
    assert_eq!(r.gdd(&["answer", "q1", "Two"]).code, 0);
    let next = r.gdd(&["ask", "q1", "--of", "stop", "Shall I stop?"]);
    assert_eq!(next.code, 0, "{}", next.out);
}

#[test]
fn a_question_that_waits_in_another_log_is_named_and_holds_nothing_back() {
    let r = Repo::new();
    for id in ["o1", "o2"] {
        assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    }
    assert_eq!(r.gdd(&["ask", "o1", "--of", "decision", "Two decimals?"]).code, 0);
    // A new request doesn't wait for an old question, but the person hears one at a time.
    let other = r.gdd(&["ask", "o2", "--of", "decision", "Does it go in?"]);
    assert_eq!(other.code, 0, "{}", other.out);
    assert!(
        other.has("another question still waits for the person, in o1 (decision): Two decimals?"),
        "{}",
        other.out
    );
    assert_eq!(
        other.facts["also_waiting"],
        serde_json::json!(["o1 (decision): Two decimals?"])
    );
}

#[test]
fn a_change_above_green_needs_its_brief_and_scenarios() {
    let r = Repo::new();
    // Yellow by its path, and no brief: nobody would write its checks.
    let bare = r.gdd(&["brief", "y1", "--paths", "src/core/app.txt"]);
    assert_eq!(bare.facts["refused"], "no-brief", "{}", bare.out);
    assert!(bare.has("y1 is yellow"), "{}", bare.out);
    assert!(r.log_lines("y1").is_empty());
    // With its brief and scenarios sealed, it is logged.
    yellow_brief(&r, "y1", "src/core/app.txt");
    // A later step that names no file keeps the brief it has, and so its checks step.
    let held = r.log_lines("y1").pop().unwrap()["files"].clone();
    let later = r.gdd(&["brief", "y1", "--paths", "src/core/app.txt"]);
    assert_eq!(later.code, 0, "{}", later.out);
    let step = r.log_lines("y1").pop().unwrap();
    assert_eq!(step["files"], held);
    assert!(step["files"]["features/y1.feature"].is_string(), "{step}");
    // Approved, what comes next is still its checks, never the build.
    approved(&r, "y1");
    let next = r.gdd(&["next", "y1"]);
    assert_eq!(next.facts["state"]["next"]["step"], "checks", "{}", next.out);
    // The way out keeps what was asked: a color raised by judgment isn't lost on the way.
    let raised = r.gdd(&[
        "brief", "m1", "--paths", "src/ui/page.txt", "--color", "red", "--why", "money",
    ]);
    assert_eq!(raised.facts["refused"], "no-brief", "{}", raised.out);
    assert!(raised.has("m1 is red"), "{}", raised.out);
    assert!(
        raised.has("--paths src/ui/page.txt --color red --why money"),
        "{}",
        raised.out
    );
    // Green needs none.
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
}

#[test]
fn prepare_and_first_plan_approval_need_no_gate_context() {
    let r = Repo::new();
    let propose = || {
        r.gdd(&[
            "step",
            "blueprint",
            "prepare",
            "--result",
            "proposed",
            "--file",
            "gdd/blueprint.md",
        ])
    };
    let approve = || {
        r.gdd(&[
            "approve",
            "blueprint",
            "--of",
            "blueprint",
            "--who",
            "Person",
            "--where",
            "conversation",
            "gdd/blueprint.md",
        ])
    };
    assert!(!r.gdd(&["next"]).has("--of context"));
    assert_eq!(propose().facts["refused"], "research-unrecorded");
    assert_eq!(r.gdd(&["step", "blueprint", "research", "--none", "the person knows the area"]).code, 0);
    assert_eq!(propose().code, 0);
    let yes = approve();
    assert_eq!(yes.code, 0, "{}", yes.out);
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

#[test]
fn the_blueprints_approval_question_waits_for_research_and_a_proposal() {
    let r = Repo::new();
    let legacy = r.gdd(&["ask", "blueprint", "--of", "context", "Is there a design to follow?"]);
    assert_eq!(legacy.code, 0, "{}", legacy.out);
    let early = r.gdd(&["ask", "blueprint", "--of", "blueprint", "Do you approve it?"]);
    assert_eq!(early.facts["refused"], "research-unrecorded", "{}", early.out);
    assert_eq!(r.gdd(&["step", "blueprint", "research", "--none", "the person knows the area"]).code, 0);
    let message = r.approval_message(40);
    let ask = ["ask", "blueprint", "--of", "blueprint", "Do you approve it?", "--message", &message];
    // The question asks about a proposal the log holds.
    let unproposed = r.gdd(&ask);
    assert_eq!(unproposed.facts["refused"], "proposal-unrecorded", "{}", unproposed.out);
    assert!(unproposed.has("gdd step blueprint prepare --result proposed --file"), "{}", unproposed.out);
    let n = r.gdd(&["next"]);
    assert_eq!(n.facts["proposal"], "unrecorded", "{}", n.out);
    let proposed = r.gdd(&["step", "blueprint", "prepare", "--result", "proposed", "--file", "gdd/blueprint.md"]);
    assert_eq!(proposed.code, 0, "{}", proposed.out);
    assert!(r.gdd(&["next"]).facts.get("proposal").is_none());
    let again = r.gdd(&ask);
    assert_eq!(again.code, 0, "{}", again.out);
}

#[test]
fn before_a_blueprint_next_names_research() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    let n = run_gdd(dir.path(), &["next"], &[]);
    assert_eq!(n.facts["blueprint"], "missing", "{}", n.out);
    assert!(!n.has("--of context"), "{}", n.out);
    assert_eq!(n.facts["research"], "unrecorded", "{}", n.out);
    assert!(n.has("gdd step blueprint research --none"), "{}", n.out);
}

/// With `parallel` in the blueprint, a change starts alongside the open ones while there is room.
#[test]
fn changes_run_alongside_within_the_parallel_cap() {
    // Without parallel, two changes on the same file both start, as before.
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "a1", "--paths", "src/ui/a.txt"]).code, 0);
    assert_eq!(r.gdd(&["brief", "a2", "--paths", "src/ui/a.txt"]).code, 0);

    let r = Repo::with(&BLUEPRINT.replacen("contract: gdd/1\n", "contract: gdd/1\nparallel: 2\n", 1));
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/a.txt"]).code, 0);
    let next = r.gdd(&["next"]);
    assert!(next.has("room for 1 more change at once: 1 open"), "{}", next.out);
    // A shared estimate is shown, and the cap still controls admission.
    let preview = r.gdd(&["color", "--paths", "src/ui/a.txt"]);
    assert!(preview.has("it shares src/ui/a.txt with the open change g1"), "{}", preview.out);
    let shared = r.gdd(&["brief", "g2", "--paths", "src/ui/a.txt"]);
    assert_eq!(shared.code, 0, "{}", shared.out);
    let full = r.gdd(&["brief", "g4", "--paths", "src/ui/c.txt"]);
    assert_eq!(full.facts["refused"], "parallel-full", "{}", full.out);
    // Waiting for room, tried again, is no question for the person: the change waits.
    assert_eq!(r.gdd(&["brief", "g4", "--paths", "src/ui/c.txt"]).facts["refused"], "parallel-full");
    let project = r.gdd(&["next"]);
    assert!(project.has("no room for another change: 2 open"), "{}", project.out);
    assert!(!project.has("refused twice"), "{}", project.out);
    let waits = r.gdd(&["next", "g4"]);
    assert_eq!(waits.facts["state"]["next"]["step"], "wait", "{}", waits.out);
    // An open change's own preview says nothing about waiting for itself.
    assert!(!r.gdd(&["color", "g1", "--paths", "src/ui/a.txt"]).has("it shares"));
    // A folder collides with a file a change plans inside it, even one that doesn't exist yet.
    let folder = r.gdd(&["color", "--paths", "src/ui"]);
    assert!(folder.has("it shares src/ui with the open change g1"), "{}", folder.out);
    // A change the person dropped makes room, and what waited for it can start.
    assert_eq!(r.gdd(&["brief", "g1", "--stop", "They dropped it"]).code, 0);
    let after = r.gdd(&["brief", "g4", "--paths", "src/ui/c.txt"]);
    assert_eq!(after.code, 0, "{}", after.out);
    // Taking the dropped change up again goes through the same hold.
    let again = r.gdd(&["brief", "g1", "--paths", "src/ui/a.txt"]);
    assert_eq!(again.facts["refused"], "parallel-full", "{}", again.out);

    // A parallel that is no whole number from 1 on is a problem of the blueprint.
    let bad = Repo::with(&BLUEPRINT.replacen("contract: gdd/1\n", "contract: gdd/1\nparallel: 0\n", 1));
    assert!(bad.gdd(&["next"]).has("parallel is not a whole number of changes from 1 on"));
}

#[test]
fn the_metrics_count_the_brief_approvals_that_brought_a_correction() {
    let r = Repo::new();
    let approve = |id: &str| {
        let a = r.gdd(&[
            "approve",
            id,
            "--of",
            "brief",
            "--who",
            "Person",
            "--where",
            "conversation",
            &format!("gdd/briefs/{id}.md"),
            &format!("features/{id}.feature"),
        ]);
        assert_eq!(a.code, 0, "{}", a.out);
    };
    let ask = |id: &str| assert_eq!(r.gdd(&["ask", id, "--of", "brief", "Shall I build it?"]).code, 0);
    // The person corrects the first brief, and approves its second version.
    yellow_brief(&r, "y8", "src/core/app.txt");
    ask("y8");
    assert_eq!(r.gdd(&["answer", "y8", "It should say fine"]).code, 0);
    r.write("features/y8.feature", &ok_feature("y8").replace("says ok", "says fine"));
    let files = ["gdd/briefs/y8.md", "features/y8.feature"];
    assert_eq!(r.gdd(&[&["seal", "y8"][..], &files].concat()).code, 0);
    let again = r.gdd(&[&["brief", "y8"][..], &files, &["--paths", "src/core/app.txt"]].concat());
    assert_eq!(again.code, 0, "{}", again.out);
    ask("y8");
    approve("y8");
    // The second is approved as it came, and the third was never asked.
    yellow_brief(&r, "y9", "src/core/two.txt");
    ask("y9");
    approve("y9");
    yellow_brief(&r, "y10", "src/core/three.txt");
    // A stop only ends the question: taken up again as it was and approved, nothing was corrected.
    yellow_brief(&r, "y11", "src/core/four.txt");
    ask("y11");
    assert_eq!(r.gdd(&["brief", "y11", "--stop", "Later, they said"]).code, 0);
    let files = ["gdd/briefs/y11.md", "features/y11.feature"];
    let up = r.gdd(&[&["brief", "y11"][..], &files, &["--paths", "src/core/four.txt"]].concat());
    assert_eq!(up.code, 0, "{}", up.out);
    approve("y11");
    let m = r.gdd(&["metrics", "--all", "--format", "json"]);
    let all: serde_json::Value = serde_json::from_str(&m.out).unwrap();
    let rows = all["tables"]["changes"].as_array().unwrap().clone();
    let of = |id: &str| rows.iter().find(|c| c["change"] == id).unwrap()["brief_corrections"].clone();
    let none = serde_json::Value::Null;
    assert_eq!((of("y8"), of("y9"), of("y10")), (serde_json::json!(1), serde_json::json!(0), none));
    assert_eq!(of("y11"), serde_json::json!(0));
    let s = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(s.has("briefs whose approval brought a correction: yellow 1 of 3"), "{}", s.out);
}

/// A change cut where its builder stopped on what it learned (decision 139): a new version leaves
/// the scenario out, the checks role takes its test out of the seal, and what was built for the
/// rest gets through its gates, with no word of the test that left.
#[test]
fn a_change_cut_where_its_builder_stopped_ships_without_the_scenario_it_learned_about() {
    let r = Repo::new();
    let two = "Feature: Ok\n  Rule: The app reports its status\n    @brief:cut @id:cut-1\n    Scenario: It says ok\n      Given the app\n      When I read its status\n      Then it says ok\n  Rule: The app reports its age\n    @brief:cut @id:cut-2\n    Scenario: It says how old it is\n      Given the app\n      When I read its age\n      Then it says 3 years\n";
    yellow_brief(&r, "cut", "src/core/app.txt");
    r.write("features/cut.feature", two);
    let brief = "gdd/briefs/cut.md";
    let text = r.read(brief).replace("scenarios: [cut-1]", "scenarios: [cut-1, cut-2]");
    r.write(brief, &text);
    assert_eq!(r.gdd(&["seal", "cut", brief, "features/cut.feature"]).code, 0);
    let b = r.gdd(&["brief", "cut", brief, "features/cut.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    approved(&r, "cut");
    r.commit_on(
        "gdd-seal/cut",
        None,
        &[
            ("tests/run.sh", "sh tests/cut-1.sh && sh tests/cut-2.sh\n"),
            ("tests/cut-1.sh", "grep -q ok src/core/app.txt # gdd:cut-1\n"),
            ("tests/cut-2.sh", "grep -q years src/core/app.txt # gdd:cut-2\n"),
        ],
        "Seal",
    );
    let proofs = serde_json::json!([
        {"check": "tests", "scenario":"cut-1","example":"tests/cut-1.sh:1", "test": "gdd:cut-1 it says ok", "wrong": "says nothing", "case": "rejects",
         "command": "sh tests/cut-1.sh", "exit": 1, "tail": "no ok"},
        {"check": "tests", "scenario":"cut-2","example":"tests/cut-2.sh:1", "test": "gdd:cut-2 it says its age", "wrong": "says nothing", "case": "rejects",
         "command": "sh tests/cut-2.sh", "exit": 1, "tail": "no years"},
    ]);
    let both = report_text("gdd-checks", "sealed", &format!("```json\n{proofs}\n```"));
    let c = r.report("cut", "checks", &both, &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let start = r.git(&["rev-parse", "gdd-seal/cut"]);
    r.commit_on("work/cut", Some(&start), &[("src/core/app.txt", "it says ok\n")], "Round 1");
    let says = report_text("gdd-build", "stopped", "CANNOT: the app keeps no date it was made on, so it can't say its age (@id:cut-2)");
    let stop = r.report("cut", "build", &says, &[]);
    assert_eq!(stop.code, 0, "{}", stop.out);
    // The person takes the cut: the new version keeps the status and leaves the age for later.
    let backlog = r.gdd(&["backlog", "add", "app-age", "--what", "The app says how old it is, once it keeps the date it was made on", "--color", "yellow"]);
    assert_eq!(backlog.code, 0, "{}", backlog.out);
    r.write("features/cut.feature", &ok_feature("cut"));
    r.write(brief, &r.read(brief).replace("scenarios: [cut-1, cut-2]", "scenarios: [cut-1]"));
    new_version(&r, "cut", &[brief, "features/cut.feature"], &["--paths", "src/core/app.txt"]);
    approved(&r, "cut");
    assert_eq!(r.gdd(&["next", "cut"]).facts["state"]["next"]["step"], "checks");
    // The checks role takes the test of the scenario that left out of the seal.
    let dir = r.dir.path().join("seal-cut");
    let path = dir.to_str().unwrap();
    r.git(&["worktree", "add", "-q", path, "gdd-seal/cut"]);
    git(&dir, &["rm", "-q", "tests/cut-2.sh"]);
    std::fs::write(dir.join("tests/run.sh"), "sh tests/cut-1.sh\n").unwrap();
    git(&dir, &["commit", "-qam", "The age waits for its own change"]);
    r.git(&["worktree", "remove", path]);
    assert_eq!(r.report("cut", "checks", &fixture_proofs(&["tests"], Some(("cut-1","tests/cut-1.sh:1"))), &[]).code, 0);
    merge_corrected_seal(&r, "cut");
    let built = r.report("cut", "build", &build_report(""), &[]);
    assert_eq!(built.facts["next"], "gates", "{}", built.out);
    let gates = r.gdd(&["gates", "cut"]);
    assert_eq!(gates.facts["next"], "review", "{}", gates.out);
    let review = r.gdd(&["launch", "cut", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert!(!prompt.contains("cut-2"), "{prompt}");
}

/// A color the first yes left provisional is asked when its first change comes (decision 141):
/// `gdd color` and `gdd next` say so, its brief waits with no question counted, and once the
/// person decided and the blueprint says it, the brief goes.
#[test]
fn a_provisional_color_waits_for_the_person_before_its_first_brief() {
    let r = Repo::with(&BLUEPRINT.replace("limits:\n  lines_per_change", "provisional: [yellow]\nlimits:\n  lines_per_change"));
    let all = r.gdd(&["next"]);
    assert!(all.has("still the template's proposal for yellow"), "{}", all.out);
    let c = r.gdd(&["color", "y1", "--paths", "src/core/app.txt"]);
    assert_eq!(c.facts["provisional"], true, "{}", c.out);
    assert!(c.has("gdd ask blueprint --of blueprint"), "{}", c.out);
    r.write("gdd/briefs/y1.md", "---\ncontract: gdd/1\nid: y1\nversion: 1\ncolor: yellow\nscenarios: [y1-1]\n---\n\n# Ok\n");
    r.write("features/y1.feature", &ok_feature("y1"));
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/y1.feature"]).code, 0);
    for _ in 0..2 {
        let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt"]);
        assert_eq!(b.facts["refused"], "provisional", "{}", b.out);
        assert!(b.has("references/provisional.md"), "{}", b.out);
    }
    assert!(r.log_lines("y1").iter().all(|v| v["step"] != "brief"), "only its seal is logged");
    assert!(!r.gdd(&["next", "y1"]).has("gdd ask y1"));
    // A green change goes as before.
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    // An edit of the copy alone lifts nothing: the decision counts once it is on the main branch.
    r.write("gdd/blueprint.md", BLUEPRINT);
    let edited = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(edited.facts["refused"], "needs-approval", "{}", edited.out);
    // The person decided yellow, and the main branch no longer has it as provisional.
    r.commit("Yellow, as the person decided");
    r.approve_fixture_plan();
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert!(!r.gdd(&["next"]).has("template's proposal"));
}

/// A check that judges the change's own tests, such as one of planted faults, sends them back to
/// whoever wrote them when it fails, and never to the builder, who can't touch a sealed test
/// (decision 142).
#[test]
fn a_failing_check_of_planted_faults_goes_back_to_whoever_wrote_the_checks() {
    let bp = BLUEPRINT
        .replace(
            "  - id: review\n    type: reviewer\n",
            "  - id: mutants\n    type: machine\n    command: sh tests/mutants.sh\n    runs: before review\n    fails_to: checks\n  - id: review\n    type: reviewer\n",
        )
        .replace(
            "  yellow:\n    checks: [brief-approval, seal, tests, slow, review]",
            "  yellow:\n    checks: [brief-approval, seal, tests, slow, mutants, review]",
        );
    let r = Repo::with(&bp);
    r.write("tests/mutants.sh", "test -f tests/strong || { echo 'a mutant survived: the app may say anything'; exit 1; }\n");
    r.commit("A check of planted faults");
    checked(&r, "m1");
    let start = r.git(&["rev-parse", "gdd-seal/m1"]);
    r.commit_on("work/m1", Some(&start), &[("src/core/app.txt", "it says ok\n")], "Round 1");
    assert_eq!(r.report("m1", "build", &build_report(""), &[]).code, 0);
    let g = r.gdd(&["gates", "m1"]);
    assert!(g.has("goes back to whoever wrote them (checks)"), "{}", g.out);
    assert_eq!(r.log_lines("m1").last().unwrap()["fix_role"], "checks");
    let n = r.gdd(&["next", "m1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "checks", "{}", n.out);
    // The builder can't take it: the tests are what is weak.
    let early = r.report("m1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    let c = r.gdd(&["launch", "m1", "checks"]);
    let prompt = c.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("found what your sealed tests let through"), "{prompt}");
    assert!(prompt.contains("a mutant survived"), "{prompt}");
    // The checks role strengthens them, the builder merges the seal, and the gates pass.
    r.commit_on("gdd-seal/m1", None, &[("tests/strong", "the test now looks at what the app says\n")], "Stronger tests");
    let sealed = r.report("m1", "checks", &fixture_proofs(&["tests"], Some(("m1-1","tests/strong:1"))), &[]);
    assert_eq!(sealed.code, 0, "{}", sealed.out);
    merge_corrected_seal(&r, "m1");
    let merged = r.report("m1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(merged.facts["next"], "gates", "{}", merged.out);
    let again = r.gdd(&["gates", "m1"]);
    assert_eq!(again.facts["next"], "review", "{}", again.out);
    let m = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(m.has("changes the gates sent back to whoever wrote their checks: yellow 1"), "{}", m.out);
}

/// A check the blueprint has report runs and is written without stopping a change, and one that
/// passes and fails on the same commit goes into quarantine by the person's rule (decision 145).
#[test]
fn a_reporting_check_stops_nothing_and_a_flaky_one_goes_into_quarantine() {
    let place = tempfile::tempdir().unwrap();
    let counter = place.path().join("count");
    let flips = format!(
        "sh -c 'n=$(cat {c} 2>/dev/null || echo 0); n=$((n+1)); echo $n > {c}; [ $((n % 2)) -eq 0 ]'",
        c = counter.display()
    );
    let bp = BLUEPRINT
        .replace("    command: sh -c 'echo the slow check ran'\n", &format!("    command: \"{}\"\n", flips.replace('"', "\\\"")))
        .replace("context: []", "quarantine: 2\ncontext: []")
        .replace("      runs_before_review: 1\n", "      runs_before_review: 3\n");
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    // The first run fails on slow, and the same commit judged again passes it: flaky.
    let first = r.gdd(&["gates", "g1"]);
    assert_eq!(first.facts["passed"], false, "{}", first.out);
    let again = r.gdd(&["gates", "g1"]);
    assert_eq!(again.facts["passed"], true, "{}", again.out);
    assert!(again.has("slow passed and failed on the same commit"), "{}", again.out);
    assert!(again.has("for the next 2 changes"), "{}", again.out);
    assert_eq!(r.log_lines("g1").last().unwrap()["flaky"], serde_json::json!(["slow"]));
    assert!(r.read("gdd/backlog.md").contains("| adjust-flaky-slow |"));
    // Red doesn't ask for slow here, so retiring it is proposed with no reserve.
    assert!(r.read("gdd/backlog.md").contains("or propose retiring it | "));
    // The change whose gates found it gets no quarantine of its own: slow still blocks it.
    let third = r.gdd(&["gates", "g1"]);
    assert_eq!(third.facts["passed"], false, "{}", third.out);
    // The next change: slow fails again, and in quarantine it only reports.
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/other.txt"]).code, 0);
    r.commit_on("work/g2", Some("main"), &[("src/ui/other.txt", "another page\n")], "Build");
    assert_eq!(r.report("g2", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    std::fs::write(&counter, "4\n").unwrap();
    let g2 = r.gdd(&["gates", "g2"]);
    assert_eq!(g2.facts["passed"], true, "{}", g2.out);
    let slow = r.log_lines("g2").last().unwrap()["gates"].as_array().unwrap().iter().find(|g| g["gate"] == "slow").cloned().unwrap();
    assert_eq!((slow["result"].clone(), slow["reports"].clone()), (serde_json::json!("reported"), serde_json::json!(true)));
    // Nobody counts it as a failure: the gates passed at the first try and no round was spent.
    let limits = r.gdd(&["limits", "g2"]);
    assert_eq!(limits.code, 0, "{}", limits.out);
}

/// A flaky check red asks for still gets its item, and what it proposes is never a weaker red.
#[test]
fn a_flaky_check_red_asks_for_is_never_proposed_for_retiring_on_red() {
    let place = tempfile::tempdir().unwrap();
    let counter = place.path().join("count");
    let flips = format!(
        "sh -c 'n=$(cat {c} 2>/dev/null || echo 0); n=$((n+1)); echo $n > {c}; [ $((n % 2)) -eq 0 ]'",
        c = counter.display()
    );
    let bp = BLUEPRINT
        .replace("    command: sh -c 'echo the slow check ran'\n", &format!("    command: \"{}\"\n", flips.replace('"', "\\\"")))
        .replace("checks: [brief-approval, seal, tests, review, person-review]", "checks: [brief-approval, seal, tests, slow, review, person-review]")
        .replace("      runs_before_review: 1\n", "      runs_before_review: 3\n");
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["passed"], false);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["passed"], true);
    let backlog = r.read("gdd/backlog.md");
    assert!(
        backlog.contains("Find why its answer changes, or propose retiring it on the colors below red, never on red | "),
        "{backlog}"
    );
}

#[test]
fn a_check_the_blueprint_has_report_fails_without_stopping_the_change() {
    let bp = BLUEPRINT.replace(
        "    command: sh -c 'echo the slow check ran'\n    runs: before review\n",
        "    command: sh -c 'echo it found something; exit 1'\n    runs: before review\n    state: reports\n",
    );
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["passed"], true, "{}", g.out);
    assert_eq!(g.facts["next"], "review", "{}", g.out);
    let slow = r.log_lines("g1").last().unwrap()["gates"].as_array().unwrap().iter().find(|g| g["gate"] == "slow").cloned().unwrap();
    assert_eq!(slow["reports"], true);
    assert_eq!(slow["result"], "reported");
    assert_eq!(r.gdd(&["limits", "g1"]).code, 0, "a reported failure spends no round");
    // The reviewer gets what it found as a map, never as findings.
    let review = r.gdd(&["launch", "g1", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("These gates only report"), "{prompt}");
    assert!(prompt.contains("it found something"), "{prompt}");
}

/// A reporting check reaches the reviewer when it passes too, with more than the five lines kept
/// of the others: mutation that exits 0 printed its survivors above its last five (decision 150).
#[test]
fn a_reporting_check_that_passes_still_reaches_the_reviewer() {
    let bp = BLUEPRINT.replace(
        "    command: sh -c 'echo the slow check ran'\n    runs: before review\n",
        "    command: sh -c 'echo survived at line 3; for i in 1 2 3 4 5 6 7 8 9 10; do echo row $i; done'\n    runs: before review\n    state: reports\n",
    );
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["next"], "review", "{}", g.out);
    let review = r.gdd(&["launch", "g1", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("- slow, exit 0:"), "{prompt}");
    assert!(prompt.contains("survived at line 3"), "{prompt}");
    assert!(prompt.contains("row 10"), "{prompt}");
}

/// A correction confined to the sealed tests, on the product the review judged: the layer merges the
/// seal into the branch with no builder, and the gates leave out what only reports, whose earlier map
/// the reviewer gets (decisions 153 and 154).
#[test]
fn a_tests_only_correction_is_merged_by_the_layer_and_keeps_the_earlier_map() {
    let bp = BLUEPRINT.replace(
        "    command: sh -c 'echo the slow check ran'\n    runs: before review\n    when: [':(glob)src/ui/**']\n",
        "    command: sh -c 'echo survived at line 3'\n    runs: before review\n    when: [':(glob)src/**']\n    state: reports\n",
    );
    let r = Repo::with(&bp);
    gated_change(&r, "lay", "");
    let mapped = r.log_lines("lay").len();
    return_test(&r, "lay");
    r.commit_on("gdd-seal/lay", None, &[("tests/lay.sh", "test -s src/core/app.txt")], "Correct the test");
    let sealed = r.report("lay", "checks", &sealed_case("lay"), &[]);
    assert_eq!(sealed.facts["next"], "build", "{}", sealed.out);
    let before = r.git(&["rev-parse", "work/lay"]);
    let launch = r.gdd(&["launch", "lay", "build"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    assert!(launch.has("No builder runs: gdd gates lay"), "{}", launch.out);
    assert_eq!(r.git(&["rev-parse", "work/lay^1"]), before);
    assert_eq!(r.git(&["rev-parse", "work/lay^2"]), r.git(&["rev-parse", "gdd-seal/lay"]));
    let step = r.log_lines("lay").last().unwrap().clone();
    assert_eq!((&step["step"], &step["seal_only"], &step["by"]), (&serde_json::json!("build"), &serde_json::json!(true), &serde_json::json!("layer")));
    assert_eq!(r.gdd(&["limits", "lay"]).facts["caps"]["rounds"]["used"], 0.0);
    let g = r.gdd(&["gates", "lay"]);
    assert_eq!(g.facts["next"], "review", "{}", g.out);
    let gates = r.log_lines("lay").last().unwrap().clone();
    assert!(!gates["gates"].to_string().contains("\"slow\""), "{gates}");
    assert!(gates["skipped"].to_string().contains(&format!("line {mapped} still maps it")), "{gates}");
    let review = r.gdd(&["launch", "lay", "review"]);
    let prompt = review.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains(&format!("- slow, at the gates of line {mapped}, before the tests were corrected")), "{prompt}");
    assert!(prompt.contains("survived at line 3"), "{prompt}");
    assert!(prompt.contains("Changed tests: tests/lay.sh."), "{prompt}");
    assert_eq!(r.gdd(&["verify", "lay"]).facts["errors"], 0);
}

/// A check that only reports and failed, or that never ran on the reviewed product, runs again on the
/// layer's merge: its output maps nothing of the product (decision 154). And a builder that comes back
/// after that merge hears that the layer moved its branch, and gets its own last attempt (decision 153).
#[test]
fn a_failed_map_runs_again_and_a_returning_builder_hears_of_the_merge() {
    let bp = BLUEPRINT.replace(
        "    command: sh -c 'echo the slow check ran'\n    runs: before review\n    when: [':(glob)src/ui/**']\n",
        "    command: sh -c 'echo the tool cannot run; exit 1'\n    runs: before review\n    when: [':(glob)src/**']\n    state: reports\n",
    ).replace("runs_before_review: 2", "runs_before_review: 5");
    let r = Repo::with(&bp);
    checked(&r, "redo");
    r.commit_on("work/redo", Some("gdd-seal/redo"), &[("src/core/app.txt", "ok")], "Build");
    let claim = serde_json::json!([{"check": "tests", "command": "sh tests/run.sh", "exit": 0, "tail": "the builder's own run"}]);
    let built = r.report("redo", "build", &format!("```json\n{claim}\n```\n{}", build_report("")), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    assert_eq!(r.gdd(&["gates", "redo"]).facts["next"], "review");
    return_test(&r, "redo");
    r.commit_on("gdd-seal/redo", None, &[("tests/redo.sh", "test -s src/core/app.txt")], "Correct the test");
    r.report("redo", "checks", &sealed_case("redo"), &[]);
    assert!(r.gdd(&["launch", "redo", "build"]).has("No builder runs"));
    let g = r.gdd(&["gates", "redo"]);
    assert_eq!(g.facts["next"], "review", "{}", g.out);
    let gates = r.log_lines("redo").last().unwrap().clone();
    assert!(gates["gates"].to_string().contains("\"slow\""), "it ran again: {gates}");
    let product = review_text("fix", "yellow", "f2 src/core/app.txt:1 wrong value | @id:redo-1");
    let fix = r.report("redo", "review", &product, &[]);
    assert_eq!(fix.facts["next"], "build", "{}", fix.out);
    let prompt = r.gdd(&["launch", "redo", "build"]).facts["prompt"].as_str().unwrap().to_string();
    assert!(prompt.contains("The layer merged the corrected seal into work/redo itself"), "{prompt}");
    assert!(prompt.contains("the builder's own run"), "{prompt}");
}

/// A worktree that has the branch checked out, clean, moves with the layer's merge: the builder finds
/// the corrected tests there if it comes back (decision 153).
#[test]
fn the_layer_moves_a_clean_worktree_with_its_merge() {
    let r = Repo::new();
    gated_change(&r, "wt", "");
    return_test(&r, "wt");
    r.commit_on("gdd-seal/wt", None, &[("tests/wt.sh", "test -s src/core/app.txt")], "Correct the test");
    r.report("wt", "checks", &sealed_case("wt"), &[]);
    let dir = r.dir.path().join("builder");
    r.git(&["worktree", "add", "-q", dir.to_str().unwrap(), "work/wt"]);
    let launch = r.gdd(&["launch", "wt", "build"]);
    assert!(launch.has("No builder runs"), "{}", launch.out);
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), r.git(&["rev-parse", "work/wt"]));
    assert_eq!(std::fs::read_to_string(dir.join("tests/wt.sh")).unwrap(), "test -s src/core/app.txt");
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
}

/// What a reporting check fails stops no later tier, and the seal never reports.
#[test]
fn a_reporting_check_that_fails_lets_the_later_tiers_run() {
    let bp = BLUEPRINT.replace(
        "    command: sh tests/run.sh
    runs: each round
",
        "    command: sh tests/run.sh
    runs: each round
  - id: lint
    type: machine
    command: sh -c 'echo a warning; exit 1'
    runs: each round
    state: reports
",
    ).replace("    checks: [seal, tests, slow, review]", "    checks: [seal, tests, lint, slow, review]");
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["passed"], true, "{}", g.out);
    let ran: Vec<String> = r.log_lines("g1").last().unwrap()["gates"].as_array().unwrap().iter().map(|g| g["gate"].as_str().unwrap().to_string()).collect();
    assert!(ran.contains(&"slow".to_string()), "the tier after it ran: {ran:?}");
    let sealed = gdd::blueprint::Blueprint::parse(&BLUEPRINT.replace("    runs: each round
  - id: tests", "    runs: each round
    state: reports
  - id: tests")).unwrap();
    assert!(sealed.problems().iter().any(|p| p.contains("the seal always blocks")), "{:?}", sealed.problems());
    assert!(!sealed.check("seal").unwrap().reports());
}

/// A change that brings a risk no gate covers waits for the gate it needs before its gates, and is
/// briefed and built meanwhile (decision 146).
#[test]
fn a_change_waits_for_the_gate_its_new_risk_needs() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["backlog", "add", "gates-core", "--setup", "--what", "The core's own gate, for the first data it stores", "--color", "yellow"]).code, 0);
    r.write("gdd/briefs/y1.md", "---\ncontract: gdd/1\nid: y1\nversion: 1\ncolor: yellow\nscenarios: [y1-1]\n---\n\n# Ok\n");
    r.write("features/y1.feature", &ok_feature("y1"));
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/y1.feature"]).code, 0);
    let wrong = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt", "--waits-for", "g1"]);
    assert_ne!(wrong.code, 0, "{}", wrong.out);
    assert!(wrong.has("--waits-for names a setup item"), "{}", wrong.out);
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt", "--waits-for", "gates-core"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert!(b.has("waits for gates-core before its gates"), "{}", b.out);
    approved(&r, "y1");
    r.commit_on("gdd-seal/y1", None, &[("tests/y1.sh", "true\n")], "Seal");
    assert_eq!(r.report("y1", "checks", &sealed_case("y1"), &[]).code, 0);
    let start = r.git(&["rev-parse", "gdd-seal/y1"]);
    r.commit_on("work/y1", Some(&start), &[("src/core/app.txt", "it says ok\n")], "Round 1");
    assert_eq!(r.report("y1", "build", &build_report(""), &[]).code, 0);
    for _ in 0..2 {
        let g = r.gdd(&["gates", "y1"]);
        assert_eq!(g.facts["refused"], "waits-for", "{}", g.out);
    }
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["command"], "gdd next gates-core", "{}", n.out);
    assert!(!n.has("gdd ask y1"), "{}", n.out);
    // A later version can take the wait back, and then nothing holds its gates.
    let r2 = Repo::new();
    assert_eq!(r2.gdd(&["backlog", "add", "gates-core", "--setup", "--what", "The core's own gate", "--color", "yellow"]).code, 0);
    yellow_brief(&r2, "y2", "src/core/app.txt");
    new_version(&r2, "y2", &["gdd/briefs/y2.md", "features/y2.feature"], &["--waits-for", "gates-core"]);
    assert_eq!(r2.log_lines("y2").iter().rev().find(|v| v["step"] == "brief").unwrap()["waits_for"], "gates-core");
    let brief = r2.read("gdd/briefs/y2.md").replace("version: 2", "version: 3");
    r2.write("gdd/briefs/y2.md", &brief);
    assert_eq!(r2.gdd(&["seal", "y2", "gdd/briefs/y2.md"]).code, 0);
    let back = r2.gdd(&["brief", "y2", "gdd/briefs/y2.md", "features/y2.feature", "--paths", "src/core/app.txt", "--waits-for", "none"]);
    assert_eq!(back.code, 0, "{}", back.out);
    assert!(r2.log_lines("y2").iter().rev().find(|v| v["step"] == "brief").unwrap()["waits_for"].is_null());
    // The gate holds: the change's gates run with it.
    let done = r.read("gdd/backlog.md").replace("| gates-core | The core's own gate, for the first data it stores | yellow | | | todo |", "| gates-core | The core's own gate, for the first data it stores | yellow | | | done |");
    assert!(done.contains("stores | yellow | | | done |"), "{done}");
    r.write("gdd/backlog.md", &done);
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(g.facts["next"], "review", "{}", g.out);
}

#[test]
fn a_session_observation_only_informs_metrics() {
    let r = Repo::with(&BLUEPRINT.replace("limits:\n  lines_per_change", "limits:\n  tokens_per_change: 100\n  lines_per_change"));
    assert_eq!(r.gdd(&["brief", "small", "--paths", "src/ui/page.txt"]).code, 0);
    let before = r.log_lines("small");
    r.write("observations.json", r#"{"changes":{"small":{"environment_tokens":500,"source":"session export"}}}"#);
    let file = r.path("observations.json");
    let metrics = r.gdd(&["metrics", "small", "--observations", file.to_str().unwrap(), "--summary"]);
    assert!(metrics.has("500 environment tokens"), "{}", metrics.out);
    let rejected = r.gdd(&["limits", "small", "--environment-tokens", "500", "--source", "session export"]);
    assert_eq!(rejected.code, 2, "{}", rejected.out);
    let remaining = r.gdd(&["limits", "small"]);
    assert_eq!(remaining.code, 0, "{}", remaining.out);
    assert_eq!(remaining.facts["caps"]["tokens"]["used"], 0.0);
    assert_eq!(r.log_lines("small"), before);
}

#[test]
fn verify_rejects_usage_as_an_unknown_event() {
    let r = Repo::new();
    let ask = r.gdd(&["ask", "small", "--of", "parts", "Should these ship together?"]);
    assert_eq!(ask.code, 0, "{}", ask.out);
    let unknown = serde_json::json!({"contract":"gdd/1", "brief":"small",
        "ts":"2000-01-01T00:00:00Z", "event":"usage", "arbitrary":"anything"});
    let path = "gdd/log/small.jsonl";
    r.write(path, &format!("{}{unknown}\n", r.read(path)));
    let checked = r.gdd(&["verify", "small"]);
    assert_eq!(checked.code, 1, "{}", checked.out);
    assert_eq!(checked.facts["errors"], 1, "{}", checked.out);
    assert!(checked.has("\"usage\" is not an event of the contract"), "{}", checked.out);
    assert!(checked.has("time-backwards"), "{}", checked.out);
}

/// A brief of y9 at `version`, listing `ids` as its scenarios.
fn y9_brief(version: u32, ids: &str) -> String {
    format!("---\ncontract: gdd/1\nid: y9\nversion: {version}\ncolor: yellow\nzones: [core]\ntouches:\n  - 'src/core/app.txt'\nscenarios: [{ids}]\nbacklog: y9\n---\n\n# A yellow change\n\n## Request\n\n\"Make it ok.\"\n\n## What changes\n\nThe app says ok.\n\n## What it won't do yet\n\nNothing else.\n\n## Undoing it\n\nUndo: Revert the merge commit.\n")
}

/// The scenarios of y9, each an id and what the app says.
fn y9_feature(scenarios: &[(&str, &str)]) -> String {
    let each = |(id, says): &(&str, &str)| {
        format!("    @brief:y9 @id:{id}\n    Scenario: It says {says}\n      Given the app\n      When I read its status\n      Then it says {says}\n")
    };
    format!("Feature: Ok\n  Rule: The app reports its status\n{}", scenarios.iter().map(each).collect::<String>())
}

/// A role launched for a new version of the brief hears what changed since the version it last
/// worked on: the scenarios added, changed and removed, and the diff of the brief's own files,
/// never its tests. In one night the orchestrator wrote that by hand fifteen times (decision 219).
#[test]
fn a_role_hears_what_changed_in_the_brief_since_its_last_version() {
    let r = Repo::new();
    let files = ["gdd/briefs/y9.md", "features/y9.feature"];
    r.write(files[0], &y9_brief(1, "y9-1, y9-3"));
    r.write(files[1], &y9_feature(&[("y9-1", "ok"), ("y9-3", "fine")]));
    assert_eq!(r.gdd(&["seal", "y9", files[0], files[1]]).code, 0);
    let b = r.gdd(&["brief", "y9", files[0], files[1], "--paths", "src/core/app.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    approved(&r, "y9");
    let first = r.gdd(&["launch", "y9", "checks"]);
    assert!(!first.has("What changed in the brief"), "{}", first.out);
    r.commit_on("gdd-seal/y9", None, &[("tests/y9.sh", "true\ntrue\n")], "Seal");
    let proof = |scenario: &str, line: u32| {
        serde_json::json!({"check":"tests","test":scenario,"wrong":"says nothing","case":"rejects","command":"sh tests/y9.sh","exit":1,"tail":"no","scenario":scenario,"example":format!("tests/y9.sh:{line}")})
    };
    let proofs = serde_json::json!([proof("y9-1", 1), proof("y9-3", 2)]);
    let sealed = report_text("gdd-checks", "sealed", &format!("```json\n{proofs}\n```"));
    let c = r.report("y9", "checks", &sealed, &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    // Version 2 changes y9-1, adds y9-2 and takes y9-3 out.
    r.write(files[0], &y9_brief(2, "y9-1, y9-2"));
    r.write(files[1], &y9_feature(&[("y9-1", "ok, plainly"), ("y9-2", "well")]));
    new_version(&r, "y9", &files, &[]);
    approved(&r, "y9");
    let again = r.gdd(&["launch", "y9", "checks"]);
    let prompt = again.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("What changed in the brief since version 1, the last one a checks role worked on:"), "{prompt}");
    assert!(prompt.contains("- scenarios added: y9-2\n- scenarios changed: y9-1\n- scenarios removed: y9-3"), "{prompt}");
    assert!(prompt.contains("+      Then it says well"), "{prompt}");
    assert!(prompt.contains("-version: 1\n+version: 2"), "{prompt}");
    assert!(!prompt.contains("diff --git a/tests/"), "{prompt}");
    // Its paths logged again, with no file and no seal, change nothing of what changed.
    assert_eq!(r.gdd(&["brief", "y9", "--paths", "src/core/app.txt"]).code, 0);
    let paths = r.gdd(&["launch", "y9", "checks"]);
    assert!(paths.has("- scenarios added: y9-2"), "{}", paths.out);
    // A log line a role forged gives no flag to git and no test to read: its seal isn't a commit,
    // and only the brief and its scenarios count as its files.
    let log = r.read("gdd/log/y9.jsonl");
    let seal = r.git(&["rev-parse", "gdd-seal/y9"]);
    let forged = log.replacen(&format!("\"seal\":\"{seal}\""), "\"seal\":\"--output=forged.txt\"", 1);
    r.write_as_it_is("gdd/log/y9.jsonl", &forged);
    let at = r.gdd(&["launch", "y9", "checks"]);
    assert!(!at.has("What changed in the brief"), "{}", at.out);
    assert!(!r.path("forged.txt").exists());
    let lines: Vec<String> = log.lines().map(|line| {
        let mut v: serde_json::Value = serde_json::from_str(line).unwrap();
        if v["step"] == "brief" && v["files"].is_object() {
            v["files"]["tests/y9.sh"] = serde_json::json!("0000000000000000000000000000000000000000");
        }
        v.to_string()
    }).collect();
    r.write_as_it_is("gdd/log/y9.jsonl", &format!("{}\n", lines.join("\n")));
    let tests = r.gdd(&["launch", "y9", "checks"]);
    assert!(tests.has("- scenarios added: y9-2"), "{}", tests.out);
    assert!(!tests.has("tests/y9.sh b/tests/y9.sh"), "{}", tests.out);
}

/// A diff too long to read in a prompt gives the scenarios and the command that shows it.
#[test]
fn a_long_change_to_the_brief_gives_its_ids_and_a_pointer() {
    let r = Repo::new();
    checked(&r, "yl");
    let brief = "gdd/briefs/yl.md";
    let long: String = (1..=400).map(|n| format!("A line of prose, number {n}.\n")).collect();
    r.write(brief, &format!("{}\n{long}", r.read(brief)));
    new_version(&r, "yl", &[brief, "features/yl.feature"], &[]);
    let again = r.gdd(&["launch", "yl", "checks"]);
    let prompt = again.facts["prompt"].as_str().unwrap_or_else(|| panic!("{}", again.out));
    assert!(prompt.contains("- no scenario was added, changed or removed"), "{prompt}");
    assert!(prompt.contains("Its diff is too long to give here: git diff "), "{prompt}");
    assert!(!prompt.contains("number 200"), "{prompt}");
}

/// The report of a role that worked in a clone of its own names it, and the layer brings back
/// the role's branch from there, fast-forward only and nothing else: in one night Codex's sandbox
/// kept the role from fetching it into the project, and the orchestrator copied files by hand
/// (decision 220).
#[test]
fn the_layer_brings_a_builders_branch_back_from_its_clone() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "l1", "--paths", "src/ui/page.txt"]).code, 0);
    let clone = r.dir.path().join("clone-l1");
    git(r.dir.path(), &["clone", "-q", r.root.to_str().unwrap(), clone.to_str().unwrap()]);
    git(&clone, &["checkout", "-q", "-b", "work/l1"]);
    std::fs::write(clone.join("src/ui/page.txt"), "built\n").unwrap();
    git(&clone, &["commit", "-qam", "Build"]);
    let head = git(&clone, &["rev-parse", "HEAD"]);
    // What else the clone holds stays there.
    git(&clone, &["branch", "other"]);
    git(&clone, &["tag", "a-tag"]);
    let said = format!("caught: none\nclone: {}", clone.display());
    let b = r.report("l1", "build", &report_block("gdd-build", "done").replace("caught: none", &said), &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.git(&["rev-parse", "work/l1"]), head);
    assert!(!git_ok(&r.root, &["rev-parse", "--verify", "-q", "refs/heads/other"]));
    assert!(!git_ok(&r.root, &["rev-parse", "--verify", "-q", "refs/tags/a-tag"]));
}

/// A checks role launched by hand in a clone: `--from` names it, and the seal comes back.
#[test]
fn the_layer_brings_the_seal_back_from_the_clone_a_report_names() {
    let r = Repo::new();
    yellow_brief(&r, "yc", "src/core/app.txt");
    approved(&r, "yc");
    let clone = r.dir.path().join("clone-yc");
    git(r.dir.path(), &["clone", "-q", r.root.to_str().unwrap(), clone.to_str().unwrap()]);
    git(&clone, &["checkout", "-q", "-b", "gdd-seal/yc", "origin/gdd-seal/yc"]);
    std::fs::create_dir_all(clone.join("tests")).unwrap();
    std::fs::write(clone.join("tests/yc.sh"), "true\n").unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "Seal the test"]);
    let tip = git(&clone, &["rev-parse", "HEAD"]);
    let c = r.report("yc", "checks", &sealed_case("yc"), &["--from", clone.to_str().unwrap()]);
    assert_eq!(c.code, 0, "{}", c.out);
    assert_eq!(r.git(&["rev-parse", "gdd-seal/yc"]), tip);
}

/// The copy a stopped checks role left, with the seal still checked out, doesn't keep the next
/// round's seal from coming back from its clone: git refuses to fetch into a branch a worktree holds.
#[test]
fn a_seal_comes_back_from_a_clone_past_a_stopped_roles_copy() {
    let r = Repo::new();
    yellow_brief(&r, "yc", "src/core/app.txt");
    approved(&r, "yc");
    let copy = r.root.join(".gdd/copies/yc-checks-1");
    r.git(&["worktree", "add", "-q", copy.to_str().unwrap(), "gdd-seal/yc"]);
    let clone = r.dir.path().join("clone-yc");
    git(r.dir.path(), &["clone", "-q", r.root.to_str().unwrap(), clone.to_str().unwrap()]);
    git(&clone, &["checkout", "-q", "-b", "gdd-seal/yc", "origin/gdd-seal/yc"]);
    std::fs::create_dir_all(clone.join("tests")).unwrap();
    std::fs::write(clone.join("tests/yc.sh"), "true\n").unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "Seal the test"]);
    let tip = git(&clone, &["rev-parse", "HEAD"]);
    let c = r.report("yc", "checks", &sealed_case("yc"), &["--from", clone.to_str().unwrap()]);
    assert_eq!(c.code, 0, "{}", c.out);
    assert_eq!(r.git(&["rev-parse", "gdd-seal/yc"]), tip);
    assert_eq!(git(&copy, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD", "the copy is detached");
}

/// Each builder round makes its own copy with the change's branch checked out, and git won't check
/// out a branch twice: the second round of one run worked in a clone, and the layer couldn't bring
/// the branch back while the first round's copy held it. Before a new round, the copy of an earlier
/// round that is over lets the branch go.
#[test]
fn a_new_round_has_the_branch_an_earlier_rounds_copy_held() {
    let r = Repo::new();
    r.write("tests/run.sh", "echo 'app output was empty'; exit 1\n");
    r.commit("A failing check");
    checked(&r, "yb");
    assert_eq!(r.gdd(&["launch", "yb", "build"]).code, 0);
    let first = r.root.join(".gdd/copies/yb-build-1");
    r.git(&["worktree", "add", "-q", "-b", "work/yb", first.to_str().unwrap(), "gdd-seal/yb"]);
    std::fs::write(first.join("src/core/app.txt"), "built\n").unwrap();
    git(&first, &["commit", "-qam", "Build"]);
    let b = r.report("yb", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.gdd(&["gates", "yb"]).code, 1);
    let next = r.gdd(&["launch", "yb", "build"]);
    assert_eq!(next.code, 0, "{}", next.out);
    assert!(next.has("detached the copy") && next.has("yb-build-1"), "{}", next.out);
    assert_eq!(git(&first, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
    let second = r.root.join(".gdd/copies/yb-build-2");
    r.git(&["worktree", "add", "-q", second.to_str().unwrap(), "work/yb"]);
}

/// A builder that made its copy and then worked in a clone has its branch brought back: the copy
/// is its own, and its report is the end of its launch.
#[test]
fn a_branch_comes_back_from_a_clone_past_the_rounds_own_copy() {
    let r = Repo::new();
    checked(&r, "yb");
    assert_eq!(r.gdd(&["launch", "yb", "build"]).code, 0);
    let copy = r.root.join(".gdd/copies/yb-build-1");
    r.git(&["worktree", "add", "-q", "-b", "work/yb", copy.to_str().unwrap(), "gdd-seal/yb"]);
    let clone = r.dir.path().join("clone-yb");
    git(r.dir.path(), &["clone", "-q", r.root.to_str().unwrap(), clone.to_str().unwrap()]);
    git(&clone, &["checkout", "-q", "-b", "work/yb", "origin/work/yb"]);
    std::fs::write(clone.join("src/core/app.txt"), "ok, built\n").unwrap();
    git(&clone, &["commit", "-qam", "Build"]);
    let head = git(&clone, &["rev-parse", "HEAD"]);
    let said = format!("caught: none\nclone: {}", clone.display());
    let b = r.report("yb", "build", &report_block("gdd-build", "done").replace("caught: none", &said), &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.git(&["rev-parse", "work/yb"]), head);
    assert_eq!(git(&copy, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
}

/// A role that stops before it commits in its clone has its stop read: a clone without its branch,
/// or with a tip the project's branch already holds, brings nothing back.
#[test]
fn a_stop_from_a_clone_with_nothing_new_is_read() {
    let r = Repo::new();
    checked(&r, "ys");
    let clone = r.dir.path().join("clone-ys");
    git(r.dir.path(), &["clone", "-q", r.root.to_str().unwrap(), clone.to_str().unwrap()]);
    let says = report_text("gdd-build", "stopped", "CANNOT: tests/ys.sh expects a word the brief never says")
        .replace("caught: none", &format!("caught: none\nclone: {}", clone.display()));
    let b = r.report("ys", "build", &says, &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    // A tip the project already holds: the clone took the project's branch and added nothing.
    let head = r.commit_on("work/ys", Some("gdd-seal/ys"), &[("src/core/app.txt", "ok, built\n")], "Build");
    git(&clone, &["fetch", "-q", "origin", "work/ys:work/ys"]);
    r.commit_on("work/ys", None, &[("src/core/app.txt", "ok, built again\n")], "Build on");
    let ahead = r.git(&["rev-parse", "work/ys"]);
    assert_ne!(ahead, head);
    let b = r.report("ys", "build", &says, &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.git(&["rev-parse", "work/ys"]), ahead);
}

/// A clone that isn't an absolute folder, or whose branch doesn't descend from the project's,
/// refuses the report, and nothing moves.
#[test]
fn a_clone_the_layer_cant_bring_back_from_refuses_the_report() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "l1", "--paths", "src/ui/page.txt"]).code, 0);
    let done = |clone: &str| report_block("gdd-build", "done").replace("caught: none", &format!("caught: none\nclone: {clone}"));
    for bad in ["relative/clone", "/no/such/clone", "-uhack"] {
        let b = r.report("l1", "build", &done(bad), &[]);
        assert_eq!(b.facts["refused"], "bad-clone", "{bad}: {}", b.out);
    }
    let head = r.commit_on("work/l1", Some("main"), &[("src/ui/page.txt", "one\n")], "Build");
    let clone = r.dir.path().join("clone-l1");
    git(r.dir.path(), &["clone", "-q", r.root.to_str().unwrap(), clone.to_str().unwrap()]);
    // The clone's work/l1 starts again from main, beside the project's.
    git(&clone, &["checkout", "-q", "-b", "work/l1", "origin/main"]);
    std::fs::write(clone.join("src/ui/page.txt"), "two\n").unwrap();
    git(&clone, &["commit", "-qam", "Another build"]);
    let b = r.report("l1", "build", &done(clone.to_str().unwrap()), &[]);
    assert_eq!(b.facts["refused"], "clone-fetch", "{}", b.out);
    assert!(b.has("instead: "), "{}", b.out);
    assert_eq!(r.git(&["rev-parse", "work/l1"]), head);
}
