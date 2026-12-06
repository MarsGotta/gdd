mod common;
use common::*;
use serde_json::{Value, json};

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
