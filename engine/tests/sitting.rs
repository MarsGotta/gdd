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
    r.write_as_it_is(
        "gdd/log/coupon.jsonl",
        &[brief, run1, run2, review, ship].concat(),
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
    assert_eq!(got.facts["gates"]["slow"]["median_seconds"], 3.0);
    assert_eq!(got.facts["gates"]["tests"]["failures"]["environment"], 1);
    assert_eq!(got.facts["zones"]["ui"]["hidden_first_pass"], 1);
    assert_eq!(r.read("gdd/blueprint.md"), bp);
    assert_eq!(r.read("gdd/backlog.md"), board);
}
