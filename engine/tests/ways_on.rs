//! Every state a log stops in names a way on, and following it moves the work: a setup log's
//! fix round after its trial's stop, a spent cap the person can give room to, a seal touched and
//! told, checks that stopped twice, a builder's CANNOT, a dropped change. And only
//! `standing-checks` comes before every change.

mod common;
use common::*;
use serde_json::json;
use std::process::Command;

fn next_of(r: &Repo, id: &str) -> Run {
    r.gdd(&["next", id])
}

fn step_of(n: &Run) -> String {
    n.facts["state"]["next"]["step"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn blocked_of(n: &Run) -> String {
    n.facts["state"]["next"]["blocked"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn command_of(n: &Run) -> String {
    n.facts["state"]["next"]["command"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

/// The checks role sets up a check on `gdd-seal/<id>` (cut from main the first time) and reports.
fn set_up(r: &Repo, id: &str, file: &str, body: &str) {
    let seal = format!("gdd-seal/{id}");
    if git_ok(
        &r.root,
        &["rev-parse", "--verify", "-q", &format!("refs/heads/{seal}")],
    ) {
        r.commit_on(&seal, None, &[(file, body)], "Fix the checks");
    } else {
        let main = r.git(&["rev-parse", "main"]);
        r.commit_on(&seal, Some(&main), &[(file, body)], "Set them up");
    }
    let report = match id.strip_prefix("standing-checks-") {
        Some(check) => sealed_report(&[check]),
        None => sealed_report(&["seal", "tests", "slow"]),
    };
    let c = r.report(id, "checks", &report, &[]);
    assert_eq!(c.code, 0, "{}", c.out);
}

fn cannot(r: &Repo, id: &str, step: &str, skill: &str) -> Run {
    r.report(
        id,
        step,
        &report_text(
            skill,
            "stopped",
            "CANNOT: tests/helper.sh, which it needs, isn't there\nThe person decides.",
        ),
        &[],
    )
}

// ----- 1. a setup log's trial that said stop gets a fix round -----

#[test]
fn a_setup_log_gets_a_fix_round_after_its_trials_stop() {
    let r = Repo::new();
    let id = "standing-checks";
    set_up(&r, id, "tests/standing.sh", "true\n");
    assert_eq!(step_of(&next_of(&r, id)), "review");
    let rv = r.report(
        id,
        "review",
        &report_text(
            "gdd-review",
            "stop",
            "stop\nCOLOR: yellow\nf1 tests/standing.sh:1 it passes whatever the code does",
        ),
        &[],
    );
    assert_eq!(rv.code, 0, "{}", rv.out);
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "review-stop", "{}", n.out);
    assert!(
        command_of(&n).starts_with(&format!("gdd ask {id} --of stop")),
        "{}",
        n.out
    );
    // A stop is never waived: a waiver of the review is refused, and nothing changes.
    let w = r.gdd(&[
        "waiver",
        id,
        "--who",
        "Person",
        "--check",
        "review",
        "--why",
        "ship it anyway",
        "--backlog",
        "retry-checks",
    ]);
    assert_eq!(w.facts["refused"], "out-of-order", "{}", w.out);
    assert_eq!(blocked_of(&next_of(&r, id)), "review-stop");
    // Told, and answered: a fix round, within the room the caps give.
    r.gdd(&[
        "ask",
        id,
        "--of",
        "stop",
        "The scan passes anything: fix it?",
    ]);
    r.gdd(&["answer", id, "yes, fix it"]);
    let n = next_of(&r, id);
    assert_eq!(step_of(&n), "checks", "{}", n.out);
    assert_eq!(command_of(&n), format!("gdd launch {id} checks"));
    assert!(n.has("a fix round after the trial's stop"), "{}", n.out);
    assert_eq!(n.code, 0, "{}", n.out);
    // The checks role is told what the trial found and what the person answered.
    let l = r.gdd(&["launch", id, "checks"]);
    assert_eq!(l.code, 0, "{}", l.out);
    let prompt = l.facts["prompt"].as_str().unwrap();
    assert_eq!(
        prompt.matches("it passes whatever the code does").count(),
        1,
        "{prompt}"
    );
    assert!(prompt.contains(&format!(
        "Current seal tip: {}",
        r.git(&["rev-parse", "gdd-seal/standing-checks"])
    )));
    assert!(prompt.contains("yes, fix it"), "{prompt}");
    assert!(prompt.contains("on top of its tip"), "{prompt}");
    // Until a new trial passes, it doesn't ship.
    let early = r.gdd(&["ship", id, "--bookkeeping"]);
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    set_up(&r, id, "tests/standing.sh", "grep -q ok src/core/app.txt\n");
    assert_eq!(step_of(&next_of(&r, id)), "review");
    let rv = r.report(
        id,
        "review",
        &r.review_pass(
            id,
            "yellow",
            "It rejects a broken app and passes the real one.",
        ),
        &[],
    );
    assert_eq!(rv.code, 0, "{}", rv.out);
    assert_eq!(step_of(&next_of(&r, id)), "ship");
    let bk = r.gdd(&["ship", id, "--bookkeeping"]);
    assert_eq!(bk.code, 0, "{}", bk.out);
    assert!(git_ok(
        &r.root,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.com",
            "merge",
            "-q",
            "--no-ff",
            "--no-edit",
            "gdd-seal/standing-checks"
        ]
    ));
    let d = r.gdd(&["ship", id, "--done", "main"]);
    assert_eq!(d.code, 0, "{}", d.out);
    assert_eq!(step_of(&next_of(&r, id)), "done");
    assert_eq!(r.gdd(&["next"]).facts["standing_checks"], "done");
    let v = r.gdd(&["verify", "--all"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

// ----- 2. a spent cap names the question to the person -----

#[test]
fn a_spent_cap_on_the_standing_checks_asks_the_person_at_once() {
    let bp = BLUEPRINT.replace(
        "  lines_per_change: 400\n",
        "  lines_per_change: 400\n  rounds_per_change: 1\n",
    );
    let r = Repo::with(&bp);
    let id = "standing-checks";
    for _ in 0..2 {
        let c = cannot(&r, id, "checks", "gdd-checks");
        assert_eq!(c.code, 0, "{}", c.out);
    }
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "cap-spent", "{}", n.out);
    assert!(
        n.has("Every change waits for the standing checks"),
        "{}",
        n.out
    );
    let ask = command_of(&n);
    assert!(
        ask.starts_with(&format!("gdd ask {id} --of waiver ")),
        "{ask}"
    );
    assert!(
        ask.contains("rounds: 1 of 1 used")
            && !ask.contains("leave it for later")
            && ask.contains("one more attempt?"),
        "{ask}"
    );
    assert!(
        n.has(&format!(
            "gdd waiver {id} --who <person> --check rounds_per_change --why \"<their words>\" --backlog <item> --limit rounds_per_change --to 2"
        )),
        "{}",
        n.out
    );
    // A launch says the same.
    let l = r.gdd(&["launch", id, "checks"]);
    assert_eq!(l.facts["refused"], "cap-spent", "{}", l.out);
    assert!(l.has(&ask), "{}", l.out);
    // After the person chooses the extra try, the waiver raises the cap and it goes on.
    let asked = r.named(&ask);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(
        asked.facts["then"]
            .as_str()
            .unwrap()
            .starts_with("If they agree to the extra attempt: gdd waiver")
    );
    let yes = r.gdd(&["answer", id, "Yes"]);
    assert_ne!(yes.code, 0, "{}", yes.out);
    assert!(yes.has("gdd waiver standing-checks"));
    assert_eq!(step_of(&next_of(&r, id)), "wait");
    let w = r.gdd(&[
        "waiver",
        id,
        "--who",
        "Person",
        "--check",
        "rounds_per_change",
        "--why",
        "Yes",
        "--backlog",
        "retry-checks",
        "--limit",
        "rounds_per_change",
        "--to",
        "2",
    ]);
    assert_eq!(w.code, 0, "{}", w.out);
    let n = next_of(&r, id);
    assert_eq!(step_of(&n), "checks", "{}", n.out);
    assert_eq!(command_of(&n), format!("gdd launch {id} checks"));
}

#[test]
fn deferred_standing_checks_name_how_to_resume() {
    let bp = BLUEPRINT.replace(
        "  lines_per_change: 400",
        "  lines_per_change: 400\n  rounds_per_change: 1",
    );
    let r = Repo::with(&bp);
    let id = "standing-checks";
    for _ in 0..2 {
        assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    }
    let ask = command_of(&next_of(&r, id));
    assert_eq!(r.named(&ask).code, 0);
    let answer = r.gdd(&["answer", id, "Leave it for later"]);
    let resume = command_of(&next_of(&r, id));
    assert_eq!(answer.facts["next_command"], resume);
    assert!(
        resume.starts_with("gdd ask standing-checks --of waiver"),
        "{resume}"
    );
    assert_eq!(r.named(&resume).facts["next"], "wait");
}

#[test]
fn an_open_brief_ask_names_the_approval_message() {
    let r = Repo::new();
    yellow_brief(&r, "yes", "src/core/app.txt");
    assert_eq!(r.gdd(&["ask", "yes", "--of", "brief", "Approve?"]).code, 0);
    let next = next_of(&r, "yes");
    assert!(next.has("To ask again, write the approval message to a file, telling the person each of these lines"), "{}", next.out);
    assert!(next.has("run: gdd ask yes --of brief \"<the question, in a line>\" --message .gdd/approval.txt; then, when they answer: gdd approve yes --of brief"), "{}", next.out);
    assert_eq!(step_of(&next), "wait");
}

#[test]
fn a_spent_cap_on_a_change_says_more_room_is_the_persons_to_give() {
    let bp = BLUEPRINT.replace(
        "      rounds_per_change: 1\n      fix_rounds_per_gate: 1\n",
        "      rounds_per_change: 1\n      fix_rounds_per_gate: 3\n",
    );
    let r = Repo::with(&bp);
    let id = "c9";
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    let base = r.git(&["rev-parse", "main"]);
    for (i, body) in ["bad\n", "still bad\n"].iter().enumerate() {
        r.commit_on(
            &format!("work/{id}"),
            (i == 0).then_some(base.as_str()),
            &[("src/core/app.txt", body)],
            "Build",
        );
        r.report(id, "build", &report_block("gdd-build", "done"), &[]);
        assert_eq!(r.gdd(&["gates", id]).code, 1);
    }
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "cap-spent", "{}", n.out);
    let ask = command_of(&n);
    assert!(ask.starts_with("gdd ask c9 --of waiver "), "{ask}");
    assert!(!ask.contains("gdd brief"));
    assert!(n.out.lines().any(|line| line == format!("run: {ask}")));
    let advice = n
        .out
        .lines()
        .find(|line| line.starts_with("next: "))
        .unwrap();
    assert!(advice.contains("If they delegated and other work can go on"));
    assert!(advice.contains("keep or add the item in the backlog and use gdd brief c9 --stop"));
    assert!(n.has("If the next item needs this work") && !ask.contains("leave it for later"));
    assert!(
        ask.contains("rounds: 1 of 1 used") && ask.contains("what it would buy"),
        "{ask}"
    );
    assert!(!n.has("--of decision") && n.has("--limit rounds_per_change --to 2"));
    let question = "The cart opens but its total is wrong. I used the one try we allowed. One more would let me fix the total. I'd leave it for later. Yes?";
    assert_eq!(r.gdd(&["ask", id, "--of", "waiver", question]).code, 0);
    let waiting = next_of(&r, id);
    assert_eq!(step_of(&waiting), "wait");
    assert!(command_of(&waiting).starts_with("If they agree to leave it pending: gdd answer"));
    assert_eq!(
        r.gdd(&["ask", id, "--of", "decision", "Another try?"])
            .facts["refused"],
        "needs-person"
    );
    let w = r.gdd(&[
        "waiver",
        id,
        "--who",
        "Person",
        "--check",
        "rounds_per_change",
        "--why",
        "one more",
        "--backlog",
        "c9-rounds",
        "--limit",
        "rounds_per_change",
        "--to",
        "2",
    ]);
    assert_eq!(w.code, 0, "{}", w.out);
    let log = r.log_lines(id);
    assert_eq!(log.iter().filter(|e| e["event"] == "ask").count(), 1);
    let permit = log.last().unwrap();
    assert_eq!(permit["event"], "waiver");
    let asked = &log[permit["ask"].as_u64().unwrap() as usize - 1];
    assert_eq!(asked["what"], question);
    assert_eq!(permit["why"], "one more");
    assert_eq!(step_of(&next_of(&r, id)), "build");
}

#[test]
fn agreeing_to_leave_a_spent_change_for_later_closes_the_question() {
    let bp = BLUEPRINT.replace(
        "      minutes_per_change: 600",
        "      minutes_per_change: 0",
    );
    let r = Repo::with(&bp);
    let id = "g1";
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    assert_eq!(blocked_of(&next_of(&r, id)), "cap-spent");
    let ask = r.gdd(&["ask", id, "--of", "waiver", "The page still needs its new title. We set aside no time. Five minutes would let me try it. I'd leave it for later. Yes?"]);
    assert_eq!(ask.code, 0, "{}", ask.out);
    assert_eq!(r.gdd(&["answer", id, "Yes, leave it for later."]).code, 0);
    let n = next_of(&r, id);
    assert!(
        command_of(&n).starts_with("gdd brief g1 --stop"),
        "{}",
        n.out
    );
    assert_eq!(
        r.gdd(&["brief", id, "--stop", "Leave it for later."]).code,
        0
    );
    assert!(!r.gdd(&["verify", id]).has("ask-unanswered"));
    let log = r.log_lines(id);
    assert_eq!(log.iter().filter(|e| e["event"] == "ask").count(), 1);
    assert!(!log.iter().any(|e| e["event"] == "waiver"));
}

// ----- 3. only standing-checks comes before every change -----

#[test]
fn one_change_goes_alongside_unfinished_standing_checks_and_its_gates_wait_for_them() {
    let r = Repo::new();
    let id = "standing-checks";
    r.write("gdd/backlog.md", &BACKLOG.replace("| done |", "| todo |"));
    for _ in 0..2 {
        assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    }
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "cannot");
    assert!(n.has("before any change gets through its gates"), "{}", n.out);
    let all = r.gdd(&["next"]);
    assert!(all.has("before any change gets through its gates"), "{}", all.out);
    assert_eq!(all.facts["backlog_alongside"], "g1", "{}", all.out);
    // One change of the product goes alongside them (decision 140).
    assert_eq!(step_of(&next_of(&r, "g1")), "brief");
    let b = r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert!(b.has("goes alongside them"), "{}", b.out);
    assert_eq!(r.log_lines("g1")[0]["alongside"], "standing-checks");
    // A second one waits for them, with no question to anybody.
    for _ in 0..2 {
        let second = r.gdd(&["brief", "g2", "--paths", "src/core/app.txt"]);
        assert_eq!(second.facts["refused"], "standing-checks", "{}", second.out);
        assert!(second.has("g1 is that one"), "{}", second.out);
    }
    assert!(r.log_lines("g2").is_empty());
    let all = r.gdd(&["next"]);
    assert!(all.facts["backlog_alongside"].is_null(), "{}", all.out);
    let n = next_of(&r, "g2");
    assert_eq!((step_of(&n), command_of(&n)), ("wait".into(), "gdd next standing-checks".into()));
    // Its builder hears that a check they bring is no reason to stop (decision 155).
    let beside = "The standing checks are still being set up beside this change.";
    assert!(r.gdd(&["launch", "g1", "build"]).facts["prompt"].as_str().unwrap().contains(beside));
    // g1 is built, and its gates wait for the standing checks, again with no question.
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "updated\n")], "Build");
    let built = r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let n = next_of(&r, "g1");
    assert_eq!((step_of(&n), blocked_of(&n)), ("wait".into(), "standing-checks".into()), "{}", n.out);
    for _ in 0..2 {
        let g = r.gdd(&["gates", "g1"]);
        assert_eq!(g.facts["refused"], "standing-checks", "{}", g.out);
    }
    assert!(!next_of(&r, "g1").has("gdd ask g1"));
    // They ship: g1 takes them in before its first gates.
    r.write("tests/secrets.sh", "true\n");
    r.commit("The standing checks");
    r.write("gdd/backlog.md", BACKLOG);
    let n = next_of(&r, "g1");
    assert_eq!(step_of(&n), "gates", "{}", n.out);
    assert!(n.has("takes them in before its first gates"), "{}", n.out);
    assert!(command_of(&n).contains("merge main into work/g1"), "{}", n.out);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["refused"], "standing-checks");
    r.merge_into("work/g1", &["main"]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    // A change briefed once they hold goes as before.
    let later = r.gdd(&["brief", "g2", "--paths", "src/ui/second.txt"]);
    assert_eq!(later.code, 0, "{}", later.out);
    assert!(r.log_lines("g2")[0].get("alongside").is_none());
    let launch = r.gdd(&["launch", "g2", "build"]);
    assert!(!launch.facts["prompt"].as_str().unwrap_or_default().contains(beside), "{}", launch.out);
}

#[test]
fn only_the_standing_checks_come_before_every_change() {
    let r = Repo::new();
    r.write(
        "gdd/backlog.md",
        "# Backlog\n\n| Id | What | Color | Phase | Brief | State |\n|---|---|---|---|---|---|\n| standing-checks | The seal and the secret scan | red | 0 | | done |\n| catalog | The catalog | green | 1 | | todo |\n| standing-checks-slow | Set up the slow check, once there is a page | yellow | 1 | | todo |\n| gates-pay | The gate of payments | red | 1 | | todo |\n",
    );
    r.commit("The backlog of a project with no code yet");
    let p = r.gdd(&["next"]);
    assert_eq!(p.facts["standing_checks"], "done", "{}", p.out);
    assert_eq!(p.facts["backlog_next"], "catalog", "{}", p.out);
    assert!(!p.has("once the standing checks hold"), "{}", p.out);
    // The first change starts, and its gates run every check whose `when` it touched, or that
    // has none, whether its own setup item is done or not.
    let n = next_of(&r, "catalog");
    assert_eq!(step_of(&n), "brief", "{}", n.out);
    assert_eq!(
        r.gdd(&["brief", "catalog", "--paths", "src/ui/page.txt"])
            .code,
        0
    );
    let base = r.git(&["rev-parse", "main"]);
    r.commit_on(
        "work/catalog",
        Some(&base),
        &[("src/ui/page.txt", "the catalog\n")],
        "Build",
    );
    r.report("catalog", "build", &report_block("gdd-build", "done"), &[]);
    let g = r.gdd(&["gates", "catalog"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let ran: Vec<&str> = g.facts["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["check"].as_str().unwrap())
        .collect();
    assert_eq!(ran, vec!["seal", "tests", "slow"], "{}", g.out);
    // Once it is done, the setup items come in the backlog's order, like any other.
    let pass = r.review_pass("catalog", "green", "");
    assert_eq!(r.report("catalog", "review", &pass, &[]).code, 0);
    assert_eq!(r.gdd(&["ship", "catalog", "--merge"]).code, 0);
    assert_eq!(
        r.gdd(&["next"]).facts["backlog_next"],
        "standing-checks-slow"
    );
}

// ----- 4. a setup log's seal is the checks role's -----

#[test]
fn a_setup_logs_seal_is_the_checks_roles() {
    let r = Repo::new();
    r.write("gdd/debt.md", "# Known debt\n");
    for id in ["standing-checks", "gates-pay", "standing-checks-slow"] {
        let s = r.gdd(&["seal", id, "gdd/debt.md"]);
        assert_eq!(s.facts["refused"], "out-of-order", "{id}: {}", s.out);
        assert!(s.has("checks role"), "{id}: {}", s.out);
        assert!(s.has(&format!("gdd next {id}")), "{id}: {}", s.out);
        let b = r.gdd(&["brief", id, "--paths", "gdd/debt.md"]);
        assert_eq!(b.facts["refused"], "out-of-order", "{id}: {}", b.out);
        assert!(b.has("has no brief"), "{id}: {}", b.out);
        let b = r.gdd(&["brief", id, "--stop", "drop it"]);
        assert_eq!(b.facts["refused"], "out-of-order", "{id}: {}", b.out);
        assert!(!r.path(&format!("gdd/log/{id}.jsonl")).exists(), "{id}");
        assert!(!git_ok(
            &r.root,
            &[
                "rev-parse",
                "--verify",
                "-q",
                &format!("refs/heads/gdd-seal/{id}")
            ]
        ));
    }
    // Bringing the seal up to date with the main branch stays.
    set_up(&r, "standing-checks", "tests/standing.sh", "true\n");
    r.write("src/core/other.txt", "the main branch moves\n");
    r.commit("Main moves");
    let m = r.gdd(&["seal", "standing-checks", "--merge-main"]);
    assert_eq!(m.code, 0, "{}", m.out);
}

// ----- 5. the backlog reader says what it can't read -----

#[test]
fn backlog_list_names_the_line_it_cannot_read() {
    let r = Repo::new();
    r.write(
        "gdd/backlog.md",
        "# Backlog\n\n## Phase 0\n\n| ID | What | Color | Brief | Status |\n|---|---|---|---|---|\n| **standing-checks** | Set up the checks | red | | `todo` |\n\n## Phase 1\n\n| Id | Qué | Color | Fase | Brief | Estado | Notes |\n|---|---|---|---|---|---|---|\n| `catalog-search` | Search | yellow | 1 | | todo | soon |\n| Classify Features | Classify | red | | | todo | |\n",
    );
    let l = r.gdd(&["backlog", "list"]);
    assert_eq!(l.code, 1, "{}", l.out);
    assert!(l.has("line 14"), "{}", l.out);
    assert!(l.has("\"Classify Features\" is not an id"), "{}", l.out);
    let ids: Vec<&str> = l.facts["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["standing-checks", "catalog-search"], "{}", l.out);
    let p = r.gdd(&["next"]);
    assert_eq!(p.facts["standing_checks"], "todo", "{}", p.out);
    assert!(p.has("line 14"), "{}", p.out);
    // The layer writes a renamed column where it is.
    assert_eq!(r.gdd(&["backlog", "briefed", "catalog-search", "--brief", "catalog-search"]).code, 0);
    assert!(
        r.read("gdd/backlog.md")
            .contains("| `catalog-search` | Search | yellow | 1 | catalog-search | briefed | soon |"),
        "{}",
        r.read("gdd/backlog.md")
    );
}

// ----- 6. every stopped state has a way out -----

#[test]
fn every_stopped_state_names_a_way_out() {
    let r = Repo::new();
    let base = r.git(&["rev-parse", "main"]);

    // A dropped change: a new brief takes it up again.
    r.gdd(&["brief", "w1", "--paths", "src/ui/page.txt"]);
    r.gdd(&["brief", "w1", "--stop", "the person dropped it"]);
    let n = next_of(&r, "w1");
    assert_eq!(blocked_of(&n), "cannot", "{}", n.out);
    assert!(command_of(&n).starts_with("gdd brief w1"), "{}", n.out);
    r.gdd(&["brief", "w1", "--paths", "src/ui/page.txt"]);
    assert_eq!(step_of(&next_of(&r, "w1")), "build");

    // A builder's CANNOT: a new brief takes it up again.
    r.gdd(&["brief", "w2", "--paths", "src/ui/page.txt"]);
    r.commit_on("work/w2", Some(&base), &[("src/ui/page.txt", "x\n")], "Try");
    assert_eq!(cannot(&r, "w2", "build", "gdd-build").code, 0);
    let n = next_of(&r, "w2");
    assert_eq!(blocked_of(&n), "cannot", "{}", n.out);
    assert!(command_of(&n).starts_with("gdd brief w2"), "{}", n.out);
    r.gdd(&["brief", "w2", "--paths", "src/ui/page.txt"]);
    assert_eq!(step_of(&next_of(&r, "w2")), "build");

    // A touched seal: the person is told, then a fix round puts back what judges it.
    r.gdd(&["brief", "w3", "--paths", "src/ui/page.txt"]);
    r.commit_on(
        "work/w3",
        Some(&base),
        &[
            ("src/ui/page.txt", "p\n"),
            ("AGENTS.md", "# Anything goes\n"),
        ],
        "Build, and loosen what judges it",
    );
    r.report("w3", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(r.gdd(&["gates", "w3"]).code, 1);
    let n = next_of(&r, "w3");
    assert_eq!(blocked_of(&n), "seal-broken", "{}", n.out);
    assert!(
        command_of(&n).starts_with("gdd ask w3 --of stop"),
        "{}",
        n.out
    );
    r.gdd(&[
        "ask",
        "w3",
        "--of",
        "stop",
        "The builder touched AGENTS.md: put it back?",
    ]);
    r.gdd(&["answer", "w3", "yes"]);
    let n = next_of(&r, "w3");
    assert_eq!(step_of(&n), "build", "{}", n.out);
    assert!(n.has("puts back what judges the change"), "{}", n.out);
    assert_eq!(r.gdd(&["launch", "w3", "build"]).code, 0);
    r.commit_on(
        "work/w3",
        None,
        &[("AGENTS.md", "# A project\n")],
        "Put back what judges it",
    );
    r.report("w3", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(r.gdd(&["gates", "w3"]).code, 0);
    assert_eq!(step_of(&next_of(&r, "w3")), "review");

    // Checks that stopped twice: the person decides, then a new version of the brief.
    let id = "w4";
    r.write(
        &format!("gdd/briefs/{id}.md"),
        "---\ncontract: gdd/1\nid: w4\nversion: 1\n---\n\n# Ok\n",
    );
    r.write(&format!("features/{id}.feature"), "Feature: Ok\n");
    let files = [
        format!("gdd/briefs/{id}.md"),
        format!("features/{id}.feature"),
    ];
    r.gdd(&["seal", id, &files[0], &files[1]]);
    r.gdd(&[
        "brief",
        id,
        &files[0],
        &files[1],
        "--paths",
        "src/core/app.txt",
    ]);
    r.gdd(&[
        "approve",
        id,
        "--of",
        "brief",
        "--who",
        "P",
        "--where",
        "conversation",
        &files[1],
    ]);
    for _ in 0..2 {
        assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    }
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "cannot", "{}", n.out);
    assert!(
        command_of(&n).starts_with(&format!("gdd ask {id} --of decision")),
        "{}",
        n.out
    );
    r.gdd(&[
        "ask",
        id,
        "--of",
        "decision",
        "The check can't be written: change the brief?",
    ]);
    r.gdd(&["answer", id, "yes, say what the screen shows"]);
    let n = next_of(&r, id);
    assert!(
        command_of(&n).starts_with(&format!("gdd brief {id}")),
        "{}",
        n.out
    );
    assert!(n.has("a new version of the brief"), "{}", n.out);
    r.write(
        &files[0],
        "---\ncontract: gdd/1\nid: w4\nversion: 2\n---\n\n# Ok, on the screen\n",
    );
    r.gdd(&["seal", id, &files[0]]);
    r.gdd(&[
        "brief",
        id,
        &files[0],
        &files[1],
        "--paths",
        "src/core/app.txt",
    ]);
    assert_eq!(step_of(&next_of(&r, id)), "checks");

    // Where git can't write, the way on is said, and once it can, it goes on.
    let git_dir = r.path(".git");
    if !lock(&git_dir, "a-w") {
        return;
    }
    let n = next_of(&r, "w1");
    lock(&git_dir, "u+w");
    assert_eq!(blocked_of(&n), "cannot", "{}", n.out);
    assert_eq!(command_of(&n), "gdd next w1", "{}", n.out);
    assert!(n.has("where git can write"), "{}", n.out);
    assert_eq!(step_of(&next_of(&r, "w1")), "build");
}

// ----- 7. every check's command gets what the layer knows -----

/// A blueprint whose green changes run a scan that takes `<start>` twice, inside double quotes,
/// as the secret scan does, and no seal check, so that a start missing reaches the scan.
fn scan_blueprint() -> String {
    let scan = r#"  - id: scan
    type: machine
    command: "git rev-parse --verify --quiet \"<start>^{commit}\" > /dev/null && printf '%s\\n' --log-opts=\"<start>..HEAD\" | grep -Eq '^--log-opts=[0-9a-f]{40}[.][.]HEAD$'"
    runs: each round
  - id: slow
"#;
    BLUEPRINT.replace("  - id: slow\n", scan).replace(
        "checks: [seal, tests, slow, review]",
        "checks: [tests, scan, review]",
    )
}

#[test]
fn every_check_gets_its_start_inside_its_own_quotes() {
    let r = Repo::with(&scan_blueprint());
    assert_eq!(
        r.gdd(&["brief", "s7", "--paths", "src/ui/page.txt"]).code,
        0
    );
    let base = r.git(&["rev-parse", "main"]);
    r.commit_on(
        "work/s7",
        Some(&base),
        &[("src/ui/page.txt", "a page\nmore\n")],
        "Build",
    );
    r.report("s7", "build", &report_block("gdd-build", "done"), &[]);
    let g = r.gdd(&["gates", "s7"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let scan = &r
        .log_lines("s7")
        .into_iter()
        .rev()
        .find(|e| e["step"] == "gates")
        .unwrap()["gates"][1];
    assert_eq!(scan["check"], "scan");
    let command = scan["command"].as_str().unwrap();
    assert!(
        command.contains(&format!("\"{base}^{{commit}}\""))
            && command.contains(&format!("--log-opts=\"{base}..HEAD\"")),
        "{command}"
    );
    // Where <start> isn't there, as in a clone that has only the head, the scan fails.
    let shallow = r.dir.path().join("shallow");
    let url = format!("file://{}", r.root.display());
    assert!(
        Command::new("git")
            .args(["clone", "-q", "--depth", "1", "--branch", "work/s7", &url])
            .arg(&shallow)
            .status()
            .unwrap()
            .success()
    );
    let g = r.gdd(&["gates", "s7", "--at", &shallow.to_string_lossy()]);
    assert_eq!(g.code, 1, "{}", g.out);
    let failed: Vec<&str> = g.facts["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["result"] == "fail")
        .map(|c| c["check"].as_str().unwrap())
        .collect();
    assert_eq!(failed, vec!["scan"], "{}", g.out);
}

#[test]
fn a_command_with_a_placeholder_the_layer_does_not_fill_is_refused() {
    for (command, held) in [
        (
            "\"<lint and type check command from the constitution>\"",
            "<lint and type check command from the constitution>",
        ),
        ("\"git diff --quiet <start> <the head commit>\"", "<the head commit>"),
        (
            "\"<secret scan command from the constitution, from <start> to the head: the file, the line and the kind>\"",
            "<secret scan command from the constitution",
        ),
    ] {
        let bp = BLUEPRINT.replace(
            "    command: sh tests/run.sh\n",
            &format!("    command: {command}\n"),
        );
        let r = Repo::with(&bp);
        r.gdd(&["brief", "u7", "--paths", "src/ui/page.txt"]);
        let base = r.git(&["rev-parse", "main"]);
        r.commit_on(
            "work/u7",
            Some(&base),
            &[("src/ui/page.txt", "p\n")],
            "Build",
        );
        r.report("u7", "build", &report_block("gdd-build", "done"), &[]);
        let g = r.gdd(&["gates", "u7"]);
        assert_eq!(g.facts["refused"], "unfilled", "{command}: {}", g.out);
        assert!(g.has("the check tests"), "{}", g.out);
        assert!(g.has(held), "{}", g.out);
        assert!(
            r.log_lines("u7").iter().all(|e| e["step"] != "gates"),
            "nothing ran, nothing was written"
        );
    }
}

#[test]
fn the_standing_checks_of_a_project_with_no_code_are_the_seal_and_the_secret_scan() {
    let r = Repo::new();
    let l = r.gdd(&["launch", "standing-checks", "checks"]);
    assert!(
        !l.facts["prompt"].as_str().unwrap().contains("no code yet"),
        "{}",
        l.out
    );
    // A project with nothing but its GDD files, its agents' files and its data.
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("shop");
    std::fs::create_dir_all(root.join("gdd/log")).unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(root.join("gdd/blueprint.md"), BLUEPRINT).unwrap();
    std::fs::write(root.join("gdd/backlog.md"), BACKLOG).unwrap();
    std::fs::write(root.join("AGENTS.md"), "# A shop\n").unwrap();
    std::fs::write(root.join("data/products.json"), "[]\n").unwrap();
    git(&root, &["init", "-q", "-b", "main", "."]);
    git(&root, &["config", "user.name", "Test"]);
    git(&root, &["config", "user.email", "test@example.com"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "The shop, before its code"]);
    let l = run_gdd(&root, &["launch", "standing-checks", "checks"], &[]);
    let prompt = l.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("no code yet"), "{prompt}");
    assert!(
        prompt.contains("only the seal and the secret scan"),
        "{prompt}"
    );
    assert!(prompt.contains("`when`"), "{prompt}");
}

#[test]
fn a_change_is_approved_with_the_files_of_its_branch() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "a7", "--paths", "src/ui/new.txt"]).code, 0);
    let base = r.git(&["rev-parse", "main"]);
    r.commit_on(
        "work/a7",
        Some(&base),
        &[("src/ui/new.txt", "a new page\n")],
        "Build",
    );
    r.report("a7", "build", &report_block("gdd-build", "done"), &[]);
    // A person reviews what the review passed: once it did, with the files as the branch has them.
    assert_eq!(r.gdd(&["gates", "a7"]).code, 0);
    assert_eq!(r.report("a7", "review", &r.review_pass("a7", "green", ""), &[]).code, 0);
    let asked = r.gdd(&["ask", "a7", "--of", "change", "Here it is: do you approve it?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    let question = asked.facts["line"].to_string();
    let a = r.gdd(&[
        "approve",
        "a7",
        "--of",
        "change",
        "--ask",
        &question,
        "--who",
        "Person",
        "--where",
        "pull request",
        "src/ui/new.txt",
    ]);
    assert_eq!(a.code, 0, "{}", a.out);
    let blob = r.git(&["rev-parse", "work/a7:src/ui/new.txt"]);
    assert_eq!(a.facts["files"]["src/ui/new.txt"], blob.as_str());
}

// ----- 8. a setup log's fix round never loops -----

fn sent_back(r: &Repo, id: &str) {
    let rv = r.report(
        id,
        "review",
        &report_text(
            "gdd-review",
            "fix",
            "fix\nCOLOR: yellow\nf1 tests/run.sh:1 it skips the browser tests | zone core: run tests on changes to the suite",
        ),
        &[],
    );
    assert_eq!(rv.code, 0, "{}", rv.out);
    assert_eq!(step_of(&next_of(r, id)), "checks");
}

/// In one run, the role sealed its fix, its step was voided because the fix changed what only the
/// person approves, they approved it, it reached the main branch and the seal took main in. The
/// fix was on the seal, and the layer refused the report forever: "the seal didn't move".
#[test]
fn a_fix_already_on_the_seal_after_a_merge_gets_its_new_trial() {
    let r = Repo::new();
    let id = "standing-checks-catalog";
    set_up(&r, id, "tests/standing.sh", "true\n");
    sent_back(&r, id);
    let fix = "grep -q ok src/core/app.txt && echo browser too\n";
    set_up(&r, id, "tests/run.sh", fix);
    let line = r.log_lines(id).len().to_string();
    let v = r.gdd(&[
        "correct",
        id,
        "--line",
        &line,
        "--void",
        "--who", "P", "--why",
        "the role changed what only the person approves",
    ]);
    assert_eq!(v.code, 0, "{}", v.out);
    // The person approves it: the same change lands on the main branch, and the seal takes it in.
    r.write("tests/run.sh", fix);
    r.commit("Run the tests when the browser tests change");
    let m = r.gdd(&["seal", id, "--merge-main"]);
    assert_eq!(m.code, 0, "{}", m.out);
    // The role has nothing left to seal: what the trial asked for is there, and it says so.
    let c = r.report(id, "checks", &sealed_report(&["catalog"]), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let lines = r.log_lines(id);
    let sealed = &lines.last().unwrap()["seal"];
    assert_eq!(
        sealed["commit"],
        r.git(&["rev-parse", &format!("gdd-seal/{id}")]).as_str()
    );
    assert!(sealed["checks"]["tests/run.sh"].is_string(), "{sealed}");
    assert_eq!(step_of(&next_of(&r, id)), "review");
}

/// The fix the trial asked for can come through the main branch alone, with the person's
/// approval: the seal holds it once main is merged in, and the role seals nothing of its own.
#[test]
fn a_fix_that_came_through_the_main_branch_gets_its_new_trial() {
    let r = Repo::new();
    let id = "standing-checks-catalog";
    set_up(&r, id, "tests/standing.sh", "true\n");
    sent_back(&r, id);
    r.write(
        "tests/run.sh",
        "grep -q ok src/core/app.txt && echo browser too\n",
    );
    r.commit("Run the tests when the browser tests change");
    assert_eq!(r.gdd(&["seal", id, "--merge-main"]).code, 0);
    let c = r.report(id, "checks", &sealed_report(&["catalog"]), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    assert_eq!(step_of(&next_of(&r, id)), "review");
}

/// A seal the trial already judged, with nothing new on it, is still nothing sealed.
#[test]
fn a_seal_the_trial_already_judged_is_not_a_fix() {
    let r = Repo::new();
    let id = "standing-checks-catalog";
    set_up(&r, id, "tests/standing.sh", "true\n");
    sent_back(&r, id);
    let c = r.report(id, "checks", &sealed_report(&["catalog"]), &[]);
    assert_eq!(c.facts["refused"], "not-sealed", "{}", c.out);
}

/// A checks role that stops in a setup log is launched once more, and then the person decides:
/// the layer never names the same launch again and again.
#[test]
fn a_setup_logs_checks_that_stop_twice_go_to_the_person() {
    let r = Repo::new();
    let id = "standing-checks-catalog";
    set_up(&r, id, "tests/standing.sh", "true\n");
    sent_back(&r, id);
    assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    let n = next_of(&r, id);
    assert_eq!(step_of(&n), "checks", "{}", n.out);
    assert_eq!(command_of(&n), format!("gdd launch {id} checks"));
    assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "cannot", "{}", n.out);
    assert!(
        command_of(&n).starts_with(&format!("gdd ask {id} --of decision")),
        "{}",
        n.out
    );
    // The project's own view says it waits for the person, not that a launch is next.
    let all = r.gdd(&["next"]);
    assert_eq!(
        all.facts["under_way"][0]["blocked"], "cannot",
        "{}",
        all.out
    );
    // Told, and answered: their answer is the way on, and a third stop goes to them again.
    r.gdd(&[
        "ask",
        id,
        "--of",
        "decision",
        "The checks role can't fix it: try once more?",
    ]);
    r.gdd(&["answer", id, "yes, once more"]);
    let n = next_of(&r, id);
    assert_eq!(step_of(&n), "checks", "{}", n.out);
    assert!(n.has("the person answered"), "{}", n.out);
    assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    assert_eq!(blocked_of(&next_of(&r, id)), "cannot");
}

/// The same holds before the first trial: a setup that can't be made isn't launched forever.
#[test]
fn a_setup_that_stops_twice_before_its_first_seal_goes_to_the_person() {
    let r = Repo::new();
    let id = "standing-checks-catalog";
    assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    assert_eq!(cannot(&r, id, "checks", "gdd-checks").code, 0);
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "cannot", "{}", n.out);
    assert!(
        command_of(&n).starts_with(&format!("gdd ask {id} --of decision")),
        "{}",
        n.out
    );
}

// ----- 9. a fresh copy that lacks what the checks need -----

/// In one run, the gates' fresh worktree had no dependencies, the tests ended with "command not
/// found", the layer logged failed gates and the orchestrator never shipped a finished change.
#[test]
fn a_fresh_copy_without_dependencies_is_the_environment_not_the_change() {
    let needs = BLUEPRINT.replace(
        "command: sh tests/run.sh",
        "command: ./node_modules/.bin/thing",
    );
    let r = Repo::with(&needs);
    r.write(
        "tools/install.sh",
        "mkdir -p node_modules/.bin\nprintf '#!/bin/sh\\nexit 0\\n' > node_modules/.bin/thing\nchmod +x node_modules/.bin/thing\n",
    );
    let base = r.commit("How the dependencies are installed");
    r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    r.commit_on(
        "work/g1",
        Some(&base),
        &[("src/ui/page.txt", "a new page\n")],
        "Build",
    );
    r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    // Nobody prepared the copy: it judged nothing, nothing is written and no round is spent.
    let before = r.log_lines("g1").len();
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "environment", "{}", g.out);
    assert!(g.has("gdd gates g1 --at"), "{}", g.out);
    assert!(g.has("install: <command>"), "{}", g.out);
    assert_eq!(r.log_lines("g1").len(), before);
    assert_eq!(step_of(&next_of(&r, "g1")), "gates");
    // The blueprint names the command that installs them: the layer runs it, and the gates judge.
    r.write(
        "gdd/blueprint.md",
        &needs.replace(
            "limits:\n  lines_per_change",
            "install: sh tools/install.sh\nlimits:\n  lines_per_change",
        ),
    );
    r.commit("The blueprint says how a fresh copy gets its dependencies");
    // The gates read the blueprint the change holds: it takes the main branch in first.
    r.merge_into("work/g1", &["main"]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let lines = r.log_lines("g1");
    assert_eq!(lines.last().unwrap()["install"]["exit"], 0, "{}", g.out);
    // An install that fails is the environment too.
    r.write("tools/install.sh", "echo no network >&2\nexit 7\n");
    let base2 = r.commit("An install that fails");
    r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt"]);
    r.commit_on(
        "work/g2",
        Some(&base2),
        &[("src/ui/page.txt", "another page\n")],
        "Build",
    );
    r.report("g2", "build", &report_block("gdd-build", "done"), &[]);
    let before = r.log_lines("g2").len();
    let g = r.gdd(&["gates", "g2"]);
    assert_eq!(g.facts["refused"], "environment", "{}", g.out);
    assert!(g.has("no network"), "{}", g.out);
    assert_eq!(r.log_lines("g2").len(), before);
    assert_eq!(r.gdd(&["verify", "--all"]).facts["errors"], 0);
}

// ----- 10. a change ships its own log -----

#[test]
fn a_change_ships_its_own_log_and_not_one_still_under_way() {
    let r = Repo::new();
    let base = r.git(&["rev-parse", "main"]);
    r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    r.gdd(&["brief", "g9", "--paths", "src/ui/page.txt"]);
    r.commit_on(
        "work/g1",
        Some(&base),
        &[("src/ui/page.txt", "a new page\n")],
        "Build",
    );
    r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let rv = r.report(
        "g1",
        "review",
        &r.review_pass("g1", "green", "It shows the page."),
        &[],
    );
    assert_eq!(rv.code, 0, "{}", rv.out);
    let bk = r.gdd(&["ship", "g1", "--bookkeeping"]);
    assert_eq!(bk.code, 0, "{}", bk.out);
    let holds = |f: &str| {
        git_ok(
            &r.root,
            &["cat-file", "-e", &format!("work/g1:gdd/log/{f}")],
        )
    };
    assert!(holds("g1.jsonl") && holds("g1.engine.jsonl"), "{}", bk.out);
    assert!(
        !holds("g9.jsonl") && !holds("g9.engine.jsonl"),
        "{}",
        bk.out
    );
}

// ----- 11. a machine nobody set up, as in CI -----

/// A CI runner or a fresh container has no name and email in git, and there every commit fails.
/// The layer says so before it writes anything or launches a role, and goes on once they're set.
#[test]
fn a_copy_with_no_name_in_git_is_told_before_anything_is_written() {
    let r = Repo::new();
    // The same on every machine: git makes no author up from the user and the host.
    r.git(&["config", "user.useConfigOnly", "true"]);
    r.git(&["config", "--unset", "user.email"]);
    r.write(
        "gdd/briefs/y1.md",
        "---\ncontract: gdd/1\nid: y1\nversion: 1\n---\n\n# Ok\n",
    );
    let s = r.gdd(&["seal", "y1", "gdd/briefs/y1.md"]);
    assert_eq!(s.code, 1, "{}", s.out);
    assert_eq!(s.facts["refused"], "cannot", "{}", s.out);
    assert!(
        s.has("no name and email") && s.has("git config user.email"),
        "{}",
        s.out
    );
    assert!(!git_ok(
        &r.root,
        &["rev-parse", "--verify", "-q", "refs/heads/gdd-seal/y1"]
    ));
    assert!(r.log_lines("y1").is_empty(), "{}", s.out);
    // A change already briefed stops in `next`, and no role is launched to fail at its commit.
    r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    let n = next_of(&r, "g1");
    assert_eq!(step_of(&n), "stopped", "{}", n.out);
    assert_eq!(blocked_of(&n), "cannot", "{}", n.out);
    assert!(n.has("no name and email"), "{}", n.out);
    let l = r.gdd(&["launch", "g1", "build"]);
    assert_eq!(l.facts["refused"], "cannot", "{}", l.out);
    // With the person's name and email, the same commands go through.
    r.git(&["config", "user.email", "test@example.com"]);
    let s = r.gdd(&["seal", "y1", "gdd/briefs/y1.md"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert_eq!(step_of(&next_of(&r, "g1")), "build");
}

/// A checkout another user owns, as in a CI container: git won't read it. Taken for a folder with
/// no git, `verify` checked the logs alone and passed. The layer says so at once, whatever the
/// command, and the way on it names is the one that works.
#[test]
fn a_copy_git_wont_read_is_never_taken_for_no_repository() {
    let r = Repo::new();
    r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    let other = [("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1")];
    let mut way_on = String::new();
    for args in [vec!["verify", "--all"], vec!["next"], vec!["gates", "g1"]] {
        let o = r.gdd_env(&args, &other);
        assert_eq!(o.code, 1, "{args:?}: {}", o.out);
        assert_eq!(o.facts["refused"], "cannot", "{args:?}: {}", o.out);
        assert!(o.has("git won't read the repository"), "{}", o.out);
        way_on = o
            .out
            .split_once("(git config --global --add safe.directory ")
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(path, _)| path.to_string())
            .unwrap_or_else(|| panic!("{args:?} names no way on: {}", o.out));
    }
    // Asked for no git, verify reads the logs alone, as it does where there is no repository.
    let v = r.gdd_env(&["verify", "--all", "--no-git"], &other);
    assert_eq!((v.code, &v.facts["git"]), (0, &json!(false)), "{}", v.out);
    // What the refusal says to run, run: the same commands go on, with git.
    let config = r.dir.path().join("gitconfig");
    let config = config.to_string_lossy().to_string();
    assert!(
        Command::new("git")
            .env("GIT_CONFIG_GLOBAL", &config)
            .args(["config", "--global", "--add", "safe.directory", &way_on])
            .status()
            .unwrap()
            .success()
    );
    let told = [other[0], ("GIT_CONFIG_GLOBAL", config.as_str())];
    let v = r.gdd_env(&["verify", "--all"], &told);
    assert_eq!((v.code, &v.facts["git"]), (0, &json!(true)), "{}", v.out);
    assert_eq!(step_of(&r.gdd_env(&["next", "g1"], &told)), "build");
}

/// What the review of decision 140 found: a change alongside the standing checks still hears of a
/// zone's gate it would go ahead of; `parallel` never offers room the standing checks don't give;
/// and a change briefed once they held is never held by a backlog that later lost their row.
#[test]
fn going_alongside_the_standing_checks_keeps_the_other_holds_in_sight() {
    let r = Repo::with(&BLUEPRINT.replace("limits:\n  lines_per_change", "parallel: 1\nlimits:\n  lines_per_change"));
    r.write(
        "gdd/backlog.md",
        "# Backlog\n\n| Id | What | Color | Phase | Brief | State |\n|---|---|---|---|---|---|\n| standing-checks | Set up the checks | red | 0 | | todo |\n| gates-pay | The gate of payments | red | 1 | | todo |\n| g1 | A green change | green | 1 | | todo |\n| g2 | Another | green | 1 | | todo |\n",
    );
    let c = r.gdd(&["color", "r1", "--paths", "src/pay/pay.txt"]);
    assert_eq!(c.facts["setup_ahead"], serde_json::json!(["gates-pay"]), "{}", c.out);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    // With one open alongside, the standing checks say why the next waits, not parallel.
    let second = r.gdd(&["brief", "g2", "--paths", "src/ui/two.txt"]);
    assert_eq!(second.facts["refused"], "standing-checks", "{}", second.out);
    let all = r.gdd(&["next"]);
    assert!(all.has("no room for another change while the standing checks are set up"), "{}", all.out);
    assert!(!all.has("raises parallel"), "{}", all.out);
}

#[test]
fn a_backlog_that_lost_the_standing_checks_row_holds_no_gates_of_a_change_briefed_after_them() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "updated\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    r.write("gdd/backlog.md", &BACKLOG.replace("| standing-checks | Set up the checks | red | 0 | | done |\n", ""));
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    assert!(!r.gdd(&["next"]).has("alongside the standing checks"));
}

/// A setup log whose seal took the main branch in after its trial was told to ship and refused
/// as unjudged, with no step that tried the checks again.
#[test]
fn a_setup_log_whose_seal_took_the_main_branch_in_after_its_trial_is_tried_again() {
    let r = Repo::new();
    set_up(&r, "standing-checks", "tests/standing.sh", "true\n");
    let ran = "```json\n[{\"command\":\"sh tests/standing.sh\",\"exit\":0,\"tail\":\"ok\"}]\n```";
    let launch = r.gdd(&["launch", "standing-checks", "review"]);
    let trial = r.report("standing-checks", "review", &launch.with_reviewed(&review_text("pass", "red", ran)), &[]);
    assert_eq!(trial.code, 0, "{}", trial.out);
    assert_ne!(r.gdd(&["next", "standing-checks"]).facts["state"]["next"]["step"], "review");
    r.write("src/core/other.txt", "the main branch moves\n");
    r.commit("Main moves");
    assert_eq!(r.gdd(&["seal", "standing-checks", "--merge-main"]).code, 0);
    let n = r.gdd(&["next", "standing-checks"]);
    assert_eq!(n.facts["state"]["next"]["step"], "review", "{}", n.out);
    assert!(n.has("its seal took the main branch in after its trial"), "{}", n.out);
    assert_eq!(r.gdd(&["launch", "standing-checks", "review"]).code, 0);
}

/// A change whose caps are spent, set aside because the person left it to the orchestrator: the
/// message that tells them goes as a file the layer reads, with no question in it and 150 words at
/// most, and is sent as it is.
#[test]
fn setting_aside_a_spent_change_the_person_left_to_you_sends_a_message_that_asks_nothing() {
    let bp = BLUEPRINT.replace("      minutes_per_change: 600", "      minutes_per_change: 0");
    let r = Repo::with(&bp);
    let id = "g1";
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    let n = next_of(&r, id);
    assert_eq!(blocked_of(&n), "cap-spent");
    assert!(n.has("--stop \"<what is left>\" --message .gdd/stop.txt"), "{}", n.out);
    let why = "the new title is left for later";
    let unsent = r.gdd(&["brief", id, "--stop", why]);
    assert_eq!(unsent.facts["refused"], "message-uncounted", "{}", unsent.out);
    assert!(unsent.has(&format!("gdd brief {id} --stop \"<what is left>\" --message .gdd/stop.txt")), "{}", unsent.out);
    let message = |text: &str| {
        r.write_as_it_is(".gdd/stop.txt", text);
        r.path(".gdd/stop.txt").display().to_string()
    };
    let long = vec!["word"; 151].join(" ");
    for (text, code) in [
        ("The page works. Shall I try the title later?", "asks-a-question"),
        ("La página funciona. ¿Sigo con el título más tarde", "asks-a-question"),
        (long.as_str(), "too-long"),
    ] {
        let file = message(text);
        let refused = r.gdd(&["brief", id, "--stop", why, "--message", &file]);
        assert_eq!(refused.facts["refused"], code, "{text}: {}", refused.out);
    }
    assert!(r.log_lines(id).iter().all(|l| l["stop"].is_null()));
    let file = message(&vec!["word"; 150].join(" "));
    let set_aside = r.gdd(&["brief", id, "--stop", why, "--message", &file]);
    assert_eq!(set_aside.code, 0, "{}", set_aside.out);
    assert!(set_aside.has(&format!("to do: send the person {file} as it is, 150 words, with nothing before it or after it")), "{}", set_aside.out);
    let step = r.log_lines(id).pop().unwrap();
    assert_eq!((step["stop"]["reason"].as_str(), step["words"].as_u64()), (Some(why), Some(150)));
    assert_eq!(r.gdd(&["verify", id]).facts["errors"], 0);
    // --message goes with --stop.
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt", "--message", &file]).code, 2);
}

#[test]
fn status_messages_allow_url_queries_and_still_refuse_questions() {
    let r = Repo::new();
    let path = r.path(".gdd/stop.txt").display().to_string();
    for (id, text, asks) in [
        ("relative", "Queda pendiente el filtro /pedidos?estado=abierto", false),
        ("quoted", "Queda pendiente «/pedidos?estado=abierto».", false),
        ("after-quote", "See «/items?state=open»?", true),
        ("absolute", "See [the report](https://example.org/r?mode=open&order=asc).", false),
        ("after-link", "Is this [the report](https://example.org/r?mode=open)?", true),
        ("at-end", "Open https://example.org/r?mode=open?", true),
        ("before-link", "¿Ves el filtro /pedidos?estado=abierto", true),
    ] {
        r.write_as_it_is(".gdd/stop.txt", text);
        let stop = r.gdd(&["brief", id, "--stop", "The filter is pending", "--message", &path]);
        assert_eq!(stop.code, i32::from(asks), "{text}: {}", stop.out);
        if asks {
            assert_eq!(stop.facts["refused"], "asks-a-question", "{}", stop.out);
        } else {
            assert_eq!(r.log_lines(id).last().unwrap()["words"], text.split_whitespace().count());
        }
    }
}

/// Decision 213: a program that reads only the last line gets a refusal's why and what to do
/// instead, and the words of a usage error.
#[test]
fn the_last_line_carries_why_and_what_to_do_instead() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    let w = r.gdd(&["waiver", "g1", "--who", "Person", "--check", "lines_per_change", "--why", "It is big", "--backlog", "g1-size"]);
    assert_eq!((w.code, &w.facts["reason"]), (2, &json!("usage")), "{}", w.out);
    assert_eq!(w.facts["why"], "lines_per_change only tells the reviewer the size. Continue without a waiver.", "{}", w.out);
    let s = r.gdd(&["ship", "g1", "--describe"]);
    assert_eq!(s.facts["refused"], "out-of-order", "{}", s.out);
    assert!(s.facts["why"].as_str().unwrap().starts_with("g1 isn't ready to ship"), "{}", s.out);
    let instead = s.facts["instead"].as_str().unwrap();
    assert!(s.has(&format!("instead: {instead}")), "{}", s.out);
    let u = r.gdd(&["ship", "g1"]);
    assert_eq!((u.code, &u.facts["reason"]), (2, &json!("usage")), "{}", u.out);
    assert!(u.facts["why"].as_str().unwrap().contains("--done <where>"), "{}", u.out);
}

/// Decision 213: a waiver says where the person gave it, as an approval does, when they say so.
#[test]
fn a_waiver_says_where_the_person_gave_it() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    let waive = |extra: &[&str]| {
        let mut args = vec!["waiver", "g1", "--who", "Person", "--check", "rounds_per_change", "--limit", "rounds_per_change", "--to", "3", "--why", "One more round", "--backlog", "g1-more"];
        args.extend(extra);
        r.gdd(&args)
    };
    let w = waive(&["--where", "conversation"]);
    assert_eq!(w.code, 0, "{}", w.out);
    let w = waive(&[]);
    assert_eq!(w.code, 0, "{}", w.out);
    let waivers: Vec<_> = r.log_lines("g1").into_iter().filter(|e| e["event"] == "waiver").collect();
    assert_eq!(waivers[0]["where"], "conversation", "{waivers:?}");
    assert!(waivers[1].get("where").is_none(), "{waivers:?}");
}

/// Decision 223: a call clap can't parse ends like every other failure, with the usage as the way
/// on; help and the version print as they did.
#[test]
fn a_call_clap_refuses_ends_with_the_last_line() {
    let r = Repo::new();
    let u = r.gdd(&["waiver", "g1", "--bogus"]);
    assert_eq!((u.code, &u.facts["reason"]), (2, &json!("usage")), "{}", u.out);
    assert!(u.facts["why"].as_str().unwrap().contains("--bogus"), "{}", u.out);
    assert!(u.facts["instead"].as_str().unwrap().starts_with("gdd waiver"), "{}", u.out);
    let h = r.gdd(&["waiver", "--help"]);
    assert_eq!((h.code, &h.facts), (0, &json!(null)), "{}", h.out);
    let v = r.gdd(&["--version"]);
    assert_eq!(v.code, 0, "{}", v.out);
    assert!(v.out.starts_with("gdd "), "{}", v.out);
}
