//! The log of a change, `gdd/log/<id>.jsonl`: one event per line, only appended.
//!
//! Reading is pure: [`parse`] turns text into entries. [`shape`] checks an event against the
//! contract's shape of its kind. [`append`] is the only writer, and it writes one line at a time.

use serde_json::{Map, Value, json};
use std::io::Write;
use std::path::Path;

/// One line of a log.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The line number, from 1.
    pub line: usize,
    pub raw: String,
    pub value: Option<Value>,
    /// Why the line can't be read as an event: not JSON, or not an object.
    pub error: Option<String>,
    pub blank: bool,
    /// The project found no journal receipt for this cap waiver.
    pub(crate) unconfirmed_cap: bool,
}

impl Entry {
    pub fn event(&self) -> Option<&Value> {
        self.value.as_ref().filter(|v| v.is_object())
    }
}

pub(crate) fn agile(entries: &[Entry]) -> bool {
    entries.first().is_none_or(|entry| entry.event().is_some_and(|event| event["flow"] == "agile"))
}

pub fn parse(text: &str) -> Vec<Entry> {
    text.lines()
        .enumerate()
        .map(|(i, raw)| {
            let line = i + 1;
            if raw.trim().is_empty() {
                return Entry {
                    line,
                    raw: raw.into(),
                    value: None,
                    error: Some("an empty line".into()),
                    blank: true,
                    unconfirmed_cap: false,
                };
            }
            match serde_json::from_str::<Value>(raw) {
                Ok(mut v) if v.is_object() => {
                    normalize_names(&mut v);
                    Entry {
                        line,
                        raw: raw.into(),
                        value: Some(v),
                        error: None,
                        blank: false,
                        unconfirmed_cap: false,
                    }
                }
                Ok(_) => Entry {
                    line,
                    raw: raw.into(),
                    value: None,
                    error: Some("not a JSON object".into()),
                    blank: false,
                    unconfirmed_cap: false,
                },
                Err(e) => Entry {
                    line,
                    raw: raw.into(),
                    value: None,
                    error: Some(format!("not valid JSON: {e}")),
                    blank: false,
                    unconfirmed_cap: false,
                },
            }
        })
        .collect()
}

pub(crate) fn rename_key(v: &mut Value, old: &str, new: &str) {
    if let Some(obj) = v.as_object_mut()
        && let Some(value) = obj.shift_remove(old)
    {
        obj.entry(new).or_insert(value);
    }
}

/// Proofs used `check` for the gate and `case` for its rejecting or passing check.
pub(crate) fn normalize_proof(proof: &mut Value) {
    if proof.get("case").is_some() && proof.get("gate").is_none() {
        rename_key(proof, "check", "gate");
    }
    rename_key(proof, "case", "check");
}

/// Keep the original line for evidence. Readers of its structured data use the current names.
fn normalize_names(v: &mut Value) {
    if kind(v) == "waiver" {
        rename_key(v, "check", "gate");
    }
    match step_name(str_of(v, "step")) {
        "brief" => rename_key(v, "checks", "gates"),
        "adjust" => rename_key(v, "expected_check", "expected_gate"),
        "gates" => {
            for key in ["gates", "skipped"] {
                for gate in v.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
                    rename_key(gate, "check", "gate");
                }
            }
        }
        "checks" => {
            for proof in v.pointer_mut("/seal/proofs").and_then(Value::as_array_mut).into_iter().flatten() {
                normalize_proof(proof);
            }
        }
        "build" | "review" => {
            let key = if step(v) == "build" { "claims" } else { "ran" };
            for claim in v.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
                rename_key(claim, "check", "gate");
            }
        }
        _ => {}
    }
}

/// The lines a `correction` with `"void": true` takes out of the change's state.
pub fn voided(entries: &[Entry]) -> Vec<usize> {
    entries
        .iter()
        .filter_map(|e| e.event())
        .filter(|v| kind(v) == "correction" && v["void"] == json!(true))
        .filter_map(|v| v["line"].as_u64().map(|n| n as usize))
        .collect()
}

/// The events a correction voided. They are out of the change's state, but what they used was
/// used: the caps still count them, or voiding a round would give it back.
pub fn voided_events(entries: &[Entry]) -> Vec<(usize, &Value)> {
    let void = voided(entries);
    entries
        .iter()
        .filter(|e| void.contains(&e.line))
        .filter_map(|e| e.event().map(|v| (e.line, v)))
        .collect()
}

/// Why a line is never voided, when it isn't: it sent the change back, and with it out of the
/// change's state the change would go on without what the line asked for. A reviewer's `fix` gets a
/// fix round and a new review, its `stop` goes to the person, and so does a seal the builder
/// touched. Voiding one would waive it by another name. Neither is a line that holds the color:
/// a brief or a review of a change whose color is above what its zones give, whose void would
/// lower it, which only a person does, and a person's `lower`, which steps since may rest on.
pub fn never_voided(v: &Value) -> Option<&'static str> {
    if is_step(v, "review") {
        match str_of(v, "verdict") {
            "fix" => return Some("a review that said fix gets a fix round and a new review, and voiding it would waive it"),
            "stop" => return Some("a review that said stop goes to the person, and a stop is never waived"),
            _ => {}
        }
    }
    let seal_failed = |g: &Value| str_of(g, "gate") == "seal" && str_of(g, "result") == "fail";
    if is_step(v, "gates")
        && v.get("gates")
            .and_then(Value::as_array)
            .is_some_and(|items| items.iter().any(seal_failed))
    {
        return Some(
            "gates that found what judges the change touched go to the person, and a fix round puts it back",
        );
    }
    if matches!(step(v), "brief" | "review") && above_its_floor(v) {
        return Some(
            "a step whose color is above what its zones give, and voiding it would lower the color: only a person does that, with gdd lower",
        );
    }
    if kind(v) == "lower" {
        return Some(
            "a person's lowering of a color, which steps since may rest on: the color rises again with its brief, gdd brief --color",
        );
    }
    None
}

/// The same, for a line in its log: a waiver whose check the gates left since is never voided
/// either. Voided, the log would say that nobody left what the gates left, and the change would
/// owe it to no one.
pub fn never_voided_in(entries: &[Entry], line: usize, v: &Value) -> Option<&'static str> {
    let left_since = |(at, gates): &(usize, &Value)| {
        *at > line && gates["left"].as_array().is_some_and(|left| left.contains(&v["gate"]))
    };
    let acted_on = decision_kind(v) == "waiver" && events(entries).iter().any(left_since);
    if kind(v) == "seat" && v["action"] == "assigned" && events(entries).iter().any(|(_, decision)| {
        kind(decision) == "seat" && decision["seat"].as_u64() == Some(line as u64)
    }) {
        return Some("a delegation that a decision cites");
    }
    never_voided(v).or(acted_on.then_some(
        "a waiver of a gate the change still owes to whoever approved leaving it for afterwards",
    ))
}

/// Whether a brief or a review step of a change holds a color above its own floor, the one its
/// zones gave. A review with no git has no floor (`null`): its color is all the reviewer's word,
/// above green. A step that names no floor at all, as older ones may, isn't read as one, and a
/// log that sets up checks has no color a person lowers.
fn above_its_floor(v: &Value) -> bool {
    let color = &v["color"];
    let of_a_change = crate::state::log_kind(str_of(v, "brief")) == crate::state::LogKind::Change;
    let (Some(held), Some(floor)) = (
        color["color"].as_str().and_then(crate::color_rank),
        color.get("floor"),
    ) else {
        return false;
    };
    of_a_change && held > floor.as_str().and_then(crate::color_rank).unwrap_or(0)
}

/// The events of a log that count: readable, and not voided by a correction.
pub fn events(entries: &[Entry]) -> Vec<(usize, &Value)> {
    let void = voided(entries);
    entries
        .iter()
        .filter(|e| !e.unconfirmed_cap && !void.contains(&e.line))
        .filter_map(|e| e.event().map(|v| (e.line, v)))
        .collect()
}

pub fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// `approval`, `waiver`, `ask`, `step`, `answer` or `correction`.
pub fn kind(v: &Value) -> &str {
    str_of(v, "event")
}

/// How a decision moves the workflow. Reporting and metrics keep the original event name.
pub(crate) fn decision_kind(v: &Value) -> &str {
    match (kind(v), str_of(v, "action")) {
        ("seat", "yes") => "approval",
        ("seat", "waiver") => "waiver",
        (kind, _) => kind,
    }
}

pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The step of a `step` event, or empty.
pub fn step(v: &Value) -> &str {
    if kind(v) == "step" {
        step_name(str_of(v, "step"))
    } else {
        ""
    }
}

/// A step's name as the contract has it. `harden` is the name older layers wrote for `adjust`:
/// it is read here and nowhere else, so a line of theirs is an adjustment record like any other.
pub fn step_name(name: &str) -> &str {
    if name == "harden" { "adjust" } else { name }
}

pub fn is_step(v: &Value, name: &str) -> bool {
    step(v) == name
}

pub fn ts(v: &Value) -> Option<i64> {
    v.get("ts")
        .and_then(Value::as_str)
        .and_then(crate::time::parse)
}

pub fn result(v: &Value) -> &str {
    v.get("report")
        .and_then(|r| r.get("result"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// Whether some object inside the event has this key with this string value.
pub fn any_kv(v: &Value, key: &str, val: &str) -> bool {
    match v {
        Value::Object(m) => m
            .iter()
            .any(|(k, x)| (k == key && x.as_str() == Some(val)) || any_kv(x, key, val)),
        Value::Array(a) => a.iter().any(|x| any_kv(x, key, val)),
        _ => false,
    }
}

/// The sum of every `tokens` number inside the event, their whole part, as the counter adds them.
pub fn tokens_in(v: &Value) -> i64 {
    match v {
        Value::Object(m) => m
            .iter()
            .map(|(k, x)| {
                if k == "tokens" {
                    x.as_f64()
                        .filter(|f| *f >= 0.0)
                        .map(|f| f as i64)
                        .unwrap_or(0)
                } else {
                    tokens_in(x)
                }
            })
            .sum(),
        Value::Array(a) => a.iter().map(tokens_in).sum(),
        _ => 0,
    }
}

/// A number as the counter reads it: a JSON number, or the digits a string starts with.
pub fn number_like(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|f| *f >= 0.0).map(|f| f as i64),
        Value::String(s) => {
            let d: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            d.parse().ok()
        }
        _ => None,
    }
}

// ----- shapes -----

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    Str,
    StrOrNull,
    Int,
    IntOrNull,
    NumOrNull,
    NumberLike,
    Bool,
    Obj,
    Arr,
    Hashes,
    OneOf(&'static [&'static str]),
    Session,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Need {
    /// Missing or of the wrong type, the event can't be read: an error.
    Must,
    /// Written by the layer every time; on reading, a wrong type is a warning and a missing one is fine.
    Writes,
    /// Optional everywhere.
    May,
}

type Field = (&'static str, T, Need);

pub const EVENTS: [&str; 14] = [
    "approval",
    "waiver",
    "lower",
    "ask",
    "step",
    "answer",
    "correction",
    "seal",
    "close",
    "seat",
    "goal",
    "confirm",
    "question",
    "pause",
];
pub const STEPS: [&str; 15] = [
    "prepare", "reading", "brief", "checks", "build", "gates", "review", "ship", "adjust", "exam",
    "explore", "release", "research", "inventory", "judgment",
];
pub const APPROVAL_OF: [&str; 5] = ["brief", "change", "blueprint", "gates", "debt"];
pub const ASK_OF: [&str; 15] = [
    "brief",
    "change",
    "blueprint",
    "gates",
    "debt",
    "waiver",
    "decision",
    "levels",
    "context",
    "before-checks",
    "goals",
    "parts",
    "review-limit",
    "stop",
    "close",
];

/// How the first brief of a change took its request (decision 178): the line of the question of
/// parts the person answered in its log, why it is one thing, or the change whose log holds that
/// answer. One key, and only one.
fn parts_form(v: &Value) -> bool {
    let mut keys = v.as_object().into_iter().flatten();
    match (keys.next(), keys.next()) {
        (Some((k, n)), None) if k == "asked" => n.is_u64(),
        (Some((k, s)), None) if k == "one_thing" || k == "part_of" => s.is_string(),
        _ => false,
    }
}

/// An empty list keeps the request whole. A split names all the changes the person agreed to.
pub(crate) fn agreed_parts(v: &Value) -> bool {
    v.as_array().is_some_and(|parts| {
        let mut seen = std::collections::BTreeSet::new();
        parts.len() != 1 && parts.iter().all(|part| part.as_str().is_some_and(|id| {
            crate::state::product_id(id) && seen.insert(id)
        }))
    })
}

const REPORT: [Field; 13] = [
    ("skill", T::Str, Need::Must),
    ("result", T::Str, Need::Must),
    ("version", T::StrOrNull, Need::Writes),
    ("level", T::StrOrNull, Need::Writes),
    ("model", T::StrOrNull, Need::Writes),
    ("round", T::Int, Need::Writes),
    ("caught", T::Str, Need::Writes),
    ("seconds", T::NumOrNull, Need::Writes),
    ("tokens", T::NumOrNull, Need::Writes),
    ("tokens_read", T::IntOrNull, Need::May),
    ("codex_thread", T::Obj, Need::May),
    ("session", T::Session, Need::May),
    ("agent", T::Str, Need::May),
];

fn fields_of(event: &str, step: &str) -> Vec<Field> {
    use Need::*;
    use T::*;
    match (event, step) {
        ("approval", _) => vec![
            ("who", Str, Must),
            ("of", OneOf(&APPROVAL_OF), Must),
            ("version", Int, Writes),
            ("files", Hashes, Must),
            ("where", Str, Must),
            ("plan", Str, May),
            // Of a change: the commit the person saw, which its gates judged.
            ("head", Str, May),
        ],
        ("waiver", _) => vec![
            ("who", Str, Must),
            ("gate", Str, Must),
            ("why", Str, Must),
            ("backlog", Str, Writes),
            ("ask", Int, May),
            ("limit", Str, May),
            ("to", NumberLike, May),
            ("caps", Obj, May),
            // Of the emergency gate: the blob of the approved blueprint it was opened on.
            ("blueprint", Str, May),
            ("blueprint_approval", Int, May),
            // Where the person gave it, when they said (decision 213).
            ("where", Str, May),
            // The commit whose unjudged content it keeps (decision 212).
            ("at", Str, May),
        ],
        // A wait for a tool's usage limit, written as it ends: no minute of it counts (decision 375).
        ("pause", _) => vec![("from", Str, Must), ("why", Str, Must)],
        ("lower", _) => vec![
            ("who", Str, Must),
            ("why", Str, Must),
            ("from", OneOf(&crate::COLORS), Must),
            ("to", OneOf(&crate::COLORS), Must),
            ("floor", OneOf(&crate::COLORS), Writes),
        ],
        ("ask", _) => vec![
            ("of", OneOf(&ASK_OF), Must),
            ("what", Str, Must),
            ("limits", Arr, May),
            ("levels", Obj, May),
            ("version", Int, May),
            ("brief_line", Int, May),
            ("gate_context", Bool, May),
        ],
        ("answer", _) => vec![
            ("what", Str, Must),
            ("of", Str, Writes),
            ("ask", Int, Writes),
            ("yes", Bool, May),
        ],
        ("confirm", _) => vec![("scenario", Str, Must), ("file", Str, Must), ("text", Str, Must), ("who", Str, May)],
        ("role-answer", _) => vec![
            ("what", Str, Must),
            ("question", Int, Must),
            ("by", OneOf(&["orchestrator", "person"]), Must),
            ("test_correction", Arr, May),
        ],
        ("question", _) => vec![
            ("role", OneOf(&["checks", "build", "review", "reading"]), Must),
            ("what", Str, Must),
            ("proof", Str, Must),
            ("person_required", Bool, May),
        ],
        ("goal", _) => vec![
            ("goal", Obj, Must),
        ],
        ("seal", _) => vec![
            ("ref", Str, Must),
            ("from", StrOrNull, Writes),
            ("to", Str, Must),
            ("why", Str, Writes),
            ("files", Hashes, May),
        ],
        ("close", _) => vec![
            ("goal_id", Str, May),
            ("changes", Arr, May),
            ("release", Int, May),
            ("verdict", OneOf(&crate::closing::VERDICTS), Must),
            ("who", Str, Must),
            ("where", Str, Must),
            ("saw", Str, Must),
            ("then", Str, May),
            ("ask", Int, May),
        ],
        ("correction", _) => vec![
            ("line", Int, Must),
            ("what", Str, Must),
            ("void", Bool, May),
            ("undoing", Obj, May),
        ],
        ("step", "brief") => vec![
            ("version", Int, Writes),
            ("color", Obj, Must),
            ("files", Hashes, Must),
            ("seal", StrOrNull, Writes),
            ("branch_checks", Bool, May),
            ("branch_start", Str, May),
            ("request", Str, May),
            ("goal", Obj, May),
            ("nature", OneOf(&["new", "fix", "tidy", "text", "around", "checks", "undo", "debt"]), May),
            ("retires", Bool, May),
            ("raised_color", OneOf(&crate::COLORS), May),
            ("closing", Obj, May),
            ("alongside", OneOf(&["standing-checks"]), May),
            ("fixes", StrOrNull, May),
            ("undoes", StrOrNull, May),
            ("trust_lost", Arr, May),
            ("orchestrator", Str, May),
            ("waits_for", StrOrNull, May),
            ("parts", Obj, May),
            ("checks_read_brief", Bool, May),
            // The machine gates its color and the paths it planned ask for.
            ("gates", Arr, May),
            // Of a change set aside with a message to the person: how many words it had.
            ("words", Int, May),
        ],
        ("step", "judgment") => vec![("kind", Str, Must), ("judgment", Obj, Must)],
        ("step", "checks") => vec![("seal", Obj, Must), ("checks_removed", Arr, May), ("color", Obj, May), ("setup_gates", Arr, May), ("missing", Arr, May)],
        ("step", "build") => vec![("claims", Arr, Writes), ("decisions", Arr, May), ("head", Str, May)],
        ("step", "gates") => vec![
            ("start", Str, Must),
            ("where", Str, Writes),
            ("gates", Arr, Must),
            ("head", Str, May),
            ("trigger", OneOf(&["whole", "schedule", "after-ship"]), May),
            ("install", Obj, May),
            // What an emergency left for afterwards, and the run of it once the change shipped.
            ("left", Arr, May),
            ("owed", Bool, May),
            ("plan", Str, May),
            ("plan_at", Str, May),
            ("merged_main", Bool, May),
            ("debt_paid", Arr, May),
        ],
        ("step", "review") => vec![
            ("verdict", OneOf(&["pass", "fix", "stop"]), Must),
            ("color", Obj, Writes),
            ("ran", Arr, Writes),
            ("findings", Arr, Writes),
            ("closed", Arr, Writes),
            // Only older logs have it: a fix with an uncited finding is now sent back (decision 107).
            ("uncited", Arr, May),
            ("evidence", Arr, May),
        ],
        ("step", "reading") => vec![("findings", Arr, Writes), ("missing", Arr, May)],
        ("step", "ship") => vec![
            ("where", Str, Must),
            ("color", Str, Writes),
            ("head", Str, May),
            // What the main branch had changed where it went in, when it shipped behind it.
            ("behind", Arr, May),
            // What went in that nobody judged, which the person kept (decision 212).
            ("unjudged", Str, May),
            ("judgment", Obj, May),
        ],
        ("step", "prepare") => vec![
            ("files", Arr, May),
            ("probe", Arr, May),
            ("levels", Arr, May),
        ],
        ("step", "adjust") => vec![
            ("change", StrOrNull, Writes),
            ("crack", Str, Writes),
            ("expected_gate", Str, Writes),
            ("caught_by", Str, Writes),
            ("action", OneOf(&["strengthen", "relax", "retire"]), May),
            ("scenario", StrOrNull, Writes),
            ("proposal", Str, Writes),
        ],
        ("step", "exam") => vec![
            ("reviewer", Obj, Writes),
            ("asked", Int, Writes),
            ("caught", Int, Writes),
            ("missed", Arr, Writes),
        ],
        ("step", "explore") => vec![
            ("zone", Str, Writes),
            ("charter", Str, Writes),
            ("found", Int, Writes),
        ],
        // What the main branch holds at `head` is in use, and where, when someone said.
        ("step", "release") => vec![("head", Str, Must), ("where", Str, May), ("goal", Obj, May)],
        // What Prepare looked up, each copy in gdd/context/ by its blob, or why nothing was.
        ("step", "inventory") => vec![("head", Str, Must), ("proposals", Arr, Must), ("debt", Arr, Must)],
        ("step", "research") => vec![("sources", Arr, May), ("none", Str, May)],
        _ => vec![],
    }
}

fn fits(v: &Value, t: T) -> bool {
    match t {
        T::Str => v.is_string(),
        T::StrOrNull => v.is_string() || v.is_null(),
        T::Int => v.is_i64() || v.is_u64(),
        T::IntOrNull => v.is_i64() || v.is_u64() || v.is_null(),
        T::NumOrNull => v.is_number() || v.is_null(),
        T::NumberLike => number_like(v).is_some(),
        T::Bool => v.is_boolean(),
        T::Obj => v.is_object(),
        T::Arr => v.is_array(),
        T::Hashes => v
            .as_object()
            .is_some_and(|m| m.values().all(Value::is_string)),
        T::OneOf(words) => v.as_str().is_some_and(|s| words.contains(&s)),
        T::Session => v.as_str().is_some_and(crate::launch::valid_session),
    }
}

fn describe(t: T) -> String {
    match t {
        T::Str => "a string".into(),
        T::StrOrNull => "a string or null".into(),
        T::Int | T::IntOrNull => "a whole number".into(),
        T::NumOrNull => "a number or null".into(),
        T::NumberLike => "a number".into(),
        T::Bool => "true or false".into(),
        T::Obj => "an object".into(),
        T::Arr => "a list".into(),
        T::Hashes => "an object of paths and blob hashes".into(),
        T::OneOf(w) => format!("one of {}", w.join(", ")),
        T::Session => "a session id: a letter or digit, then letters, digits, - or _".into(),
    }
}

struct Acc {
    errors: Vec<String>,
    warnings: Vec<String>,
    writing: bool,
}

impl Acc {
    fn check(&mut self, key: &str, t: T, need: Need, x: Option<&Value>, at: &str) {
        match x {
            None if need == Need::Must || (self.writing && need == Need::Writes) => {
                self.errors.push(format!("{at}{key} is missing"))
            }
            Some(x) if !fits(x, t) => {
                let msg = format!("{at}{key} is not {}", describe(t));
                if need == Need::Must || self.writing {
                    self.errors.push(msg)
                } else {
                    self.warnings.push(msg)
                }
            }
            _ => {}
        }
    }
}

/// What is wrong with an event's shape. `writing` holds it to everything the layer writes.
/// Returns the errors, which make it unreadable as that event, and the warnings.
pub fn shape(v: &Value, writing: bool) -> (Vec<String>, Vec<String>) {
    let mut a = Acc {
        errors: vec![],
        warnings: vec![],
        writing,
    };
    let Some(obj) = v.as_object() else {
        return (vec!["not a JSON object".into()], vec![]);
    };
    for key in ["contract", "ts", "brief", "event"] {
        if !obj.get(key).is_some_and(Value::is_string) {
            a.errors.push(format!("it has no {key}"));
        }
    }
    if let Some(c) = obj.get("contract").and_then(Value::as_str)
        && !matches!(c, crate::CONTRACT | crate::OLD_CONTRACT)
    {
        a.errors
            .push(format!("its contract is {c}. The layer reads gdd/1 and gdd/2"));
    }
    if let Some(t) = obj.get("ts").and_then(Value::as_str) {
        if crate::time::parse(t).is_none() {
            a.errors.push(format!("its time {t:?} is not a UTC time"));
        } else if !crate::time::is_contract_form(t) {
            a.warnings.push(format!(
                "its time {t:?} is not written as date -u +%FT%TZ writes it"
            ));
        }
    }
    let event = str_of(v, "event");
    if !event.is_empty() && !EVENTS.contains(&event) {
        a.errors
            .push(format!("{event:?} is not an event of the contract"));
        return (a.errors, a.warnings);
    }
    let step = step_name(str_of(v, "step"));
    if event == "step" && !STEPS.contains(&step) {
        a.errors.push(if step.is_empty() {
            "a step event without its step".into()
        } else {
            format!("{step:?} is not a step of the contract")
        });
        return (a.errors, a.warnings);
    }
    let stopped = obj.get("stop").is_some();
    let decision = if event == "answer" && v.get("question").is_some() { "role-answer" } else { decision_kind(v) };
    if event == "seat" {
        use Need::Must;
        a.check("action", T::OneOf(&["assigned", "yes", "waiver"]), Must, obj.get("action"), "");
        a.check("agent", T::Str, Must, obj.get("agent"), "");
        a.check("who", T::Str, Must, obj.get("who"), "");
        let (key, ty) = if decision == "seat" { ("why", T::Str) } else { ("seat", T::Int) };
        a.check(key, ty, Must, obj.get(key), "");
    }
    for (key, t, need) in fields_of(decision, step) {
        // A role that stopped with CANNOT: leaves no seal and no verdict.
        let need = if stopped && matches!(key, "seal" | "verdict" | "claims" | "findings" | "color")
            || key == "backlog" && crate::limits::is_cap_waiver(v)
        {
            Need::May
        } else {
            need
        };
        let value = obj.get(key).or_else(|| {
            if writing {
                return None;
            }
            match (event, step, key) {
                ("waiver", _, "gate") => obj.get("check"),
                ("step", "brief", "gates") => obj.get("checks"),
                ("step", "adjust", "expected_gate") => obj.get("expected_check"),
                _ => None,
            }
        });
        a.check(key, t, need, value, "");
    }
    if event == "close" && (obj.contains_key("goal_id") || obj.contains_key("changes") || obj.contains_key("release"))
        && !(crate::valid_id(str_of(v, "goal_id"))
            && v["changes"].as_array().is_some_and(|ids| (!ids.is_empty() || v["release"].as_u64().is_some_and(|line| line > 0))
                && ids.iter().all(|id| id.as_str().is_some_and(crate::state::product_id))))
    {
        a.errors.push("a goal verdict needs its goal_id and the ids of its shipped changes or its release line".into());
    }
    if is_step(v, "adjust") {
        let reduction = matches!(v["action"].as_str(), Some("relax" | "retire"));
        if writing
            && reduction
            && matches!(
                v["expected_gate"].as_str().map(str::trim),
                None | Some("none" | "unknown")
            )
        {
            a.errors
                .push("--expected-gate names the gate to relax or retire".into());
        }
        for field in ["expected_gate", "caught_by", "catches", "cost"] {
            let needs_value = reduction && matches!(field, "catches" | "cost");
            let present = v[field]
                .as_str()
                .is_some_and(|s| !writing || !s.trim().is_empty());
            if (needs_value || writing && obj.contains_key(field)) && !present {
                a.errors
                    .push(format!("an adjust step needs --{}", field.replace('_', "-")));
            }
        }
    }
    if is_step(v, "build")
        && let Some(claims) = v["claims"].as_array()
    {
        for (i, claim) in claims.iter().enumerate() {
            let n = &claim["failures"];
            if !n.is_null() && !n.is_u64() {
                let issues = if writing {
                    &mut a.errors
                } else {
                    &mut a.warnings
                };
                issues.push(format!(
                    "claims[{i}].failures is not a non-negative whole number or null"
                ));
            }
        }
    }
    if is_step(v, "research") {
        match (obj.get("sources").and_then(Value::as_array), obj.get("none")) {
            (Some(sources), None) if !sources.is_empty() => {
                for (i, s) in sources.iter().enumerate() {
                    for key in ["path", "blob", "source", "date"] {
                        a.check(key, T::Str, Need::Must, s.get(key), &format!("sources[{i}]."));
                    }
                }
            }
            (None, Some(_)) if !obj.contains_key("sources") => {}
            _ => a.errors.push("a research step has its sources or why nothing was looked up (none), one of the two".into()),
        }
    }
    if event == "step" && !matches!(step, "gates" | "ship" | "exam" | "release" | "research" | "inventory") {
        match obj.get("report") {
            Some(r) if r.is_object() => {
                for (key, t, need) in REPORT {
                    a.check(key, t, need, r.get(key), "report.");
                }
            }
            Some(_) => a.errors.push("report is not an object".into()),
            None => a.errors.push("report is missing".into()),
        }
    }
    if stopped {
        let st = &obj["stop"];
        if !st.is_object() {
            a.errors.push("stop is not an object".into());
        } else {
            a.check("reason", T::Str, Need::Must, st.get("reason"), "stop.");
            a.check("needs", T::Str, Need::Writes, st.get("needs"), "stop.");
            a.check("retry", T::Bool, Need::May, st.get("retry"), "stop.");
        }
    }
    if event == "step"
        && step == "gates"
        && let Some(Value::Array(items)) = obj.get("gates")
    {
        for (i, g) in items.iter().enumerate() {
            let at = format!("gates[{i}].");
            if !g.is_object() {
                a.errors.push(format!("gates[{i}] is not an object"));
                continue;
            }
            let gate = g.get("gate").or_else(|| if writing { None } else { g.get("check") });
            a.check("gate", T::Str, Need::Must, gate, &at);
            a.check(
                "result",
                T::OneOf(&["pass", "fail", "reported"]),
                Need::Must,
                g.get("result"),
                &at,
            );
            a.check("seconds", T::NumOrNull, Need::Writes, g.get("seconds"), &at);
            a.check("command", T::Str, Need::Writes, g.get("command"), &at);
            a.check("exit", T::IntOrNull, Need::Writes, g.get("exit"), &at);
            a.check("tail", T::Str, Need::Writes, g.get("tail"), &at);
            if g.get("seconds").is_none() && !writing {
                a.warnings.push(format!(
                    "{at}seconds is missing: write null when nothing timed it"
                ));
            }
        }
    }
    if let Some(c) = obj
        .get("closing")
        .filter(|_| event == "step" && step == "brief")
        && !crate::closing::is_form(c)
    {
        let msg = "closing is neither the three lines, expected, signal and where, nor nothing"
            .to_string();
        if writing {
            a.errors.push(msg)
        } else {
            a.warnings.push(msg)
        }
    }
    if event == "answer" && let Some(parts) = obj.get("parts")
        && (!matches!(str_of(v, "of"), "parts" | "review-limit") || !agreed_parts(parts))
    {
        a.errors.push("only an answer of parts takes --part: name each agreed change once, at least two, or omit it to keep the request whole".into());
    }
    if let Some(parts) = obj
        .get("parts")
        .filter(|p| event == "step" && step == "brief" && p.is_object() && !parts_form(p))
    {
        let msg = format!("parts is {parts}, not one of {{\"asked\": <line>}}, {{\"one_thing\": \"<why>\"}} and {{\"part_of\": \"<id>\"}}");
        if writing {
            a.errors.push(msg)
        } else {
            a.warnings.push(msg)
        }
    }
    if event == "step"
        && step == "brief"
        && let Some(c) = obj.get("color").filter(|c| c.is_object())
    {
        a.check("base", T::Str, Need::Must, c.get("base"), "color.");
        a.check(
            "color",
            T::OneOf(&crate::COLORS),
            Need::Must,
            c.get("color"),
            "color.",
        );
        a.check("paths", T::Arr, Need::Writes, c.get("paths"), "color.");
        a.check("zones", T::Arr, Need::Writes, c.get("zones"), "color.");
        a.check(
            "uncovered",
            T::Arr,
            Need::Writes,
            c.get("uncovered"),
            "color.",
        );
    }
    if event == "step"
        && step == "checks"
        && !stopped
        && let Some(sl) = obj.get("seal").filter(|s| s.is_object())
    {
        a.check("ref", T::Str, Need::Writes, sl.get("ref"), "seal.");
        a.check(
            "commit",
            T::StrOrNull,
            Need::Must,
            sl.get("commit"),
            "seal.",
        );
        a.check("checks", T::Hashes, Need::Must, sl.get("checks"), "seal.");
        a.check("proofs", T::Arr, Need::Writes, sl.get("proofs"), "seal.");
    }
    if let Some(Value::Object(m)) = obj.get("files") {
        for (p, h) in m {
            if let Some(h) = h.as_str()
                && !is_hash(h)
            {
                a.warnings
                    .push(format!("files.{p} is {h:?}, not a git blob hash"));
            }
        }
    }
    (a.errors, a.warnings)
}

pub fn is_hash(h: &str) -> bool {
    (h.len() == 40 || h.len() == 64) && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// A new event with the fields every event has, in the contract's order, then the rest.
pub fn new_event(brief: &str, event: &str, ts: &str, rest: Map<String, Value>) -> Value {
    let mut m = Map::new();
    m.insert("contract".into(), json!(crate::CONTRACT));
    m.insert("ts".into(), json!(ts));
    m.insert("brief".into(), json!(brief));
    m.insert("event".into(), json!(event));
    for (k, v) in rest {
        m.insert(k, v);
    }
    Value::Object(m)
}

/// Append one event to a log, as one line. Refuses an event whose shape isn't the contract's.
pub fn append(root: &Path, path: &Path, event: &Value) -> Result<usize, String> {
    let result = (|| {
        let options = &mut std::fs::OpenOptions::new();
        options.read(true).append(true).create(true);
        let mut file = crate::project::open_write(root, path, options, true)?;
        file.lock()?;
        append_event(&mut file, event)
    })();
    result.map_err(|e| e.to_string())
}

pub(crate) fn append_event(f: &mut std::fs::File, event: &Value) -> std::io::Result<usize> {
    use std::io::{Error, ErrorKind::InvalidInput};
    let (errors, _) = shape(event, true);
    if !errors.is_empty() {
        return Err(Error::new(
            InvalidInput,
            format!(
                "the event isn't the contract's shape: {}",
                errors.join("; ")
            ),
        ));
    }
    let line = serde_json::to_string(event)?;
    if line.contains('\n') {
        return Err(Error::new(InvalidInput, "an event must fit on one line"));
    }
    // A log that doesn't end with a newline gets one first, so the new event is a line of its own.
    use std::io::{Read, Seek};
    let mut existing = Vec::new();
    f.rewind()?;
    f.read_to_end(&mut existing)?;
    if !existing.is_empty() && !existing.ends_with(b"\n") {
        f.write_all(b"\n")?;
    }
    f.write_all(line.as_bytes())?;
    f.write_all(b"\n")?;
    let n = existing.iter().filter(|b| **b == b'\n').count()
        + usize::from(!existing.is_empty() && !existing.ends_with(b"\n"))
        + 1;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template_events() -> Vec<Value> {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../skills/gdd/assets/log-events.jsonl"),
        )
        .unwrap();
        parse(&text).into_iter().filter_map(|e| e.value).collect()
    }

    #[test]
    fn every_template_event_is_known() {
        for v in template_events() {
            let (errors, _) = shape(&v, false);
            // The template holds placeholders, such as "<UTC time>": only those may fail.
            for e in &errors {
                assert!(
                    e.contains("time")
                        || e.contains("one of")
                        || e.contains("not an event")
                        || e.contains("not a step")
                        || e.contains("is not a number")
                        || e.contains("not a whole number"),
                    "{e} in {v}"
                );
            }
        }
    }

    #[test]
    fn reads_and_flags() {
        let e = parse("{\"a\":1}\n\nnot json\n[1]\n");
        assert!(e[0].event().is_some());
        assert!(e[1].blank);
        assert!(e[2].error.as_ref().unwrap().contains("not valid JSON"));
        assert_eq!(e[3].error.as_deref(), Some("not a JSON object"));
    }

    #[test]
    fn shapes() {
        let ok = json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"ask","of":"brief","what":"Approve it"});
        assert!(shape(&ok, true).0.is_empty());
        let bad = json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"ask","of":"lunch","what":"x"});
        assert!(!shape(&bad, false).0.is_empty());
        let unknown =
            json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"note"});
        assert!(shape(&unknown, false).0[0].contains("not an event"));
        let gates = json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"step","step":"gates","start":"abc","gates":[{"check":"seal","result":"maybe"}]});
        let (errors, warnings) = shape(&gates, false);
        assert!(errors.iter().any(|e| e.contains("gates[0].result")));
        assert!(warnings.iter().any(|w| w.contains("seconds is missing")));
    }

    #[test]
    fn counts_like_the_counter() {
        let v = json!({"report":{"tokens":12.7},"x":[{"tokens":3}],"tokens":"9"});
        assert_eq!(tokens_in(&v), 15);
        assert_eq!(number_like(&json!("60")), Some(60));
        assert_eq!(number_like(&json!(45)), Some(45));
        assert!(any_kv(
            &json!({"gates":[{"result":"fail"}]}),
            "result",
            "fail"
        ));
    }

    #[test]
    fn a_line_that_holds_the_color_is_never_voided() {
        let of = |id: &str, st: &str, color: Value| json!({"brief": id, "event": "step", "step": st, "verdict": "pass", "color": color});
        let step = |st: &str, color: Value| of("x", st, color);
        assert!(never_voided(&step("brief", json!({"color": "yellow", "floor": "green"}))).is_some());
        assert!(never_voided(&step("review", json!({"color": "red", "floor": "yellow"}))).is_some());
        // With no git a review has no floor, and its color is all the reviewer's word.
        assert!(never_voided(&step("review", json!({"color": "yellow", "floor": null}))).is_some());
        for at_floor in [
            json!({"color": "yellow", "floor": "yellow"}),
            json!({"color": "green", "floor": null}),
            json!({"color": null, "floor": null}),
            json!({"color": "yellow"}),
        ] {
            assert!(never_voided(&step("brief", at_floor.clone())).is_none(), "{at_floor}");
            assert!(never_voided(&step("review", at_floor.clone())).is_none(), "{at_floor}");
        }
        // No other step sets the color of a change, and a log that sets up checks has none to lower.
        let above = json!({"color": "yellow", "floor": "green"});
        assert!(never_voided(&step("checks", above.clone())).is_none());
        for setup in ["standing-checks", "gates-pay"] {
            assert!(never_voided(&of(setup, "review", above.clone())).is_none(), "{setup}");
        }
        // A person's lowering stays: steps since may rest on it.
        let lowered = never_voided(&json!({"brief": "x", "event": "lower", "to": "green"}));
        assert!(lowered.is_some_and(|why| why.contains("gdd brief --color")));
    }

    #[test]
    fn a_brief_keeps_how_it_took_its_request_in_one_of_three_forms() {
        let brief = |parts: Value| json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"step","step":"brief","version":1,"report":{"skill":"gdd-brief","result":"yellow","version":"1","level":"standard","model":null,"round":1,"caught":"none","seconds":null,"tokens":null},"color":{"base":"abc","color":"yellow","paths":[],"zones":[],"uncovered":[]},"files":{},"seal":null,"parts":parts});
        for ok in [json!({"asked": 3}), json!({"one_thing": "the person asked for it whole"}), json!({"part_of": "search"})] {
            assert_eq!(shape(&brief(ok.clone()), true), (vec![], vec![]), "{ok}");
        }
        for bad in [json!({}), json!({"asked": "3"}), json!({"asked": 3, "part_of": "search"}), json!({"why": "x"})] {
            assert_eq!(shape(&brief(bad.clone()), true).0.len(), 1, "{bad}");
            let (errors, warnings) = shape(&brief(bad.clone()), false);
            assert!(errors.is_empty() && warnings[0].starts_with("parts is "), "{bad}: {warnings:?}");
        }
        let ask = json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"ask","of":"parts","what":"Two parts?"});
        assert!(shape(&ask, true).0.is_empty());
    }

    #[test]
    fn lower_is_a_person_lowering_a_color() {
        let lower = |to: &str| json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"lower","who":"Person","why":"only a label","from":"yellow","to":to,"floor":"green"});
        assert!(shape(&lower("green"), true).0.is_empty());
        assert!(shape(&lower("blue"), true).0.iter().any(|e| e.contains("to is not one of")));
        let mut nobody = lower("green");
        nobody.as_object_mut().unwrap().remove("who");
        assert!(shape(&nobody, false).0.iter().any(|e| e.contains("who is missing")));
    }

    #[test]
    fn appends_one_line() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("gdd/log/x.jsonl");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{\"a\":1}").unwrap();
        let ev = json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"ask","of":"brief","what":"y"});
        assert_eq!(append(dir.path(), &p, &ev).unwrap(), 2);
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.ends_with("}\n"));
        let bad = json!({"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":"ask"});
        assert!(append(dir.path(), &p, &bad).is_err());
    }
}
