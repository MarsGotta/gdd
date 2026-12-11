//! The reading of a brief, split in three parts where the blueprint asks its color for three
//! readings: what a reader took the change to do, what it can break and what it could spare.

mod common;
use common::*;

/// The fixture's blueprint, with a red brief read in three parts.
fn split_in_three() -> String {
    let red = "  red:\n    checks: [brief-approval, seal, tests, review, person-review]\n";
    assert!(BLUEPRINT.contains(red));
    BLUEPRINT.replace(red, &format!("{red}    readings: 3\n"))
}

/// What a reader of the brief says at the end, naming its part when the reading is split.
fn reading(part: Option<&str>, body: &str) -> String {
    let text = review_text("pass", "red", body);
    match part {
        Some(part) => text.replace("caught: none", &format!("caught: none\npart: {part}")),
        None => text,
    }
}

fn next_step(r: &Repo, id: &str) -> (String, Run) {
    let n = r.gdd(&["next", id]);
    let step = n.facts["state"]["next"]["step"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    (step, n)
}

fn modern_blueprint() -> String {
    BLUEPRINT.replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "")
        .replace("    level: light\n", "")
        .replace("    level: standard\n", "")
}

#[test]
fn a_cold_reading_uses_the_deep_model_on_the_work_based_ladder() {
    let r = Repo::with(&modern_blueprint());
    yellow_brief(&r, "cold", "src/ui/page.txt");
    r.keep_separate_reading("cold");
    let launch = r.gdd(&["launch", "cold", "reading"]);
    assert_eq!(launch.facts["level"], "deep", "{}", launch.out);
    assert!(launch.facts["prompt"].as_str().unwrap().contains("at the deep level"));
    let read = r.report("cold", "reading", &reading(None, ""), &[]);
    assert_eq!(read.code, 0, "{}", read.out);
    assert_eq!(r.log_lines("cold").last().unwrap()["report"]["level"], "deep");
}

#[test]
fn a_followup_reads_only_the_first_gaps_and_a_third_launch_points_to_the_next_step() {
    let r = Repo::with(&modern_blueprint());
    let id = "cart";
    let path = "src/core/cart.txt";
    yellow_brief(&r, id, path);
    r.keep_separate_reading(id);
    let gap = "@id:cart-1 needs the starting stock";
    let read = r.report(id, "reading", &review_text(
        "fix", "yellow", &format!("MISSING:\n- {gap}\n\nLATER:\n- Simplify the wording.")
    ), &[]);
    assert_eq!(read.code, 0, "{}", read.out);
    assert_eq!(next_step(&r, id).0, "brief");
    let launch = r.gdd(&["launch", id, "reading"]);
    assert_eq!(launch.facts["blocked"], "reading-complete", "{}", launch.out);
    assert!(launch.facts["prompt"].is_null(), "{}", launch.out);

    a_new_version(&r, id, path);
    assert_eq!(next_step(&r, id).0, "reading");
    let launch = r.gdd(&["launch", id, "reading"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("Check only") && prompt.contains(gap), "{prompt}");
    assert!(!prompt.contains("Simplify the wording."), "{prompt}");
    let still_missing = "@id:cart-1 still needs a quantity";
    let read = r.report(id, "reading", &review_text(
        "fix", "yellow", &format!("MISSING:\n- {still_missing}")
    ), &[]);
    assert_eq!(read.code, 0, "{}", read.out);
    let (step, n) = next_step(&r, id);
    assert_eq!(step, "brief", "{}", n.out);
    assert!(n.has(still_missing) && n.has("new sealed brief") && n.has("@assumed"), "{}", n.out);
    assert!(!n.has("gdd ask cart --of before-checks"), "{}", n.out);
    let early = r.gdd(&["ask", id, "--of", "before-checks", "Is the proposed quantity fine?"]);
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    let checks = r.gdd(&["launch", id, "checks"]);
    assert_eq!(checks.facts["blocked"], "out-of-order", "{}", checks.out);
    assert!(checks.facts["prompt"].is_null(), "{}", checks.out);
    assert!(checks.has(still_missing), "{}", checks.out);

    a_new_version(&r, id, path);
    assert_ne!(next_step(&r, id).0, "reading");
    let launch = r.gdd(&["launch", id, "reading"]);
    assert_eq!(launch.facts["blocked"], "reading-complete", "{}", launch.out);
    assert!(launch.facts["prompt"].is_null(), "{}", launch.out);
    assert_ne!(r.report(id, "reading", &reading(None, ""), &[]).code, 0);
    assert_eq!(r.log_lines(id).iter().filter(|v| v["step"] == "reading").count(), 2);
}

#[test]
fn a_stopped_reading_leaves_the_same_reading_due() {
    let r = Repo::with(&modern_blueprint());
    let id = "cart";
    let path = "src/core/cart.txt";
    let gap = "@id:cart-1 needs the starting stock";
    yellow_brief(&r, id, path);
    r.keep_separate_reading(id);
    let stop = review_text("stop", "yellow", "");
    let stopped = r.report(id, "reading", &stop, &[]);
    assert_eq!(stopped.code, 0, "{}", stopped.out);
    assert_eq!(next_step(&r, id).0, "reading");
    assert_eq!(r.report(id, "reading", &reading_with_a_gap(gap), &[]).code, 0);
    a_new_version(&r, id, path);
    let stopped = r.report(id, "reading", &report_block("gdd-review", "stopped"), &[]);
    assert_eq!(stopped.code, 0, "{}", stopped.out);
    assert_eq!(next_step(&r, id).0, "reading");
    let launch = r.gdd(&["launch", id, "reading"]);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("Check only") && prompt.contains(gap), "{prompt}");
    assert_eq!(r.report(id, "reading", &reading(None, ""), &[]).code, 0);
    assert_ne!(next_step(&r, id).0, "reading");
}

#[test]
fn a_due_followup_holds_rounds_even_while_another_question_waits() {
    let bp = modern_blueprint().replace("  yellow:\n    gates: [brief-approval, review]", "  yellow:\n    gates: [review]");
    let r = Repo::with(&bp);
    let id = "cart";
    let path = "src/core/cart.txt";
    yellow_brief(&r, id, path);
    r.keep_separate_reading(id);
    assert_eq!(r.report(id, "reading", &reading_with_a_gap("@id:cart-1 needs the starting stock"), &[]).code, 0);
    a_new_version(&r, id, path);
    assert_eq!(r.gdd(&["ask", id, "--of", "decision", "What quantity is available?"]).code, 0);
    assert_eq!(next_step(&r, id).0, "wait");
    // Every round is held, by the reading or by what the guard checks before it.
    for args in [vec!["launch", id, "checks"], vec!["launch", id, "build"], vec!["gates", id], vec!["launch", id, "review"], vec!["ship", id, "--merge"]] {
        let run = r.gdd(&args);
        assert!(run.facts["refused"].is_string(), "{args:?}\n{}", run.out);
    }
}

#[test]
fn higher_risk_or_wider_paths_start_a_new_full_reading() {
    for added in [&["--color", "red", "--why", "A bad result has a higher cost"][..], &["src/pay/pay.txt"][..]] {
        let r = Repo::with(&modern_blueprint());
        let id = "cart";
        let path = "src/core/cart.txt";
        let gap = "@id:cart-1 needs the starting stock";
        yellow_brief(&r, id, path);
        r.keep_separate_reading(id);
        assert_eq!(r.report(id, "reading", &reading_with_a_gap(gap), &[]).code, 0);
        if added[0] == "--color" {
            a_new_version(&r, id, path);
        }
        let mut args = vec!["brief", id, "gdd/briefs/cart.md", "features/cart.feature", "--paths", path];
        args.extend(added);
        let brief = r.gdd(&args);
        assert_eq!(brief.code, 0, "{}", brief.out);
        let (step, next) = next_step(&r, id);
        assert_eq!(step, "reading");
        assert_ne!(next.facts["orchestration"]["step"], "judgment");
        let launch = r.gdd(&["launch", id, "reading"]);
        let prompt = launch.facts["prompt"].as_str().unwrap();
        assert!(!prompt.contains("Check only") && !prompt.contains(gap), "{prompt}");
    }
}

#[test]
fn wording_keeps_a_brief_moving_and_a_changed_request_starts_a_full_reading() {
    let r = Repo::with(&modern_blueprint());
    let id = "catalogue";
    let path = "src/core/catalogue.txt";
    yellow_brief(&r, id, path);
    r.keep_separate_reading(id);
    let read = r.report(id, "reading", &reading(None, "LATER:\n- One behavior per rule."), &[]);
    assert_eq!(read.code, 0, "{}", read.out);
    assert_ne!(next_step(&r, id).0, "brief");
    a_new_version(&r, id, path);
    assert_ne!(next_step(&r, id).0, "reading");

    let brief = "gdd/briefs/catalogue.md";
    let feature = "features/catalogue.feature";
    r.write(brief, &r.read(brief).replace("Make it ok.", "Show items alphabetically."));
    let s = r.gdd(&["seal", id, brief]);
    assert_eq!(s.code, 0, "{}", s.out);
    let b = r.gdd(&["brief", id, brief, feature, "--paths", path]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(next_step(&r, id).0, "reading");
    let launch = r.gdd(&["launch", id, "reading"]);
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(!prompt.contains("Check only"), "{prompt}");
}

#[test]
fn a_brief_whose_color_asks_for_three_readings_is_read_in_three_parts() {
    let r = Repo::with(&split_in_three());
    yellow_brief(&r, "s1", "src/pay/pay.txt");
    for part in ["understood", "breaks", "spare"] {
        let (step, n) = next_step(&r, "s1");
        assert_eq!(step, "reading", "{}", n.out);
        assert!(n.has(&format!("`{part}` is next")), "{}", n.out);
        let launch = r.gdd(&["launch", "s1", "reading"]);
        let prompt = launch.facts["prompt"].as_str().unwrap_or_default();
        assert!(prompt.contains(&format!("part: {part}")), "{prompt}");
        let body = if part == "understood" {
            "UNDERSTOOD: The app says ok when you ask for its status, and nothing else changes.\n"
        } else {
            ""
        };
        let read = r.report("s1", "reading", &reading(Some(part), body), &[]);
        assert_eq!(read.code, 0, "{}", read.out);
    }
    let parts: Vec<String> = r
        .log_lines("s1")
        .iter()
        .filter(|v| v["step"] == "reading")
        .map(|v| v["part"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(parts, ["understood", "breaks", "spare"]);

    // With the three in, the person's yes is next, and what a reader understood goes first.
    let (step, n) = next_step(&r, "s1");
    assert_ne!(step, "reading", "{}", n.out);
    let understood =
        "understood: The app says ok when you ask for its status, and nothing else changes.";
    let rule = "rule: The app reports its status";
    let (first, second) = (n.out.find(understood), n.out.find(rule));
    assert!(first.is_some() && first < second, "{}", n.out);
    assert!(n.has("Give 'understood' right after what it won't do yet"), "{}", n.out);
}

#[test]
fn a_split_reading_says_which_part_it_is() {
    let r = Repo::with(&split_in_three());
    yellow_brief(&r, "s2", "src/pay/pay.txt");
    for part in [None, Some("style")] {
        let refused = r.report("s2", "reading", &reading(part, ""), &[]);
        assert_eq!(refused.facts["refused"], "no-part", "{}", refused.out);
    }
    // Any part can go first, for readers that run side by side.
    let launch = r.gdd(&["launch", "s2", "reading", "--part", "spare"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default();
    assert!(prompt.contains("part: spare"), "{prompt}");
    let read = r.report("s2", "reading", &reading(Some("spare"), ""), &[]);
    assert_eq!(read.code, 0, "{}", read.out);
    let twice = r.report("s2", "reading", &reading(Some("spare"), ""), &[]);
    assert_eq!(twice.facts["refused"], "out-of-order", "{}", twice.out);
    let (step, n) = next_step(&r, "s2");
    assert_eq!(step, "reading");
    assert!(n.has("`understood` is next"), "{}", n.out);
    assert_eq!(
        r.gdd(&["launch", "s2", "reading", "--part", "style"]).code,
        2
    );
}

#[test]
fn one_reading_reads_the_brief_whole_where_the_blueprint_asks_for_no_more() {
    let r = Repo::new();
    yellow_brief(&r, "s3", "src/pay/pay.txt");
    let launch = r.gdd(&["launch", "s3", "reading"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default();
    assert!(!prompt.is_empty() && !prompt.contains("part:"), "{prompt}");
    assert_eq!(
        r.gdd(&["launch", "s3", "reading", "--part", "spare"]).code,
        2
    );
    let read = r.report("s3", "reading", &reading(None, ""), &[]);
    assert_eq!(read.code, 0, "{}", read.out);
    let (step, n) = next_step(&r, "s3");
    assert_ne!(step, "reading", "{}", n.out);
}

/// Read the three parts of a brief, the first one saying what it understood.
fn read_in_three(r: &Repo, id: &str, understood: &str) {
    for part in ["understood", "breaks", "spare"] {
        let body = if part == "understood" {
            format!("UNDERSTOOD: {understood}\n")
        } else {
            String::new()
        };
        let read = r.report(id, "reading", &reading(Some(part), &body), &[]);
        assert_eq!(read.code, 0, "{}", read.out);
    }
}

#[test]
fn what_a_reader_understood_only_stands_for_the_version_it_read() {
    let r = Repo::with(&split_in_three());
    yellow_brief(&r, "s4", "src/pay/pay.txt");
    read_in_three(&r, "s4", "The app says ok, and nothing else changes.");
    assert!(r.gdd(&["next", "s4"]).has("understood: The app says ok"));

    // A new version, with a rule nobody read: the old paraphrase no longer speaks for it.
    let (brief, feature) = ("gdd/briefs/s4.md", "features/s4.feature");
    r.write(brief, &r.read(brief).replace("version: 1", "version: 2"));
    r.write(
        feature,
        &format!(
            "{}  Rule: Every order is refunded\n    @brief:s4 @id:s4-2\n    Scenario: A refund\n      Given an order\n      When I refund it\n      Then it is refunded\n",
            ok_feature("s4")
        ),
    );
    assert_eq!(r.gdd(&["seal", "s4", brief, feature]).code, 0);
    let b = r.gdd(&["brief", "s4", brief, feature, "--paths", "src/pay/pay.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    let n = r.gdd(&["next", "s4"]);
    assert!(n.has("rule: Every order is refunded"), "{}", n.out);
    assert!(!n.has("understood:"), "{}", n.out);
}

#[test]
fn once_the_three_parts_are_in_another_reading_is_one_more() {
    let r = Repo::with(&split_in_three());
    yellow_brief(&r, "s5", "src/pay/pay.txt");
    read_in_three(&r, "s5", "The app says ok.");
    let launch = r.gdd(&["launch", "s5", "reading"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default();
    assert!(!prompt.is_empty() && !prompt.contains("part:"), "{prompt}");
    let whole = r.report("s5", "reading", &reading(None, ""), &[]);
    assert_eq!(whole.code, 0, "{}", whole.out);
    let again = r.report("s5", "reading", &reading(Some("spare"), ""), &[]);
    assert_eq!(again.code, 0, "{}", again.out);
}

#[test]
fn the_layer_knows_which_part_it_launched() {
    let r = Repo::with(&split_in_three());
    yellow_brief(&r, "s6", "src/pay/pay.txt");
    // Its reader says it read another part: the layer launched `understood`, and that is logged.
    let script = r.dir.path().join("reader.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nprintf 'pass\\nCOLOR: red\\n```gdd-report\\nskill: gdd-review 0.24.1\\nresult: pass\\ncaught: none\\npart: spare\\n```\\n'\n",
    )
    .unwrap();
    let command = format!("sh {} <model> <prompt file>", script.display());
    let run = r.gdd(&[
        "launch",
        "s6",
        "reading",
        "--run",
        "--command",
        &command,
        "--start-wait",
        "5",
    ]);
    assert_eq!(run.code, 0, "{}", run.out);
    let log = r.log_lines("s6");
    let read = log.iter().find(|v| v["step"] == "reading").unwrap();
    assert_eq!(read["part"], "understood");
    let (step, n) = next_step(&r, "s6");
    assert_eq!(step, "reading");
    assert!(n.has("`breaks` is next"), "{}", n.out);
}

#[test]
fn a_number_of_readings_that_is_neither_one_nor_three_is_said() {
    let r = Repo::with(&split_in_three().replace("readings: 3", "readings: 2"));
    yellow_brief(&r, "s7", "src/pay/pay.txt");
    // The project's next says what is wrong with its blueprint.
    let n = r.gdd(&["next"]);
    assert!(n.has("readings 2, which is neither 1 nor 3"), "{}", n.out);
    // It reads as one reading, whole.
    let launch = r.gdd(&["launch", "s7", "reading"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default();
    assert!(!prompt.is_empty() && !prompt.contains("part:"), "{prompt}");
}

/// A reading that found a scenario the checks role couldn't turn into a failing test.
fn reading_with_a_gap(gap: &str) -> String {
    review_text("fix", "red", &format!("MISSING:\n- {gap}\n"))
}

/// The same brief in a new version, its scenario with one more step.
fn a_new_version(r: &Repo, id: &str, path: &str) {
    let (brief, feature) = (format!("gdd/briefs/{id}.md"), format!("features/{id}.feature"));
    let current = r.log_lines(id).into_iter().rfind(|event| event["step"] == "brief").unwrap();
    let version = current["version"].as_u64().unwrap();
    r.write(&brief, &r.read(&brief).replace(&format!("version: {version}"), &format!("version: {}", version + 1)));
    r.write(
        &feature,
        &r.read(&feature).replace("      Given the app\n", "      Given the app is running\n"),
    );
    assert_eq!(r.gdd(&["seal", id, &brief, &feature]).code, 0);
    let b = r.gdd(&["brief", id, &brief, &feature, "--paths", path]);
    assert_eq!(b.code, 0, "{}", b.out);
}

#[test]
fn what_a_reading_left_as_missing_is_answered_before_the_person_is_asked() {
    let r = Repo::new();
    yellow_brief(&r, "m1", "src/pay/pay.txt");
    let gap = "m1-1 names no starting state";
    let read = r.report("m1", "reading", &reading_with_a_gap(gap), &[]);
    assert_eq!(read.code, 0, "{}", read.out);

    // The next step is a new version of the brief, not the person's yes.
    let (step, n) = next_step(&r, "m1");
    assert_eq!(step, "brief", "{}", n.out);
    assert!(n.has(gap) && n.has("before asking the person"), "{}", n.out);
    let lines = r.log_lines("m1").len();
    let early = r.gdd(&["ask", "m1", "--of", "brief", "Shall I go ahead?"]);
    assert_eq!(early.facts["refused"], "gaps-unanswered", "{}", early.out);
    assert!(early.has(gap), "{}", early.out);
    assert_eq!(r.log_lines("m1").len(), lines, "nothing was written");

    // The new version answers it: now the person is asked.
    a_new_version(&r, "m1", "src/pay/pay.txt");
    let (step, n) = next_step(&r, "m1");
    assert_ne!(step, "brief", "{}", n.out);
    assert!(!n.has(gap), "{}", n.out);
    let asked = r.gdd(&["ask", "m1", "--of", "brief", "Shall I go ahead?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
}

#[test]
fn a_yes_that_comes_with_a_gap_open_is_kept_and_the_gap_still_comes_first() {
    let r = Repo::new();
    yellow_brief(&r, "m2", "src/core/app.txt");
    let gap = "m2-1 names no result to observe";
    let read = review_text("fix", "yellow", &format!("MISSING:\n- {gap}\n"));
    assert_eq!(r.report("m2", "reading", &read, &[]).code, 0);
    // The yes is the person's to give, unasked too: it is written, with a word on what is left.
    let yes = r.gdd(&[
        "approve",
        "m2",
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        "gdd/briefs/m2.md",
        "features/m2.feature",
    ]);
    assert_eq!(yes.code, 0, "{}", yes.out);
    assert!(yes.has("note: the reading left") && yes.has(gap), "{}", yes.out);
    let (step, n) = next_step(&r, "m2");
    assert_eq!(step, "brief", "{}", n.out);
    assert!(n.has("before its checks"), "the yes is in: {}", n.out);
    // No step is refused for it: a log written before this rule reads as it did.
    r.commit_on(
        "gdd-seal/m2",
        None,
        &[("tests/m2.sh", "true # gdd:m2-1\n")],
        "Seal",
    );
    let sealed = r.report("m2", "checks", &sealed_case("m2"), &[]);
    assert_eq!(sealed.code, 0, "{}", sealed.out);
    // Once the checks role got past it, the gap holds nothing, and a reading that comes late
    // holds nothing either.
    let (step, n) = next_step(&r, "m2");
    assert_eq!(step, "build", "{}", n.out);
    assert_eq!(r.report("m2", "reading", &read, &[]).code, 0);
    let (step, n) = next_step(&r, "m2");
    assert_eq!(step, "build", "{}", n.out);
    assert_eq!(r.gdd(&["verify", "m2"]).facts["errors"], 0);
}

#[test]
fn a_brief_logged_again_as_it_was_answers_nothing() {
    let r = Repo::new();
    yellow_brief(&r, "m4", "src/pay/pay.txt");
    let gap = "m4-1 names no starting state";
    assert_eq!(r.report("m4", "reading", &reading_with_a_gap(gap), &[]).code, 0);
    // The same gap from a second reader is said once.
    assert_eq!(r.report("m4", "reading", &reading_with_a_gap(gap), &[]).code, 0);
    let (_, n) = next_step(&r, "m4");
    assert_eq!(n.out.matches(gap).count(), 1, "{}", n.out);
    // The same files, or no file at all, are no new version.
    let (brief, feature) = ("gdd/briefs/m4.md", "features/m4.feature");
    for files in [vec![brief, feature], vec![]] {
        let mut args = vec!["brief", "m4"];
        args.extend(files);
        args.extend(["--paths", "src/pay/pay.txt"]);
        assert_eq!(r.gdd(&args).code, 0);
        let (step, n) = next_step(&r, "m4");
        assert_eq!(step, "brief", "{}", n.out);
    }
    // Asking twice all the same sends nobody to the person: the way on is still the new version.
    for _ in 0..2 {
        let early = r.gdd(&["ask", "m4", "--of", "brief", "Shall I go ahead?"]);
        assert_eq!(early.facts["refused"], "gaps-unanswered", "{}", early.out);
    }
    let (step, n) = next_step(&r, "m4");
    assert_eq!(step, "brief", "{}", n.out);
    a_new_version(&r, "m4", "src/pay/pay.txt");
    let (step, n) = next_step(&r, "m4");
    assert_ne!(step, "brief", "{}", n.out);
}

#[test]
fn a_reading_that_found_nothing_missing_holds_nothing() {
    for none in ["MISSING: none\n", "MISSING:\n- none\n", "MISSING:\n- None.\n", "MISSING: ninguno.\n"] {
        let r = Repo::new();
        yellow_brief(&r, "m5", "src/pay/pay.txt");
        let read = r.report("m5", "reading", &reading(None, none), &[]);
        assert_eq!(read.code, 0, "{}", read.out);
        assert!(r.log_lines("m5").last().unwrap()["missing"].is_null());
        let (step, n) = next_step(&r, "m5");
        assert_ne!(step, "brief", "{none}: {}", n.out);
        assert_eq!(r.gdd(&["ask", "m5", "--of", "brief", "Shall I go ahead?"]).code, 0);
    }
    // A change with no brief file has no version to write: a gap holds nothing there.
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g5", "--paths", "src/ui/page.txt"]).code, 0);
    let read = review_text("fix", "green", "MISSING:\n- nothing says what the page shows\n");
    assert_eq!(r.report("g5", "reading", &read, &[]).code, 0);
    let (step, n) = next_step(&r, "g5");
    assert_eq!(step, "build", "{}", n.out);
}

#[test]
fn a_fix_keeps_the_gap_and_drops_a_bare_placeholder() {
    let r = Repo::new();
    yellow_brief(&r, "stock", "src/pay/pay.txt");
    let read = r.report("stock", "reading", &reading_with_a_gap(
        "ninguno.\n- @id:stock-1 needs the starting stock"
    ), &[]);
    assert_eq!(read.code, 0, "{}", read.out);
    assert_eq!(r.log_lines("stock").last().unwrap()["missing"],
        serde_json::json!(["@id:stock-1 needs the starting stock"]));
}

#[test]
fn a_fix_keeps_terse_gaps_in_the_report_and_after_replaying_it() {
    let asks = "  yellow:\n    checks: [brief-approval, seal,";
    for (missing, expected) in [
        ("Pagination", vec!["Pagination"]),
        ("一覧にはページ分割が必要です。", vec!["一覧にはページ分割が必要です。"]),
        ("ninguno.\n- Pagination\n- @id:stock-1 needs the starting stock",
            vec!["Pagination", "@id:stock-1 needs the starting stock"]),
        ("ninguno.", vec!["ninguno."]),
    ] {
        let r = Repo::with(&BLUEPRINT.replace(asks, "  yellow:\n    checks: [seal,"));
        yellow_brief(&r, "stock", "src/core/app.txt");
        let read = r.report("stock", "reading", &reading_with_a_gap(missing), &[]);
        assert_eq!(read.code, 0, "{}", read.out);
        assert_eq!(r.log_lines("stock").last().unwrap()["missing"], serde_json::json!(expected));
        let (step, n) = next_step(&r, "stock");
        assert_eq!(step, "brief", "{}", n.out);
    }
}

#[test]
fn where_no_yes_is_asked_a_gap_comes_before_the_checks() {
    let asks = "  yellow:\n    checks: [brief-approval, seal,";
    assert!(BLUEPRINT.contains(asks));
    let r = Repo::with(&BLUEPRINT.replace(asks, "  yellow:\n    checks: [seal,"));
    yellow_brief(&r, "m3", "src/core/app.txt");
    let (step, n) = next_step(&r, "m3");
    assert_eq!(step, "checks", "{}", n.out);
    let read = review_text("fix", "yellow", "MISSING:\n- m3-1 names no action\n");
    assert_eq!(r.report("m3", "reading", &read, &[]).code, 0);
    let (step, n) = next_step(&r, "m3");
    assert_eq!(step, "brief", "{}", n.out);
    assert!(n.has("before its checks"), "{}", n.out);
    a_new_version(&r, "m3", "src/core/app.txt");
    let (step, n) = next_step(&r, "m3");
    assert_eq!(step, "checks", "{}", n.out);
}

#[test]
fn a_cold_reading_that_writes_the_project_cannot_report_its_step() {
    let r = Repo::new();
    let mut setup = BLUEPRINT.replace("the Agent tool, with its model field", "sh -c 'exit 2' <model> <prompt>");
    setup = setup.replace("    light: model-a", "    read_only: sh reader.sh <model> <prompt>\n    light: model-a");
    r.write("gdd/blueprint.md", &setup);
    r.write("reader.sh", r#"printf 'changed by reader\n' > src/ui/page.txt
git add src/ui/page.txt
git commit -qm 'Reader wrote product'
git update-ref refs/heads/gdd-seal/cold HEAD
cat <<'REPORT'
pass
```gdd-report
skill: gdd-review 0.24.1
result: pass
caught: none
```
REPORT
"#);
    r.commit("Configure a cold reader");
    let brief = sealed_brief(&r, "cold");
    let started = r.gdd(&["brief", "cold", &brief[0], &brief[1], "--paths", "src/core/app.txt"]);
    assert_eq!(started.code, 0, "{}", started.out);
    let read = r.gdd(&["launch", "cold", "reading", "--run"]);
    assert_eq!(read.facts["refused"], "reading-wrote-product", "{}", read.out);
    assert!(r.log_lines("cold").iter().all(|line| line["step"] != "reading"));
    assert_eq!(r.git(&["log", "-1", "--format=%s"]), "Reader wrote product");
}

#[test]
fn the_reading_can_check_next_without_changing_the_project_journal() {
    let bp = BLUEPRINT.replace("    light: model-a", "    read_only: sh reader.sh <model> <prompt>\n    light: model-a");
    let r = Repo::with(&bp);
    yellow_brief(&r, "read-only", "src/core/app.txt");
    r.write("reader.sh", &format!("{} next read-only >/dev/null || exit 1\ncat <<'REPORT'\n{}\nREPORT\n",
        gdd::gates::quote(BIN), review_text("pass", "yellow", "")));
    let read = r.gdd(&["launch", "read-only", "reading", "--run"]);
    assert_eq!(read.code, 0, "{}", read.out);
    assert_eq!(r.log_lines("read-only").last().unwrap()["step"], "reading");
    assert!(!r.read("gdd/log/read-only.engine.jsonl").lines().any(|line|
        serde_json::from_str::<serde_json::Value>(line).unwrap()["command"] == "next"));
}

#[test]
fn a_concurrent_next_keeps_its_receipt_and_does_not_cancel_a_reading() {
    let bp = BLUEPRINT.replace("    light: model-a", "    read_only: sh reader.sh <model> <prompt>\n    light: model-a");
    let r = Repo::with(&bp);
    let id = "read-only";
    yellow_brief(&r, id, "src/core/app.txt");
    let ready = r.dir.path().join("reader-ready");
    let resume = r.dir.path().join("reader-resume");
    r.write("reader.sh", &format!(
        "touch {ready}\nwhile [ ! -f {resume} ]; do sleep 0.05; done\ncat <<'REPORT'\n{report}\nREPORT\n",
        ready = gdd::gates::quote(ready.to_str().unwrap()),
        resume = gdd::gates::quote(resume.to_str().unwrap()),
        report = review_text("pass", "yellow", ""),
    ));
    let journal = format!("gdd/log/{id}.engine.jsonl");
    let before = r.read(&journal);
    let read = std::thread::scope(|scope| {
        let reader = scope.spawn(|| r.gdd(&["launch", id, "reading", "--run"]));
        let started = std::time::Instant::now();
        while !ready.exists() && !reader.is_finished() && started.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let next = ready.exists().then(|| r.gdd(&["next", id]));
        std::fs::write(&resume, "").unwrap();
        let read = reader.join().unwrap();
        let next = next.unwrap_or_else(|| panic!("the reader never started: {}", read.out));
        assert_eq!(next.code, 0, "{}", next.out);
        read
    });
    assert_eq!(read.code, 0, "{}", read.out);
    assert_eq!(r.log_lines(id).last().unwrap()["step"], "reading");
    assert!(r.read(&journal).strip_prefix(&before).unwrap().lines().any(|line|
        serde_json::from_str::<serde_json::Value>(line).unwrap()["command"] == "next"));
}

#[test]
fn a_reading_that_rewrites_earlier_journal_lines_is_refused() {
    let bp = BLUEPRINT.replace("    light: model-a", "    read_only: sh reader.sh <model> <prompt>\n    light: model-a");
    let r = Repo::with(&bp);
    let id = "read-only";
    yellow_brief(&r, id, "src/core/app.txt");
    let journal = format!("gdd/log/{id}.engine.jsonl");
    assert!(!r.read(&journal).is_empty());
    r.write("reader.sh", &format!(
        "printf '%s\\n' '{{\"schema\":\"gdd-engine/1\",\"brief\":\"{id}\",\"command\":\"next\"}}' > {}\ncat <<'REPORT'\n{}\nREPORT\n",
        gdd::gates::quote(r.path(&journal).to_str().unwrap()), review_text("pass", "yellow", ""),
    ));
    let read = r.gdd(&["launch", id, "reading", "--run"]);
    assert_eq!(read.facts["refused"], "reading-wrote-product", "{}", read.out);
    assert!(read.has(&journal), "{}", read.out);
    assert!(r.log_lines(id).iter().all(|line| line["step"] != "reading"));
}
