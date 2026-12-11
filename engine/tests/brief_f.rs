mod common;
use common::*;

fn blueprint() -> String {
    BLUEPRINT.replace("contract: gdd/1", "contract: gdd/2")
        .replace("  review_rounds: 9\n", "")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "")
        .replace("    level: light\n", "")
        .replace("    level: standard\n", "")
        .replace("[brief-approval, seal, tests, slow, review]", "[seal, tests, slow, review]")
}

fn ok(run: Run) -> Run {
    assert_eq!(run.code, 0, "{}\n{}", run.out, run.err);
    run
}

fn next(r: &Repo, id: &str) -> Run {
    r.gdd(&["next", id])
}

#[test]
fn checks_reads_and_stops_only_for_a_blocker() {
    let r = Repo::with(&blueprint());
    yellow_brief(&r, "cart", "src/core/cart.txt");
    let launch = ok(r.gdd(&["launch", "cart", "checks"]));
    let prompt = launch.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains("Read the brief against the goal") && prompt.contains("contradiction"));
    assert_ne!(r.gdd(&["launch", "cart", "reading"]).code, 0);
    ok(r.report("cart", "checks", &report_text("gdd-checks", "stopped",
        "CANNOT: brief\nMISSING:\n- cart-1 needs the starting stock"), &[]));
    assert!(next(&r, "cart").has("needs the starting stock"));
    assert_ne!(r.gdd(&["launch", "cart", "checks"]).code, 0);
    assert_ne!(r.gdd(&["launch", "cart", "build"]).code, 0);
    let file = "features/cart.feature";
    r.write(file, &ok_feature("cart").replace("Given the app", "Given the app has 1 item"));
    ok(r.gdd(&["seal", "cart", file]));
    ok(r.gdd(&["brief", "cart", "gdd/briefs/cart.md", file, "--paths", "src/core/cart.txt"]));
    assert_eq!(next(&r, "cart").facts["state"]["next"]["step"], "checks");
    assert!(r.log_lines("cart").iter().all(|e| e["step"] != "reading"));
}

#[test]
fn the_orchestrator_can_answer_a_checks_reading_question() {
    let r = Repo::with(&blueprint());
    yellow_brief(&r, "cart", "src/core/cart.txt");
    let report = "```gdd-report\nskill: gdd-checks\nresult: question\ncaught: none\nquestion-scope: brief\nquestion: Which stock does the goal refer to in @id:cart-1?\nproof: @id:cart-1 omits the stock name.\n```";
    let question = ok(r.report("cart", "checks", report, &[]));
    let line = question.facts["question_line"].to_string();
    assert_eq!(r.gdd(&["launch", "cart", "checks"]).facts["refused"], "brief-question");
    ok(r.gdd(&["answer", "cart", "--question", &line, "--by", "orchestrator", "Use the stock named in the goal."]));
    let launch = ok(r.gdd(&["launch", "cart", "checks"]));
    assert!(launch.has("Use the stock named in the goal."));
    assert_eq!(r.log_lines("cart").iter().filter(|e| e["step"] == "brief").count(), 1);
}

#[test]
fn red_confirms_the_scenarios_and_has_no_reading() {
    let r = Repo::with(&blueprint());
    yellow_brief(&r, "protected", "src/pay/pay.txt");
    assert_eq!(next(&r, "protected").facts["state"]["next"]["step"], "ask");
    assert_ne!(r.gdd(&["launch", "protected", "reading"]).code, 0);
    assert_ne!(r.gdd(&["launch", "protected", "checks"]).code, 0);
    ok(r.gdd(&["approve", "protected", "--of", "brief", "--who", "Owner", "--where", "conversation",
        "gdd/briefs/protected.md", "features/protected.feature"]));
    let launch = ok(r.gdd(&["launch", "protected", "checks"]));
    assert!(!launch.has("Read the brief against the goal"));
}

const RED_ASKS: &str = "gates: [brief-approval, seal, tests, review, person-review]";
const RED: &str = "gates: [seal, tests, review, person-review]";
const YELLOW: &str = "yellow:\n    gates: [seal, tests, slow, review]";
const NO_CONFIRMATION: &str = "\n    confirm_scenarios: false";

/// The plan says where the person approves a change's scenarios before its checks (decision 415):
/// `brief-approval` asks on any color, and red without it still confirms its protected scenarios
/// unless red says `confirm_scenarios: false`. Where the person's yes on red is missing, the checks
/// launch reads the scenarios against the goal.
#[test]
fn the_plan_says_where_the_person_confirms_the_scenarios() {
    assert!(blueprint().contains(RED_ASKS) && blueprint().contains(YELLOW));
    let with_key = |gates: &str| format!("{gates}{NO_CONFIRMATION}");
    for (path, plan, asks) in [
        ("src/pay/pay.txt", blueprint(), true),
        ("src/pay/pay.txt", blueprint().replace(RED_ASKS, &with_key(RED_ASKS)), true),
        ("src/pay/pay.txt", blueprint().replace(RED_ASKS, RED), true),
        ("src/pay/pay.txt", blueprint().replace(RED_ASKS, RED).replace(YELLOW, &with_key(YELLOW)), true),
        ("src/pay/pay.txt", blueprint().replace(RED_ASKS, &with_key(RED)), false),
        ("src/core/app.txt", blueprint().replace(YELLOW, "yellow:\n    gates: [brief-approval, seal, tests, slow, review]"), true),
        ("src/core/app.txt", blueprint(), false),
    ] {
        let r = Repo::with(&plan);
        yellow_brief(&r, "change", path);
        let said = format!("{path} with\n{plan}");
        let mut launch = r.gdd(&["launch", "change", "checks"]);
        if asks {
            assert_eq!(next(&r, "change").facts["state"]["next"]["step"], "ask", "{said}");
            assert_eq!(launch.facts["refused"], "needs-approval", "{said}\n{}", launch.out);
            ok(r.gdd(&["approve", "change", "--of", "brief", "--who", "Owner", "--where", "conversation",
                "gdd/briefs/change.md", "features/change.feature"]));
            launch = r.gdd(&["launch", "change", "checks"]);
        }
        assert_eq!(launch.code, 0, "{said}\n{}", launch.out);
        let red = path == "src/pay/pay.txt";
        assert_eq!(launch.has("Read the brief against the goal"), !(red && asks), "{said}");
    }
}

/// The key loosens the plan, so it holds only once the person approves the plan that has it, and
/// a change already briefed keeps the plan it started under.
#[test]
fn confirm_scenarios_false_waits_for_the_persons_plan_approval() {
    let plan = blueprint().replace(RED_ASKS, RED);
    let r = Repo::with(&plan);
    yellow_brief(&r, "protected", "src/pay/pay.txt");
    r.write("gdd/blueprint.md", &plan.replace(RED, &format!("{RED}{NO_CONFIRMATION}")));
    r.commit("Red reads its scenarios in the checks launch");
    let refused = r.gdd(&["launch", "protected", "checks"]);
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    assert!(refused.has("the blueprint changed after its last approval"), "{}", refused.out);
    r.approve_fixture_plan();
    assert_eq!(next(&r, "protected").facts["state"]["next"]["step"], "ask");
    ok(r.gdd(&["brief", "protected", "--stop", "Briefed again under the new plan"]));
    yellow_brief(&r, "later", "src/pay/pay.txt");
    assert_eq!(next(&r, "later").facts["state"]["next"]["step"], "checks");
    assert!(ok(r.gdd(&["launch", "later", "checks"])).has("Read the brief against the goal"));
}

/// A change with no way back is red with no protected path: a scenario draft of it waits for the
/// person's yes where red confirms its scenarios, and not under `confirm_scenarios: false`.
#[test]
fn a_red_scenario_draft_waits_for_the_person_only_where_red_confirms_scenarios() {
    for (gates, waits) in [(RED.to_string(), true), (format!("{RED}{NO_CONFIRMATION}"), false)] {
        let plan = blueprint().replace(RED_ASKS, &gates);
        let r = Repo::with(&plan);
        let judge = r.path(".gdd/judge");
        let launch = format!("sh '{0}' <model> <prompt file>\n    read_only: sh '{0}' <model> <prompt file>", judge.display());
        r.write("gdd/blueprint.md", &plan.replace("the Agent tool, with its model field", &launch));
        r.commit("Configure a fake judge");
        let files = ["gdd/briefs/send.md", "features/send.feature"];
        r.write(files[0], "# Send\n\n## Undoing it\n\nNo way back: the message reaches people at once.\n");
        r.write(files[1], &ok_feature("send"));
        ok(r.gdd(&["seal", "send", files[0], files[1]]));
        ok(r.gdd(&["brief", "send", files[0], files[1], "--paths", "src/ui/page.txt"]));
        let brief = r.log_lines("send").into_iter().rfind(|e| e["step"] == "brief").unwrap();
        assert_eq!(brief["color"]["color"], "red", "{brief}");
        let revised = ok_feature("send").replace("it says ok", "it says sent");
        let draft = serde_json::json!({"decision": "draft", "text": "Say sent.", "features": {files[1]: revised}});
        r.write_as_it_is(".gdd/judge", &format!("cat <<'JUDGMENT'\n{draft}\nJUDGMENT\n"));
        let judged = ok(r.gdd(&["judge", "send", "scenarios"]));
        assert_eq!(judged.facts["waiting"].is_object(), waits, "{gates}\n{}", judged.out);
    }
}

/// Each log is checked against the plan it started under: once the person puts `brief-approval`
/// on yellow, a yellow change shipped before without it still verifies.
#[test]
fn verify_reads_a_shipped_change_under_the_plan_it_started_with() {
    let r = Repo::with(&blueprint());
    ok(r.gdd(&["brief", "page", "--nature", "text", "--paths", PAGE]));
    build(&r, 1);
    ok(r.report("page", "review", &r.review_pass("page", "yellow", ""), &[]));
    ok(r.gdd(&["ship", "page", "--merge"]));
    ok(r.gdd(&["verify", "--all"]));
    r.write("gdd/blueprint.md", &blueprint().replace(YELLOW, "yellow:\n    gates: [brief-approval, seal, tests, slow, review]"));
    r.commit("Yellow asks for the person's yes");
    r.approve_fixture_plan();
    ok(r.gdd(&["verify", "--all"]));
}

/// A start the layer can't vouch for gives no older plan: a brief line edited by hand reads
/// under today's plan, which asks the person's yes on yellow.
#[test]
fn verify_reads_an_edited_start_under_todays_plan() {
    let r = Repo::with(&blueprint());
    ok(r.gdd(&["brief", "page", "--nature", "text", "--paths", PAGE]));
    build(&r, 1);
    ok(r.report("page", "review", &r.review_pass("page", "yellow", ""), &[]));
    ok(r.gdd(&["ship", "page", "--merge"]));
    r.write("gdd/blueprint.md", &blueprint().replace(YELLOW, "yellow:\n    gates: [brief-approval, seal, tests, slow, review]"));
    r.commit("Yellow asks for the person's yes");
    r.approve_fixture_plan();
    let edited: Vec<String> = r.read("gdd/log/page.jsonl").lines().map(|line| {
        let mut v: serde_json::Value = serde_json::from_str(line).unwrap();
        if v["step"] == "brief" { v["color"]["why"] = "edited by hand".into(); }
        v.to_string()
    }).collect();
    r.write("gdd/log/page.jsonl", &(edited.join("\n") + "\n"));
    r.commit("Edit the start by hand");
    let run = r.gdd(&["verify", "--all"]);
    assert!(run.out.contains("needs-approval"), "{}", run.out);
}

#[test]
fn clashes_require_a_shared_id_feature_or_rule() {
    for shared in ["nothing", "id", "feature", "rule"] {
        let r = Repo::with(&blueprint());
        for id in ["left", "right"] {
            let file = if shared == "feature" { "features/shared.feature".into() } else { format!("features/{id}.feature") };
            let mut scenario = ok_feature(id);
            if shared != "rule" {
                scenario = scenario.replace("Rule: The app reports its status", &format!("Rule: {id} reports its status"));
            }
            if shared == "id" { scenario = scenario.replace(&format!("{id}-1"), "status-1"); }
            r.write(&file, &scenario);
            let brief = brief_md(&r, id);
            ok(r.gdd(&["seal", id, &brief, &file]));
            ok(r.gdd(&["brief", id, &brief, &file, "--paths", "src/ui/page.txt", "--request", "Show the status."]));
        }
        let n = next(&r, "right");
        assert_eq!(n.has("gdd judge right clash --with left"), shared != "nothing", "{shared}: {}", n.out);
        if shared == "nothing" {
            let run = r.gdd(&["judge", "right", "clash", "--with", "left"]);
            assert_eq!(run.facts["refused"], "no-clash-pair", "{}", run.out);
        }
    }
}

const PAGE: &str = "src/core/page.txt";

fn build(r: &Repo, round: i64) {
    let text = format!("A paragraph, revision {round}.\n");
    r.commit_on("work/page", (round == 1).then_some("main"), &[(PAGE, &text)], "Edit the page");
    ok(r.report("page", "build", &report_block("gdd-build", "done"), &[]));
    ok(r.gdd(&["gates", "page"]));
}

fn finding(r: &Repo) {
    ok(r.report("page", "review", &review_text("fix", "yellow",
        "f1 src/core/page.txt:1 Saved drafts can disappear | data-loss"), &[]));
}

#[test]
fn review_stops_at_its_limit_and_the_person_can_buy_one_round() {
    for (bp, limit) in [(blueprint(), 2), (blueprint().replacen("limits:\n", "limits:\n  review_rounds: 1\n", 1), 1)] {
        let r = Repo::with(&bp);
        ok(r.gdd(&["brief", "page", "--nature", "text", "--paths", PAGE]));
        for round in 1..=limit {
            build(&r, round);
            let launch = ok(r.gdd(&["launch", "page", "review"]));
            assert!(launch.has("exposes credentials") && launch.has("person's data"));
            finding(&r);
        }
        let n = next(&r, "page");
        assert!(n.has("review-limit") && n.has("ship") && n.has("split") && n.has("written reason"), "{}", n.out);
        assert_ne!(r.gdd(&["launch", "page", "review"]).code, 0);
        assert_ne!(r.gdd(&["launch", "page", "build"]).code, 0);
        assert_eq!(r.gdd(&["brief", "page", "--nature", "text", "--paths", PAGE]).facts["refused"], "review-limit");
        ok(r.gdd(&["ask", "page", "--of", "review-limit", "Ship, split, or review the draft save once more?"]));
        assert_ne!(r.gdd(&["answer", "page", "review:"]).code, 0);
        ok(r.gdd(&["answer", "page", "review: The save issue has an isolated correction."]));
        build(&r, limit + 1);
        ok(r.gdd(&["launch", "page", "review"]));
        finding(&r);
        assert!(next(&r, "page").has("review-limit"));
    }
}

#[test]
fn briefing_a_small_goal_does_not_launch_a_split_judgment() {
    let r = Repo::with(&blueprint());
    ok(r.gdd(&["goal", "cart", "Show the cart total", "--know", "People see the total", "--where", "Cart"]));
    assert!(next(&r, "cart").has("gdd judge cart nature"));
    assert!(!next(&r, "cart").has("gdd judge cart split"));
    assert_eq!(r.gdd(&["judge", "cart", "split"]).facts["refused"], "split-in-brief");
    let [brief, feature] = sealed_brief(&r, "cart");
    ok(r.gdd_as_is(&["brief", "cart", &brief, &feature, "--paths", "src/core/cart.txt", "--goal", "cart"]));
    assert_eq!(next(&r, "cart").facts["state"]["next"]["step"], "checks");
}

#[test]
fn an_over_cap_brief_still_asks_the_person_about_parts() {
    let r = Repo::with(&blueprint().replacen("limits:\n", "limits:\n  scenarios_per_change: 1\n", 1));
    let [brief, feature] = sealed_brief(&r, "cart");
    let extra = ok_feature("cart").replace("cart-1", "cart-2").replace("It says ok", "It says ready");
    r.write(&feature, &format!("{}{}", ok_feature("cart"), extra.split_once('\n').unwrap().1));
    ok(r.gdd(&["seal", "cart", &brief, &feature]));
    let args = ["brief", "cart", &brief, &feature, "--paths", "src/core/cart.txt", "--goal", r.fixture_goal()];
    let over = r.gdd_as_is(&args);
    assert_eq!(over.facts["refused"], "parts-undecided");
    assert!(over.has("2 scenarios") && over.has("gdd ask cart --of parts"));
    ok(r.gdd(&["ask", "cart", "--of", "parts", "Both scenarios together, or a separate part for ready?"]));
    ok(r.gdd(&["answer", "cart", "Keep both together."]));
    ok(r.gdd_as_is(&args));
}

#[test]
fn a_small_doubt_in_checks_reaches_the_builder() {
    let r = Repo::with(&blueprint());
    yellow_brief(&r, "cart", "src/ui/page.txt");
    r.commit_on("gdd-seal/cart", None, &[("tests/cart.sh", "grep -q ok src/ui/page.txt\n")], "Seal a test");
    let proof = serde_json::json!([{"gate":"tests", "check":"rejects", "command":"sh tests/cart.sh", "exit":1,
        "test":"status", "wrong":"no status", "failed":"expected status", "tail":"expected status",
        "scenario":"cart-1", "example":"tests/cart.sh:1"}]);
    let note = "The tooltip wording can follow the existing page.";
    ok(r.report("cart", "checks", &report_text("gdd-checks", "sealed", &format!("MISSING:\n- {note}\n\n```json\n{proof}\n```")), &[]));
    assert!(ok(r.gdd(&["launch", "cart", "build"])).has(note));
}

#[test]
fn unresolved_and_minor_findings_keep_their_origin_when_the_person_ships() {
    let r = Repo::with(&blueprint());
    ok(r.gdd(&["brief", "page", "--nature", "text", "--paths", PAGE]));
    build(&r, 1);
    finding(&r);
    build(&r, 2);
    let review = r.review_pass("page", "yellow", "f2 src/core/page.txt:1 The helper name could be clearer | request: Edit the page");
    ok(r.report("page", "review", &review, &[]));
    assert!(next(&r, "page").has("Saved drafts can disappear"));
    assert_eq!(r.log_lines("page").last().unwrap()["verdict"], "fix");
    assert_ne!(r.gdd(&["ship", "page", "--merge"]).code, 0);
    ok(r.gdd(&["ask", "page", "--of", "review-limit", "Ship with the draft issue deferred, split, or review again?"]));
    ok(r.gdd(&["answer", "page", "ship"]));
    ok(r.gdd(&["ship", "page", "--merge"]));
    assert_eq!(r.log_lines("page").iter().filter(|e| e["step"] == "review").count(), 2);
    let backlog = r.read("gdd/backlog.md");
    for finding in ["Saved drafts can disappear", "The helper name could be clearer"] {
        assert!(backlog.lines().any(|line| line.contains(finding) && line.contains("review of page")), "{backlog}");
    }
    ok(r.gdd(&["verify", "page"]));
}

#[test]
fn the_person_can_split_after_the_last_review() {
    let r = Repo::with(&blueprint().replacen("limits:\n", "limits:\n  review_rounds: 1\n", 1));
    ok(r.gdd(&["brief", "page", "--nature", "text", "--paths", PAGE]));
    build(&r, 1);
    finding(&r);
    ok(r.gdd(&["ask", "page", "--of", "review-limit", "Move draft recovery to its own change?"]));
    ok(r.gdd(&["answer", "page", "split: Draft recovery needs its own change.", "--part", "draft-recovery"]));
    assert_eq!(next(&r, "page").facts["state"]["next"]["blocked"], "parts-revision");
    ok(r.gdd(&["brief", "draft-recovery", "--nature", "text", "--paths", PAGE, "--part-of", "page"]));
    assert_eq!(r.log_lines("draft-recovery").last().unwrap()["parts"]["part_of"], "page");
}
