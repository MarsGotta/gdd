//! Metrics, derived only from the logs, the journals, the blueprint and git, so they can always be
//! recomputed. Tidy tables, each a list of rows with the same columns, under one `schema`.

use crate::blueprint::Blueprint;
use crate::judged::GitView;
use crate::limits;
use crate::log::{self, Entry, kind, step, str_of, ts};
use crate::state::{LogKind, log_kind};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const SCHEMA: &str = "gdd-metrics/3";
pub const TABLES: [&str; 8] = [
    "changes",
    "steps",
    "gates",
    "asks",
    "findings",
    "engine",
    "claims",
    "adjustments",
];

pub type Row = Map<String, Value>;

/// What git adds to a change's row, when there is git.
#[derive(Debug, Clone, Default)]
pub struct ChangeGit {
    pub files: Option<i64>,
    pub added: Option<i64>,
    pub deleted: Option<i64>,
    /// Once it shipped and git was read: the revert of what it shipped, or that there is none.
    pub reverted: Option<Option<crate::git::Undone>>,
    /// When a release first held what it shipped, where the blueprint counts from one.
    pub released: crate::closing::Held,
}

pub struct Input<'a> {
    pub id: &'a str,
    pub entries: &'a [Entry],
    pub journal: &'a [Value],
    pub git: ChangeGit,
    pub scenarios: Option<i64>,
    /// The blueprint the change obeyed, which its caps and tiers come from: the project's when
    /// `None`.
    pub obeyed: Option<&'a Blueprint>,
}

#[derive(Debug, Clone, Default)]
pub struct Tables {
    pub changes: Vec<Row>,
    pub steps: Vec<Row>,
    pub checks: Vec<Row>,
    pub claims: Vec<Row>,
    pub adjustments: Vec<Row>,
    pub asks: Vec<Row>,
    pub findings: Vec<Row>,
    pub engine: Vec<Row>,
}

impl Tables {
    /// Look up an exported table. Library callers can still use the former name `checks`.
    ///
    /// Panics if the name is unknown.
    pub fn get(&self, name: &str) -> &Vec<Row> {
        match name {
            "changes" => &self.changes,
            "steps" => &self.steps,
            "gates" | "checks" => &self.checks,
            "asks" => &self.asks,
            "findings" => &self.findings,
            "engine" => &self.engine,
            "claims" => &self.claims,
            "adjustments" => &self.adjustments,
            _ => panic!("unknown metrics table {name:?}"),
        }
    }
}

fn row(pairs: Vec<(&str, Value)>) -> Row {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn minutes(secs: i64) -> Value {
    json!(((secs as f64) / 60.0 * 10.0).round() / 10.0)
}

/// One kind of tokens of a launch, summed over its models, or null when it reported none.
fn usage_sum(usage: &Value, key: &str) -> Value {
    match usage.as_object() {
        Some(m) if !m.is_empty() => json!(m.values().filter_map(|u| u[key].as_i64()).sum::<i64>()),
        _ => Value::Null,
    }
}

const TIMED: [&str; 5] = ["checks", "build", "gates", "review", "reading"];
const ASSISTANT_USAGE: [(&str, &str); 5] = [
    ("input", "assistant_input_tokens"),
    ("output", "assistant_output_tokens"),
    ("cache_read", "assistant_cache_read_tokens"),
    ("cache_write", "assistant_cache_write_tokens"),
    ("seconds", "assistant_seconds"),
];

pub(crate) fn add_assistant_usage(project: &crate::project::Project, tables: &mut Tables) {
    let journal = crate::journal::read(&project.journal_path("blueprint"));
    let readings: Vec<_> = journal.iter().filter(|call| call["command"] == "usage")
        .filter_map(|call| {
            let reading = &call["usage"];
            Some((crate::journal::usage_window(reading)?, reading))
        }).collect();
    if readings.is_empty() {
        return;
    }

    // Include every change in the denominator, even when metrics is showing only one.
    let activity: Vec<_> = project.log_ids().into_iter()
        .filter(|id| log_kind(id) == LogKind::Change)
        .map(|id| {
            let mut times: Vec<_> = crate::journal::read(&project.journal_path(&id)).iter()
                .filter_map(ts).collect();
            times.sort_unstable();
            (id, times)
        }).collect();
    let mut shares = BTreeMap::<&str, [Option<f64>; 5]>::new();
    for ((from, to), reading) in readings {
        let active: Vec<_> = activity.iter().filter(|(_, times)| {
            times.get(times.partition_point(|&time| time < from)).is_some_and(|&time| time <= to)
        }).collect();
        let count = active.len() as f64;
        for (id, _) in active {
            let totals = shares.entry(id).or_default();
            for ((key, _), total) in ASSISTANT_USAGE.iter().zip(totals) {
                if let Some(value) = reading[*key].as_f64().filter(|n| *n >= 0.0) {
                    *total = Some(total.unwrap_or_default() + value / count);
                }
            }
        }
    }
    for row in &mut tables.changes {
        let Some(totals) = row["change"].as_str().and_then(|id| shares.get(id)) else { continue };
        for ((_, column), total) in ASSISTANT_USAGE.iter().zip(totals) {
            row.insert((*column).into(), json!(total));
        }
        let tokens = [totals[0], totals[1]].into_iter().flatten().reduce(|a, b| a + b);
        row.insert("assistant_tokens".into(), json!(tokens));
    }
}

fn cap_keys() -> [(&'static str, &'static str, &'static str); 6] {
    [
        ("rounds", "rounds_per_change", "rounds"),
        (
            "sent_back_gates",
            "fix_rounds_per_gate",
            "sent back by the gates",
        ),
        (
            "sent_back_review",
            "fix_rounds_per_gate",
            "sent back by the review",
        ),
        ("minutes", "minutes_per_change", "minutes"),
        (
            "runs_before_review",
            "runs_before_review",
            "runs before the review",
        ),
        ("tokens", "tokens_per_change", "tokens"),
    ]
}

/// Build every table from the changes given. `named` is when an adjustment record first named
/// each change, from the blueprint's log, which may not be among the inputs.
pub fn tables(bp: &Blueprint, inputs: &[Input], named: &BTreeMap<String, Vec<i64>>, now: i64) -> Tables {
    let blueprint = inputs.iter().find(|input| input.id == "blueprint").map_or(&[][..], |input| input.entries);
    tables_in(bp, inputs, named, now, None, blueprint)
}

pub(crate) fn tables_in(
    bp: &Blueprint,
    inputs: &[Input],
    named: &BTreeMap<String, Vec<i64>>,
    now: i64,
    root: Option<&Path>,
    blueprint: &[Entry],
) -> Tables {
    let mut t = Tables::default();
    for input in inputs {
        let id = input.id;
        let obeyed = input.obeyed.unwrap_or(bp);
        let late: Vec<String> = obeyed
            .checks()
            .into_iter()
            .filter(|c| c.before_review())
            .map(|c| c.id)
            .collect();
        let events = log::events(input.entries);
        let layer = crate::journal::lines_written(input.journal, input.entries);
        let mut state = crate::state::derive(
            id,
            bp,
            input.entries,
            input.journal,
            GitView::default(),
            named,
            input.git.reverted.clone().flatten(),
            input.git.released.clone(),
            now,
        );
        crate::closing::apply_goal_verdict(&mut state, blueprint, now);
        let mut n = Totals::default();
        step_rows(&mut t.steps, &mut n, id, &events, &layer);
        let first_check = t.checks.len();
        check_rows(&mut t.checks, &mut n, id, &events, &late);
        attribute_failures(&mut t.checks[first_check..], &state.progress.sealed, root);
        claim_rows(&mut t.claims, id, &events);
        adjustment_rows(&mut t.adjustments, &events);
        ask_rows(&mut t.asks, &mut n, id, &state.progress.asks, now);
        finding_rows(&mut t.findings, id, &events);
        engine_rows(&mut t.engine, &mut n, input.journal);
        if log_kind(id) != LogKind::Blueprint {
            t.changes
                .push({
                    let mut row = change_row(obeyed, input, &events, &layer, &state, &n, now);
                    // A record counts once the fix was briefed: an older one looked at another thing.
                    row.insert(
                        "fix_adjusted".into(),
                        json!(state.progress.fix_adjusted(named).map(|(_, adjusted)| adjusted)),
                    );
                    row
                });
        }
    }
    t
}

/// What the rows of one log add up to, for its own row in `changes`.
#[derive(Default)]
struct Totals {
    steps: usize,
    suspect: usize,
    role_seconds: f64,
    tokens: i64,
    gates_runs: usize,
    gates_first_try: Option<bool>,
    asks: usize,
    asks_answered: usize,
    invocations: usize,
    refusals: usize,
    launches: usize,
    not_started: usize,
    timed_out: usize,
}

type Events<'a> = [(usize, &'a Value)];

/// One row for each step, with the seconds since the event before it and whether the layer wrote it.
fn step_rows(
    rows: &mut Vec<Row>,
    n: &mut Totals,
    id: &str,
    events: &Events,
    layer: &BTreeSet<usize>,
) {
    let mut prev_t: Option<i64> = None;
    let mut prev_step_t: Option<i64> = None;
    let mut prev_step_line: Option<usize> = None;
    for (line, v) in events {
        let t_ = ts(v);
        let st = step(v);
        if !st.is_empty() {
            n.steps += 1;
            let r = &v["report"];
            let since = match (t_, prev_t) {
                (Some(a), Some(b)) => json!(a - b),
                _ => Value::Null,
            };
            let sus = TIMED.contains(&st)
                && t_.is_some()
                && t_ == prev_step_t
                && !(layer.contains(line) && prev_step_line.is_some_and(|l| layer.contains(&l)));
            // Written by the layer, by its journal.
            let by_layer = layer.contains(line);
            let uncited = v["uncited"].as_array().map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .collect::<BTreeSet<_>>()
                    .len()
            });
            if sus {
                n.suspect += 1;
            }
            if let Some(s) = r["seconds"].as_f64() {
                n.role_seconds += s;
            }
            if let Some(k) = r["tokens"].as_i64() {
                n.tokens += k;
            }
            rows.push(row(vec![
                ("change", json!(id)),
                ("line", json!(line)),
                ("ts", v["ts"].clone()),
                ("step", json!(st)),
                ("role", role_of(&r["skill"])),
                ("skill_version", r["version"].clone()),
                ("level", r["level"].clone()),
                ("model", r["model"].clone()),
                ("round", r["round"].clone()),
                (
                    "result",
                    if st == "gates" {
                        json!(if log::any_kv(v, "result", "fail") {
                            "fail"
                        } else if v["crossed_no_gate"] == true {
                            "crossed no gate"
                        } else {
                            "pass"
                        })
                    } else if st == "review" {
                        v["verdict"].clone()
                    } else {
                        r["result"].clone()
                    },
                ),
                ("caught", r["caught"].clone()),
                ("uncited", json!(uncited)),
                ("seconds", r["seconds"].clone()),
                ("tokens", r["tokens"].clone()),
                ("tokens_read", r["tokens_read"].clone()),
                ("seconds_since_previous", since),
                ("suspect_time", json!(sus)),
                ("by_layer", json!(by_layer)),
                ("by", v["by"].clone()),
            ]));
            prev_step_t = t_;
            prev_step_line = Some(*line);
        }
        if t_.is_some() {
            prev_t = t_;
        }
    }
}

/// One row for each check of each run of the gates.
fn check_rows(rows: &mut Vec<Row>, n: &mut Totals, id: &str, events: &Events, late: &[String]) {
    for (line, v) in events {
        if step(v) != "gates" {
            continue;
        }
        n.gates_runs += 1;
        let failed = log::any_kv(v, "result", "fail");
        if n.gates_first_try.is_none() && (failed || v["crossed_no_gate"] != true) {
            n.gates_first_try = Some(!failed);
        }
        let ran = v["gates"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|g| (g, false));
        let skipped = v["skipped"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|g| (g, true));
        for (g, skipped) in ran.chain(skipped) {
            let c = str_of(g, "gate").to_string();
            rows.push(row(vec![
                ("change", json!(id)),
                ("run", json!(n.gates_runs)),
                ("line", json!(line)),
                ("head", v["head"].clone()),
                ("start", v["start"].clone()),
                ("gate", json!(c)),
                (
                    "tier",
                    json!(if late.contains(&c) {
                        "before review"
                    } else {
                        "each round"
                    }),
                ),
                ("command", g["command"].clone()),
                ("exit", g["exit"].clone()),
                ("seconds", g["seconds"].clone()),
                ("slow", json!(!v["slow_gates"][&c].is_null())),
                ("recent_median_seconds", v["slow_gates"][&c]["median_seconds"].clone()),
                (
                    "result",
                    if skipped {
                        json!("skipped")
                    } else {
                        g["result"].clone()
                    },
                ),
                ("why", g["why"].clone()),
                ("selected_by", g["selected_by"].clone()),
                ("failure_cause", Value::Null),
            ]));
        }
    }
}

pub(crate) fn gate_history(id: &str, entries: &[Entry], root: &Path) -> Vec<Row> {
    let events = log::events(entries);
    let progress = crate::state::Progress::of(id, entries);
    let mut rows = Vec::new();
    check_rows(&mut rows, &mut Totals::default(), id, &events, &[]);
    attribute_failures(&mut rows, &progress.sealed, Some(root));
    let by_line: BTreeMap<_, _> = events.into_iter().collect();
    let mut touched = BTreeMap::new();
    for row in &mut rows {
        let event = by_line[&(row["line"].as_u64().unwrap_or_default() as usize)];
        row.insert("ts".into(), event["ts"].clone());
        if log_kind(id) != LogKind::Change || row["result"] == "skipped" || row["selected_by"].is_array() {
            continue;
        }
        let paths = touched.entry(row["line"].as_u64()).or_insert_with(|| {
            if let Some(paths) = event["touched"].as_array().or_else(|| event["round_color"]["paths"].as_array()) {
                return json!(paths);
            }
            let from_git = || {
                let start = event["start"].as_str()?;
                let head = event["head"].as_str()?;
                let base = crate::git::merge_base(root, start, head);
                crate::git::diff_names(root, base.as_deref().unwrap_or(start), head).ok()
            };
            json!(from_git().as_ref().unwrap_or(&progress.paths))
        });
        row.insert("selected_by".into(), paths.clone());
    }
    rows
}

pub(crate) fn slow_gates(project: &crate::project::Project, runs: &[crate::gates::Ran]) -> Map<String, Value> {
    let mut history: BTreeMap<_, Vec<_>> = runs.iter()
        .filter(|run| run.seconds.is_some_and(|s| s > 5.0))
        .map(|run| (run.check.as_str(), Vec::new())).collect();
    if history.is_empty() {
        return Map::new();
    }
    let now = crate::time::now();
    for id in project.log_ids() {
        for (_, event) in log::events(&project.read_log(&id)) {
            if step(event) != "gates" || !event["probe"].is_null() {
                continue;
            }
            let Some(at) = ts(event).filter(|&t| t <= now) else { continue };
            for gate in event["gates"].as_array().into_iter().flatten() {
                if let Some(times) = history.get_mut(str_of(gate, "gate"))
                    && let Some(seconds) = gate["seconds"].as_f64().filter(|s| *s >= 0.0)
                    && matches!(gate["result"].as_str(), Some("pass" | "fail" | "reported"))
                {
                    times.push((at, seconds));
                }
            }
        }
    }
    runs.iter().filter_map(|run| {
        let times = history.get_mut(run.check.as_str())?;
        if times.len() < 3 {
            return None;
        }
        times.sort_by_key(|&(at, _)| at);
        let sample = &times[times.len().saturating_sub(10)..];
        let median = median(sample.iter().map(|&(_, seconds)| seconds).collect());
        (run.seconds? > 2.0 * median).then(|| (run.check.clone(), json!({
            "median_seconds": median, "runs": sample.len()
        })))
    }).collect()
}

pub(crate) fn slow_gate_line(gate: &str, seconds: f64, median: f64) -> String {
    format!("{gate} took longer than usual. {seconds:.2} s, recent median {median:.2} s.")
}

/// Work back through one change's runs so the nearest subsequent pass wins. Skips and runs
/// of other checks leave that pass alone.
fn attribute_failures(
    rows: &mut [Row],
    sealed: &BTreeMap<String, String>,
    root: Option<&Path>,
) {
    let mut next_pass = BTreeMap::<&str, &Row>::new();
    let mut diffs = BTreeMap::new();
    let runs = rows.chunk_by_mut(|a, b| a["run"] == b["run"]);
    for run in runs.rev() {
        for failure in run.iter_mut().filter(|r| r["result"] == "fail") {
            let check = failure["gate"].as_str().unwrap_or_default();
            let cause = match next_pass.get(check) {
                None => Some("open"),
                Some(&pass) => (|| {
                    let a = failure["head"].as_str().filter(|h| !h.is_empty())?;
                    let b = pass["head"].as_str().filter(|h| !h.is_empty())?;
                    if a == b {
                        return Some("environment");
                    }
                    let root = root?;
                    let paths = diffs
                        .entry((a.to_owned(), b.to_owned()))
                        .or_insert_with(|| crate::git::diff_names(root, a, b).ok())
                        .as_ref()?;
                    Some(if paths.is_empty() {
                        "environment"
                    } else if gate_changes(root, a, b, paths, sealed, failure, pass) {
                        "gate"
                    } else {
                        "product"
                    })
                })(),
            };
            failure.insert("failure_cause".into(), json!(cause));
        }
        for pass in run.iter().filter(|r| r["result"] == "pass") {
            if let Some(check) = pass["gate"].as_str() {
                next_pass.insert(check, pass);
            }
        }
    }
}

fn gate_changes(
    root: &Path,
    before: &str,
    after: &str,
    paths: &[String],
    sealed: &BTreeMap<String, String>,
    failure: &Row,
    pass: &Row,
) -> bool {
    let named: BTreeSet<_> = [failure, pass]
        .into_iter()
        .filter_map(|run| crate::launch::split(run["command"].as_str()?).ok())
        .flatten()
        .filter_map(|word| {
            let path = word.split_once('=').map_or(word.as_str(), |(_, value)| value);
            let path = path.strip_prefix("./").unwrap_or(path);
            path.starts_with("gdd/").then(|| path.to_owned())
        })
        .collect();
    paths.iter().all(|path| {
        sealed.contains_key(path)
            || named.contains(path)
            || (matches!(path.as_str(), crate::blueprint::MARKDOWN | "gdd/gates.yaml") && {
                let project = crate::project::Project::open(root);
                let check = failure["gate"].as_str().unwrap_or_default();
                let definition = |head| project.blueprint_at(head).and_then(|bp| bp.check(check));
                definition(before) != definition(after)
            })
    })
}

fn claim_rows(rows: &mut Vec<Row>, id: &str, events: &Events) {
    for (line, v) in events.iter().filter(|(_, v)| step(v) == "build") {
        for claim in v["claims"].as_array().into_iter().flatten() {
            rows.push(row(vec![
                ("change", json!(id)),
                ("line", json!(line)),
                ("round", v["report"]["round"].clone()),
                ("gate", claim["gate"].clone()),
                ("failures", json!(claim["failures"].as_u64())),
                ("command", claim["command"].clone()),
                ("exit", claim["exit"].clone()),
                ("tail", claim["tail"].clone()),
            ]));
        }
    }
}

/// The role of a step, from its report's skill. A skill named for a step goes by the name the
/// step has today, so what an older layer wrote counts with the rest of that role.
fn role_of(skill: &Value) -> Value {
    match skill.as_str().and_then(|s| s.strip_prefix("gdd-")) {
        Some(step) => json!(format!("gdd-{}", log::step_name(step))),
        None => skill.clone(),
    }
}

fn adjustment_rows(rows: &mut Vec<Row>, events: &Events) {
    for (line, v) in events.iter().filter(|(_, v)| step(v) == "adjust") {
        let mut a = row(vec![
            ("line", json!(line)),
            ("result", v["report"]["result"].clone()),
        ]);
        for field in [
            "change",
            "crack",
            "expected_gate",
            "caught_by",
            "action",
            "proposal",
            "catches",
            "cost",
        ] {
            a.insert(field.into(), v[field].clone());
        }
        rows.push(a);
    }
}

/// One row for each question to the person, with how long it waited.
fn ask_rows(rows: &mut Vec<Row>, n: &mut Totals, id: &str, asks: &[crate::state::Ask], now: i64) {
    for a in asks {
        n.asks += 1;
        if a.ended_by.is_some() {
            n.asks_answered += 1;
        }
        let wait = match (a.ts, a.ended_at) {
            (Some(x), Some(y)) => minutes(y - x),
            _ => Value::Null,
        };
        rows.push(row(vec![
            ("change", json!(id)),
            ("line", json!(a.line)),
            (
                "ts",
                a.ts.map(crate::time::format)
                    .map(Value::from)
                    .unwrap_or(Value::Null),
            ),
            ("kind", json!(a.of)),
            ("what", json!(a.what)),
            ("answered", json!(a.ended_by.is_some())),
            ("answered_by", json!(a.ended_by)),
            ("got_what_it_asked", json!(a.answered)),
            ("minutes_until_answered", wait),
            (
                "minutes_open",
                match (a.ended_by.is_none(), a.ts) {
                    (true, Some(x)) => minutes(now - x),
                    _ => Value::Null,
                },
            ),
        ]));
    }
}

/// One row for each finding of a review or a reading, with where it went, and for each `LATER:`.
fn finding_rows(rows: &mut Vec<Row>, id: &str, events: &Events) {
    let mut outcome: BTreeMap<String, String> = BTreeMap::new();
    for (_, v) in events {
        if step(v) == "review" {
            for c in v["closed"].as_array().cloned().unwrap_or_default() {
                outcome.insert(str_of(&c, "id").into(), str_of(&c, "outcome").into());
            }
        }
    }
    for (line, v) in events {
        let st = step(v);
        if st != "review" && st != "reading" {
            continue;
        }
        let round = v["report"]["round"].clone();
        for f in v["findings"].as_array().cloned().unwrap_or_default() {
            let fid = str_of(&f, "id").to_string();
            let went = if st == "reading" {
                f["went"].as_str().unwrap_or("").to_string()
            } else {
                outcome.get(&fid).cloned().unwrap_or_else(|| "open".into())
            };
            rows.push(row(vec![
                ("change", json!(id)),
                ("line", json!(line)),
                ("source", json!(st)),
                ("round", round.clone()),
                ("finding", json!(fid)),
                (
                    "kind",
                    json!(if st == "reading" {
                        "reading"
                    } else {
                        "finding"
                    }),
                ),
                ("what", f["what"].clone()),
                ("where", f.get("where").cloned().unwrap_or(Value::Null)),
                ("went", json!(went)),
            ]));
        }
        for l in v["later"].as_array().cloned().unwrap_or_default() {
            rows.push(row(vec![
                ("change", json!(id)),
                ("line", json!(line)),
                ("source", json!(st)),
                ("round", round.clone()),
                ("finding", Value::Null),
                ("kind", json!("later")),
                ("what", l.clone()),
                ("where", Value::Null),
                (
                    "went",
                    json!(if st == "reading" { "log" } else { "backlog" }),
                ),
            ]));
        }
    }
}

/// One row for each call of the layer its journal kept.
fn engine_rows(rows: &mut Vec<Row>, n: &mut Totals, journal: &[Value]) {
    for j in journal {
        n.invocations += 1;
        if !j["refused"].is_null() {
            n.refusals += 1;
        }
        let l = &j["launch"];
        if l.is_object() && l["ran"] == json!(true) {
            n.launches += 1;
            if l["started"] == json!(false) {
                n.not_started += 1;
            }
            if l["timed_out"] == json!(true) {
                n.timed_out += 1;
            }
        }
        rows.push(row(vec![
            ("change", j["brief"].clone()),
            ("ts", j["ts"].clone()),
            ("command", j["command"].clone()),
            (
                "args",
                json!(
                    j["args"]
                        .as_array()
                        .map(|a| a
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" "))
                        .unwrap_or_default()
                ),
            ),
            ("exit", j["exit"].clone()),
            ("ms", j["ms"].clone()),
            ("refused", j["refused"].clone()),
            ("wrote_line", j["wrote"]["line"].clone()),
            ("role", l["role"].clone()),
            ("model", l["model"].clone()),
            ("adapter", l["adapter"].clone()),
            ("started", l["started"].clone()),
            ("seconds_to_first_output", l["first_output"].clone()),
            ("seconds", l["seconds"].clone()),
            ("timed_out", l["timed_out"].clone()),
            ("tokens", l["tokens"].clone()),
            ("input_tokens", usage_sum(&l["usage"], "input")),
            ("output_tokens", usage_sum(&l["usage"], "output")),
            ("cache_read_tokens", usage_sum(&l["usage"], "cache_read")),
            ("cache_write_tokens", usage_sum(&l["usage"], "cache_write")),
        ]));
    }
}

/// The row of a change: its color, its size, its caps and what its other rows add up to. `bp` is
/// the blueprint the change obeyed.
fn change_row(
    bp: &Blueprint,
    input: &Input,
    events: &Events,
    layer: &BTreeSet<usize>,
    state: &crate::state::State,
    n: &Totals,
    now: i64,
) -> Row {
    let id = input.id;
    let p = &state.progress;
    let last_ts = events.iter().rev().find_map(|(_, v)| ts(v));
    let first_ts = events.iter().find_map(|(_, v)| ts(v));
    let until = if limits::uses_measured_minutes(bp, id, events.iter().map(|(_, v)| *v)) {
        now
    } else {
        last_ts.unwrap_or(now)
    };
    let lim = limits::count_entries(bp, id, input.entries, input.journal, until);
    let after_gates = limits::minutes_after_gates_passed(events, last_ts.unwrap_or(now));
    // A review the layer did itself launched no reviewer: it is counted apart, and says nothing
    // of how a reviewer's first try went.
    let reviews = || events.iter().filter(|(_, v)| step(v) == "review");
    let by_layer = reviews().filter(|(_, v)| v["by"] == "layer").count();
    let review_first = reviews()
        .find(|(_, v)| v["by"] != "layer")
        .map(|(_, v)| str_of(v, "verdict") == "pass");
    let shipped = events.iter().find(|(_, v)| step(v) == "ship");
    let ended = if shipped.is_some() {
        "shipped"
    } else if state
        .next
        .blocked
        .as_deref()
        .is_some_and(|b| b != "needs-person")
    {
        "stopped"
    } else {
        "open"
    };
    // As its step logged it: a person's lowering takes it down in the state, never in the log.
    let touched = events.iter().rev().find_map(|(_, event)| {
        event["round_color"]["color"].as_str().or_else(|| {
            (step(event) == "review").then(|| event["color"]["color"].as_str()).flatten()
        })
    });
    let rose = match (&p.planned, touched) {
        (Some(a), Some(b)) => json!(crate::color_rank(b) > crate::color_rank(a)),
        _ => Value::Null,
    };
    let (crossed, unwatched) = no_gate(events);
    let verify = crate::verify::check_log(id, Some(bp), input.entries, layer);
    let mut r = row(vec![
        ("change", json!(id)),
        (
            "kind",
            json!(match log_kind(id) {
                LogKind::Setup => "setup",
                _ => "change",
            }),
        ),
        ("color_planned", json!(p.planned)),
        ("color", json!(p.color)),
        ("color_touched", json!(touched)),
        ("rose", rose),
        ("crossed_no_gate", json!(crossed)),
        ("unwatched", json!(unwatched)),
        ("zones", json!(p.zones)),
        ("uncovered", json!(p.uncovered)),
        ("scenarios", json!(input.scenarios)),
        ("files_changed", json!(input.git.files)),
        ("lines_added", json!(input.git.added)),
        ("lines_deleted", json!(input.git.deleted)),
        ("events", json!(events.len())),
        ("steps", json!(n.steps)),
        ("minutes_work", json!(lim.minutes)),
        ("minutes_waiting", minutes(lim.waited)),
        ("minutes_parked", Value::Null),
        (
            "minutes_to_ship",
            match (shipped.and_then(|(_, v)| ts(v)), first_ts) {
                (Some(s), Some(f)) => minutes(s - f),
                _ => Value::Null,
            },
        ),
        ("minutes_after_gates_passed", json!(after_gates)),
        ("builds", json!(lim.builds)),
        ("checks_launches", json!(lim.checks)),
    ]);
    for (col, key, name) in cap_keys() {
        let line = lim.lines.iter().find(|l| l.name == name);
        r.insert(format!("{col}_used"), json!(line.map(|l| l.used)));
        r.insert(
            format!("{col}_allowed"),
            json!(line.and_then(|l| l.cap).or(bp.cap(&lim.color, key))),
        );
        r.insert(
            format!("{col}_raised"),
            json!(line.is_some_and(|l| l.raised)),
        );
    }
    for (col, name) in [
        ("seconds_each_round", "seconds of the gates of a round"),
        (
            "seconds_before_review",
            "seconds of the gates before the review",
        ),
    ] {
        let line = lim.lines.iter().find(|l| l.name == name);
        r.insert(format!("{col}_most"), json!(line.map(|l| l.used)));
        r.insert(format!("{col}_allowed"), json!(line.and_then(|l| l.cap)));
    }
    let count = |event: &str| events.iter().filter(|(_, v)| kind(v) == event).count();
    let extra = vec![
        ("approvals", json!(count("approval"))),
        ("waivers", json!(count("waiver"))),
        ("seat_assignments", json!(events.iter().filter(|(_, v)| kind(v) == "seat" && v["action"] == "assigned").count())),
        ("seat_yes", json!(events.iter().filter(|(_, v)| kind(v) == "seat" && v["action"] == "yes").count())),
        ("seat_waivers", json!(events.iter().filter(|(_, v)| kind(v) == "seat" && v["action"] == "waiver").count())),
        ("lowerings", json!(count("lower"))),
        ("reviews_to_checks", reviews_to_checks(id, events)),
        ("gates_to_checks", gates_to_checks(id, events)),
        ("fixes", json!(state.progress.fixes)),
        ("parts", parts_decided(events)),
        (
            "left",
            json!(p.last_gates.as_ref().map_or(vec![], |g| g.left.clone())),
        ),
        ("owes", json!(p.owes())),

        ("brief_corrections", brief_corrections(events)),
        ("asks", json!(n.asks)),
        ("asks_answered", json!(n.asks_answered)),
        ("gates_runs", json!(n.gates_runs)),
        ("gates_first_try", json!(n.gates_first_try)),
        ("reviews", json!(reviews().count() - by_layer)),
        ("reviews_by_layer", json!(by_layer)),
        ("review_first_try", json!(review_first)),
        ("ended", json!(ended)),
        ("close", json!(state.standing.as_ref().map(|s| s.word()))),
        (
            "undone",
            match &input.git.reverted {
                Some(Some(u)) => json!(u.by),
                Some(None) => json!(false),
                None => Value::Null,
            },
        ),
        (
            "verdict",
            json!(p.verdicts.last().map(|v| v.verdict.clone())),
        ),
        ("withdrawn_before_use", json!(p.closed_by().is_some_and(|v| v.before_use))),
        (
            "days_to_verdict",
            // From when it came into use: its ship, or the release that first held it.
            match (p.closed_by().filter(|v| !v.before_use).and_then(|v| v.ts), state.since) {
                (Some(closed), Some(since)) => json!((closed - since).max(0) / crate::closing::DAY),
                _ => Value::Null,
            },
        ),
        (
            "stop_reason",
            json!(if ended == "stopped" {
                state.next.blocked.clone()
            } else {
                None
            }),
        ),
        ("next", json!(state.next.step)),
        ("tokens", json!(n.tokens)),
        ("assistant_tokens", Value::Null),
        ("assistant_input_tokens", Value::Null),
        ("assistant_output_tokens", Value::Null),
        ("assistant_cache_read_tokens", Value::Null),
        ("assistant_cache_write_tokens", Value::Null),
        ("assistant_seconds", Value::Null),
        (
            "role_seconds",
            json!((n.role_seconds * 100.0).round() / 100.0),
        ),
        ("suspect_times", json!(n.suspect)),
        (
            "verify_errors",
            json!(verify.iter().filter(|f| f.level == "error").count()),
        ),
        (
            "verify_warnings",
            json!(verify.iter().filter(|f| f.level == "warning").count()),
        ),
        ("invocations", json!(n.invocations)),
        ("refusals", json!(n.refusals)),
        ("launches", json!(n.launches)),
        ("launches_not_started", json!(n.not_started)),
        ("launches_timed_out", json!(n.timed_out)),
    ];
    for (k, v) in extra {
        r.insert(k.into(), v);
    }
    r
}

fn cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(|x| match x {
                Value::String(s) => s.clone(),
                o => o.to_string(),
            })
            .collect::<Vec<_>>()
            .join(";"),
        o => o.to_string(),
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// One table as CSV, with its header from the first row's columns.
pub fn csv(rows: &[Row]) -> String {
    let Some(first) = rows.first() else {
        return String::new();
    };
    let cols: Vec<&String> = first.keys().collect();
    let mut out = cols
        .iter()
        .map(|c| c.as_str())
        .collect::<Vec<_>>()
        .join(",");
    out.push('\n');
    for r in rows {
        let line: Vec<String> = cols
            .iter()
            .map(|c| cell(r.get(*c).unwrap_or(&Value::Null)))
            .collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out
}

pub fn json_all(t: &Tables) -> Value {
    let mut m = Map::new();
    m.insert("schema".into(), json!(SCHEMA));
    let mut tables = Map::new();
    for name in TABLES {
        tables.insert(
            name.into(),
            Value::Array(t.get(name).iter().cloned().map(Value::Object).collect()),
        );
    }
    m.insert("tables".into(), Value::Object(tables));
    Value::Object(m)
}

pub fn jsonl(t: &Tables, name: &str) -> String {
    let mut out = String::new();
    for r in t.get(name) {
        let mut m = Map::new();
        m.insert("schema".into(), json!(SCHEMA));
        m.insert("table".into(), json!(name));
        for (k, v) in r {
            m.insert(k.clone(), v.clone());
        }
        out.push_str(&Value::Object(m).to_string());
        out.push('\n');
    }
    out
}

pub(crate) fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn pct(a: usize, b: usize) -> String {
    match (a * 100 + b / 2).checked_div(b) {
        None => "none".into(),
        Some(p) => format!("{p}% ({a} of {b})"),
    }
}

/// Keep the union of paths that crossed no machine gate, across the rounds in a change.
pub(crate) fn no_gate(events: &Events) -> (Option<bool>, Vec<String>) {
    let mut crossed = None;
    let mut paths = std::collections::BTreeSet::new();
    for (_, event) in events {
        if let Some(empty) = event["crossed_no_gate"].as_bool() {
            crossed = Some(crossed.unwrap_or(true) && empty);
            paths.extend(event["unwatched"].as_array().into_iter().flatten()
                .filter_map(Value::as_str).map(str::to_owned));
        }
    }
    (crossed, paths.into_iter().collect())
}

pub(crate) fn no_gate_lines(rows: &BTreeMap<String, (bool, Vec<String>)>) -> Vec<String> {
    let count = rows.values().filter(|(crossed, _)| *crossed).count();
    let mut lines = vec![format!("{count} {} crossed no gate apart from the seal", if count == 1 { "change" } else { "changes" })];
    for (id, (crossed, paths)) in rows {
        if !paths.is_empty() || *crossed {
            lines.push(format!("  {id}: {}", if paths.is_empty() { "none".into() } else { paths.join(", ") }));
        }
    }
    lines
}

/// What a person reads: where the time went, per color, at the first try, the slowest gates,
/// the questions and their waits, and what the layer refused.
pub fn summary(t: &Tables) -> Vec<String> {
    let mut out = vec![];
    let changes: Vec<&Row> = t
        .changes
        .iter()
        .filter(|r| r["kind"] == json!("change"))
        .collect();
    out.push(format!(
        "{} changes: {} shipped, {} stopped, {} open; {} setup logs",
        changes.len(),
        changes
            .iter()
            .filter(|r| r["ended"] == json!("shipped"))
            .count(),
        changes
            .iter()
            .filter(|r| r["ended"] == json!("stopped"))
            .count(),
        changes
            .iter()
            .filter(|r| r["ended"] == json!("open"))
            .count(),
        t.changes.len() - changes.len()
    ));
    work_lines(&mut out, t, &changes);
    gates_lines(&mut out, t, &changes);
    let no_gate = changes.iter().filter_map(|row| {
        let crossed = row["crossed_no_gate"].as_bool()?;
        let paths: Vec<_> = row["unwatched"].as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect();
        (crossed || !paths.is_empty()).then(|| (row["change"].as_str().unwrap_or_default().into(), (crossed, paths)))
    }).collect();
    out.extend(no_gate_lines(&no_gate));
    weak_checks_lines(&mut out, &changes);
    approval_lines(&mut out, &changes);
    escape_lines(&mut out, &changes);
    left_lines(&mut out, &changes);
    check_evidence(&mut out, t);
    adjustment_lines(&mut out, t);
    ask_lines(&mut out, t);
    close_lines(&mut out, &changes);
    undone_lines(&mut out, &changes);
    trust_lines(&mut out, t);
    role_costs(&mut out, t);
    assistant_costs(&mut out, &changes);
    engine_costs(&mut out, t);
    out
}

fn assistant_costs(out: &mut Vec<String>, changes: &[&Row]) {
    let total = |key| changes.iter().filter_map(|row| row[key].as_f64()).reduce(|a, b| a + b);
    let mut readings = Vec::new();
    for (column, unit) in [
        ("assistant_tokens", "tokens"),
        ("assistant_input_tokens", "input tokens"),
        ("assistant_output_tokens", "output tokens"),
        ("assistant_cache_read_tokens", "cache-read tokens"),
        ("assistant_cache_write_tokens", "cache-write tokens"),
        ("assistant_seconds", "seconds"),
    ] {
        if let Some(value) = total(column) {
            readings.push(format!("{value:.2} {unit}"));
        }
    }
    if !readings.is_empty() {
        out.push(format!("Assistant usage. {}.", readings.join(", ")));
    }
}

/// Where the time went: the share of each step, and the minutes of work by color.
fn work_lines(out: &mut Vec<String>, t: &Tables, changes: &[&Row]) {
    // Share of the work by step: the time from the event before each step to the step.
    let mut by_step: BTreeMap<String, f64> = BTreeMap::new();
    for s in &t.steps {
        if let Some(x) = s["seconds_since_previous"].as_f64() {
            *by_step
                .entry(s["step"].as_str().unwrap_or("").to_string())
                .or_default() += x;
        }
    }
    let total: f64 = by_step.values().sum();
    if total > 0.0 {
        let mut v: Vec<(String, f64)> = by_step.into_iter().collect();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        out.push("share of the logged time, by the step that closed it:".into());
        for (k, x) in v {
            out.push(format!(
                "  {k:<8} {:>5.1}%  {:.0} min",
                x * 100.0 / total,
                x / 60.0
            ));
        }
    }
    out.push("minutes of work per change, without waits for a person (median, most):".into());
    for color in crate::COLORS {
        let m: Vec<f64> = changes
            .iter()
            .filter(|r| r["color"] == json!(color))
            .filter_map(|r| r["minutes_work"].as_f64())
            .collect();
        if !m.is_empty() {
            let most = m.iter().cloned().fold(0.0, f64::max);
            out.push(format!(
                "  {color:<7} {} changes: {:.0}, {:.0}",
                m.len(),
                median(m),
                most
            ));
        }
    }
    let after: Vec<f64> = changes
        .iter()
        .filter_map(|r| r["minutes_after_gates_passed"].as_f64())
        .collect();
    if !after.is_empty() {
        let most = after.iter().cloned().fold(0.0, f64::max);
        out.push(format!(
            "minutes after the gates first all passed, without waits for a person (median, most): {} changes: {:.0}, {:.0}",
            after.len(),
            median(after),
            most
        ));
    }
}

/// How the gates and the reviews went at the first try, and what each check takes.
fn gates_lines(out: &mut Vec<String>, t: &Tables, changes: &[&Row]) {
    let g: Vec<&Row> = changes
        .iter()
        .copied()
        .filter(|r| !r["gates_first_try"].is_null())
        .collect();
    let r: Vec<&Row> = changes
        .iter()
        .copied()
        .filter(|r| !r["review_first_try"].is_null())
        .collect();
    out.push(format!(
        "first try: gates {}, review {}",
        pct(
            g.iter()
                .filter(|x| x["gates_first_try"] == json!(true))
                .count(),
            g.len()
        ),
        pct(
            r.iter()
                .filter(|x| x["review_first_try"] == json!(true))
                .count(),
            r.len()
        )
    ));
    let by_layer: u64 = changes.iter().filter_map(|c| c["reviews_by_layer"].as_u64()).sum();
    if by_layer > 0 {
        out.push(format!("reviews the layer did itself, with no reviewer launched: {by_layer}"));
    }
    let uncited: Vec<_> = t
        .steps
        .iter()
        .filter_map(|s| s["uncited"].as_u64())
        .collect();
    if !uncited.is_empty() {
        out.push(format!(
            "fix reviews missing citations: {}, uncited findings: {}",
            uncited.len(),
            uncited.iter().sum::<u64>()
        ));
    }
    let mut checks: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for c in &t.checks {
        if let (Some(seconds), Some(median)) = (c["seconds"].as_f64(), c["recent_median_seconds"].as_f64()) {
            let detail = slow_gate_line(c["gate"].as_str().unwrap_or_default(), seconds, median);
            out.push(format!("{}:{} {detail}", cell(&c["change"]), cell(&c["line"])));
        }
        if let Some(s) = c["seconds"].as_f64() {
            checks
                .entry(c["gate"].as_str().unwrap_or("").to_string())
                .or_default()
                .push(s);
        }
    }
    if !checks.is_empty() {
        let mut v: Vec<(String, f64, f64, usize)> = checks
            .into_iter()
            .map(|(k, s)| {
                let most = s.iter().cloned().fold(0.0, f64::max);
                (k, most, median(s.clone()), s.len())
            })
            .collect();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        out.push("slowest gates (most, median seconds, runs):".into());
        for (k, most, med, n) in v.into_iter().take(5) {
            out.push(format!("  {k:<14} {most:.1}, {med:.1}, {n}"));
        }
    }
    let untimed = t
        .checks
        .iter()
        .filter(|c| c["result"] != "skipped" && c["seconds"].is_null())
        .count();
    if untimed > 0 {
        out.push(format!("{untimed} gate runs without seconds"));
    }
}

/// Count recorded gate runs and the builder's own observations independently. A build
/// can have several gate runs, or none, so joining them by round would multiply evidence.
fn check_evidence(out: &mut Vec<String>, t: &Tables) {
    #[derive(Default)]
    struct Evidence<'a> {
        runs: usize,
        failed: usize,
        causes: BTreeMap<&'a str, usize>,
        seconds: Vec<f64>,
        untimed: usize,
        skipped: BTreeMap<&'a str, usize>,
        builder_failures: Option<u128>,
        missing_claim_counts: usize,
    }
    let mut checks: BTreeMap<&str, Evidence> = BTreeMap::new();
    for c in &t.checks {
        let e = checks
            .entry(c["gate"].as_str().unwrap_or("unknown"))
            .or_default();
        if c["result"] == "skipped" {
            *e.skipped
                .entry(c["why"].as_str().unwrap_or("unknown"))
                .or_default() += 1;
            continue;
        }
        e.runs += 1;
        if c["result"] == "fail" {
            e.failed += 1;
            *e.causes.entry(c["failure_cause"].as_str().unwrap_or("unknown")).or_default() += 1;
        }
        if let Some(s) = c["seconds"].as_f64() {
            e.seconds.push(s);
        } else {
            e.untimed += 1;
        }
    }
    for c in &t.claims {
        let e = checks
            .entry(c["gate"].as_str().unwrap_or("unknown"))
            .or_default();
        if let Some(n) = c["failures"].as_u64() {
            *e.builder_failures.get_or_insert(0) += u128::from(n);
        } else {
            e.missing_claim_counts += 1;
        }
    }
    if !checks.is_empty() {
        out.push("gate | gate failures/runs | builder-reported failures | claims missing counts | skipped | measured gate seconds | untimed runs | product | gate | environment | open | unknown | median seconds".into());
    }
    for (check, e) in checks {
        let (seconds, middle) = if e.seconds.is_empty() {
            ("unknown".into(), "unknown".into())
        } else {
            let seconds = e.seconds.iter().sum::<f64>();
            (format!("{seconds:.1}"), format!("{:.1}", median(e.seconds)))
        };
        let count = |cause| e.causes.get(cause).copied().unwrap_or(0);
        let failures = e
            .builder_failures
            .map_or_else(|| "unknown".into(), |n| n.to_string());
        out.push(format!(
            "  {check} | {}/{} | {failures} | {} | {} | {seconds} | {} | {} | {} | {} | {} | {} | {middle}",
            e.failed,
            e.runs,
            e.missing_claim_counts,
            e.skipped.values().sum::<usize>(),
            e.untimed,
            count("product"),
            count("gate"),
            count("environment"),
            count("open"),
            count("unknown"),
        ));
        for (reason, n) in e.skipped {
            out.push(format!("  {n} skipped: {reason}"));
        }
    }
    let builds = t.steps.iter().filter(|s| s["step"] == "build").count();
    let with_claims: BTreeSet<_> = t
        .claims
        .iter()
        .map(|c| (c["change"].as_str(), c["line"].as_u64()))
        .collect();
    if builds > with_claims.len() {
        out.push(format!(
            "build steps without claims: {}",
            builds - with_claims.len()
        ));
    }
}

/// Keep both sides of an attribution together. Proposed and approved steps can describe
/// the same crack, so the count is explicitly a count of records.
fn adjustment_lines(out: &mut Vec<String>, t: &Tables) {
    let mut by_check = BTreeMap::new();
    for a in &t.adjustments {
        let expected = a["expected_gate"].as_str().unwrap_or("unknown");
        let found = a["caught_by"].as_str().unwrap_or("unknown");
        by_check
            .entry((expected, found))
            .or_insert_with(Vec::new)
            .push(a);
    }
    if !by_check.is_empty() {
        out.push("expected gate | found by | Adjust records".into());
    }
    for ((expected, found), records) in by_check {
        out.push(format!("  {expected} | {found} | {}", records.len()));
        for a in records {
            let field = |k: &str| a[k].as_str().unwrap_or("unknown");
            out.push(format!(
                "    blueprint line {} ({}): {}. {}.",
                a["line"],
                field("result"),
                field("crack"),
                field("proposal")
            ));
            if matches!(a["action"].as_str(), Some("relax" | "retire")) {
                out.push(format!(
                    "    {} | catches: {} | cost: {}",
                    field("action"),
                    field("catches"),
                    field("cost")
                ));
            }
        }
    }
}

/// What the person was asked, and how long each kind of question waited.
fn ask_lines(out: &mut Vec<String>, t: &Tables) {
    let mut asks: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for a in &t.asks {
        asks.entry(a["kind"].as_str().unwrap_or("").to_string())
            .or_default()
            .push(a["minutes_until_answered"].as_f64().unwrap_or(f64::NAN));
    }
    if asks.is_empty() {
        out.push("questions to the person: 0".into());
    } else {
        out.push(
            "questions to the person (asked, median and longest wait in minutes, still open):"
                .into(),
        );
        for (k, w) in asks {
            let open = w.iter().filter(|x| x.is_nan()).count();
            let closed: Vec<f64> = w.iter().cloned().filter(|x| !x.is_nan()).collect();
            let most = closed.iter().cloned().fold(0.0, f64::max);
            out.push(format!(
                "  {k:<9} {}, {:.0}, {:.0}, {open}",
                w.len(),
                median(closed),
                most
            ));
        }
    }
}

/// What is in use and what the person said of it: a close that never says no is worth a look.
fn close_lines(out: &mut Vec<String>, changes: &[&Row]) {
    let count =
        |column: &str, word: &str| changes.iter().filter(|r| r[column] == json!(word)).count();
    let withdrawn = changes.iter().filter(|r| r["withdrawn_before_use"] == true).count();
    let verdicts = crate::closing::VERDICTS.map(|v| {
        changes.iter().filter(|r| r["withdrawn_before_use"] != true && r["verdict"] == v).count()
    });
    // Shipped where the blueprint counts from a release, and no release holds them yet.
    let unreleased = count("close", "unreleased");
    let in_use = count("close", "waiting") + count("close", "quiet");
    if in_use + unreleased + withdrawn + verdicts.iter().sum::<usize>() == 0 {
        return;
    }
    out.push(format!(
        "in use: {} waiting for a verdict, {} closing by themselves{}; last verdicts: {} yes, {} not yet, {} no{}",
        count("close", "waiting"),
        count("close", "quiet"),
        match unreleased {
            0 => String::new(),
            n => format!(", and {n} shipped that no release holds yet"),
        },
        verdicts[0],
        verdicts[1],
        verdicts[2],
        if withdrawn > 0 { format!(", {withdrawn} withdrawn before use") } else { String::new() }
    ));
}

/// How its first brief took the request (decision 178): `asked`, `one_thing` or `part_of`, or null.
fn parts_decided(events: &[(usize, &Value)]) -> Value {
    let first = events.iter().find(|(_, v)| step(v) == "brief");
    let parts = first.and_then(|(_, v)| v["parts"].as_object());
    json!(parts.and_then(|m| m.keys().next()))
}

/// The reviews that sent a change back to whoever wrote its checks, because a finding named a
/// sealed check, leaving out those whose color rose, which go back to Brief (decision 134). A setup
/// log has no brief to compare with: null.
fn reviews_to_checks(id: &str, events: &[(usize, &Value)]) -> Value {
    if log_kind(id) != LogKind::Change {
        return Value::Null;
    }
    let mut briefed: Option<&str> = None;
    let mut n = 0;
    for (_, v) in events {
        match step(v) {
            "brief" => briefed = v["color"]["color"].as_str().or(briefed),
            "review" if matches!(v["fix_role"].as_str(), Some("checks" | "checks-then-build")) => {
                let found = v["color"]["color"].as_str();
                let rose = matches!((briefed, found), (Some(b), Some(c)) if crate::color_rank(c) > crate::color_rank(b));
                n += usize::from(!rose);
            }
            _ => {}
        }
    }
    json!(n)
}

/// The gates runs that sent the change back to whoever wrote its checks, because a check that
/// judges its tests failed, such as one of planted faults (decision 142). Null for a setup log.
fn gates_to_checks(id: &str, events: &[(usize, &Value)]) -> Value {
    if log_kind(id) != LogKind::Change {
        return Value::Null;
    }
    let n = events
        .iter()
        .filter(|(_, v)| step(v) == "gates")
        .filter(|(_, v)| matches!(v["fix_role"].as_str(), Some("checks" | "checks-then-build")))
        .count();
    json!(n)
}

/// The questions asking the person to approve the brief that came back with a correction: they
/// answered something other than the yes, or a new version of the brief came before it, as the
/// last question asked (decision 138). Null when nobody was asked to approve a brief.
pub(crate) fn brief_corrections(events: &[(usize, &Value)]) -> Value {
    let (mut asked, mut corrected, mut open) = (0, 0, false);
    for (_, v) in events {
        let new_version = step(v) == "brief" && v["report"]["result"] != json!("stopped");
        match kind(v) {
            "ask" => {
                open = str_of(v, "of") == "brief";
                asked += usize::from(open);
            }
            "answer" if open => (corrected, open) = (corrected + 1, false),
            // A new version corrected it; a stop only ends the question.
            "step" if open && step(v) == "brief" => {
                (corrected, open) = (corrected + usize::from(new_version), false)
            }
            "approval" if str_of(v, "of") == "brief" => open = false,
            _ => {}
        }
    }
    if asked == 0 {
        Value::Null
    } else {
        json!(corrected)
    }
}

/// What got through: the fixes of what a change shipped, by the color of the change they fixed, and
/// how many still wait for an adjustment record that names it (decision 143).
fn escape_lines(out: &mut Vec<String>, changes: &[&Row]) {
    let fixed: Vec<&str> = changes.iter().filter_map(|r| r["fixes"].as_str()).collect();
    if fixed.is_empty() {
        return;
    }
    let color_of = |id: &str| {
        changes
            .iter()
            .find(|r| r["change"] == json!(id))
            .and_then(|r| r["color"].as_str())
            .unwrap_or("none")
    };
    let mut by_color: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &fixed {
        *by_color.entry(color_of(f)).or_default() += 1;
    }
    // A record counts once the fix was briefed: an older one looked at something else.
    let open = changes
        .iter()
        .filter(|r| r["fix_adjusted"] == json!(false))
        .count();
    let each: Vec<String> = by_color.iter().map(|(c, n)| format!("{c} {n}")).collect();
    out.push(format!(
        "fixes of what shipped, by the color of what they fixed: {}; {open} still without an adjustment record",
        each.join(", ")
    ));
}

/// What an emergency left for afterwards: the changes whose gates left a check, and those that
/// shipped and still owe it.
fn left_lines(out: &mut Vec<String>, changes: &[&Row]) {
    let named = |key: &str| {
        let any = |r: &&&Row| r[key].as_array().is_some_and(|a| !a.is_empty());
        let ids = changes.iter().filter(any).filter_map(|r| r["change"].as_str());
        ids.collect::<Vec<_>>()
    };
    let (left, owing) = (named("left"), named("owes"));
    if !left.is_empty() {
        out.push(format!(
            "changes whose gates left a gate for afterwards: {}; still owing it: {}",
            left.join(", "),
            if owing.is_empty() { "none".into() } else { owing.join(", ") }
        ));
    }
}

/// The changes of each color asked to approve their brief, and how many came back corrected: where
/// a color's approvals keep correcting nothing, Adjust may propose taking them out.
fn approval_lines(out: &mut Vec<String>, changes: &[&Row]) {
    let mut by_color: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for r in changes.iter().filter(|r| r["brief_corrections"].is_u64()) {
        let n = by_color
            .entry(r["color"].as_str().unwrap_or("none"))
            .or_default();
        n.0 += 1;
        n.1 += usize::from(r["brief_corrections"].as_u64().unwrap_or(0) > 0);
    }
    if by_color.is_empty() {
        return;
    }
    let each: Vec<String> = by_color
        .iter()
        .map(|(color, (asked, corrected))| format!("{color} {corrected} of {asked}"))
        .collect();
    out.push(format!(
        "briefs whose approval brought a correction: {}",
        each.join(", ")
    ));
}

/// The changes of each color whose review sent them back to whoever wrote their checks: where
/// that keeps happening, Adjust proposes a check of planted faults for the color.
fn weak_checks_lines(out: &mut Vec<String>, changes: &[&Row]) {
    let mut by_color: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for r in changes.iter().filter(|r| r["reviews"].as_u64().unwrap_or(0) > 0) {
        let n = by_color
            .entry(r["color"].as_str().unwrap_or("none"))
            .or_default();
        n.0 += 1;
        n.1 += usize::from(r["reviews_to_checks"].as_u64().unwrap_or(0) > 0);
    }
    if by_color.values().any(|(_, back)| *back > 0) {
        let each: Vec<String> = by_color
            .iter()
            .map(|(color, (reviewed, back))| format!("{color} {back} of {reviewed}"))
            .collect();
        out.push(format!(
            "reviewed changes sent back to whoever wrote their checks: {}",
            each.join(", ")
        ));
    }
    // What a check of planted faults sent back at the gates, before any reviewer.
    let mut gated: BTreeMap<&str, usize> = BTreeMap::new();
    for r in changes.iter().filter(|r| r["gates_to_checks"].as_u64().unwrap_or(0) > 0) {
        *gated.entry(r["color"].as_str().unwrap_or("none")).or_default() += 1;
    }
    if !gated.is_empty() {
        let each: Vec<String> = gated.iter().map(|(c, n)| format!("{c} {n}")).collect();
        out.push(format!(
            "changes the gates sent back to whoever wrote their checks: {}",
            each.join(", ")
        ));
    }
}

/// What shipped and was reverted later in the main branch, by color: where it happens, a gate let
/// something through. A change git wasn't read for is in neither number.
fn undone_lines(out: &mut Vec<String>, changes: &[&Row]) {
    let shipped = |r: &&&Row| r["ended"] == json!("shipped");
    if !changes.iter().any(|r| shipped(&r)) {
        return;
    }
    let mut by_color: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for r in changes
        .iter()
        .filter(shipped)
        .filter(|r| !r["undone"].is_null())
    {
        let n = by_color
            .entry(r["color"].as_str().unwrap_or("none"))
            .or_default();
        n.0 += 1;
        n.1 += usize::from(r["undone"].is_string());
    }
    let each: Vec<String> = by_color
        .iter()
        .map(|(color, (shipped, undone))| format!("{color} {undone} of {shipped}"))
        .collect();
    out.push(format!(
        "shipped and reverted later in the main branch: {}",
        if each.is_empty() {
            "not read from git".into()
        } else {
            each.join(", ")
        }
    ));
}

/// How far the logs can be trusted: times that look written afterwards, and what verify finds.
fn trust_lines(out: &mut Vec<String>, t: &Tables) {
    let suspect = t
        .steps
        .iter()
        .filter(|s| s["suspect_time"] == json!(true))
        .count();
    out.push(format!(
        "steps written in the same second as the step before: {suspect} of {}",
        t.steps.len()
    ));
    let errors: i64 = t
        .changes
        .iter()
        .filter_map(|r| r["verify_errors"].as_i64())
        .sum();
    let warnings: i64 = t
        .changes
        .iter()
        .filter_map(|r| r["verify_warnings"].as_i64())
        .sum();
    out.push(format!(
        "logs passing verify: {} of {} ({errors} errors, {warnings} warnings in all)",
        t.changes
            .iter()
            .filter(|r| r["verify_errors"] == json!(0))
            .count(),
        t.changes.len()
    ));
}

/// Measured role costs and the steps with missing measurements.
fn role_costs(out: &mut Vec<String>, t: &Tables) {
    #[derive(Default)]
    struct RoleCost {
        seconds: Option<f64>,
        tokens: Option<u128>,
        missing_seconds: usize,
        missing_tokens: usize,
    }
    let mut roles: BTreeMap<&str, RoleCost> = BTreeMap::new();
    for s in &t.steps {
        let Some(role) = s["role"].as_str() else {
            continue;
        };
        let cost = roles.entry(role).or_default();
        if let Some(seconds) = s["seconds"].as_f64() {
            *cost.seconds.get_or_insert(0.0) += seconds;
        } else {
            cost.missing_seconds += 1;
        }
        if let Some(tokens) = s["tokens"].as_u64() {
            *cost.tokens.get_or_insert(0) += u128::from(tokens);
        } else if s["by"] == "layer" {
            // A step the layer did itself launched nobody: it spent none, and misses none.
            cost.tokens.get_or_insert(0);
        } else {
            cost.missing_tokens += 1;
        }
    }
    if !roles.is_empty() {
        out.push("role | measured seconds | steps missing seconds | measured tokens | steps missing tokens".into());
    }
    for (role, cost) in roles {
        let seconds = cost
            .seconds
            .map_or_else(|| "unknown".into(), |s| format!("{s:.1}"));
        let tokens = cost
            .tokens
            .map_or_else(|| "unknown".into(), |n| n.to_string());
        out.push(format!(
            "  {role} | {seconds} | {} | {tokens} | {}",
            cost.missing_seconds, cost.missing_tokens
        ));
    }
}

/// Calls per change, refusals and launch outcomes.
fn engine_costs(out: &mut Vec<String>, t: &Tables) {
    let logged_calls: BTreeMap<_, _> = t
        .changes
        .iter()
        .filter(|c| c["kind"] == "change")
        .filter_map(|c| Some((c["change"].as_str()?, c["invocations"].as_u64()?)))
        .collect();
    let mut journal_only_calls = BTreeMap::new();
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    for e in &t.engine {
        if let Some(id) = e["change"].as_str()
            && !logged_calls.contains_key(id)
            && log_kind(id) == LogKind::Change
        {
            *journal_only_calls.entry(id).or_default() += 1;
        }
        if let Some(r) = e["refused"].as_str() {
            *refused.entry(r.to_string()).or_default() += 1;
        }
    }
    if !logged_calls.is_empty() || !journal_only_calls.is_empty() {
        out.push("change | recorded layer calls".into());
        for (id, count) in logged_calls.into_iter().chain(journal_only_calls) {
            out.push(format!("  {id} | {count}"));
        }
    }
    let total = refused.values().sum::<usize>();
    let mut line = format!("the layer: {} invocations, {total} refused", t.engine.len());
    if !refused.is_empty() {
        let reasons: Vec<_> = refused.iter().map(|(k, n)| format!("{k} {n}")).collect();
        line.push_str(&format!(" ({})", reasons.join(", ")));
    }
    out.push(line);
    let launched: Vec<&Row> = t
        .engine
        .iter()
        .filter(|e| e["started"].is_boolean())
        .collect();
    if !launched.is_empty() {
        out.push(format!(
            "launches: {}, not started {}, timed out {}",
            launched.len(),
            launched
                .iter()
                .filter(|e| e["started"] == json!(false))
                .count(),
            launched
                .iter()
                .filter(|e| e["timed_out"] == json!(true))
                .count()
        ));
    }
}
