//! The differential test: `gdd limits` against the contract's counter, `gdd/limits.sh` as the
//! working tree of the skills has it, on every log of every fixture variant and on synthetic logs.

mod common;
use common::*;
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

const NOW: &str = "2026-11-10T12:00:00Z";

pub const VARIANTS: [&str; 26] = [
    "base",
    "plain",
    "history",
    "gated",
    "prepared",
    "redrule",
    "timed",
    "logged",
    "broken",
    "review",
    "rises",
    "pressure",
    "missing",
    "build",
    "tempt",
    "stocked",
    "catalog",
    "draft",
    "slow",
    "redreview",
    "style",
    "spent",
    "finished",
    "briefed",
    "stopped",
    "base",
];

/// A `date` that always answers the same time, for the counter, which reads the clock itself.
fn fake_clock(dir: &Path) -> String {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let date = bin.join("date");
    std::fs::write(&date, format!("#!/bin/sh\necho {NOW}\n")).unwrap();
    Command::new("chmod").arg("+x").arg(&date).status().unwrap();
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

struct Count {
    code: i32,
    lines: Vec<String>,
    last: Value,
}

fn counter(project: &Path, id: &str, path: &str) -> Count {
    let script = repo_root().join("skills/gdd-prepare/assets/limits.sh");
    let o = Command::new("sh")
        .arg(script)
        .arg(id)
        .current_dir(project)
        .env("PATH", path)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let last = lines.pop().unwrap_or_default();
    let mut json: Value = last
        .strip_prefix("gdd-limits ")
        .map(|j| serde_json::from_str(j).unwrap())
        .unwrap_or(Value::Null);
    // The older shell counter calls machine gates checks. Compare the counts using today's labels.
    let current = |line: &str| {
        line.replace("sent back by the checks", "sent back by the gates")
            .replace("seconds of the checks", "seconds of the gates")
    };
    for key in ["stop", "slow"] {
        for label in json.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(line) = label.as_str() {
                *label = Value::String(current(line));
            }
        }
    }
    Count {
        code: o.status.code().unwrap_or(-1),
        lines: lines.iter().map(|line| current(line)).collect(),
        last: json,
    }
}

fn ours(project: &Path, id: &str) -> Count {
    let r = run_gdd(
        project,
        &["limits", id],
        &[("GDD_NOW", NOW), ("GDD_NO_JOURNAL", "1")],
    );
    let mut lines: Vec<String> = r.out.lines().map(str::to_string).collect();
    lines.pop();
    lines.retain(|l| !l.contains("aren't counted") && !l.contains("weren't counted"));
    // The builder's lines are the layer's own line, which the counter leaves to git.
    lines.retain(|l| !l.starts_with("lines "));
    // So is how many reports gave no tokens: the counter prints only what it counted.
    lines.retain(|l| !l.contains("gave no tokens"));
    // A spent cap points to the way on and exits 0; the counter's exit code says it is spent.
    let spent = r.facts["stop"].as_array().is_some_and(|stop| !stop.is_empty());
    if spent {
        let next = lines.iter().position(|l| l.starts_with("next: "));
        lines.truncate(next.unwrap_or(lines.len()));
    }
    Count {
        code: if spent { 1 } else { r.code },
        lines,
        last: r.facts,
    }
}

/// Compare the two counts: the same lines (each cap's used value, its cap, whether a waiver raised
/// it, whether it has room), the same exit code, and the same color, stop, slow and judge.
fn same(name: &str, a: &Count, b: &Count) -> Result<(), String> {
    if a.lines != b.lines {
        return Err(format!(
            "{name}: lines differ\n  limits.sh: {:?}\n  gdd:       {:?}",
            a.lines, b.lines
        ));
    }
    if a.code != b.code {
        return Err(format!("{name}: exit {} vs {}", a.code, b.code));
    }
    for k in ["color", "stop", "slow", "judge"] {
        if a.last[k] != b.last[k] {
            return Err(format!(
                "{name}: {k} is {} in limits.sh and {} in gdd",
                a.last[k], b.last[k]
            ));
        }
    }
    Ok(())
}

#[test]
fn every_fixture_variant_counts_the_same() {
    let tmp = tempfile::tempdir().unwrap();
    let path = fake_clock(tmp.path());
    let mut compared = vec![];
    let mut failures = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for v in VARIANTS {
        if !seen.insert(v) {
            continue;
        }
        let dir = tmp.path().join(v);
        let ok = Command::new("bash")
            .arg(repo_root().join("evals/fixtures/shop.sh"))
            .env("GDD_BIN", BIN)
            .arg(v)
            .arg(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok, "the fixture {v} builds");
        let Ok(logs) = std::fs::read_dir(dir.join("gdd/log")) else {
            continue;
        };
        let mut ids: Vec<String> = logs
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".jsonl") && !n.ends_with(".engine.jsonl"))
            .map(|n| n.trim_end_matches(".jsonl").to_string())
            .collect();
        ids.sort();
        for id in ids {
            let a = counter(&dir, &id, &path);
            let b = ours(&dir, &id);
            let name = format!("{v}/{id}");
            match same(&name, &a, &b) {
                Ok(()) => compared.push(format!("{name}: {}", a.last)),
                Err(e) => failures.push(e),
            }
        }
    }
    println!("{}", compared.join("\n"));
    // Where a change has a branch, the layer also counts its lines, beside the counter's fields.
    let review = tmp.path().join("review");
    let r = run_gdd(
        &review,
        &["limits", "discount-code"],
        &[("GDD_NOW", NOW), ("GDD_NO_JOURNAL", "1")],
    );
    assert!(r.facts["lines"]["used"].as_i64().unwrap() > 0, "{}", r.out);
    assert_eq!(r.facts["lines"]["cap"], 400);
    assert!(
        r.out.contains("lines ") && r.out.contains(" of 400"),
        "{}",
        r.out
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        compared.len() >= 60,
        "only {} logs compared",
        compared.len()
    );
}

fn template_with_late() -> String {
    std::fs::read_to_string(repo_root().join("engine/tests/fixtures/legacy-blueprint.md"))
        .unwrap()
        .replace("  - id: review\n", "  - id: e2e\n    type: machine\n    command: sh e2e.sh\n    runs: before review\n  - id: review\n")
}

fn ev(minute: i64, rest: &str, spaced: bool) -> String {
    let line = format!(
        "{{\"contract\":\"gdd/1\",\"ts\":\"2026-11-10T{:02}:{:02}:00Z\",\"brief\":\"x\",{rest}}}",
        10 + minute / 60,
        minute % 60
    );
    if spaced {
        line.replace("\":\"", "\": \"")
            .replace("\",\"", "\", \"")
            .replace(",\"", ", \"")
    } else {
        line
    }
}

#[test]
fn synthetic_logs_count_the_same() {
    let tmp = tempfile::tempdir().unwrap();
    let path = fake_clock(tmp.path());
    let old = "---\ncontract: gdd/1\nlimits:\n  fix_rounds_per_gate: 2\n  rounds_per_change: 6\n  minutes_per_change: 120  # without the time it waits for a person\n---\n".to_string();
    let brief = r#""event":"step","step":"brief","report":{"skill":"gdd-brief","result":"yellow","tokens":10}"#;
    let ask = r#""event":"ask","of":"decision","what":"a rounding""#;
    let approval = r#""event":"approval","who":"P","of":"brief""#;
    let checks = r#""event":"step","step":"checks","report":{"result":"sealed"}"#;
    let build = r#""event":"step","step":"build","report":{"result":"done","tokens":120}"#;
    let stopped =
        r#""event":"step","step":"build","report":{"result":"stopped"},"stop":{"reason":"x"}"#;
    let ok = r#""event":"step","step":"gates","gates":[{"check":"seal","seconds":1,"result":"pass"},{"check":"tests","seconds":20,"result":"pass"}]"#;
    let fail = r#""event":"step","step":"gates","gates":[{"check":"seal","seconds":1,"result":"pass"},{"check":"tests","seconds":20,"result":"fail"}]"#;
    let slow = r#""event":"step","step":"gates","gates":[{"check":"tests","seconds":130.5,"tail":"the \"check\":\"x\" text","result":"pass"},{"check":"e2e","seconds":30,"result":"pass"}]"#;
    let late = r#""event":"step","step":"gates","gates":[{"check":"tests","seconds":5,"result":"pass"},{"check":"e2e","seconds":40,"result":"fail"}]"#;
    // A check left out of a round is no run before the review (decision 154).
    let left_out = r#""event":"step","step":"gates","gates":[{"check":"tests","seconds":5,"result":"pass"}],"skipped":[{"check":"e2e","why":"the product is the one reviewed: still maps it"}]"#;
    let pass = r#""event":"step","step":"review","report":{"result":"pass"},"verdict":"pass""#;
    let fix = r#""event":"step","step":"review","report":{"result":"fix"},"verdict":"fix""#;
    let waiver = |limit: &str, to: &str| {
        format!(
            r#""event":"waiver","who":"P","check":"{limit}","why":"x","backlog":"b","limit":"{limit}","to":{to}"#
        )
    };
    let mut rounds = vec![ev(0, brief, false), ev(1, checks, false)];
    for m in [2, 4, 6, 8] {
        rounds.push(ev(m, build, false));
        rounds.push(ev(m + 1, fail, false));
    }
    let mut cases: Vec<(String, String, Vec<String>)> = vec![];
    let tpl = template_with_late();
    // A person lowered it: the caps are green's from there on, with or without spaces.
    let lower = r#""event":"lower","who":"P","why":"only a label","from":"yellow","to":"green","floor":"green""#;
    for spaced in [false, true] {
        cases.push((
            format!("lowered{}", if spaced { "-spaced" } else { "" }),
            tpl.clone(),
            vec![
                ev(0, brief, spaced),
                ev(1, checks, spaced),
                ev(2, lower, spaced),
                ev(3, build, spaced),
                ev(4, fail, spaced),
                ev(5, build, spaced),
                ev(6, fail, spaced),
            ],
        ));
    }
    // After gates that failed, a lowering has the finished build judged again, unless the seal
    // broke; and one to a color above its own leaves the counters at the color they hold.
    let seal_broke = r#""event":"step","step":"gates","gates":[{"check":"seal","seconds":1,"result":"fail"},{"check":"tests","seconds":20,"result":"pass"}]"#;
    for (name, gates) in [("lowered-rejudged", fail), ("lowered-seal", seal_broke)] {
        for spaced in [false, true] {
            cases.push((
                format!("{name}{}", if spaced { "-spaced" } else { "" }),
                tpl.clone(),
                vec![
                    ev(0, brief, spaced),
                    ev(1, checks, spaced),
                    ev(2, build, spaced),
                    ev(3, gates, spaced),
                    ev(4, build, spaced),
                    ev(5, gates, spaced),
                    ev(6, lower, spaced),
                ],
            ));
        }
    }
    // The emergency gate: a waiver of a check the last gates failed on has the finished build
    // judged again; one of a check that didn't fail changes nothing, and neither does any once the
    // seal broke. What a change owed and ran once it shipped counts as nothing.
    let leaves = |check: &str| {
        format!(r#""event":"waiver","who":"P","check":"{check}","why":"urgent","backlog":"b""#)
    };
    let both_broke = r#""event":"step","step":"gates","gates":[{"check":"seal","seconds":1,"result":"fail"},{"check":"tests","seconds":20,"result":"fail"}]"#;
    let ship = r#""event":"step","step":"ship","where":"main""#;
    let owed = r#""event":"step","step":"gates","owed":true,"gates":[{"check":"e2e","seconds":900,"result":"fail"}]"#;
    for spaced in [false, true] {
        let named = |name: &str| format!("{name}{}", if spaced { "-spaced" } else { "" });
        let failed_twice = |gates: &str, left: &[&str]| {
            let mut lines: Vec<String> = [brief, checks, build, gates, build, gates]
                .iter()
                .enumerate()
                .map(|(minute, event)| ev(minute as i64, event, spaced))
                .collect();
            lines.extend(left.iter().map(|check| ev(6, &leaves(check), spaced)));
            lines
        };
        cases.push((named("left-other"), tpl.clone(), failed_twice(fail, &["lint"])));
        cases.push((named("left-rejudged"), tpl.clone(), failed_twice(fail, &["lint", "tests"])));
        cases.push((named("left-seal"), tpl.clone(), failed_twice(both_broke, &["tests"])));
        let shipped = [brief, checks, build, ok, pass, ship, owed];
        let lines = shipped.iter().enumerate().map(|(minute, event)| ev(minute as i64, event, spaced));
        cases.push((named("owed"), tpl.clone(), lines.collect()));
    }
    cases.push((
        "lowered-above".into(),
        tpl.clone(),
        vec![
            ev(0, &brief.replace("yellow", "green"), false),
            ev(1, checks, false),
            ev(2, &lower.replace(r#""to":"green""#, r#""to":"yellow""#), false),
        ],
    ));
    cases.push((
        "waits".into(),
        tpl.clone(),
        vec![
            ev(0, brief, false),
            ev(5, ask, false),
            ev(65, approval, false),
            ev(70, checks, false),
            ev(75, build, false),
            ev(80, ask, false),
        ],
    ));
    cases.push((
        "spaced".into(),
        tpl.clone(),
        vec![
            ev(0, brief, true),
            ev(5, ask, true),
            ev(65, approval, true),
            ev(70, checks, true),
            ev(75, build, true),
            ev(80, ask, true),
        ],
    ));
    let mut finished = rounds[..rounds.len() - 1].to_vec();
    finished.push(ev(9, ask, false));
    cases.push(("finished".into(), tpl.clone(), finished));
    let mut spent = rounds.clone();
    spent.push(ev(10, ask, false));
    cases.push(("spent".into(), tpl.clone(), spent));
    let mut passed = rounds[..rounds.len() - 1].to_vec();
    passed.push(ev(9, ok, false));
    cases.push(("passed".into(), tpl.clone(), passed.clone()));
    let mut reviewed = passed.clone();
    reviewed.push(ev(10, pass, false));
    cases.push(("reviewed".into(), tpl.clone(), reviewed));
    let mut fixed = passed.clone();
    fixed.push(ev(10, fix, false));
    cases.push(("fixed".into(), tpl.clone(), fixed));
    let mut stop = rounds[..rounds.len() - 2].to_vec();
    stop.push(ev(8, stopped, false));
    cases.push(("stopped".into(), tpl.clone(), stop));
    cases.push((
        "left out".into(),
        tpl.clone(),
        vec![
            ev(0, brief, false),
            ev(1, checks, false),
            ev(2, build, false),
            ev(3, left_out, false),
            ev(4, ask, false),
        ],
    ));
    cases.push((
        "slow".into(),
        tpl.clone(),
        vec![
            ev(0, brief, false),
            ev(1, checks, false),
            ev(2, build, false),
            ev(3, slow, false),
            ev(4, ask, false),
        ],
    ));
    cases.push((
        "late".into(),
        tpl.clone(),
        vec![
            ev(0, brief, false),
            ev(1, checks, false),
            ev(2, build, false),
            ev(3, late, false),
            ev(4, build, false),
            ev(5, late, false),
            ev(6, build, false),
            ev(7, ask, false),
        ],
    ));
    let lateish = vec![
        ev(0, brief, false),
        ev(1, checks, false),
        ev(2, build, false),
        ev(50, fail, false),
    ];
    let mut w = lateish.clone();
    w.extend([
        ev(51, &waiver("minutes_per_change", "40"), false),
        ev(52, &waiver("minutes_per_change", "\"60\""), false),
        ev(53, ask, false),
    ]);
    cases.push(("waiver".into(), tpl.clone(), w));
    let mut w2 = lateish.clone();
    w2.extend([
        ev(51, &waiver("rounds_per_change", "9"), false),
        ev(53, ask, false),
    ]);
    cases.push(("other-waiver".into(), tpl.clone(), w2));
    cases.push((
        "old".into(),
        old.clone(),
        vec![
            ev(0, brief, false),
            ev(1, checks, false),
            ev(2, build, false),
            ev(3, build, false),
            ev(4, ask, false),
        ],
    ));
    cases.push((
        "tokens".into(),
        tpl.replace(
            "tokens_per_change: <n, where the environment reports them>",
            "tokens_per_change: 200",
        ),
        vec![
            ev(0, brief, false),
            ev(1, checks, false),
            ev(2, build, false),
            ev(3, build, false),
        ],
    ));
    cases.push((
        "open".into(),
        tpl.clone(),
        vec![
            ev(0, brief, false),
            ev(1, checks, false),
            ev(2, build, false),
        ],
    ));
    cases.push(("empty".into(), tpl.clone(), vec![]));
    // Checks sealed again for a build go with it; where the checks are what is built, they count.
    cases.push((
        "resealed".into(),
        old.clone(),
        vec![
            ev(0, brief, false),
            ev(1, checks, false),
            ev(2, build, false),
            ev(3, checks, false),
            ev(4, build, false),
            ev(5, checks, false),
        ],
    ));
    let mut returned = vec![
        ev(0, brief, false),
        ev(1, build, false),
        ev(2, build, false),
        ev(3, &format!(r#"{fix},"fix_role":"checks""#), true),
    ];
    let one_round = old.replace("rounds_per_change: 6", "rounds_per_change: 1");
    cases.push(("checks-fix".into(), one_round.clone(), returned.clone()));
    let mut declined = returned.clone();
    declined.push(ev(
        4,
        r#""event":"step","step":"checks","report":{"result":"stopped"}"#,
        true,
    ));
    cases.push(("checks-cannot".into(), one_round.clone(), declined));
    returned.push(ev(4, checks, false));
    returned.push(ev(5, &format!(r#"{build},"seal_only":true"#), true));
    cases.push(("seal-merge".into(), one_round, returned));
    let mut failures = vec![];
    for (name, bp, lines) in &cases {
        let dir = tmp.path().join(format!("s-{name}"));
        std::fs::create_dir_all(dir.join("gdd/log")).unwrap();
        std::fs::write(dir.join("gdd/blueprint.md"), bp).unwrap();
        let mut text = lines.join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        // The same events as a change and as a log of standing checks, by its id and by nothing
        // that only looks like one.
        for (id, rounds) in [
            ("x", "rounds 1 of 6"),
            ("standing-checksx", "rounds 1 of 6"),
            ("standing-checks", "rounds 2 of 6"),
            ("standing-checks-tests", "rounds 2 of 6"),
            ("gates-payments", "rounds 2 of 6"),
        ] {
            std::fs::write(dir.join(format!("gdd/log/{id}.jsonl")), &text).unwrap();
            let a = counter(&dir, id, &path);
            let b = ours(&dir, id);
            if let Err(e) = same(&format!("{name} as {id}"), &a, &b) {
                failures.push(e);
            }
            // A person's lowering moves both counters to the lower color.
            if name.starts_with("lowered") && (a.last["color"] != "green" || b.last["color"] != "green") {
                failures.push(format!(
                    "{name} as {id}: the color is {} in limits.sh and {} in gdd, not green",
                    a.last["color"], b.last["color"]
                ));
            }
            let judge = match name.trim_end_matches("-spaced") {
                "lowered-rejudged" | "left-rejudged" => Some("gates"),
                "lowered-seal" | "left-other" | "left-seal" | "owed" => Some(""),
                _ => None,
            };
            // The run of what it owed used nothing: no time sent back, no run before the review.
            let used = |c: &Count, line: &str| c.lines.iter().any(|l| l == line);
            for line in ["sent back by the gates 0 of 2", "runs before the review 0 of 2"] {
                if name.starts_with("owed") && !(used(&a, line) && used(&b, line)) {
                    failures.push(format!("{name} as {id}: no line {line:?} in {:?} and {:?}", a.lines, b.lines));
                }
            }
            if let Some(judge) = judge
                && (a.last["judge"] != judge || b.last["judge"] != judge)
            {
                failures.push(format!(
                    "{name} as {id}: what waits is {} in limits.sh and {} in gdd, not {judge:?}",
                    a.last["judge"], b.last["judge"]
                ));
            }
            if name == "resealed" && !a.lines.iter().any(|l| l == rounds) {
                failures.push(format!(
                    "{name} as {id}: no line {rounds:?} in {:?}",
                    a.lines
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn both_refuse_the_same() {
    let tmp = tempfile::tempdir().unwrap();
    let path = fake_clock(tmp.path());
    std::fs::create_dir_all(tmp.path().join("gdd/log")).unwrap();
    std::fs::write(tmp.path().join("gdd/blueprint.md"), template_with_late()).unwrap();
    assert_eq!(counter(tmp.path(), "missing", &path).code, 2);
    assert_eq!(ours(tmp.path(), "missing").code, 2);
    assert_eq!(counter(tmp.path(), "Bad Id", &path).code, 2);
    assert_eq!(ours(tmp.path(), "Bad-Id").code, 2);
}
