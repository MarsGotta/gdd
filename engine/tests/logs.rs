//! Reading blueprints, verifying logs that reproduce each anomaly, and the metrics tables.

mod common;
use common::*;
use gdd::blueprint::Blueprint;
use serde_json::{Value, json};
use std::process::{Command, Stdio};

fn fixture(v: &str, dir: &std::path::Path) {
    let ok = Command::new("bash")
        .arg(repo_root().join("evals/fixtures/shop.sh"))
        .env("GDD_BIN", BIN)
        .arg(v)
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(ok, "fixture {v}");
}

#[test]
fn every_fixture_blueprint_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let t = std::fs::read_to_string(repo_root().join("engine/tests/fixtures/legacy-blueprint.md"))
        .unwrap();
    let template = Blueprint::parse(&t).unwrap();
    assert_eq!(template.zones().len(), 1);
    let mut read = 0;
    for v in [
        "base",
        "gated",
        "prepared",
        "redrule",
        "timed",
        "logged",
        "slow",
        "catalog",
        "spent",
        "finished",
        "briefed",
        "redreview",
    ] {
        let dir = tmp.path().join(v);
        fixture(v, &dir);
        let text = std::fs::read_to_string(dir.join("gdd/blueprint.md")).unwrap();
        let b = Blueprint::parse(&text).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert!(b.problems().is_empty(), "{v}: {:?}", b.problems());
        assert!(b.environments()[0].models.of("standard").is_some());
        match v {
            "gated" => {
                assert_eq!(b.check("prices").unwrap().when, vec![":(glob)src/pay/**"]);
            }
            "slow" => assert!(b.check("e2e").unwrap().before_review()),
            "redrule" => assert!(b.uncovered_is_red()),
            "base" => {
                assert_eq!(
                    b.cap("yellow", "rounds_per_change"),
                    Some(6),
                    "an old blueprint's caps hold for every color"
                );
                assert!(!b.uncovered_is_red());
            }
            "catalog" => assert_eq!(b.cap("yellow", "rounds_per_change"), Some(3)),
            _ => {}
        }
        read += 1;
    }
    assert_eq!(read, 12);
}

fn ev(sec: u32, rest: &str) -> String {
    format!(
        "{{\"contract\":\"gdd/1\",\"ts\":\"2026-11-10T10:{:02}:{:02}Z\",\"brief\":\"x\",{rest}}}",
        sec / 60,
        sec % 60
    )
}

fn verify_codes(r: &Repo, lines: &[String]) -> Vec<String> {
    r.write("gdd/log/x.jsonl", &(lines.join("\n") + "\n"));
    let v = r.gdd(&["verify", "x", "--no-git"]);
    v.facts["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn verify_finds_each_anomaly() {
    let r = Repo::new();
    let brief = r#""event":"step","step":"brief","report":{"skill":"gdd-brief","result":"yellow"},"color":{"base":"b0","color":"yellow"},"files":{"features/x.feature":"2222222222222222222222222222222222222222"},"seal":"s1""#;
    let approval = r#""event":"approval","who":"P","of":"brief","version":1,"files":{"features/x.feature":"2222222222222222222222222222222222222222"},"where":"conversation""#;
    let checks = r#""event":"step","step":"checks","report":{"skill":"gdd-checks","result":"sealed"},"seal":{"commit":"s2","checks":{}}"#;
    let build = r#""event":"step","step":"build","report":{"skill":"gdd-build","result":"done"}"#;
    let pass = r#""event":"step","step":"gates","start":"s2","gates":[{"check":"tests","seconds":1,"result":"pass"}]"#;
    let fail = r#""event":"step","step":"gates","start":"s2","gates":[{"check":"tests","seconds":1,"result":"fail"}]"#;
    let review = r#""event":"step","step":"review","report":{"skill":"gdd-review","result":"pass"},"verdict":"pass""#;
    let ship = r#""event":"step","step":"ship","where":"abc1234","color":"yellow""#;
    let good = vec![
        ev(0, brief),
        ev(30, r#""event":"ask","of":"brief","what":"ok?""#),
        ev(60, approval),
        ev(120, checks),
        ev(300, build),
        ev(330, pass),
        ev(600, review),
        ev(700, ship),
    ];
    assert!(
        verify_codes(&r, &good).is_empty(),
        "{:?}",
        verify_codes(&r, &good)
    );
    let has = |lines: Vec<String>, code: &str| {
        let c = verify_codes(&r, &lines);
        assert!(c.iter().any(|x| x == code), "{code} not in {c:?}");
    };
    has(vec![ev(0, brief), "{not json".into()], "json");
    has(
        vec![ev(0, brief), ev(10, r#""event":"note","what":"x""#)],
        "shape",
    );
    has(
        vec![ev(0, brief), ev(120, checks), ev(300, build)],
        "needs-approval",
    );
    has(
        vec![
            ev(0, brief),
            ev(60, approval),
            ev(120, checks),
            ev(300, build),
            ev(600, review),
        ],
        "order",
    );
    has(
        vec![
            ev(0, brief),
            ev(60, approval),
            ev(120, checks),
            ev(300, build),
            ev(330, pass),
            ev(700, ship),
        ],
        "order",
    );
    has(
        vec![
            ev(0, brief),
            ev(60, approval),
            ev(120, checks),
            ev(300, build),
            ev(290, pass),
        ],
        "time-backwards",
    );
    has(
        vec![
            ev(0, brief),
            ev(60, approval),
            ev(120, checks),
            ev(300, build),
            ev(300, pass),
        ],
        "same-second",
    );
    let mut many = vec![ev(0, brief), ev(60, approval), ev(120, checks)];
    for i in 0..5 {
        many.push(ev(200 + i * 20, build));
        many.push(ev(210 + i * 20, fail));
    }
    has(many, "cap-exceeded");
    has(
        vec![
            ev(0, brief),
            ev(30, r#""event":"ask","of":"brief","what":"ok?""#),
            ev(60, checks),
        ],
        "ask-unanswered",
    );
    has(
        vec![
            ev(0, brief),
            ev(30, r#""event":"ask","of":"decision","what":"which?""#),
        ],
        "ask-open",
    );
    has(
        vec![ev(0, brief), ev(60, approval), ev(61, approval)],
        "approval-twice",
    );
    has(
        vec![
            ev(0, brief),
            ev(
                60,
                r#""event":"waiver","who":"P","check":"minutes_per_change","why":"more minutes","backlog":"b""#,
            ),
        ],
        "waiver-unseen",
    );
    has(
        vec![ev(
            0,
            r#""event":"step","step":"brief","report":{"skill":"gdd-brief","result":"yellow"},"color":{"base":"b0","color":"yellow"},"files":{},"brief":"y""#,
        )],
        "wrong-log",
    );
}

#[test]
fn metrics_tables_on_a_logged_project() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("logged");
    fixture("logged", &dir);
    let m = run_gdd(
        &dir,
        &["metrics", "--all", "--format", "json"],
        &[("GDD_NO_JOURNAL", "1")],
    );
    assert_eq!(m.code, 0, "{}", m.out);
    let all: Value = serde_json::from_str(&m.out).unwrap();
    assert_eq!(all["schema"], "gdd-metrics/3");
    let changes = all["tables"]["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 13, "twelve changes and the project's gates");
    let c4 = changes.iter().find(|c| c["change"] == "change-04").unwrap();
    assert_eq!(c4["gates_first_try"], false);
    assert_eq!(c4["gates_runs"], 2);
    assert_eq!(c4["sent_back_gates_used"], 1.0);
    assert_eq!(c4["ended"], "shipped");
    assert_eq!(c4["color"], "green");
    let c1 = changes.iter().find(|c| c["change"] == "change-01").unwrap();
    assert_eq!(c1["gates_first_try"], true);
    assert_eq!(c1["review_first_try"], true);
    assert_eq!(c1["verify_errors"], 0);
    let checks = all["tables"]["gates"].as_array().unwrap();
    assert_eq!(
        checks.len(),
        14 * 3,
        "three gates in each of fourteen runs"
    );
    assert!(checks.iter().all(|c| c["tier"] == "each round"));
    let steps = all["tables"]["steps"].as_array().unwrap();
    assert!(
        steps
            .iter()
            .any(|s| s["step"] == "gates" && s["seconds_since_previous"] == 60)
    );
    // CSV to a folder, one file per table, and the summary for a person.
    let out = tmp.path().join("csv");
    let o = out.to_string_lossy().to_string();
    let c = run_gdd(
        &dir,
        &[
            "metrics",
            "--all",
            "--format",
            "csv",
            "--out",
            &o,
            "--summary",
        ],
        &[("GDD_NO_JOURNAL", "1")],
    );
    assert_eq!(c.code, 0, "{}", c.out);
    for t in ["changes", "steps", "gates", "asks", "findings", "engine"] {
        assert!(out.join(format!("{t}.csv")).exists(), "{t}.csv");
    }
    let csv = std::fs::read_to_string(out.join("changes.csv")).unwrap();
    assert!(csv.starts_with("change,kind,color_planned,"));
    assert_eq!(csv.lines().count(), 14);
    assert!(c.has("first try: gates 83% (10 of 12)"), "{}", c.out);
    assert!(c.has("slowest gates"), "{}", c.out);
    let j = run_gdd(
        &dir,
        &["metrics", "change-04", "--format", "jsonl"],
        &[("GDD_NO_JOURNAL", "1")],
    );
    let first: Value = serde_json::from_str(j.out.lines().next().unwrap()).unwrap();
    assert_eq!(first["schema"], "gdd-metrics/3");
    assert_eq!(first["table"], "changes");
}

/// The minutes a change's row says it was allowed, as `gdd metrics` gives them.
fn minutes_allowed(dir: &std::path::Path, id: &str) -> Value {
    let m = run_gdd(dir, &["metrics", id, "--format", "jsonl"], &[("GDD_NO_JOURNAL", "1")]);
    assert_eq!(m.code, 0, "{}", m.out);
    let rows = m.out.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    let row = rows.into_iter().find(|v| v["table"] == "changes" && v["change"] == id).unwrap();
    row["minutes_allowed"].clone()
}

/// The caps a change's row gives are the ones it obeyed: never the copy's, and once it shipped,
/// those of the blueprint the main branch held where it went in, whatever it says since.
#[test]
fn metrics_give_a_change_the_caps_it_obeyed() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("logged");
    fixture("logged", &dir);
    assert_eq!(minutes_allowed(&dir, "change-04"), json!(120));
    let blueprint = dir.join("gdd/blueprint.md");
    let copy = std::fs::read_to_string(&blueprint).unwrap();
    std::fs::write(&blueprint, copy.replace("minutes_per_change: 120", "minutes_per_change: 30")).unwrap();
    assert_eq!(minutes_allowed(&dir, "change-04"), json!(120), "an edit of the copy rewrites no history");
    // A change the layer shipped, and one in flight, under the blueprint's 600 minutes for green.
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a better page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    assert_eq!(r.gdd(&["ship", "g1", "--done", "main"]).code, 0);
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/other.txt"]).code, 0);
    let fewer = r.read("gdd/blueprint.md").replace("      minutes_per_change: 600\n      rounds_per_change: 1\n", "      minutes_per_change: 30\n      rounds_per_change: 1\n");
    assert_ne!(fewer, r.read("gdd/blueprint.md"));
    r.write("gdd/blueprint.md", &fewer);
    for (id, when) in [("g1", "edited in the copy"), ("g2", "edited in the copy")] {
        assert_eq!(minutes_allowed(&r.root, id), json!(600), "{id}, {when}");
    }
    r.commit("Fewer minutes for green");
    for (id, when) in [("g1", "it shipped under 600"), ("g2", "it started under 600")] {
        assert_eq!(minutes_allowed(&r.root, id), json!(600), "{id}: {when}");
    }
}

/// A log the old flow wrote keeps reading: its `reading` step is valid input that asks for
/// nothing, and the change goes on with the checks launch, which reads the brief.
#[test]
fn an_old_log_with_a_reading_step_still_reads_and_goes_on_to_checks() {
    let r = Repo::new();
    yellow_brief(&r, "old", "src/core/app.txt");
    let reading = json!({"contract": "gdd/1", "ts": "2026-12-01T10:00:00Z", "brief": "old", "event": "step",
        "step": "reading", "report": {"skill": "gdd-review", "result": "pass", "round": 1},
        "findings": [], "understood": "it says ok"});
    r.write_as_it_is("gdd/log/old.jsonl", &format!("{}{reading}\n", r.read("gdd/log/old.jsonl")));
    let next = r.gdd(&["next", "old"]);
    assert_eq!(next.code, 0, "{}", next.out);
    assert_eq!(next.facts["state"]["next"]["step"], "checks", "{}", next.out);
}

#[test]
fn metrics_count_the_same_scenarios_with_and_without_rules() {
    let r = Repo::new();
    r.write(
        "gdd/log/x.jsonl",
        &ev(
            1,
            r#""event":"step","step":"brief","files":{"features/shared.feature":"abc"}"#,
        ),
    );
    let short = "    @brief:x @id:size-1
    Scenario: Short title
      When I save 4 letters
      Then I see all 4 letters";
    let long = "    @brief:x @id:size-2
    Scenario: Long title
      When I save 41 letters
      Then I see 'Too long'";
    let empty = "    @brief:x-longer @id:size-3
    Scenario: Empty title
      When I save 0 letters
      Then I see 'Title needed'";
    let legacy = format!("Feature: Titles\n{short}\n{long}\n{empty}\n");
    let ruled = format!(
        "Feature: Titles
  Rule: The reader sees titles of 1 to 40 letters in full
{short}
  @assumed
  Rule: Saving over 40 letters shows 'Too long'
{long}
  Rule: Empty titles need a value
{empty}
  @question
  Rule: How long can a subtitle be?
"
    );

    for (brief, expected) in [
        ("## What changes\n\n## Scenarios\n", 2),
        ("---\nscenarios: [size-1, size-2]\n---\n\n## Rules\n", 2),
        // An explicit list wins even when the feature still has tags from an earlier version.
        ("---\nscenarios: [size-1]\n---\n", 1),
        ("---\nscenarios: []\n---\n", 0),
        ("---\nscenarios: [size-1, size-1, size-4]\n---\n", 2),
    ] {
        r.write("gdd/briefs/x.md", brief);
        for feature in [&legacy, &ruled] {
            r.write("features/shared.feature", feature);
            let run = r.gdd(&["metrics", "x", "--format", "jsonl"]);
            assert_eq!(run.code, 0, "{}", run.out);
            let change = run
                .out
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .find(|row| row["table"] == "changes")
                .expect(&run.out);
            assert_eq!(change["scenarios"], expected, "{brief}\n{feature}");
        }
    }
}

#[test]
fn metrics_count_the_distinct_ids_listed_at_the_seal() {
    let r = Repo::new();
    let brief = "gdd/briefs/x.md";
    let feature = "features/shared.feature";
    r.write(brief, "---\nscenarios: [listed, shared, shared]\n---\n");
    r.write(feature, "Feature: Titles\nRule: A title is visible\n@brief:x @id:shared\nScenario: Shared\nWhen I read it\nThen I see the title\n@brief:x\n@id:tagged\nScenario: Tagged\nWhen I open it\nThen I see the title\n");
    for args in [
        vec!["seal", "x", brief, feature],
        vec!["brief", "x", brief, feature, "--paths", "src/core/app.txt"],
    ] {
        let step = r.gdd(&args);
        assert_eq!(step.code, 0, "{}", step.out);
    }
    r.write(brief, "---\nscenarios: [draft]\n---\n");
    r.write(feature, "");
    let run = r.gdd(&["metrics", "x", "--format", "jsonl"]);
    let row = run.out.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|row| row["table"] == "changes").expect(&run.out);
    assert_eq!(row["scenarios"], 2, "{row}");
}

#[test]
fn metrics_join_the_journal() {
    let r = Repo::new();
    r.gdd(&["next", "m1"]);
    r.gdd(&["next", "another-change"]);
    r.gdd(&["brief", "m1", "--paths", "src/ui/page.txt"]);
    r.gdd(&["gates", "m1"]);
    r.gdd(&["ask", "m1", "--of", "decision", "Which page?"]);
    r.gdd(&["answer", "m1", "the first"]);
    let m = r.gdd_env(
        &["metrics", "m1", "--format", "json"],
        &[("GDD_NO_JOURNAL", "1")],
    );
    let all: Value = serde_json::from_str(&m.out).unwrap();
    let engine = all["tables"]["engine"].as_array().unwrap();
    assert_eq!(engine.len(), 5, "{engine:?}");
    assert!(
        engine
            .iter()
            .any(|e| e["command"] == "gates" && e["refused"] == "out-of-order")
    );
    let change = &all["tables"]["changes"][0];
    assert_eq!(change["invocations"], 5);
    assert_eq!(engine.iter().filter(|e| e["command"] == "next").count(), 1);
    assert_eq!(change["refusals"], 1);
    let asks = all["tables"]["asks"].as_array().unwrap();
    assert_eq!(asks[0]["answered"], true);
    assert_eq!(asks[0]["answered_by"], "answer");
    assert_eq!(asks[0]["kind"], "decision");
}

#[test]
fn metrics_keep_claims_skips_and_missing_measurements_apart() {
    let r = Repo::new();
    let lines = [
        ev(
            1,
            r#""event":"step","step":"build","report":{"skill":"gdd-build","seconds":0,"tokens":null},"claims":[{"check":"tests","failures":2},{"check":"lint","failures":0}]"#,
        ),
        ev(
            2,
            r#""event":"step","step":"build","report":{"skill":"gdd-build","tokens":12},"claims":[{"check":"tests","exit":0}]"#,
        ),
        ev(
            3,
            r#""event":"step","step":"gates","gates":[{"check":"tests","result":"fail","seconds":2.5}],"skipped":[{"check":"browser","why":"tests failed first"}]"#,
        ),
        ev(
            4,
            r#""event":"step","step":"gates","gates":[{"check":"tests","result":"pass","seconds":null}],"skipped":[{"check":"browser","why":"no matching paths"}]"#,
        ),
        ev(
            5,
            r#""event":"step","step":"review","verdict":"fix","uncited":["f1","f1"],"report":{"skill":"gdd-review"}"#,
        ),
        ev(
            6,
            r#""event":"step","step":"review","verdict":"pass","report":{"skill":"gdd-review"}"#,
        ),
        ev(
            7,
            r#""event":"ask","of":"decision","what":"Round the total?" "#,
        ),
        ev(
            8,
            r#""event":"step","step":"build","report":{"skill":"gdd-build"}"#,
        ),
        ev(
            9,
            r#""event":"step","step":"build","report":{"skill":"gdd-build"},"claims":[{"check":"tests","failures":5}]"#,
        ),
        ev(
            10,
            r#""event":"correction","line":9,"void":true,"what":"duplicate report""#,
        ),
    ];
    r.write("gdd/log/x.jsonl", &lines.join("\n"));
    r.gdd(&["next", "x"]);
    r.gdd(&["next", "journal-only"]);
    let output = r.gdd_env(
        &["metrics", "--all", "--format", "jsonl"],
        &[("GDD_NO_JOURNAL", "1")],
    );
    let rows: Vec<Value> = output
        .out
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let claims: Vec<_> = rows.iter().filter(|r| r["table"] == "claims").collect();
    assert_eq!(claims.len(), 3);
    assert_eq!(claims[2]["failures"], Value::Null);
    let skipped: Vec<_> = rows.iter().filter(|r| r["result"] == "skipped").collect();
    assert_eq!(skipped.len(), 2);
    assert_eq!(skipped[0]["why"], "tests failed first");
    assert_eq!(skipped[1]["run"], 2);
    assert!(
        skipped
            .iter()
            .all(|r| r["seconds"].is_null() && r["exit"].is_null())
    );

    let summary = r.gdd_env(
        &["metrics", "--all", "--summary"],
        &[("GDD_NO_JOURNAL", "1")],
    );
    for line in [
        "tests | 1/2 | 2 | 1 | 0 | 2.5 | 1",
        "browser | 0/0 | unknown | 0 | 2 | unknown | 0",
        "1 skipped: no matching paths",
        "1 skipped: tests failed first",
        "lint | 0/0 | 0 | 0 | 0 | unknown | 0",
        "build steps without claims: 1",
        "gdd-build | 0.0 | 2 | 12 | 2",
        "gdd-review | unknown | 2 | unknown | 2",
        "fix reviews missing citations: 1, uncited findings: 1",
        "review 0% (0 of 1)",
        "decision  1,",
        "x | 1",
        "journal-only | 1",
    ] {
        assert!(summary.has(line), "missing {line} in {}", summary.out);
    }
}

#[test]
fn next_for_the_project() {
    let r = Repo::new();
    r.gdd(&["brief", "p1", "--paths", "src/ui/page.txt"]);
    r.gdd(&["ask", "p1", "--of", "decision", "Which?"]);
    let n = r.gdd(&["next"]);
    assert_eq!(n.code, 0, "{}", n.out);
    assert_eq!(n.facts["project_gates"], "done");
    assert_eq!(n.facts["waiting"][0]["id"], "p1");
    assert_eq!(n.facts["backlog_next"], "g1");
    assert!(n.has("the blueprint is approved as it is now"));
    let b = r.gdd(&["backlog", "list"]);
    assert_eq!(b.facts["items"].as_array().unwrap().len(), 4);
    assert_eq!(
        r.gdd(&[
            "backlog", "add", "p2", "--what", "Another", "--color", "green"
        ])
        .code,
        0
    );
    assert_eq!(r.gdd(&["backlog", "briefed", "p2", "--brief", "p2"]).code, 0);
    assert!(
        r.read("gdd/backlog.md")
            .contains("| p2 | Another | green | | p2 | briefed |")
    );
}

/// The backlog's order is the order of the work. In one run of the eval cases, the trials of the
/// checks that wait for code were added before the first item that brings any: the next thing to
/// do was to try the tests of a project that had none.
#[test]
fn a_checks_trial_is_added_after_an_item_of_the_product() {
    let r = Repo::new();
    let head =
        "# Backlog\n\n| Id | What | Color | Phase | Brief | State |\n|---|---|---|---|---|---|\n";
    r.write("gdd/backlog.md", head);
    let add = |id: &str| {
        let mut args = vec!["backlog", "add", id, "--what", "Something", "--color", "red"];
        if id.starts_with("standing-checks") {
            args.push("--setup");
        }
        r.gdd(&args)
    };
    assert_eq!(add("standing-checks").code, 0);
    let early = add("standing-checks-tests");
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    assert!(early.has("add first the item"), "{}", early.out);
    assert!(!r.read("gdd/backlog.md").contains("standing-checks-tests"));
    assert_eq!(add("catalog-page").code, 0);
    let after = add("standing-checks-tests");
    assert_eq!(after.code, 0, "{}", after.out);
    let listed = r.gdd(&["backlog", "list"]);
    let ids: Vec<&str> = listed.facts["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        ["standing-checks", "catalog-page", "standing-checks-tests"],
        "{}",
        listed.out
    );
}

#[test]
fn metrics_read_external_cost_attention_and_preparation_once() {
    let r = Repo::new();
    let brief = r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let observations = r.path("observations.json");
    let file = observations.to_str().unwrap();
    let readings = serde_json::json!({
        "changes": {"g1": {"environment_tokens": 120, "active_minutes": 2.5, "source": "session export and timer"}},
        "setup": {"over_changes": 4, "environment_tokens": 200, "active_minutes": 12, "source": "setup session"}
    });
    r.write("observations.json", &readings.to_string());
    let m = r.gdd(&["metrics", "g1", "--observations", file, "--summary"]);
    assert_eq!(m.code, 0, "{}", m.out);
    assert!(m.has("120 environment tokens") && m.has("2.5 active minutes") && m.has("50 tokens") && m.has("3 active minutes"), "{}", m.out);
    let dir = r.path("tables");
    let m = r.gdd(&["metrics", "g1", "--observations", file, "--out", dir.to_str().unwrap()]);
    assert_eq!(m.code, 0, "{}", m.out);
    let table: serde_json::Value = serde_json::from_str(&r.read("tables/changes.json")).unwrap();
    let row = &table["rows"][0];
    assert_eq!(row["environment_tokens"], 120);
    assert_eq!(row["active_minutes"], 2.5);
    assert_eq!(row["setup_over_changes"], 4);
    assert_eq!(row["setup_tokens_per_change"], 50.0);
    let mut partial = readings.clone();
    partial["changes"]["g1"].as_object_mut().unwrap().remove("active_minutes");
    r.write("observations.json", &partial.to_string());
    assert!(r.gdd(&["metrics", "--observations", file, "--summary"]).has("unknown active minutes"));
    let mut typo = partial.clone();
    typo["changes"]["typo"] = typo["changes"]["g1"].clone();
    r.write("observations.json", &typo.to_string());
    let rejected = r.gdd(&["metrics", "--all", "--observations", file]);
    assert!(rejected.code != 0 && rejected.has("typo"), "{}", rejected.out);
    partial["setup"]["over_changes"] = 0.into();
    r.write("observations.json", &partial.to_string());
    assert_ne!(r.gdd(&["metrics", "g1", "--observations", file]).code, 0);
}

#[test]
fn assistant_usage_is_shared_across_active_changes_and_kept_out_of_caps() {
    let r = Repo::new();
    for (id, ts) in [
        ("usage-a", "2026-12-06T09:00:00Z"),
        ("usage-b", "2026-12-06T09:01:00Z"),
        ("usage-later", "2026-12-06T10:00:00Z"),
    ] {
        let out = r.gdd_env(&["brief", id, "--paths", "src/ui/page.txt"], &[("GDD_NOW", ts)]);
        assert_eq!(out.code, 0, "{}", out.out);
    }
    let got = r.gdd(&["usage", "--environment", "assistant", "--session", "sample-1",
        "--from", "2026-12-06T09:00:00.015Z", "--to", "2026-12-06T09:01:00+00:00",
        "--model", "provider/model", "--input", "11", "--output", "4", "--cache-read", "2",
        "--cache-write", "3", "--seconds", "8.5"]);
    assert_eq!(got.code, 0, "{}", got.out);
    assert_eq!(got.out.lines().count(), 1);
    let journal = r.read("gdd/log/blueprint.engine.jsonl");
    let receipt: serde_json::Value = serde_json::from_str(journal.lines().last().unwrap()).unwrap();
    assert_eq!(receipt["command"], "usage");
    assert!(receipt["args"].is_null());
    assert_eq!(receipt["usage"]["input"], 11);
    assert_eq!(receipt["usage"]["model"], "provider/model");
    let unused = r.gdd(&["usage", "--environment", "assistant", "--session", "sample-2",
        "--from", "2026-12-06T11:00:00Z", "--to", "2026-12-06T11:00:01Z", "--input", "99"]);
    assert_eq!(unused.code, 0, "{}", unused.out);
    assert_eq!(unused.out.lines().count(), 1);
    let filtered = r.gdd(&["metrics", "usage-a", "--format", "json"]);
    let data: serde_json::Value = serde_json::from_str(&filtered.out).unwrap();
    let row = &data["tables"]["changes"][0];
    assert_eq!(row["assistant_input_tokens"], 5.5);
    assert_eq!(row["assistant_output_tokens"], 2.0);
    assert_eq!(row["assistant_cache_read_tokens"], 1.0);
    assert_eq!(row["assistant_cache_write_tokens"], 1.5);
    assert_eq!(row["assistant_tokens"], 7.5);
    assert_eq!(row["assistant_seconds"], 4.25);
    assert_eq!(row["tokens"], 0);
    let summary = r.gdd(&["metrics", "--summary"]);
    assert!(summary.has("Assistant usage. 15.00 tokens"), "{}", summary.out);
    assert!(summary.has("8.50 seconds"), "{}", summary.out);
}

#[test]
fn usage_succeeds_in_one_line_outside_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let result = std::process::Command::new(BIN).current_dir(dir.path())
        .args(["usage", "--environment", "hook", "--session", "sample", "--from",
            "2026-12-06T09:00:00Z", "--to", "2026-12-06T09:00:00Z"]).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
    assert_eq!(String::from_utf8_lossy(&result.stdout).lines().count(), 1);
    assert!(!dir.path().join("gdd").exists());
}

#[test]
fn observations_check_the_shape_of_each_external_reading() {
    use serde_json::json;
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    let file = r.path("observations.json");
    let metrics = |data: serde_json::Value| {
        r.write("observations.json", &data.to_string());
        r.gdd(&["metrics", "g1", "--observations", file.to_str().unwrap(), "--summary"])
    };
    let valid = json!({"source":"session", "active_minutes":0, "environment_tokens":null});
    let nulls = metrics(json!({"changes":{"g1":valid}, "setup":null}));
    assert_eq!(nulls.code, 0, "{}", nulls.out);
    assert!(nulls.has("unknown environment tokens, 0 active minutes"), "{}", nulls.out);
    for row in [
        json!({"active_minutes":1}),
        json!({"source":"   ", "active_minutes":1}),
        json!({"source":"session", "environment_tokens":-1}),
        json!({"source":"session", "environment_tokens":0.5, "active_minutes":0}),
        json!({"source":"session", "environment_tokens":1, "active_minutes":"2.5"}),
        json!({"source":"session", "active_minutes":-1}),
        json!({"source":"session", "active_minutes":null}),
        json!({"source":"session", "active_minutes":1, "over_changes":2}),
    ] {
        let result = metrics(json!({"changes":{"g1":row}}));
        assert_eq!(result.code, 2, "{row}: {}", result.out);
    }
    for invalid in [
        json!({}),
        json!({"changes":null}),
        json!({"changes":{}, "extra":1}),
        json!({"changes":{"g1":valid}, "setup":valid}),
        json!({"changes":{"g1":valid}, "setup":{"source":"session", "active_minutes":1, "over_changes":1.5}}),
    ] {
        let result = metrics(invalid.clone());
        assert_eq!(result.code, 2, "{invalid}: {}", result.out);
    }
}

/// Decision 213: a program reads the tables of `gdd metrics` in one pass: they alone are on
/// standard output, and the lines for a person and the last line go to standard error.
#[test]
fn metrics_give_their_tables_alone_on_standard_output() {
    let r = Repo::new();
    r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]);
    let json = r.gdd(&["metrics", "--all", "--format", "json"]);
    assert_eq!(json.code, 0, "{}", json.out);
    let all: Value = serde_json::from_str(&json.out).expect(&json.out);
    assert_eq!(all["schema"], "gdd-metrics/3");
    assert_eq!(json.facts["schema"], "gdd-metrics/3", "the last line, on standard error");
    let jsonl = r.gdd(&["metrics", "--all", "--format", "jsonl"]);
    assert!(jsonl.out.lines().all(|l| serde_json::from_str::<Value>(l).is_ok()), "{}", jsonl.out);
    let csv = r.gdd(&["metrics", "--all", "--format", "csv"]);
    assert!(!csv.out.contains("gdd {"), "{}", csv.out);
}
