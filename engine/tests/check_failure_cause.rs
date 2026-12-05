mod common;

use common::Repo;
use gdd::metrics::{TABLES, Tables};
use serde_json::{Value, json};

#[test]
fn metrics_table_lookup_keeps_the_old_name() {
    let tables = Tables::default();
    assert_eq!(TABLES, ["changes", "steps", "gates", "asks", "findings", "engine", "claims", "adjustments"]);
    for (name, rows) in TABLES.into_iter().zip([
        &tables.changes, &tables.steps, &tables.checks, &tables.asks,
        &tables.findings, &tables.engine, &tables.claims, &tables.adjustments,
    ]) {
        assert!(std::ptr::eq(tables.get(name), rows), "{name}");
    }
    assert!(std::ptr::eq(tables.get("checks"), tables.get("gates")));
}

#[test]
#[should_panic(expected = "unknown metrics table \"missing\"")]
fn metrics_table_lookup_rejects_unknown_names() {
    Tables::default().get("missing");
}

#[test]
fn metrics_classifies_a_failure_by_the_next_pass_of_that_check() {
    let repo = Repo::new();
    let sealed_test = "tests/fonts.sh";
    let before = repo.commit_on(
        "work/fonts",
        Some("main"),
        &[(sealed_test, "test\n")],
        "Seal fonts test",
    );
    let product = repo.commit_on(
        "work/fonts",
        None,
        &[("src/lib/fonts.ts", "fixed\n")],
        "Fix fonts",
    );
    let gate = repo.commit_on(
        "work/fonts",
        None,
        &[(sealed_test, "fixed test\n")],
        "Fix test",
    );
    let step = |head: &str, gates: Value, skipped: Value| {
        json!({
            "contract": "gdd/1", "ts": "2026-12-05T00:00:00Z", "brief": "fonts",
            "event": "step", "step": "gates", "head": head, "start": before,
            "gates": gates, "skipped": skipped
        })
    };
    let run = |head: &str, result: &str, seconds: u64| {
        step(
            head,
            json!([{"check": "fonts", "result": result, "seconds": seconds}]),
            json!([]),
        )
    };
    let events = [
        json!({
            "contract": "gdd/1", "ts": "2026-12-05T00:00:00Z", "brief": "fonts",
            "event": "seal", "to": before, "files": { (sealed_test): repo.git(&["rev-parse", &format!("{before}:{sealed_test}")]) }
        }),
        run(&before, "fail", 2),
        step(
            &before,
            json!([{"check": "lint", "result": "pass"}]),
            json!([{"check": "fonts", "why": "not selected"}]),
        ),
        run(&product, "pass", 4),
        run(&product, "fail", 6),
        run(&gate, "pass", 8),
        run(&gate, "fail", 10),
        run(&gate, "pass", 12),
        run(&gate, "fail", 14),
    ];
    let log = events
        .iter()
        .map(|event| format!("{event}\n"))
        .collect::<String>();
    repo.write_as_it_is("gdd/log/fonts.jsonl", &log);

    let data = repo.gdd(&["metrics", "fonts", "--format", "json"]);
    assert_eq!(data.code, 0, "{}", data.err);
    let tables: Value = serde_json::from_str(&data.out).unwrap();
    let rows = tables["tables"]["gates"].as_array().unwrap();
    let causes: Vec<_> = rows
        .iter()
        .filter(|row| row["gate"] == "fonts")
        .map(|row| row["failure_cause"].as_str())
        .collect();
    assert_eq!(
        causes,
        [
            Some("product"),
            None,
            None,
            Some("gate"),
            None,
            Some("environment"),
            None,
            Some("open")
        ]
    );

    let summary = repo.gdd(&["metrics", "fonts", "--summary"]);
    assert_eq!(summary.code, 0, "{}", summary.out);
    assert!(
        summary.has("fonts | 4/7 |") && summary.has(" | 1 | 1 | 1 | 1 | 0 | 8.0"),
        "{}",
        summary.out
    );
}
