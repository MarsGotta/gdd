mod common;
use common::*;
use serde_json::{Value, json};

#[test]
fn sitting_uses_shipped_changes_to_propose_more_or_less_room() {
    let r = Repo::new();
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.write("gdd/gates.yaml", "contract: gdd/2\ngates: []\nlimits:\n  rounds_per_change: 2\n  minutes_per_change: 120\n  tokens_per_change: 5\n");
    for (index, rounds) in [1, 2, 2, 3, 5, 9].into_iter().enumerate() {
        let id = format!("caps-{index}");
        let mut events = vec![json!({"event": "step", "step": "brief", "ts": "2026-12-01T10:00:00Z"})];
        events.extend((0..rounds).map(|_| json!({"event": "step", "step": "gates", "ts": "2026-12-01T10:05:00Z", "gates": [{"seconds": 240}]})));
        if index < 5 {
            events.push(json!({"event": "step", "step": "ship", "where": "main", "ts": "2026-12-01T10:20:00Z"}));
        }
        r.write_as_it_is(&format!("gdd/log/{id}.jsonl"), &events.into_iter().map(|mut event| {
            event["brief"] = json!(id);
            event["contract"] = json!("gdd/2");
            format!("{event}\n")
        }).collect::<String>());
    }
    let sitting = r.gdd(&["sitting"]);
    assert_eq!(sitting.code, 0, "{}", sitting.out);
    let caps = &sitting.facts["caps"];
    assert_eq!(caps["rounds_per_change"], json!({"cap": 2, "sample": 5, "measured": 5, "reached": 4, "median": 2.0, "highest": 5.0}));
    assert_eq!(caps["minutes_per_change"]["highest"], 20.0);
    assert_eq!(caps["tokens_per_change"]["measured"], 0);
    let proposals = sitting.facts["proposals"]["caps"].as_array().unwrap();
    assert_eq!(proposals.len(), 2);
    assert_eq!(proposals.iter().find(|p| p["key"] == "rounds_per_change").unwrap()["to"], 7);
    assert_eq!(proposals.iter().find(|p| p["key"] == "minutes_per_change").unwrap()["to"], 25);
    for command in ["next", "waiting"] {
        assert!(r.gdd(&[command]).facts["sitting_due"]["reasons"].as_array().unwrap().contains(&json!("caps")));
    }
}

#[test]
fn a_slow_gate_is_reported_when_it_runs_and_in_both_overviews() {
    let r = Repo::new();
    r.write("tests/run.sh", "sleep 5.1\n");
    r.commit("Measure this gate");
    let mut history = String::new();
    for (minute, seconds) in [(0, 100), (1, 100)].into_iter().chain((2..12).map(|m| (m, 1))) {
        history.push_str(&format!("{}\n", json!({
            "contract": "gdd/2", "brief": "history", "event": "step", "step": "gates",
            "ts": format!("2026-12-01T10:{minute:02}:00Z"),
            "gates": [{"gate": "tests", "seconds": seconds, "result": "pass"}]
        })));
    }
    r.write_as_it_is("gdd/log/history.jsonl", &history);
    let id = "slow-gate";
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/slow-gate", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Build the page");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let gates = r.gdd(&["gates", id]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(gates.has("tests took longer than usual"), "{}", gates.out);
    let step = r.log_lines(id).pop().unwrap();
    assert_eq!(step["slow_gates"]["tests"], json!({"median_seconds": 1.0, "runs": 10}));
    let m = r.gdd(&["metrics", id, "--format", "json"]);
    let data: Value = serde_json::from_str(&m.out).unwrap();
    let row = data["tables"]["gates"].as_array().unwrap().iter().find(|r| r["gate"] == "tests").unwrap();
    assert_eq!(row["slow"], true);
    assert_eq!(row["recent_median_seconds"], 1.0);
    assert!(r.gdd(&["metrics", id, "--summary"]).has("tests took longer than usual"));
    let sitting = r.gdd(&["sitting"]);
    assert_eq!(sitting.facts["gates"]["tests"]["slow_runs"], 1, "{}", sitting.out);
    assert_eq!(sitting.facts["gates"]["tests"]["slow"][0]["change"], id, "{}", sitting.out);
}

#[test]
fn narrow_proposals_follow_the_paths_that_selected_each_gate() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "adjust:\n  silent_runs: 2\ncontext: []"));
    let start = r.git(&["rev-parse", "main"]);
    let head = r.commit_on("work/folder", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Edit product");
    let evidence = [
        json!({"start": start, "head": start, "gates": [{"gate": "tests", "result": "fail", "selected_by": ["services/a"]}]}),
        json!({"start": start, "head": head, "gates": [{"gate": "tests", "result": "pass", "selected_by": ["services/b", "docs/a", "docs/b"]}]}),
        json!({"touched": ["docs/c"], "gates": [{"gate": "tests", "result": "pass"}]}),
        json!({"touched": ["docs/d"], "gates": [{"gate": "tests", "result": "pass", "selected_by": []}]}),
    ];
    let lines = evidence.into_iter().enumerate().map(|(index, mut event)| {
        event["event"] = json!("step");
        event["step"] = json!("gates");
        event["contract"] = json!("gdd/2");
        event["brief"] = json!("folder");
        event["ts"] = json!(format!("2026-12-01T10:0{index}:00Z"));
        format!("{event}\n")
    }).collect::<String>();
    r.write_as_it_is("gdd/log/folder.jsonl", &lines);
    let sitting = r.gdd(&["sitting"]);
    let folders = &sitting.facts["gates"]["tests"]["folders"];
    assert_eq!(folders["docs"]["runs"], 2, "{}", sitting.out);
    assert_eq!(folders["services"]["product_failures"], 1, "{}", sitting.out);
    assert_eq!(sitting.facts["proposals"]["narrow"], json!([
        {"gate": "tests", "folder": "docs", "runs": 2, "product_failures": 0}
    ]));
    for command in ["next", "waiting"] {
        assert!(r.gdd(&[command]).facts["sitting_due"]["reasons"].as_array().unwrap().contains(&json!("narrowing")));
    }
}

#[test]
fn an_open_adjustment_makes_a_sitting_due_until_it_is_done() {
    let r = Repo::new();
    let backlog = r.read("gdd/backlog.md");
    let board = format!("{backlog}\n| Id | What | Color | Phase | Brief | State |\n|---|---|---|---|---|---|\n| adjust-gate | Review the gate | yellow | 1 | | todo |\n");
    r.write_as_it_is("gdd/backlog.md", &board);
    for command in ["next", "waiting"] {
        let out = r.gdd(&[command]);
        assert_eq!(out.facts["sitting_due"]["reasons"], json!(["adjustment_items"]), "{}", out.out);
        assert_eq!(out.facts["sitting_due"]["adjustment_items"], json!(["adjust-gate"]));
    }
    assert_eq!(r.read("gdd/backlog.md"), board);
    r.write_as_it_is("gdd/backlog.md", &board.replace("| todo |\n", "| done |\n"));
    for command in ["next", "waiting"] {
        assert!(r.gdd(&[command]).facts["sitting_due"].is_null());
    }
}

#[test]
fn sitting_reports_the_runs_and_proposes_changes_for_the_person() {
    let bp = BLUEPRINT
        .replace(
            "context: []",
            "adjust:\n  trust_after: 1\n  silent_runs: 2\ncontext: []",
        )
        .replace("  - id: ui\n", "  - id: ui\n    state: provisional\n");
    let r = Repo::with(&bp);
    let head = r.git(&["rev-parse", "HEAD"]);
    let id = "coupon";
    let goal = json!({"id": "coupon-help", "what": "Use coupons", "know": "Fewer messages", "where": "Support inbox"});
    let timed_step = |step: &str, time: &str, fields: Value| {
        let mut event = json!({
            "brief": id, "contract": "gdd/2", "event": "step", "step": step, "ts": time,
        });
        event
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        format!("{event}\n")
    };
    let brief = timed_step(
        "brief",
        "2026-12-01T10:00:00Z",
        json!({
            "goal": goal, "color": {"color": "green", "zones": ["ui"], "base": head}, "start": head,
        }),
    );
    let run1 = timed_step(
        "gates",
        "2026-12-01T11:00:00Z",
        json!({
            "start": head, "head": head, "gates": [
                {"gate": "slow", "seconds": 2, "result": "pass"},
                {"gate": "tests", "seconds": 1, "result": "fail"},
                {"gate": "hidden", "seconds": 1, "result": "pass"}
            ]
        }),
    );
    let run2 = timed_step(
        "gates",
        "2026-12-01T12:00:00Z",
        json!({
            "start": head, "head": head, "gates": [
                {"gate": "slow", "seconds": 4, "result": "pass"},
                {"gate": "tests", "seconds": 1, "result": "pass"},
                {"gate": "hidden", "seconds": 1, "result": "pass"}
            ]
        }),
    );
    let review = timed_step(
        "review",
        "2026-12-01T13:00:00Z",
        json!({
            "verdict": "pass", "findings": [], "color": {"head": head, "zones": ["ui"]},
        }),
    );
    let ship = timed_step(
        "ship",
        "2026-12-01T14:00:00Z",
        json!({"where": "main", "in": head}),
    );
    let approval = json!({"brief": id, "contract": "gdd/2", "event": "approval", "of": "change",
        "who": "Person", "ts": "2026-12-01T13:30:00Z"});
    r.write_as_it_is(
        "gdd/log/coupon.jsonl",
        &[brief, run1, run2, review, format!("{approval}\n"), ship].concat(),
    );
    let board = r.read("gdd/backlog.md");
    let got = r.gdd(&["sitting"]);
    assert_eq!(got.code, 0, "{}\n{}", got.out, got.err);
    assert_eq!(got.facts["open_goals"][0]["id"], "coupon-help");
    assert_eq!(got.facts["proposals"]["trusted_zones"], json!(["ui"]));
    assert!(
        got.facts["proposals"]["silent_gates"]
            .as_array()
            .unwrap()
            .contains(&json!("slow"))
    );
    assert_eq!(got.facts["gates"]["person-review"]["runs"], 1, "{}", got.out);
    assert_eq!(got.facts["gates"]["slow"]["median_seconds"], 3.0);
    assert_eq!(got.facts["gates"]["tests"]["failures"]["environment"], 1);
    assert_eq!(got.facts["zones"]["ui"]["hidden_first_pass"], 1);
    for command in ["next", "waiting"] {
        let out = r.gdd(&[command]);
        for reason in ["open_goals", "trust", "retiring"] {
            assert!(out.facts["sitting_due"]["reasons"].as_array().unwrap().contains(&json!(reason)), "{}", out.out);
        }
    }
    assert_eq!(r.read("gdd/blueprint.md"), bp);
    assert_eq!(r.read("gdd/backlog.md"), board);
}

#[test]
fn sitting_proposes_a_dated_rule_only_for_provisional_paths_in_the_split_plan() {
    let r = Repo::new();
    let start = r.git(&["rev-parse", "main"]);
    let head = r.commit_on("work/sitting", Some("main"), &[
        ("src/core/app.txt", "a provisional edit\n"),
        ("src/pay/pay.txt", "a protected edit\n"),
        ("src/ui/page.txt", "a trusted edit\n"),
    ], "Change paths in all three zones");
    // The working plan is the one color reads, even while main still holds Markdown.
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.write("gdd/gates.yaml", "contract: gdd/2\ngates: []\nadjust:\n  trust_after: 1\n");
    r.write("gdd/protected", "/src/pay/ @mars # zone=payments\n");
    let trust = "Feature: Trusted zones\n  Rule: ui\n    Reason: Reviewed on 2026-11-20\n    Scenario: Pages\n      Given a change that touches \"src/ui\"\n      Then its color is green\n";
    r.write("gdd/trust.feature", trust);
    let mut log = String::new();
    for (step, hour, fields) in [
        ("brief", 10, json!({"start": start, "color":{"paths":["src/core/app.txt", "src/pay/pay.txt", "src/ui/page.txt"]}})),
        ("gates", 11, json!({"start":start,"head":head,"gates":[]})),
        ("review", 12, json!({"verdict":"pass","findings":[],"color":{"head":head,"zones":["payments","ui"]}})),
        ("ship", 13, json!({"where":"main","in":head})),
    ] {
        let mut event = json!({"contract":"gdd/2","brief":"sitting","event":"step","step":step,"ts":format!("2026-12-01T{hour}:00:00Z")});
        event.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        log.push_str(&format!("{event}\n"));
    }
    r.write_as_it_is("gdd/log/sitting.jsonl", &log);
    let got = r.gdd_env(&["sitting"], &[("GDD_NOW", "2026-12-06T09:00:00Z")]);
    assert_eq!(got.code, 0, "{}\n{}", got.out, got.err);
    assert_eq!(got.facts["zones"]["payments"]["changes"], 1);
    assert_eq!(got.facts["zones"]["ui"]["changes"], 1);
    assert_eq!(got.facts["proposals"]["trusted_zones"], json!(["src/core/app.txt"]));
    let rule = &got.facts["proposals"]["trust_rules"][0];
    assert_eq!(rule["paths"], json!(["src/core/app.txt"]));
    assert_eq!(rule["date"], "2026-12-06");
    assert!(rule["reason"].as_str().unwrap().contains("1 reviewed"));
    assert!(rule["reason"].as_str().unwrap().contains("0 new findings"));
    assert!(got.has("gdd/trust.feature") && got.has("Rule: Trust src/core/app.txt"), "{}", got.out);
    assert_eq!(r.read("gdd/trust.feature"), trust);
}

#[test]
fn sitting_counts_a_started_reviewer_even_when_its_report_is_refused() {
    let r = Repo::new();
    let brief = r.gdd(&["brief", "review-count", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on("work/review-count", Some("main"), &[("src/ui/page.txt", "new page\n")], "Build the page");
    assert_eq!(r.report("review-count", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "review-count"]).code, 0);
    r.write("review.sh", "printf 'A report with no verdict\\n'\n");
    let refused = r.gdd(&["launch", "review-count", "review", "--run", "--command", "sh review.sh <model> <prompt>"]);
    assert_ne!(refused.code, 0, "{}", refused.out);
    let report = r.review_pass("review-count", "green", "");
    assert_eq!(r.report("review-count", "review", &report, &[]).code, 0);
    let sitting = r.gdd(&["sitting"]);
    assert_eq!(sitting.facts["gates"]["review"]["runs"], 2, "{}", sitting.out);
}

#[test]
fn an_empty_reviewer_array_is_still_a_json_block() {
    let r = Repo::new();
    let id = "empty-review";
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/empty-review", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Build the page");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    let review = r.report(id, "review", &r.review_pass(id, "green", "```json\n[]\n```"), &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    assert!(!review.has("no json block of what it ran"), "{}", review.out);
    assert_eq!(r.log_lines(id).last().unwrap()["ran"], json!([]));
}
