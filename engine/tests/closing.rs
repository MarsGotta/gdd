//! Close: what a brief says closes its change, what waits once it is in use, and the verdict.

mod common;
use common::*;

const THREE: &str = "Expected: people find the status at once\nSignal: fewer messages asking whether it is up\nWhere: the support inbox\n";

/// A blueprint that says when a change that promised nothing closes by itself.
fn repo_with_days() -> Repo {
    Repo::with(&BLUEPRINT.replace(
        "context: []",
        "closing:\n  days: 7\n  who: the owner\ncontext: []",
    ))
}

fn brief_text(id: &str, closing: &str) -> String {
    let section = if closing.is_empty() {
        String::new()
    } else {
        format!("## Closing it\n\n{closing}\n")
    };
    format!(
        "---\ncontract: gdd/1\nid: {id}\nversion: 1\nscenarios: [{id}-1]\n---\n\n# A yellow change\n\n## Request\n\n\"Make it ok.\"\n\n{section}## Undoing it\n\nUndo: Revert the merge commit.\n"
    )
}

/// Seal and log a yellow brief that says `closing`, and return what `gdd brief` said.
fn brief_with(r: &Repo, id: &str, closing: &str) -> Run {
    brief_with_rules(r, id, closing, &ok_feature(id))
}

fn brief_with_rules(r: &Repo, id: &str, closing: &str, rules: &str) -> Run {
    let (md, feature) = (
        format!("gdd/briefs/{id}.md"),
        format!("features/{id}.feature"),
    );
    r.write_as_it_is(&md, &brief_text(id, closing));
    r.write(&feature, rules);
    assert_eq!(r.gdd(&["seal", id, &md, &feature]).code, 0);
    r.gdd(&["brief", id, &md, &feature, "--paths", "src/core/app.txt"])
}

fn merged_and_shipped(r: &Repo, id: &str) {
    let rv = r.report(id, "review", &r.review_pass(id, "yellow", ""), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    let s = r.gdd(&["ship", id, "--merge"]);
    assert_eq!(s.code, 0, "{}", s.out);
    // What the ship says next is that it is in use, with no command to run, and what waits.
    assert_eq!(s.facts["next"], "in-use", "{}", s.out);
    assert_eq!(s.facts["next_command"], "", "{}", s.out);
    assert!(
        s.has(&format!(
            "in use, waiting for a verdict: {id}, 0 minutes; expected: "
        )),
        "{}",
        s.out
    );
    assert!(s.has("with no question and no offer to look"), "{}", s.out);
}

/// A yellow change whose brief says `closing`, through every step and in the main branch.
fn yellow_shipped(r: &Repo, id: &str, closing: &str) {
    shipped_with_rules(r, id, closing, &ok_feature(id));
}

fn shipped_with_rules(r: &Repo, id: &str, closing: &str, rules: &str) {
    let b = brief_with_rules(r, id, closing, rules);
    assert_eq!(b.code, 0, "{}", b.out);
    let feature = format!("features/{id}.feature");
    let a = r.gdd(&[
        "approve",
        id,
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        &feature,
    ]);
    assert_eq!(a.code, 0, "{}", a.out);
    r.commit_on(
        &format!("gdd-seal/{id}"),
        None,
        &[(&format!("tests/{id}.sh"), "true\n")],
        "Seal its test",
    );
    let proofs = format!("```json\n[{{\"check\":\"tests\",\"case\":\"rejects\",\"test\":\"says_ok\",\"scenario\":\"{id}-1\",\"example\":\"tests/{id}.sh:1\",\"wrong\":\"prints nothing\",\"command\":\"sh tests/run.sh\",\"exit\":1,\"tail\":\"FAILED\"}}]\n```\n");
    let c = r.report(
        id,
        "checks",
        &format!("Sealed.\n{proofs}{}", report_block("gdd-checks", "sealed")),
        &[],
    );
    assert_eq!(c.code, 0, "{}", c.out);
    let start = r.git(&["rev-parse", &format!("gdd-seal/{id}")]);
    r.commit_on(
        &format!("work/{id}"),
        Some(&start),
        &[("src/core/app.txt", "ok, built\n")],
        "Build",
    );
    let built = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.code, 0, "{}", g.out);
    merged_and_shipped(r, id);
}

/// A green change with no brief file, in the main branch: it promised nothing.
fn green_shipped(r: &Repo, id: &str) {
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on(
        &format!("work/{id}"),
        Some("main"),
        &[("src/ui/page.txt", &format!("a better page, by {id}\n"))],
        "Fix the page",
    );
    let built = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    let rv = r.report(id, "review", &r.review_pass(id, "green", ""), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    r.git(&[
        "merge",
        "-q",
        "--no-ff",
        "-m",
        "Merge it",
        &format!("work/{id}"),
    ]);
    assert_eq!(r.gdd(&["ship", id, "--done", "main"]).code, 0);
}

fn verdict(r: &Repo, id: &str, verdict: &str, saw: &str) -> Run {
    let mut args = vec![
        "close",
        id,
        "--verdict",
        verdict,
        "--who",
        "Person",
        "--where",
        "conversation",
        "--saw",
        saw,
    ];
    if verdict != "yes" {
        args.extend(["--missing-gate", "none"]);
    }
    r.gdd(&args)
}

/// The clock, this many days from now.
fn in_days(days: i64) -> String {
    gdd::time::format(gdd::time::now() + days * 86_400)
}

#[test]
fn a_brief_says_how_it_closes_or_is_refused() {
    let r = Repo::new();
    // No section: refused, with the form to add.
    let none = brief_with(&r, "y1", "");
    assert_eq!(none.facts["refused"], "closing-form", "{}", none.out);
    assert!(
        none.has("## Closing it") && none.has("Nothing to close: <why>"),
        "{}",
        none.out
    );
    assert!(none.has("gdd seal y1 gdd/briefs/y1.md"), "{}", none.out);
    // The template left as it came: refused too.
    let template = brief_with(&r, "y1", "Expected: <what changes>\nSignal: s\nWhere: w\n");
    assert_eq!(
        template.facts["refused"], "closing-form",
        "{}",
        template.out
    );
    // Both forms at once say nothing.
    let both = brief_with(&r, "y1", &format!("{THREE}Nothing to close: a rename\n"));
    assert_eq!(both.facts["refused"], "closing-form", "{}", both.out);
    assert!(r.log_lines("y1").iter().all(|e| e["step"] != "brief"));
    // The three lines: kept in the brief step, and shown with what the person approves.
    let b = brief_with(&r, "y1", THREE);
    assert_eq!(b.code, 0, "{}", b.out);
    let step = r.log_lines("y1").pop().unwrap();
    assert_eq!(
        step["closing"]["expected"],
        "people find the status at once"
    );
    assert_eq!(
        step["closing"]["signal"],
        "fewer messages asking whether it is up"
    );
    assert_eq!(step["closing"]["where"], "the support inbox");
    assert!(
        b.has("closes: expected people find the status at once; signal fewer messages asking whether it is up; looked at the support inbox"),
        "{}",
        b.out
    );
}

#[test]
fn nothing_to_close_is_a_line_the_person_approves_too() {
    let r = Repo::new();
    let b = brief_with(&r, "y1", "Nothing to close: it only renames a file\n");
    assert_eq!(b.code, 0, "{}", b.out);
    let step = r.log_lines("y1").pop().unwrap();
    assert_eq!(step["closing"]["nothing"], "it only renames a file");
    assert!(
        b.has("closes: nothing to close, it only renames a file"),
        "{}",
        b.out
    );
}

#[test]
fn a_change_that_promised_something_waits_for_a_verdict_and_stops_nothing() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.code, 0, "{}", n.out);
    assert_eq!(n.facts["state"]["next"]["step"], "in-use", "{}", n.out);
    assert_eq!(n.facts["state"]["close"], "waiting");
    // Close never starts by itself: the step names no command to run.
    assert_eq!(n.facts["state"]["next"]["command"], "");
    assert!(!n.has("run: "), "{}", n.out);
    assert!(
        n.has("expected: people find the status at once"),
        "{}",
        n.out
    );
    assert!(n.has("Close never starts by itself"), "{}", n.out);
    // The project's next keeps it in sight, with how long it has been in use.
    let p = r.gdd(&["next"]);
    assert!(
        p.has(
            "in use, waiting for a verdict: y1, 0 minutes; expected: people find the status at once"
        ),
        "{}",
        p.out
    );
    assert_eq!(p.facts["in_use"][0]["id"], "y1");
    // Another change starts as if nothing waited.
    let b = r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(b.facts["next"], "build", "{}", b.out);
    assert_eq!(r.gdd(&["verify", "y1"]).facts["errors"], 0);
}

#[test]
fn the_person_gives_the_verdict_and_only_a_yes_or_a_no_closes() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    // Looking writes nothing: it says what to gather, from where not, and names the question.
    let lines = r.log_lines("y1").len();
    let look = r.gdd(&["close", "y1"]);
    assert_eq!(look.code, 0, "{}", look.out);
    for said in [
        "expected: people find the status at once",
        "signal: fewer messages asking whether it is up",
        "where: the support inbox",
        "Never from the builder's report",
        "propose no verdict",
        "run: gdd ask y1 --of close",
    ] {
        assert!(look.has(said), "{said}: {}", look.out);
    }
    assert_eq!(r.log_lines("y1").len(), lines);
    // The question waits for the person, and what answers it is their verdict.
    let ask = r.gdd(&[
        "ask",
        "y1",
        "--of",
        "close",
        "Fewer messages were expected. The inbox has 3 this week and 9 the week before. Did it help: yes, not yet or no?",
    ]);
    assert_eq!(ask.code, 0, "{}", ask.out);
    assert!(ask.has("gdd close y1 --verdict"), "{}", ask.out);
    let asked = r.log_lines("y1").len();
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "wait", "{}", n.out);
    assert_eq!(n.facts["state"]["next"]["blocked"], "needs-person");
    assert_eq!(n.code, 0, "a wait for the person is no failure: {}", n.out);
    // A not-yet keeps it in use and in sight.
    let not_yet = verdict(&r, "y1", "not-yet", "Too early: one week of messages");
    assert_eq!(not_yet.code, 0, "{}", not_yet.out);
    assert_eq!(not_yet.facts["next"], "in-use", "{}", not_yet.out);
    let event = r.log_lines("y1").pop().unwrap();
    assert_eq!(event["event"], "close");
    assert_eq!(event["verdict"], "not-yet");
    assert_eq!(event["who"], "Person");
    assert_eq!(event["ask"], asked);
    let n = r.gdd(&["next"]);
    assert!(
        n.has("in use, waiting for a verdict: y1, 0 minutes, Person looked 0 minutes ago and said not-yet"),
        "{}",
        n.out
    );
    // A yes closes it, and nothing follows.
    let yes = verdict(&r, "y1", "yes", "Three messages this month");
    assert_eq!(yes.code, 0, "{}", yes.out);
    assert_eq!(yes.facts["next"], "done", "{}", yes.out);
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["close"], "closed", "{}", n.out);
    assert!(n.has("closed, Person said yes"), "{}", n.out);
    let again = verdict(&r, "y1", "no", "On second thought");
    assert_eq!(again.facts["refused"], "out-of-order", "{}", again.out);
    let ask = r.gdd(&["ask", "y1", "--of", "close", "Did it help?"]);
    assert_eq!(ask.facts["refused"], "out-of-order", "{}", ask.out);
    assert!(!r.gdd(&["next"]).has("in use, waiting"));
    assert_eq!(r.gdd(&["verify", "y1"]).facts["errors"], 0);
}

#[test]
fn a_no_closes_and_names_its_two_ways_out() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    let no = r.gdd(&[
        "close",
        "y1",
        "--verdict",
        "no",
        "--missing-gate",
        "none",
        "--who",
        "Person",
        "--where",
        "conversation",
        "--saw",
        "As many messages as before",
        "--then",
        "none",
    ]);
    assert_eq!(no.code, 0, "{}", no.out);
    assert!(no.has("a new request in the backlog"), "{}", no.out);
    assert!(no.has("load gdd-adjust"), "{}", no.out);
    assert_eq!(no.facts["next"], "done", "{}", no.out);
    let event = r.log_lines("y1").pop().unwrap();
    assert_eq!(event["verdict"], "no");
    assert_eq!(event["then"], "none");
    // Its log is not opened again: what comes next has an id of its own.
    let brief = r.gdd(&["brief", "y1", "--paths", "src/core/app.txt"]);
    assert_eq!(brief.facts["refused"], "out-of-order", "{}", brief.out);
}

#[test]
fn a_verdict_needs_a_change_in_use_a_person_and_what_they_saw() {
    let r = Repo::new();
    assert_eq!(
        r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code,
        0
    );
    let early = verdict(&r, "g1", "yes", "It looks fine");
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    let ask = r.gdd(&["ask", "g1", "--of", "close", "Did it help?"]);
    assert_eq!(ask.facts["refused"], "out-of-order", "{}", ask.out);
    assert_eq!(r.gdd(&["close", "g1"]).facts["refused"], "out-of-order");
    yellow_shipped(&r, "y1", THREE);
    let lines = r.log_lines("y1").len();
    assert_eq!(verdict(&r, "y1", "maybe", "It looks fine").code, 2);
    assert_eq!(verdict(&r, "y1", "yes", " ").code, 2);
    assert_eq!(verdict(&r, "y1", "yes", "<what they saw>").code, 2);
    let nobody = r.gdd(&["close", "y1", "--verdict", "yes", "--saw", "Fewer messages"]);
    assert_eq!(nobody.code, 2, "{}", nobody.out);
    assert_eq!(r.log_lines("y1").len(), lines);
}

#[test]
fn what_promised_nothing_closes_by_itself_after_the_blueprints_days() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "done", "{}", n.out);
    assert_eq!(n.facts["state"]["close"], "quiet", "{}", n.out);
    assert!(
        n.has("it closes by itself in 7 days 0 hours")
            || n.has("it closes by itself in 6 days 23 hours"),
        "{}",
        n.out
    );
    assert!(!r.gdd(&["next"]).has("in use, waiting"));
    // In the meantime the person named in the blueprint can still say something.
    let look = r.gdd(&["close", "g1"]);
    assert!(
        look.has("the owner can still give a verdict"),
        "{}",
        look.out
    );
    assert!(!look.has("run: "), "{}", look.out);
    // Its days go by with nothing recorded against it: closed, and no verdict follows.
    let later = in_days(8);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "closed", "{}", n.out);
    assert!(n.has("closed, by itself"), "{}", n.out);
    let late = r.gdd_env(
        &[
            "close",
            "g1",
            "--verdict",
            "no",
            "--missing-gate",
            "none",
            "--who",
            "Person",
            "--where",
            "conversation",
            "--saw",
            "The page broke",
        ],
        &[("GDD_NOW", &later)],
    );
    assert_eq!(late.facts["refused"], "out-of-order", "{}", late.out);
    assert!(late.has("load gdd-adjust"), "{}", late.out);
}

#[test]
fn an_adjustment_record_keeps_it_from_closing_by_itself() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    let h = r.gdd(&[
        "step",
        "blueprint",
        "adjust",
        "--change",
        "g1",
        "--crack",
        "no check read the page",
        "--proposal",
        "a check that reads the page",
    ]);
    assert_eq!(h.code, 0, "{}", h.out);
    let later = in_days(8);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert!(n.has("an adjustment record names it"), "{}", n.out);
    let p = r.gdd_env(&["next"], &[("GDD_NOW", &later)]);
    assert!(
        p.has("in use, waiting for a verdict: g1, 8 days"),
        "{}",
        p.out
    );
    let no = r.gdd_env(
        &[
            "close",
            "g1",
            "--verdict",
            "no",
            "--missing-gate",
            "none",
            "--who",
            "Person",
            "--where",
            "conversation",
            "--saw",
            "The page broke",
        ],
        &[("GDD_NOW", &later)],
    );
    assert_eq!(no.code, 0, "{}", no.out);
}

#[test]
fn a_log_from_before_reads_as_closed_when_it_shipped() {
    // The blueprint names no days and the brief no closing, as before the layer knew Close.
    let r = Repo::new();
    green_shipped(&r, "g1");
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "done", "{}", n.out);
    assert_eq!(n.facts["state"]["close"], "closed", "{}", n.out);
    // An adjustment record that names it afterwards doesn't open it.
    let h = r.gdd(&[
        "step",
        "blueprint",
        "adjust",
        "--change",
        "g1",
        "--crack",
        "no check read the page",
        "--proposal",
        "a check that reads the page",
    ]);
    assert_eq!(h.code, 0, "{}", h.out);
    let later = in_days(1);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "closed", "{}", n.out);
    assert!(!r.gdd(&["next"]).has("in use, waiting"));
    assert_eq!(r.gdd(&["verify", "--all"]).facts["errors"], 0);
}

#[test]
fn a_verdict_written_wrong_is_voided_and_the_change_waits_again() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    let shipped = r.log_lines("y1").len().to_string();
    assert_eq!(verdict(&r, "y1", "yes", "Fewer messages").code, 0);
    let line = r.log_lines("y1").len().to_string();
    // No line that judged the change is voided once it shipped. Its verdict can be.
    let ship = r.gdd(&["correct", "y1", "--line", &shipped, "--void", "--who", "P", "--why", "reopen it"]);
    assert_eq!(ship.facts["refused"], "out-of-order", "{}", ship.out);
    let void = r.gdd(&[
        "correct",
        "y1",
        "--line",
        &line,
        "--void",
        "--who", "P", "--why",
        "they said not yet",
    ]);
    assert_eq!(void.code, 0, "{}", void.out);
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert_eq!(verdict(&r, "y1", "not-yet", "Too early").code, 0);
}

#[test]
fn verify_finds_a_verdict_written_before_the_change_shipped() {
    let r = Repo::new();
    assert_eq!(
        r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code,
        0
    );
    let mut log = r.read("gdd/log/g1.jsonl");
    log.push_str(&format!(
        "{{\"contract\":\"gdd/1\",\"ts\":\"{}\",\"brief\":\"g1\",\"event\":\"close\",\"verdict\":\"yes\",\"who\":\"Person\",\"where\":\"conversation\",\"saw\":\"It looks fine\"}}\n",
        in_days(0)
    ));
    r.write("gdd/log/g1.jsonl", &log);
    let v = r.gdd(&["verify", "g1", "--no-git"]);
    assert_eq!(v.code, 1, "{}", v.out);
    assert!(v.has("a verdict before the change shipped"), "{}", v.out);
}

#[test]
fn only_a_change_is_closed() {
    let r = repo_with_days();
    for id in ["standing-checks", "blueprint"] {
        let look = r.gdd(&["close", id]);
        assert_eq!(look.facts["refused"], "out-of-order", "{}", look.out);
        let ask = r.gdd(&["ask", id, "--of", "close", "Did it help?"]);
        assert_eq!(ask.facts["refused"], "out-of-order", "{}", ask.out);
        assert_eq!(verdict(&r, id, "yes", "It looks fine").code, 1);
        assert!(!r.path(&format!("gdd/log/{id}.jsonl")).is_file());
    }
}

#[test]
fn how_it_closes_is_part_of_what_the_person_approved() {
    let r = Repo::new();
    assert_eq!(brief_with(&r, "y1", THREE).code, 0);
    let approve = |r: &Repo| {
        r.gdd(&[
            "approve",
            "y1",
            "--of",
            "brief",
            "--who",
            "Person",
            "--where",
            "conversation",
            "features/y1.feature",
        ])
    };
    assert_eq!(approve(&r).code, 0);
    assert_eq!(r.gdd(&["next", "y1"]).facts["state"]["approved"], true);
    // Promising nothing instead, once approved, asks for the yes again and shows the new line.
    let b = brief_with(&r, "y1", "Nothing to close: nobody would notice");
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(b.facts["next"], "ask", "{}", b.out);
    assert!(
        b.has("closes: nothing to close, nobody would notice"),
        "{}",
        b.out
    );
    // A brief step that names no file keeps what the last one said.
    assert_eq!(approve(&r).code, 0);
    let again = r.gdd(&["brief", "y1", "--paths", "src/core/app.txt"]);
    assert_eq!(again.code, 0, "{}", again.out);
    assert_eq!(
        r.log_lines("y1").pop().unwrap()["closing"]["nothing"],
        "nobody would notice"
    );
}

#[test]
fn a_first_brief_with_files_needs_the_brief_that_says_how_it_closes() {
    let r = Repo::new();
    let (other, feature) = ("gdd/briefs/y1-brief.md", "features/y1.feature");
    r.write_as_it_is(other, &brief_text("y1", THREE));
    r.write(feature, &ok_feature("y1"));
    assert_eq!(r.gdd(&["seal", "y1", other, feature]).code, 0);
    for files in [vec![feature], vec![other, feature]] {
        let mut args = vec!["brief", "y1"];
        args.extend(files);
        args.extend(["--paths", "src/core/app.txt"]);
        let b = r.gdd(&args);
        assert_eq!(b.facts["refused"], "closing-form", "{}", b.out);
        assert!(b.has("gdd seal y1 gdd/briefs/y1.md"), "{}", b.out);
    }
}

/// A signal such as `< 200 ms at the 95th percentile` is the person's line, not a placeholder:
/// the flags, a brief's `## Closing it` and its `## Undoing it` read a placeholder as a check's
/// command does, a phrase inside `<...>`, or a line that is nothing but one `<...>`.
#[test]
fn a_line_that_starts_with_less_than_is_no_placeholder() {
    let r = Repo::new();
    let signal = "< 200 ms at the 95th percentile";
    let promise = |signal: &str| {
        let promise = ["--expected", "the page opens sooner", "--signal", signal, "--where", "the load monitor"];
        r.gdd(&[&["brief", "g1", "--paths", "src/ui/page.txt", "--request", "Open the page sooner"][..], &promise].concat())
    };
    for template in ["<what will show it, from where the builder can't write>", "<signal>", "the <time the page takes to open>"] {
        let left = promise(template);
        assert_eq!(left.code, 2, "{template}: {}", left.out);
        assert!(left.has("--signal is one line, with no placeholder left in it"), "{}", left.out);
    }
    let b = promise(signal);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.log_lines("g1").pop().unwrap()["closing"]["signal"], signal);
    // A brief file's `## Closing it` reads it the same way.
    let phrase = brief_with(&r, "y1", "Expected: a\nSignal: the <time the page takes to open>\nWhere: c\n");
    assert_eq!(phrase.facts["refused"], "closing-form", "{}", phrase.out);
    let b = brief_with(&r, "y1", &format!("Expected: it opens sooner\nSignal: {signal}\nWhere: the load monitor\n"));
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.log_lines("y1").pop().unwrap()["closing"]["signal"], signal);
    // And so does a red brief's `## Undoing it`.
    let undo = |line: &str| {
        let r = Repo::new();
        let closing = "## Closing it\n\nNothing to close: it promises nothing to whoever uses it\n";
        r.write_as_it_is("gdd/briefs/r1.md", &format!("---\ncontract: gdd/1\nid: r1\nversion: 1\n---\n\n# Pay\n\n## Undoing it\n\n{line}\n\n{closing}"));
        r.write("features/r1.feature", &ok_feature("r1"));
        let files = ["gdd/briefs/r1.md", "features/r1.feature"];
        assert_eq!(r.gdd(&[&["seal", "r1"][..], &files].concat()).code, 0);
        let b = r.gdd(&[&["brief", "r1"][..], &files, &["--paths", "src/pay/pay.txt"]].concat());
        (b, r.log_lines("r1").pop().map(|e| e["undoing"].clone()))
    };
    let (left, _) = undo("Undo: revert <the merge commit of the change>");
    assert_eq!(left.facts["refused"], "undoing-form", "{}", left.out);
    let (b, undoing) = undo("Undo: < 5 minutes: turn the flag off");
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(undoing, Some(serde_json::json!({"undo": "< 5 minutes: turn the flag off"})));
}

#[test]
fn where_no_approval_is_due_the_person_still_hears_how_it_closes() {
    let r = Repo::with(&BLUEPRINT.replace(
        "checks: [brief-approval, seal, tests, slow, review]",
        "checks: [seal, tests, slow, review]",
    ));
    let b = brief_with(&r, "y1", "Nothing to close: it only renames a file");
    assert_eq!(b.code, 0, "{}", b.out);
    assert!(
        b.has("Tell the person what will close it, in a line: closes: nothing to close, it only renames a file"),
        "{}",
        b.out
    );
}

#[test]
fn the_wait_for_a_verdict_is_no_work_on_the_change() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    let before = r.gdd(&["limits", "y1"]).out;
    let later = in_days(2);
    let ask = r.gdd_env(
        &["ask", "y1", "--of", "close", "Did it help?"],
        &[("GDD_NOW", &later)],
    );
    assert_eq!(ask.code, 0, "{}", ask.out);
    let yes = r.gdd_env(
        &[
            "close",
            "y1",
            "--verdict",
            "yes",
            "--who",
            "Person",
            "--where",
            "conversation",
            "--saw",
            "Fewer messages",
        ],
        &[("GDD_NOW", &in_days(3))],
    );
    assert_eq!(yes.code, 0, "{}", yes.out);
    let after = r
        .gdd_env(&["limits", "y1"], &[("GDD_NOW", &in_days(3))])
        .out;
    let minutes = |out: &str| {
        out.lines()
            .find(|l| l.starts_with("minutes"))
            .map(str::to_string)
    };
    assert_eq!(minutes(&after), minutes(&before), "{after}");
}

#[test]
fn the_answer_to_whether_it_helped_is_a_verdict() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    assert_eq!(
        r.gdd(&["ask", "y1", "--of", "close", "Did it help?"]).code,
        0
    );
    let answer = r.gdd(&["answer", "y1", "no, nobody uses it"]);
    assert_eq!(answer.facts["refused"], "verdict", "{}", answer.out);
    assert!(answer.has("gdd close y1 --verdict"), "{}", answer.out);
    // Looking again while the question is out names the verdict, not a second question.
    let look = r.gdd(&["close", "y1"]);
    assert_eq!(look.code, 0, "{}", look.out);
    assert!(look.has("run: gdd close y1 --verdict"), "{}", look.out);
    assert!(!look.has("--of close"), "{}", look.out);
}

#[test]
fn what_promised_nothing_waits_once_someone_looked_or_asked() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    assert_eq!(verdict(&r, "g1", "not-yet", "Too early to say").code, 0);
    let later = in_days(8);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert!(
        n.has("it promised nothing, and Person said not yet"),
        "{}",
        n.out
    );
    green_shipped(&r, "g2");
    assert_eq!(
        r.gdd(&["ask", "g2", "--of", "close", "Did it help?"]).code,
        0
    );
    let n = r.gdd_env(&["next", "g2"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert_eq!(n.facts["state"]["next"]["step"], "wait", "{}", n.out);
    let no = r.gdd_env(
        &[
            "close",
            "g2",
            "--verdict",
            "no",
            "--missing-gate",
            "none",
            "--who",
            "Person",
            "--where",
            "conversation",
            "--saw",
            "It broke the page",
        ],
        &[("GDD_NOW", &later)],
    );
    assert_eq!(no.code, 0, "{}", no.out);
}

#[test]
fn an_adjustment_record_from_before_the_ship_names_nothing_in_use() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    let h = r.gdd_env(
        &[
            "step",
            "blueprint",
            "adjust",
            "--change",
            "g1",
            "--crack",
            "found in review",
            "--proposal",
            "a check",
        ],
        &[("GDD_NOW", &in_days(-1))],
    );
    assert_eq!(h.code, 0, "{}", h.out);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &in_days(8))]);
    assert_eq!(n.facts["state"]["close"], "closed", "{}", n.out);
}

#[test]
fn a_change_named_by_an_adjustment_has_nothing_to_gather_and_metrics_see_it() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    let h = r.gdd(&[
        "step",
        "blueprint",
        "adjust",
        "--change",
        "g1",
        "--crack",
        "no check read the page",
        "--proposal",
        "a check that reads the page",
    ]);
    assert_eq!(h.code, 0, "{}", h.out);
    let look = r.gdd(&["close", "g1"]);
    assert!(
        look.has("there is nothing written to gather"),
        "{}",
        look.out
    );
    assert!(look.has("run: gdd ask g1 --of close"), "{}", look.out);
    assert!(!look.has("Gather what is seen"), "{}", look.out);
    for args in [vec!["metrics", "g1"], vec!["metrics", "--all"]] {
        let m = r.gdd(&args);
        let compact = m.out.replace(": ", ":");
        assert!(
            compact.contains("\"close\":\"waiting\""),
            "{args:?}: {}",
            m.out
        );
    }
    let adjustment = h.facts["line"].as_u64().unwrap().to_string();
    // Voiding the record that named it is said by verify.
    let void = r.gdd(&[
        "correct",
        "blueprint",
        "--line",
        &adjustment,
        "--void",
        "--who", "P", "--why",
        "wrong change",
    ]);
    assert_eq!(void.code, 0, "{}", void.out);
    assert!(
        r.gdd(&["verify", "blueprint"])
            .has("an adjustment record that names g1")
    );
}

#[test]
fn only_a_yes_or_a_no_closes_and_the_flags_say_what_they_hold() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    let mut log = r.read("gdd/log/y1.jsonl");
    log.push_str(&format!(
        "{{\"contract\":\"gdd/1\",\"ts\":\"{}\",\"brief\":\"y1\",\"event\":\"close\",\"verdict\":\"maybe\",\"who\":\"Person\",\"where\":\"conversation\",\"saw\":\"x\"}}\n",
        in_days(0)
    ));
    r.write("gdd/log/y1.jsonl", &log);
    assert_eq!(r.gdd(&["next", "y1"]).facts["state"]["close"], "waiting");
    let then = r.gdd(&[
        "close",
        "y1",
        "--verdict",
        "no",
        "--missing-gate",
        "none",
        "--who",
        "Person",
        "--where",
        "conversation",
        "--saw",
        "Nobody uses it",
        "--then",
        "<the backlog item>",
    ]);
    assert_eq!(then.code, 2, "{}", then.out);
    let stray = r.gdd(&["close", "y1", "--who", "Person", "--saw", "Nobody uses it"]);
    assert_eq!(stray.code, 2, "{}", stray.out);
}

#[test]
fn an_unreadable_closing_in_the_blueprint_is_said() {
    for closing in [
        "closing:\n  days: 7 days\n",
        "closing:\n  days: -3\n",
        "closing: 7\n",
        "closing:\n  who: [Mar, Ana]\n",
    ] {
        let r = Repo::with(&BLUEPRINT.replace("context: []", &format!("{closing}context: []")));
        let n = r.gdd(&["next"]);
        assert!(n.has("the blueprint: closing."), "{closing}: {}", n.out);
    }
}

#[test]
fn what_nobody_had_checked_is_the_first_thing_to_look_at() {
    let r = Repo::new();
    let rules = format!(
        "{}\n  @unverified\n  Rule: The carrier answers within a day\n",
        ok_feature("u1")
    );
    shipped_with_rules(&r, "u1", THREE, &rules);
    let look = r.gdd(&["close", "u1"]);
    assert_eq!(look.code, 0, "{}", look.out);
    assert!(look.has("nobody had checked them"), "{}", look.out);
    // The brief step keeps it: the seal's commit may be gone by then.
    let brief = r
        .log_lines("u1")
        .into_iter()
        .find(|v| v["step"] == "brief")
        .unwrap();
    assert_eq!(
        brief["unchecked"],
        serde_json::json!(["The carrier answers within a day"])
    );
    assert!(
        look.has("unchecked: The carrier answers within a day"),
        "{}",
        look.out
    );

    // A change that took nothing on trust says nothing about it.
    let plain = Repo::new();
    yellow_shipped(&plain, "y1", THREE);
    let look = plain.gdd(&["close", "y1"]);
    assert!(!look.has("unchecked"), "{}", look.out);
}

/// Run git with a commit date some days from now, as a revert made later would have.
fn git_in_days(r: &Repo, days: i64, args: &[&str]) {
    let date = format!("{} +0000", gdd::time::now() + days * 86_400);
    let mut c = std::process::Command::new("git");
    c.arg("-C")
        .arg(r.path(""))
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_COMMITTER_DATE", &date);
    let o = own_config(&mut c).output().unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

/// Revert the merge that brought the last change into the main branch.
fn revert_the_merge(r: &Repo, days: i64) {
    let merge = r.git(&["log", "--merges", "-1", "--format=%H"]);
    git_in_days(r, days, &["revert", "--no-edit", "-m", "1", &merge]);
}

#[test]
fn a_revert_keeps_what_promised_nothing_from_closing_by_itself() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    revert_the_merge(&r, 0);
    let later = in_days(8);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert!(n.has("what it shipped was reverted"), "{}", n.out);
    let all = r.gdd_env(&["next"], &[("GDD_NOW", &later)]);
    assert!(
        all.has("in use, waiting for a verdict: g1, 8 days"),
        "{}",
        all.out
    );
    let look = r.gdd_env(&["close", "g1"], &[("GDD_NOW", &later)]);
    assert!(
        look.has("was reverted in the main branch 8 days"),
        "{}",
        look.out
    );
    assert_eq!(look.facts["undone"], r.git(&["rev-parse", "HEAD"]));
    let m = r.gdd_env(&["metrics", "--all", "--summary"], &[("GDD_NOW", &later)]);
    assert!(
        m.has("shipped and reverted later in the main branch: green 1 of 1"),
        "{}",
        m.out
    );
}

#[test]
fn a_revert_counts_even_when_it_was_reverted_in_turn() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    revert_the_merge(&r, 0);
    let revert = r.git(&["rev-parse", "HEAD"]);
    git_in_days(&r, 0, &["revert", "--no-edit", &revert]);
    // The change went out once, whatever came after: the person is asked about it.
    let later = in_days(8);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    let m = r.gdd_env(&["metrics", "--all", "--summary"], &[("GDD_NOW", &later)]);
    assert!(
        m.has("shipped and reverted later in the main branch: green 1 of 1"),
        "{}",
        m.out
    );
}

#[test]
fn with_no_days_in_the_blueprint_a_revert_changes_nothing_at_close() {
    let r = Repo::new();
    green_shipped(&r, "g1");
    let before = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(before.has("main branch: green 0 of 1"), "{}", before.out);
    // Dated before the ship, so only the lack of days keeps it closed.
    revert_the_merge(&r, -1);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["close"], "closed", "{}", n.out);
    let m = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(m.has("main branch: green 1 of 1"), "{}", m.out);
    // Where git has no main branch to read, the summary says so and counts nothing.
    let blind = r.gdd_env(
        &["metrics", "--all", "--summary"],
        &[("GDD_MAIN", "no-such-branch")],
    );
    assert!(blind.has("main branch: not read from git"), "{}", blind.out);
}

#[test]
fn a_revert_after_its_days_leaves_it_closed_and_the_metrics_still_count_it() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    revert_the_merge(&r, 8);
    let later = in_days(9);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "closed", "{}", n.out);
    let m = r.gdd_env(&["metrics", "g1"], &[("GDD_NOW", &later)]);
    let compact = m.out.replace(": ", ":");
    assert!(
        compact.contains(&format!("\"undone\":\"{}\"", r.git(&["rev-parse", "HEAD"]))),
        "{}",
        m.out
    );
}

#[test]
fn a_change_that_expected_something_shows_its_revert_with_what_to_look_at() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    assert!(!r.gdd(&["close", "y1"]).has("was reverted"));
    // The change's log came in with the merge and went on after it, so git stops there: the
    // person keeps the log and goes on, and the commit still carries the line git writes.
    r.commit("Record the ship");
    let merge = r.git(&["log", "--merges", "-1", "--format=%H"]);
    assert!(!git_ok(
        &r.path(""),
        &["revert", "--no-edit", "-m", "1", &merge]
    ));
    r.git(&["add", "-A"]);
    r.git(&["-c", "core.editor=true", "revert", "--continue"]);
    let look = r.gdd(&["close", "y1"]);
    assert!(look.has("was reverted in the main branch"), "{}", look.out);
    assert!(
        look.has("expected: people find the status at once"),
        "{}",
        look.out
    );
    // It waited for a verdict before the revert, and it still does.
    assert_eq!(r.gdd(&["next", "y1"]).facts["state"]["close"], "waiting");
}

#[test]
fn the_question_about_a_change_in_use_is_the_only_one_in_its_log() {
    let r = Repo::new();
    yellow_shipped(&r, "y1", THREE);
    assert_eq!(r.gdd(&["ask", "y1", "--of", "close", "Did it help?"]).code, 0);
    // Another question in that log would end it without a verdict.
    let other = r.gdd(&["ask", "y1", "--of", "decision", "Keep the colours?"]);
    assert_eq!(other.facts["refused"], "one-question", "{}", other.out);
    assert_eq!(r.gdd(&["next", "y1"]).facts["state"]["close"], "waiting");
    // In another log it holds nothing back and isn't named, because it stops nothing.
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt"]).code, 0);
    let next = r.gdd(&["ask", "g2", "--of", "decision", "Two decimals?"]);
    assert_eq!(next.code, 0, "{}", next.out);
    assert_eq!(next.facts["also_waiting"], serde_json::json!([]));
}

/// A fix of what a change shipped says which one (decision 143): `gdd color` names a recent change
/// its paths share, the fix closes once an adjustment record names what it fixed, and the metrics
/// count the escape.
#[test]
fn a_fix_says_what_it_fixes_and_closes_once_adjust_looked_at_it() {
    let r = repo_with_days();
    green_shipped(&r, "g1");
    // An older record about g1 looked at something else: it doesn't close a later fix.
    let old = r.gdd(&["step", "blueprint", "adjust", "--change", "g1", "--crack", "an older crack", "--proposal", "nothing"]);
    assert_eq!(old.code, 0, "{}", old.out);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    // Sharing a path says nothing: only where its row of the backlog came from does.
    let c = r.gdd(&["color", "g2", "--paths", "src/ui/page.txt"]);
    assert!(c.facts["may_fix"].is_null(), "{}", c.out);
    assert_eq!(r.gdd(&["backlog", "add", "g2", "--what", "The page holds up", "--color", "green"]).code, 0);
    r.commit("Bookkeeping of g1: its log, the journals and the backlog");
    let c = r.gdd(&["color", "g2", "--paths", "src/ui/page.txt"]);
    assert_eq!(c.facts["may_fix"], serde_json::json!(["g1"]), "{}", c.out);
    assert!(c.has("g2 was left in the backlog when g1 shipped"), "{}", c.out);
    assert!(c.has("brief it with --fixes g1"), "{}", c.out);
    let wrong = r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt", "--fixes", "g9"]);
    assert_ne!(wrong.code, 0, "{}", wrong.out);
    assert!(wrong.has("--fixes names a change that shipped"), "{}", wrong.out);
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt", "--fixes", "g1"]).code, 0);
    assert_eq!(r.log_lines("g2")[0]["fixes"], "g1");
    r.commit_on("work/g2", Some("main"), &[("src/ui/page.txt", "the page, fixed\n")], "Fix it");
    assert_eq!(r.report("g2", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g2"]).code, 0);
    assert_eq!(r.report("g2", "review", &r.review_pass("g2", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge the fix", "work/g2"]);
    assert_eq!(r.gdd(&["ship", "g2", "--done", "main"]).code, 0);
    // Its days go by, and it still waits for Adjust to look at what let it through.
    let later = in_days(8);
    let n = r.gdd_env(&["next", "g2"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert!(n.has("it fixed what g1 shipped"), "{}", n.out);
    assert!(n.facts["state"]["next"]["command"].as_str().unwrap().contains("gdd step blueprint adjust --change g1"), "{}", n.out);
    let m = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(m.has("fixes of what shipped, by the color of what they fixed: green 1; 1 still without an adjustment record"), "{}", m.out);
    let h = r.gdd(&["step", "blueprint", "adjust", "--change", "g1", "--crack", "no check read the page", "--expected-gate", "none", "--caught-by", "person", "--proposal", "nothing: a one-off"]);
    assert_eq!(h.code, 0, "{}", h.out);
    let closed = r.gdd_env(&["next", "g2"], &[("GDD_NOW", &later)]);
    assert_eq!(closed.facts["state"]["close"], "closed", "{}", closed.out);
    assert!(r.gdd(&["metrics", "--all", "--summary"]).has("0 still without an adjustment record"));
}

/// A figure of the blueprint's `adjust`, once crossed at a ship, opens an adjustment proposal in
/// the backlog with its numbers, once (decision 144).
#[test]
fn a_figure_of_adjust_crossed_opens_a_proposal_in_the_backlog() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "adjust:\n  silent_runs: 2\ncontext: []"));
    green_shipped(&r, "g1");
    assert!(!r.read("gdd/backlog.md").contains("adjust-silent-tests"));
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g2", Some("main"), &[("src/ui/page.txt", "a page again\n")], "Again");
    assert_eq!(r.report("g2", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g2"]).code, 0);
    assert_eq!(r.report("g2", "review", &r.review_pass("g2", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g2"]);
    let s = r.gdd(&["ship", "g2", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(s.has("a figure of the blueprint's adjust crossed: added adjust-silent-tests"), "{}", s.out);
    let backlog = r.read("gdd/backlog.md");
    assert!(backlog.contains("| adjust-silent-tests | tests ran 2 times in a row and rejected nothing"), "{backlog}");
    assert_eq!(backlog.matches("adjust-silent-tests").count(), 1);
}

/// A figure never proposes a weaker red: for a check red asks for, the item proposes relaxing or
/// retiring it only on the colors below it.
#[test]
fn a_figure_never_proposes_relaxing_on_red_a_check_red_asks_for() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "adjust:\n  silent_runs: 2\ncontext: []"));
    green_shipped(&r, "g1");
    green_shipped(&r, "g2");
    let backlog = r.read("gdd/backlog.md");
    // Red asks for tests, and not for slow.
    assert!(
        backlog.contains("| adjust-silent-tests | tests ran 2 times in a row and rejected nothing, against a figure of 2: plant its bad example to see it still rejects it, then propose keeping it, or relaxing or retiring it on the colors below red, never on red | "),
        "{backlog}"
    );
    assert!(
        backlog.contains("| adjust-silent-slow | slow ran 2 times in a row and rejected nothing, against a figure of 2: plant its bad example to see it still rejects it, then propose keeping it, or relaxing or retiring it | "),
        "{backlog}"
    );
}

/// A zone touched by enough changes since it was last explored gets a proposal to explore it, and
/// an exploration is recorded in the blueprint's log with its charter and what it found
/// (decision 147).
#[test]
fn a_zone_many_changes_touched_gets_a_proposal_to_explore_it() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "adjust:\n  explore_after: 1\ncontext: []"));
    green_shipped(&r, "g1");
    let backlog = r.read("gdd/backlog.md");
    assert!(backlog.contains("| explore-ui | 1 change touched ui since it was last explored"), "{backlog}");
    let wrong = r.gdd(&["step", "blueprint", "explore", "--zone", "nowhere", "--charter", "x", "--found", "0"]);
    assert_ne!(wrong.code, 0, "{}", wrong.out);
    let e = r.gdd(&["step", "blueprint", "explore", "--zone", "ui", "--charter", "Explore the pages with a slow network to discover what a person sees while they load", "--found", "2"]);
    assert_eq!(e.code, 0, "{}", e.out);
    let line = r.log_lines("blueprint").last().cloned().unwrap();
    assert_eq!((line["step"].clone(), line["zone"].clone(), line["found"].clone()), (serde_json::json!("explore"), serde_json::json!("ui"), serde_json::json!(2)));
    assert_eq!(r.gdd(&["verify", "blueprint"]).code, 0);
}

/// Once an exploration is recorded and its item done, the figure counts again from there and a
/// later crossing gets an item of its own (decision 147).
#[test]
fn an_exploration_done_leaves_room_for_the_next_one() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "adjust:\n  explore_after: 1\ncontext: []"));
    green_shipped(&r, "g1");
    assert!(r.read("gdd/backlog.md").contains("| explore-ui |"));
    let e = r.gdd(&["step", "blueprint", "explore", "--zone", "ui", "--charter", "Explore the pages to discover what loads slowly", "--found", "0"]);
    assert_eq!(e.code, 0, "{}", e.out);
    assert_eq!(r.gdd(&["backlog", "done", "explore-ui"]).code, 0);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g2", Some("main"), &[("src/ui/page.txt", "a page again\n")], "Again");
    assert_eq!(r.report("g2", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g2"]).code, 0);
    assert_eq!(r.report("g2", "review", &r.review_pass("g2", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g2"]);
    let s = r.gdd(&["ship", "g2", "--done", "main"]);
    assert!(s.has("added explore-ui-2"), "{}", s.out);
}
