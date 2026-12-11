//! What the person sees when asked to approve a sealed brief.
mod common;
use common::*;
use serde_json::json;

const FILE: &str = "features/lines.feature";
const LOG: &str = "gdd/log/lines.jsonl";
const PATH: &str = "src/core/app.txt";
const LINES: &str = "rule: Keep the title\nyours: Wrap long lines\nlater: Who can edit?\nread: features/lines.feature";
const CLOSES: &str = "closes: nothing to close, it promises nothing to whoever uses it";
const RULES: &str = "Rule: Keep the title
  @id:one
  Scenario: Read one title
    When I open it
  @id:two
  Scenario: Read another title
    When I open another
@source @assumed
Rule: Wrap long lines
@question
Rule: Who can edit?
";

fn ok(r: &Repo, args: &[&str]) -> Run {
    let result = r.gdd(args);
    assert_eq!(result.code, 0, "{}", result.out);
    result
}

fn record(r: &Repo, rules: &str) {
    r.write(FILE, &format!("Feature: Lines\n{rules}"));
    ok(r, &["seal", "lines", &brief_md(r, "lines"), FILE]);
    ok(
        r,
        &[
            "brief",
            "lines",
            "gdd/briefs/lines.md",
            FILE,
            "--paths",
            PATH,
        ],
    );
}

fn approval_lines(result: &Run) -> String {
    result
        .out
        .lines()
        .filter(|line| {
            ["rule: ", "yours: ", "later: ", "unchecked: ", "no rule: ", "read: "]
                .iter()
                .any(|prefix| line.starts_with(prefix))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn next_shows_only_the_changed_rules_once_in_file_order() {
    let r = Repo::new();
    let old = "Rule: Keep the old spelling\n@id:old\nScenario: Old spelling\nWhen I read it\n";
    r.write(
        FILE,
        &format!("Feature: Lines\n{old}Rule: Keep the title\n"),
    );
    r.commit("Existing rules");
    record(&r, &format!("{old}{RULES}"));
    let next = ok(&r, &["next", "lines"]);
    assert_eq!(approval_lines(&next), LINES);
    let (before, after) = next.out.split_once(LINES).unwrap();
    // How the change closes comes last of what the yes covers.
    let after = after.trim_start().strip_prefix(CLOSES).unwrap_or_default();
    assert!(after.trim_start().starts_with("next: "), "{after}");
    for guidance in [
        "yes covers",
        "words and language",
        "whole sentences",
        "grouping the technical ones by what they protect while naming each",
        "what closes it",
        "as yours",
        "each file",
        "one question",
    ] {
        assert!(before.contains(guidance), "{before}");
    }
}

#[test]
fn approval_shows_the_proof_tags_of_each_rule() {
    let r = Repo::new();
    let rules = "Rule: Keep the title
  @id:one @brief:lines @preserve
  Scenario: An old title
    When I read it
Rule: Wrap the title
  @property @brief:lines @id:two
  Scenario: A longer title
    When I open it
";
    record(&r, rules);
    let next = ok(&r, &["next", "lines"]);
    assert_eq!(
        approval_lines(&next),
        "rule: Keep the title (@preserve)\nrule: Wrap the title (@property)\nread: features/lines.feature"
    );
}

#[test]
fn a_shared_rule_shows_only_the_proof_tags_of_the_change_being_approved() {
    let r = Repo::new();
    let old = "@assumed @from:ticket#1\nRule: Keep the title\n@id:old @brief:previous @property\nScenario: Existing title\nWhen I read it\n";
    r.write(FILE, &format!("Feature: Lines\n{old}"));
    r.commit("Existing promise for another change");
    record(&r, &format!("{old}@id:one @brief:lines @preserve\nScenario: New title\nWhen I open it\n"));
    let next = ok(&r, &["next", "lines"]);
    assert_eq!(approval_lines(&next), "yours: Keep the title (@preserve) (from ticket#1)\nread: features/lines.feature");
}

#[test]
fn next_repeats_the_lines_while_the_brief_question_is_open() {
    let r = Repo::new();
    record(&r, RULES);
    ok(&r, &["ask", "lines", "--of", "brief", "Use these rules?"]);
    let next = ok(&r, &["next", "lines"]);
    assert!(next.has("write the approval message to a file, telling the person each of these lines"), "{}", next.out);
    assert_eq!(approval_lines(&next), LINES);
}

#[test]
fn ask_shows_the_lines_only_for_a_brief_question() {
    let r = Repo::new();
    record(&r, RULES);
    let ask = |kind| ok(&r, &["ask", "lines", "--of", kind, "Use these rules?"]);
    assert_eq!(approval_lines(&ask("decision")), "");
    assert_eq!(approval_lines(&ok(&r, &["next", "lines"])), "");
    ok(&r, &["answer", "lines", "Yes"]);
    let brief = ask("brief");
    assert_eq!(approval_lines(&brief), LINES);
    assert!(brief.out.find("wrote the ask").unwrap() < brief.out.find(LINES).unwrap());
}

#[test]
fn approval_reads_the_recorded_version_after_the_seal_and_working_copy_move() {
    let r = Repo::new();
    record(&r, &RULES.replace("Keep the title", "First version"));
    record(&r, RULES);
    r.write(FILE, "Rule: A newer seal\n");
    ok(&r, &["seal", "lines", &brief_md(&r, "lines"), FILE]);
    r.write(FILE, "Rule: A draft\n");
    assert_eq!(approval_lines(&ok(&r, &["next", "lines"])), LINES);
}

#[test]
fn a_legacy_brief_shows_only_changed_orphans_and_names_each_file() {
    let r = Repo::new();
    let old = "Feature: Lines\nScenario: Keep this\nWhen I read it\n";
    r.write(FILE, old);
    let base = r.commit("Existing scenario");
    let text = format!("{old}Scenario Outline: Read: <n> lines\nWhen I open it\n{RULES}");
    let other = "features/more lines.feature";
    let seal = r.commit_on(
        "gdd-seal/lines",
        Some(&base),
        &[
            (FILE, &text),
            (other, "Feature: More lines\nExample: Another line\n"),
        ],
        "Legacy brief",
    );
    let blob = |path| r.git(&["rev-parse", &format!("{seal}:{path}")]);
    let log = json!({"contract":"gdd/1","ts":"2026-01-01T00:00:00Z","brief":"lines","event":"step",
        "step":"brief","version":1,"report":{"skill":"gdd-brief","result":"yellow"},"color":{"color":"yellow","base":base},
        "seal":seal,"files":{FILE:blob(FILE), other:blob(other)}});
    r.write(LOG, &format!("{log}\n"));
    let next = ok(&r, &["next", "lines"]);
    assert_eq!(
        approval_lines(&next),
        format!("no rule: Read: <n> lines\n{LINES}\nno rule: Another line\nread: {other}")
    );
}

#[test]
fn approval_needs_a_seal_and_prints_no_rule_without_a_feature() {
    let r = Repo::new();
    record(&r, RULES);
    let mut brief = r.log_lines("lines").pop().unwrap();
    assert_eq!(approval_lines(&ok(&r, &["next", "lines"])), LINES);
    brief["seal"] = json!(null);
    r.write(LOG, &format!("{brief}\n"));

    let green = BLUEPRINT.replace(
        "checks: [seal, tests, slow, review]",
        "checks: [brief-approval, seal, tests, slow, review]",
    );
    r.write("gdd/blueprint.md", &green);
    // On the main branch, where a change that starts from here reads it.
    r.commit("Green asks for the approval of its brief");
    r.approve_fixture_plan();
    let file = "gdd/briefs/green.md";
    r.write(file, "Keep the spelling.\n");
    ok(&r, &["seal", "green", file]);
    ok(&r, &["brief", "green", file, "--paths", "src/ui/page.txt"]);

    for id in ["lines", "green"] {
        let next = ok(&r, &["next", id]);
        assert!(next.has(&format!("run: gdd ask {id} --of brief")));
        for result in [
            next,
            ok(&r, &["ask", id, "--of", "brief", "Use these rules?"]),
            ok(&r, &["next", id]),
        ] {
            assert_eq!(approval_lines(&result), "");
            // A brief with no feature still says how it closes, and the person approves that.
            assert_eq!(result.has("yes covers"), id == "green", "{}", result.out);
            assert_eq!(
                result.has("closes: nothing to close, it promises nothing to whoever uses it"),
                id == "green"
            );
        }
    }
}

#[test]
fn a_seal_written_by_hand_as_a_git_option_writes_no_file() {
    let r = Repo::new();
    record(&r, RULES);
    let mut brief = r.log_lines("lines").pop().unwrap();
    let planted = r.path("planted");
    brief["seal"] = json!(format!("--output={}", planted.display()));
    brief["files"] = json!({"x.feature": brief["files"][FILE]});
    r.write(LOG, &format!("{brief}\n"));

    let next = r.gdd(&["next", "lines"]);
    assert_eq!(approval_lines(&next), "", "{}", next.out);
    let written = std::fs::read_dir(&r.root)
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().starts_with("planted"));
    assert!(!written, "git took the seal as an option and wrote a file");
}

#[test]
fn a_comment_keeps_an_assumption_yours_and_a_doc_string_adds_no_rule() {
    let r = Repo::new();
    record(
        &r,
        "@assumed\n# nobody said how long\nRule: Wrap long lines\n@id:one\nScenario: Wrap\nWhen I read\n\"\"\"\nRule: only text\n\"\"\"\n",
    );
    assert_eq!(
        approval_lines(&ok(&r, &["next", "lines"])),
        format!("yours: Wrap long lines\nread: {FILE}")
    );
}

#[test]
fn an_old_rule_is_shown_when_only_the_examples_of_its_scenario_change() {
    let r = Repo::new();
    let old = "Rule: Keep the width\n@id:one\nScenario Outline: Width\nWhen I set <n>\nExamples:\n| n |\n| 80 |\n";
    r.write(FILE, &format!("Feature: Lines\n{old}"));
    r.commit("Existing rule");
    record(&r, &old.replace("| 80 |", "| 72 |"));
    assert_eq!(
        approval_lines(&ok(&r, &["next", "lines"])),
        format!("rule: Keep the width\nread: {FILE}")
    );
}

#[test]
fn the_command_that_leaves_the_approval_next_shows_the_lines() {
    let r = Repo::new();
    r.write(FILE, &format!("Feature: Lines\n{RULES}"));
    let seal = ok(&r, &["seal", "lines", &brief_md(&r, "lines"), FILE]);
    assert_eq!(approval_lines(&seal), "");
    let brief = ok(
        &r,
        &[
            "brief",
            "lines",
            "gdd/briefs/lines.md",
            FILE,
            "--paths",
            PATH,
        ],
    );
    assert_eq!(approval_lines(&brief), LINES);
    // The lines are the last thing said before the next step, and no count follows them.
    let said = brief.out.split("\nnext: ").next().unwrap();
    assert!(
        said.trim_end().ends_with(&format!("{LINES}\n{CLOSES}")),
        "{said}"
    );
}

#[test]
fn ask_shows_the_lines_once() {
    let r = Repo::new();
    record(&r, RULES);
    let ask = ok(&r, &["ask", "lines", "--of", "brief", "Use these rules?"]);
    assert_eq!(
        ask.out.matches("Their yes covers").count(),
        1,
        "{}",
        ask.out
    );
}

#[test]
fn a_file_with_no_rule_the_layer_can_read_shows_only_how_it_closes() {
    let r = Repo::new();
    r.write(
        FILE,
        "# language: es\nCaracterística: Líneas\nRegla: Mantén el título\n",
    );
    ok(&r, &["seal", "lines", &brief_md(&r, "lines"), FILE]);
    let brief = ok(
        &r,
        &[
            "brief",
            "lines",
            "gdd/briefs/lines.md",
            FILE,
            "--paths",
            PATH,
        ],
    );
    assert_eq!(
        approval_lines(&brief),
        "read: features/lines.feature",
        "{}",
        brief.out
    );
    assert!(brief.has(CLOSES), "{}", brief.out);
}

#[test]
fn a_new_seal_shows_no_lines_until_its_brief_is_recorded() {
    let r = Repo::new();
    record(&r, RULES);
    let whole = RULES.replace("Keep the title", "Keep the whole title");
    r.write(FILE, &format!("Feature: Lines\n{whole}"));
    let seal = ok(&r, &["seal", "lines", &brief_md(&r, "lines"), FILE]);
    assert_eq!(approval_lines(&seal), "");
    let brief = ok(
        &r,
        &[
            "brief",
            "lines",
            "gdd/briefs/lines.md",
            FILE,
            "--paths",
            PATH,
        ],
    );
    assert_eq!(
        approval_lines(&brief),
        LINES.replace("Keep the title", "Keep the whole title")
    );
}

#[test]
fn what_the_change_takes_as_true_unseen_is_shown_as_unchecked() {
    let r = Repo::new();
    record(
        &r,
        &format!("{RULES}@unverified\nRule: The carrier answers within a day\n"),
    );
    let next = ok(&r, &["next", "lines"]);
    assert_eq!(
        approval_lines(&next),
        LINES.replace(
            "read: ",
            "unchecked: The carrier answers within a day\nread: "
        )
    );
    assert!(
        next.has("Mark each 'unchecked' as something you took as true of the outside without seeing it."),
        "{}",
        next.out
    );
    // A brief that takes nothing on trust hears nothing about it.
    let plain = Repo::new();
    record(&plain, RULES);
    assert!(!ok(&plain, &["next", "lines"]).has("unchecked"));
}

#[test]
fn a_rule_from_a_ticket_names_its_criterion_in_the_approval() {
    let r = Repo::new();
    let rules = "@from:APP-142#2
Rule: Keep the title
  @id:one
  Scenario: Read one title
    When I open it
@assumed
@from:APP-142#3
Rule: Wrap long lines
@question
Rule: Who can edit?
";
    record(&r, rules);
    let next = ok(&r, &["next", "lines"]);
    assert_eq!(
        approval_lines(&next),
        "rule: Keep the title (from APP-142#2)\nyours: Wrap long lines (from APP-142#3)\nlater: Who can edit?\nread: features/lines.feature"
    );
    assert!(next.has("whose words they were"), "{}", next.out);
    // Without a ticket, nothing is said of one.
    let plain = Repo::new();
    record(&plain, RULES);
    assert!(!ok(&plain, &["next", "lines"]).has("'from'"));
}

/// What the brief says the agent chose, besides its rules, and what a red change won't do yet.
const DECISIONS: &str = "# Lines

## What it won't do yet

<!-- up to three, each as a consequence -->
- A title longer than the page is cut, with no way to see the rest (backlog: long-titles).
- Nothing else.

## Decisions

<The technical decisions you took.>
- Long lines wrap at 80 characters.
- Titles keep their case,
  as the person typed them.

```text
- a quoted line, no decision
```
";

fn red(r: &Repo) {
    r.write(FILE, &format!("Feature: Lines\n{RULES}"));
    r.write("gdd/briefs/lines.md", DECISIONS);
    ok(r, &["seal", "lines", "gdd/briefs/lines.md", FILE]);
    ok(r, &["brief", "lines", "gdd/briefs/lines.md", FILE, "--paths", "src/pay/pay.txt"]);
    r.gdd(&["launch", "lines", "reading"]);
    ok(r, &["report", "lines", "reading", &write_reading(r)]);
}

fn write_reading(r: &Repo) -> String {
    let f = r.dir.path().join("reading.txt");
    std::fs::write(&f, review_text("pass", "red", "")).unwrap();
    f.display().to_string()
}

#[test]
fn the_decisions_of_a_brief_are_said_as_yours() {
    let r = Repo::new();
    r.write("gdd/briefs/lines.md", DECISIONS);
    record(&r, RULES);
    let next = ok(&r, &["next", "lines"]);
    let lines = format!("{LINES}\nyours: Long lines wrap at 80 characters.\nyours: Titles keep their case, as the person typed them.\nread: gdd/briefs/lines.md\n{CLOSES}");
    assert!(next.has(&lines), "{}", next.out);
    assert!(!next.has("a quoted line") && !next.has("technical decisions you took"), "{}", next.out);
    // What it won't do yet is said on every color, before anything else (decision 376).
    let wont = next.out.find("won't do yet: A title longer than the page is cut");
    assert!(wont.is_some() && wont < next.out.find("yours: Long lines"), "{}", next.out);
    // A brief whose decisions are still the template's, or none, says none.
    for nothing in ["## Decisions\n\n<The technical decisions you took.>\n", "## Decisions\n\nNone.\n"] {
        let plain = Repo::new();
        plain.write("gdd/briefs/lines.md", &format!("# Lines\n\n{nothing}"));
        record(&plain, RULES);
        let next = ok(&plain, &["next", "lines"]);
        assert_eq!(approval_lines(&next), LINES, "{nothing}");
    }
}

#[test]
fn on_red_what_it_wont_do_yet_goes_to_the_person_as_its_consequence() {
    let r = Repo::new();
    red(&r);
    let next = ok(&r, &["next", "lines"]);
    let wont = next.out.find("won't do yet: A title longer than the page is cut, with no way to see the rest (backlog: long-titles).\n");
    assert!(wont.is_some() && wont < next.out.find("yours: Long lines"), "{}", next.out);
    assert!(next.has("yours: Long lines wrap at 80 characters.\nyours: Titles keep their case, as the person typed them.\nread: gdd/briefs/lines.md\n"), "{}", next.out);
    assert!(!next.has("won't do yet: Nothing else"), "{}", next.out);
    assert!(next.has("Start with each 'won't do yet', before anything else, as the consequence the brief gives"), "{}", next.out);
}

#[test]
fn asking_again_carries_the_lines_of_the_approval_message() {
    let r = Repo::new();
    red(&r);
    ok(&r, &["ask", "lines", "--of", "brief", "Use these rules?"]);
    let next = ok(&r, &["next", "lines"]);
    let say = next.out.lines().find_map(|l| l.strip_prefix("next: ")).expect(&next.out).to_string();
    assert!(!say.contains("load gdd-brief"), "{say}");
    for line in [
        "yours: Wrap long lines",
        "read: features/lines.feature",
        "yours: Long lines wrap at 80 characters.",
        "won't do yet: A title longer than the page is cut",
        "read: gdd/briefs/lines.md",
        CLOSES,
    ] {
        assert!(say.contains(line), "{line}: {say}");
    }
    assert!(say.contains("write the approval message to a file"), "{say}");
}

/// The approval message warns at 200 words on yellow and 250 on red.
#[test]
fn the_message_that_asks_for_a_briefs_approval_is_counted_by_its_color() {
    let r = Repo::new();
    yellow_brief(&r, "y1", PATH);
    let message = |words: usize| {
        let file = r.dir.path().join(format!("approval-{words}.txt"));
        std::fs::write(&file, vec!["word"; words].join(" ")).unwrap();
        file.display().to_string()
    };
    let ask = |id: &str, extra: &[&str]| r.gdd_as_is(&[&["ask", id, "--of", "brief", "Approve it?"][..], extra].concat());
    let unsent = ask("y1", &[]);
    assert_eq!(unsent.code, 0, "{}", unsent.out);
    assert_eq!(unsent.facts["message_warning"], "message-uncounted", "{}", unsent.out);
    for said in ["the lines the layer printed for the approval", "in the person's words", "what is in the files stays there", "--message .gdd/approval.txt", "rule: The app reports its status"] {
        assert!(unsent.has(said), "{said}: {}", unsent.out);
    }
    let long = ask("y1", &["--message", &message(201)]);
    assert_eq!(long.code, 0, "{}", long.out);
    assert_eq!(long.facts["message_warning"], "too-long", "{}", long.out);
    assert!(long.has("has 201 words") && long.has("200 at most"), "{}", long.out);
    let file = message(200);
    let asked = ask("y1", &["--message", &file]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(asked.has(&format!("to do: send the person {file} as it is, 200 words, with nothing before it or after it")), "{}", asked.out);
    assert_eq!(r.log_lines("y1").into_iter().rfind(|e| e["event"] == "ask").unwrap()["words"], 200);
    // Asking again names the message too.
    let next = ok(&r, &["next", "y1"]);
    let command = next.facts["state"]["next"]["command"].as_str().unwrap();
    assert!(command.starts_with("gdd ask y1 --of brief \"<the question, in a line>\" --message "), "{command}");
    assert!(next.has("its whole message in that file (--message), which the layer counts"), "{}", next.out);
    // Red has 250.
    red(&r);
    let n = ok(&r, &["next", "lines"]);
    assert!(n.facts["state"]["next"]["command"].as_str().unwrap().contains("--message "), "{}", n.out);
    assert_eq!(ask("lines", &["--message", &message(251)]).facts["message_warning"], "too-long");
    assert_eq!(ask("lines", &["--message", &message(250)]).code, 0);
}

/// A brief question written before the count, still waiting, reads as it did: the yes is taken.
#[test]
fn a_brief_question_asked_before_the_count_reads_as_before() {
    let r = Repo::new();
    yellow_brief(&r, "y1", PATH);
    let brief = r.log_lines("y1").pop().unwrap();
    let ts = brief["ts"].as_str().unwrap();
    let log = r.read("gdd/log/y1.jsonl");
    r.write("gdd/log/y1.jsonl", &format!("{log}{{\"contract\":\"gdd/1\",\"ts\":\"{ts}\",\"brief\":\"y1\",\"event\":\"ask\",\"of\":\"brief\",\"what\":\"Approve it?\"}}\n"));
    assert_eq!(ok(&r, &["next", "y1"]).facts["state"]["next"]["step"], "wait");
    ok(&r, &["approve", "y1", "--of", "brief", "--who", "Person", "--where", "conversation", "gdd/briefs/y1.md", "features/y1.feature"]);
    assert_eq!(r.gdd(&["verify", "y1"]).facts["errors"], 0);
}
