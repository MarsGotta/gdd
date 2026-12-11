//! The layer's journal of its own use: one line per invocation in `gdd/log/<id>.engine.jsonl`, one
//! file per change so that changes in parallel never write the same file, and
//! `gdd/log/blueprint.engine.jsonl` for what isn't about one change.

use crate::out::Out;
use serde_json::{Map, Value, json};
use std::io::{self, Write};
use std::path::Path;

pub const SCHEMA: &str = "gdd-engine/1";

/// Whether an argument can be kept as it is: a flag, an id, a path, a number or a commit. Anything
/// else, free text above all, is written as `<text>`, so nothing that could be a secret is kept.
pub fn keepable(arg: &str) -> bool {
    if arg.starts_with("--") {
        return arg.len() <= 40 && !arg.contains(' ');
    }
    if arg.len() >= 7 && arg.len() <= 64 && arg.chars().all(|c| c.is_ascii_hexdigit()) {
        return true;
    }
    if arg.is_empty() || arg.len() > 64 {
        return false;
    }
    let ok = arg
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._/:@=+-".contains(c));
    let mut run = 0;
    let mut longest = 0;
    for c in arg.chars() {
        if c.is_ascii_alphanumeric() {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    ok && longest < 24
}

/// The arguments of an invocation as the journal keeps them. Flags keep their names; the value of
/// a flag in `free` is always `<text>`, whatever it looks like.
pub fn sanitize(args: &[String], free: &[&str]) -> Vec<String> {
    let mut out = vec![];
    let mut hide_next = false;
    for a in args {
        if hide_next {
            out.push("<text>".into());
            hide_next = false;
            continue;
        }
        if let Some((flag, _)) = a.split_once('=').filter(|(f, _)| f.starts_with("--")) {
            out.push(format!("{flag}=<text>"));
            continue;
        }
        if a.starts_with("--") {
            hide_next = free.contains(&a.as_str());
            out.push(a.clone());
            continue;
        }
        out.push(if keepable(a) {
            a.clone()
        } else {
            "<text>".into()
        });
    }
    out
}

fn current_flags(command: &str, args: &mut [Value]) {
    let (old, new) = match command {
        "waiver" => ("--check", "--gate"),
        "step" => ("--expected-check", "--expected-gate"),
        _ => return,
    };
    for arg in args {
        if arg == "--" {
            break;
        }
        if arg == old {
            *arg = json!(new);
        } else if let Some(value) = arg.as_str().and_then(|a| a.strip_prefix(old))
            && value.starts_with('=')
        {
            *arg = json!(format!("{new}{value}"));
        }
    }
}

/// Evidence a role's descendants can carry after the launch lock has gone.
pub(crate) const ROLE_ORIGIN: &str = "GDD_ROLE_ORIGIN";

pub(crate) fn role_origin() -> Option<String> {
    std::env::var(ROLE_ORIGIN).ok().filter(|origin| matches!(origin.as_str(), "role" | "judge"))
}

/// A commit hook inherits the repository index and the author environment from Git.
pub(crate) fn git_hook_origin() -> bool {
    ["GIT_EXEC_PATH", "GIT_PREFIX", "GIT_INDEX_FILE", "GIT_AUTHOR_DATE"]
        .iter().all(|key| std::env::var_os(key).is_some())
}

pub(crate) fn seat_answer_receipt(call: &Value, event: &Value) -> bool {
    call["command"] == "launch" && call["launch"]["role"] == "seat"
        && call["launch"]["ran"] == true && call["seat_answer"] == *event
}

pub fn disabled() -> bool {
    std::env::var("GDD_NO_JOURNAL").is_ok_and(|v| !v.is_empty() && v != "0")
}

fn receipt_path(root: &Path, id: Option<&str>) -> std::path::PathBuf {
    let id = id.filter(|id| crate::valid_id(id)).unwrap_or("blueprint");
    root.join(crate::project::Project::journal_rel(id))
}

#[doc(hidden)]
pub fn check_path(root: &Path, id: Option<&str>) -> crate::out::R<()> {
    if !disabled()
        && let Err(error) = crate::project::write_path(root, &receipt_path(root, id), false)
        && let Some(fail) = crate::project::write_refusal(&error)
    {
        return Err(fail);
    }
    Ok(())
}

/// Append one invocation to the journal. Ordinary I/O failures remain best effort.
pub fn record(root: &Path, id: Option<&str>, command: &str, args: &[String], ms: u128, out: &Out) -> crate::out::R<()> {
    if disabled() {
        return Ok(());
    }
    if !root.join("gdd/log").is_dir() {
        return check_path(root, id);
    }
    let id = id.filter(|i| crate::valid_id(i)).unwrap_or("blueprint");
    let mut m = Map::new();
    m.insert("schema".into(), json!(SCHEMA));
    m.insert("ts".into(), json!(crate::time::now_string()));
    m.insert("brief".into(), json!(id));
    m.insert("command".into(), json!(command));
    let mut args = args.iter().map(|arg| json!(arg)).collect::<Vec<_>>();
    current_flags(command, &mut args);
    m.insert("args".into(), Value::Array(args));
    m.insert("exit".into(), json!(out.code));
    m.insert("ms".into(), json!(ms as u64));
    m.insert("refused".into(), json!(out.refused));
    if out.refused.is_some()
        && let Some(attempt) = &out.attempt
    {
        m.insert("attempt".into(), attempt.clone());
    }
    if let Some(Value::Object(extra)) = &out.journal {
        for (k, v) in extra {
            m.insert(k.clone(), v.clone());
        }
    }
    // The log line this call wrote, so verify can tell it from a line written by hand.
    if (out.code == 0 || out.code == 1)
        && let Some(n) = out
            .facts
            .get("line")
            .and_then(Value::as_u64)
            .filter(|n| *n > 0)
    {
        let written = std::fs::read_to_string(root.join(format!("gdd/log/{id}.jsonl")))
            .ok()
            .and_then(|t| t.lines().nth(n as usize - 1).map(str::to_string))
            .and_then(|l| serde_json::from_str::<Value>(&l).ok());
        if let Some(ev) = written {
            m.insert(
                "wrote".into(),
                json!({"line": n, "ts": ev["ts"], "event": ev["event"], "step": ev.get("step"), "sum": fingerprint(&ev)}),
            );
            if command == "approve" && ev["of"] == "brief" {
                m.insert("brief_approval".into(), ev.clone());
            }
            let seat_answer = command == "launch" && m.get("launch")
                .is_some_and(|launch| launch["role"] == "seat" && launch["ran"] == true)
                && ev["event"] == "seat" && ev["by"] == "layer";
            if seat_answer {
                m.insert("seat_answer".into(), ev.clone());
            }
            if (command == "waiver" || seat_answer) && crate::limits::is_cap_waiver(&ev) {
                m.insert("cap_waiver".into(), ev);
                // Keep the marker only, never the values from the caller's environment.
                if git_hook_origin() {
                    m.insert("git_hook_origin".into(), json!(true));
                }
                if let Some(origin) = role_origin() {
                    m.insert("role_origin".into(), json!(origin));
                }
            }
        }
    }
    append(root, &receipt_path(root, Some(id)), &Value::Object(m), false).map(|_| ())
}

fn append(root: &Path, path: &Path, event: &Value, create_parents: bool) -> crate::out::R<bool> {
    let options = &mut std::fs::OpenOptions::new();
    options.create(true).append(true);
    let result: io::Result<()> = crate::project::open_write(root, path, options, create_parents)
        .and_then(|mut file| file.write_all(format!("{event}\n").as_bytes()));
    match result {
        Ok(()) => Ok(true),
        Err(error) => crate::project::write_refusal(&error).map_or(Ok(false), Err),
    }
}

fn usage_time(value: &Value) -> Option<(i64, &str)> {
    let value = value.as_str()?;
    let utc = value.strip_suffix('Z').or_else(|| value.strip_suffix("+00:00"))?;
    let (whole, digits) = match utc.split_once('.') {
        Some((whole, digits)) if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) => {
            (whole, digits.trim_end_matches('0'))
        }
        Some(_) => return None,
        None => (utc, ""),
    };
    let seconds = crate::time::parse(whole)?;
    (crate::time::format(seconds).strip_suffix('Z') == Some(whole)).then_some((seconds, digits))
}

pub(crate) fn usage_window(usage: &Value) -> Option<(i64, i64)> {
    let from = usage_time(&usage["from"])?;
    let to = usage_time(&usage["to"])?;
    (from <= to).then_some((from.0, to.0))
}

pub(crate) fn record_usage(root: &Path, usage: &Value) -> crate::out::R<bool> {
    if disabled() || std::env::var(ROLE_ORIGIN).is_ok_and(|origin| matches!(origin.as_str(), "role" | "judge")) {
        return Ok(false);
    }
    let Ok(root) = root.canonicalize() else { return Ok(false) };
    let Some(project) = root.ancestors().map(crate::project::Project::open)
        .find(|project| project.has_blueprint() || project.path(".git").exists())
        .filter(crate::project::Project::has_blueprint)
    else { return Ok(false) };
    let path = project.journal_path("blueprint");
    append(&project.root, &path, &json!({
        "schema": SCHEMA, "command": "usage", "brief": "blueprint", "exit": 0,
        "ts": crate::time::now_string(), "usage": usage,
    }), true)
}

/// A missing branch or seal is a known state too. Older journal lines lack this whole object.
pub(crate) fn attempt(
    step: &str,
    git: &crate::judged::GitView,
    entries: &[crate::log::Entry],
) -> Value {
    json!({"step": step, "seal": git.seal_tip, "head": git.head, "after_line": entries.last().map_or(0, |e| e.line)})
}

/// The calls that wrote a line or were refused a step, newest first. A status read or printing a
/// launch prompt between two refused reports is not a new attempt.
fn attempts(journal: &str) -> impl Iterator<Item = Value> + '_ {
    journal
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|j| {
            j["wrote"].is_object()
                || (j["exit"].as_i64() == Some(1)
                    && !matches!(
                        j["refused"].as_str(),
                        Some(
                            "resume-required"
                                | "standing-checks"
                                | "project-gates"
                                | "no-brief"
                                | "one-question"
                                | "parallel-full"
                                | "paths-shared"
                                | "provisional"
                                | "waits-for"
                        )
                    )
                    && !matches!(
                        j["command"].as_str(),
                        Some("next" | "run" | "limits" | "verify" | "metrics" | "color")
                    ))
        })
}

/// Whether the last launch of `role` the journal knows is over: the layer ran it itself (`--run`),
/// and its call ended with it, or a step of that role came after it. A role launched by hand
/// holds no lock and ends only with its report, so until then it may still be at work. A run the
/// layer was stopped in left no line, and what the journal holds before it says the same.
pub(crate) fn launch_ended(path: &Path, role: &str) -> bool {
    if disabled() {
        return false;
    }
    let journal = std::fs::read_to_string(path).unwrap_or_default();
    for j in journal.lines().rev().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        if j["wrote"]["step"] == role {
            return true;
        }
        if j["command"] == "launch" && j["launch"]["role"] == role {
            return j["launch"]["ran"] == true;
        }
    }
    true
}

/// Read past status calls but stop at the first other attempt or recorded decision.
pub(crate) fn tool_outages(path: &Path, role: &str) -> usize {
    let Ok(journal) = std::fs::read_to_string(path) else { return 0 };
    attempts(&journal)
        .take_while(|j| j["command"] == "launch" && j["launch"]["role"] == role
            && launch_failure(j) == "tool-unavailable")
        .take(3)
        .count()
}

/// Why the layer last sent a reviewer's report back and what it lacked, while nothing was
/// written since. A resume that didn't start or another refusal keeps the report out.
pub(crate) fn sent_back(path: &Path) -> Option<(String, Vec<String>)> {
    let journal = std::fs::read_to_string(path).ok()?;
    let refusal = sent_back_line(&journal)?;
    let lacks = refusal["unbacked"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    Some((refusal["refused"].as_str()?.to_owned(), lacks))
}

/// The session of the reviewer whose report the layer sent back, as the run it refused named it:
/// no step was written, so the journal is where it stays (decision 208).
pub(crate) fn sent_back_session(path: &Path) -> Option<String> {
    let journal = std::fs::read_to_string(path).ok()?;
    let session = sent_back_line(&journal)?["launch"]["session"].as_str()?.to_owned();
    crate::launch::valid_session(&session).then_some(session)
}

fn sent_back_line(journal: &str) -> Option<Value> {
    attempts(journal)
        .take_while(|j| !j["wrote"].is_object())
        .find(|j| j["refused"].as_str().is_some_and(|reason| crate::commands::RETURNED_REVIEWS.contains(&reason)))
}

/// The reports of a role the layer refused since a step was last written, newest first, each with
/// why in `refusal` and, where the layer ran the role, its session: no step holds them.
pub(crate) fn refused_reports(path: &Path, role: &str) -> Vec<Value> {
    let Ok(journal) = std::fs::read_to_string(path) else { return vec![] };
    attempts(&journal)
        .take_while(|j| j["wrote"]["event"] != "step")
        .filter(|j| j["refusal"].is_string() && j["attempt"]["step"] == role)
        .collect()
}

/// The last launch of `role` since a step was written, when a time limit or the tool's usage limit
/// stopped it after its session started: what it did is in that session, to resume (decision 369).
pub(crate) fn cut_launch(path: &Path, role: &str) -> Option<Value> {
    let journal = std::fs::read_to_string(path).ok()?;
    let last = attempts(&journal)
        .take_while(|j| j["wrote"]["event"] != "step")
        .find(|j| j["command"] == "launch" && j["launch"]["role"] == role)?;
    (matches!(launch_failure(&last), "timeout" | "tool-unavailable") && last["launch"]["session"].is_string())
        .then_some(last)
}

pub(crate) fn launch_failure(call: &Value) -> &str {
    call["launch_failure"].as_str().or_else(|| call["refused"].as_str()).unwrap_or_default()
}

/// The same refusal twice in a row, at the same refs: the attempt and its reason.
pub(crate) fn repeated_refusal(path: &Path) -> Option<(Value, String)> {
    let journal = std::fs::read_to_string(path).ok()?;
    let mut calls = attempts(&journal);
    let last = calls.next()?;
    let reason = last["refused"].as_str()?;
    let attempt = last.get("attempt")?;
    let before = calls.next()?;
    (before.get("attempt") == Some(attempt) && before["refused"] == reason)
        .then(|| (attempt.clone(), reason.to_owned()))
}

/// Does this invocation still match the log line it wrote? Its content too, where the journal
/// kept its fingerprint: a line edited in place, a gate's result or an approval's `seat`, no
/// longer passes as the one the layer wrote (decision 414).
pub(crate) fn wrote(j: &Value, line: usize, ev: &Value) -> bool {
    let w = &j["wrote"];
    w["line"].as_u64() == Some(line as u64)
        && ev["ts"] == w["ts"]
        && ev["event"] == w["event"]
        && ev.get("step") == w.get("step").filter(|s| !s.is_null())
        && w["sum"].as_str().is_none_or(|sum| sum == fingerprint(ev))
}

/// A fingerprint of an event's content, the same on every machine and in every version: FNV-1a
/// over its JSON as the layer writes it.
pub(crate) fn fingerprint(ev: &Value) -> String {
    let text = serde_json::to_string(ev).unwrap_or_default();
    let sum = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{sum:016x}")
}

/// Before the journal kept the entire waiver, only its recorded arguments can confirm the cap.
pub(crate) fn cap_waiver_args_match(call: &Value, waiver: &Value) -> bool {
    let Some(args) = call["args"].as_array() else { return false };
    let value = |flag| args.windows(2).take_while(|pair| pair[0] != "--")
        .find(|pair| pair[0] == flag).and_then(|pair| pair[1].as_str());
    let to = waiver["to"].as_i64().or_else(|| waiver["to"].as_str()?.parse().ok());
    value("--limit").is_some_and(|limit| waiver["limit"] == limit)
        && value("--to").and_then(|arg| arg.parse::<i64>().ok()).is_some_and(|arg| to == Some(arg))
}

/// The lines of a log that a call of the layer wrote, by its journal: a journal line names the
/// line it wrote, and the log still holds that event there, with the same time and kind.
pub fn lines_written(
    journal: &[Value],
    entries: &[crate::log::Entry],
) -> std::collections::BTreeSet<usize> {
    let mut out = std::collections::BTreeSet::new();
    for j in journal {
        let w = &j["wrote"];
        let Some(n) = w["line"].as_u64().map(|n| n as usize) else {
            continue;
        };
        let Some(ev) = entries.iter().find(|e| e.line == n).and_then(|e| e.event()) else {
            continue;
        };
        if wrote(j, n, ev) {
            out.insert(n);
        }
    }
    out
}

/// Read a journal's lines, those that are JSON objects.
pub fn read(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .filter(|v| v.is_object())
                .map(|mut v| {
                    if v["command"] == "gates" && v["probe"].is_string() {
                        crate::log::rename_key(&mut v, "checks", "gates");
                        if let Some(gates) = v.get_mut("gates").and_then(Value::as_array_mut) {
                            for gate in gates {
                                crate::log::rename_key(gate, "check", "gate");
                            }
                        }
                    }
                    let command = crate::log::str_of(&v, "command").to_string();
                    if let Some(args) = v.get_mut("args").and_then(Value::as_array_mut) {
                        current_flags(&command, args);
                    }
                    v
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the journal shows a reviewer at work on this log: a `launch` of the review that went
/// through and that the layer didn't answer itself, or a review reported, taken or refused. The
/// log alone doesn't say it when the layer refused the reviewer's report for its shape.
pub fn reviewer_launched(path: &Path) -> bool {
    // The role is the argument after the log's id: a change may itself be called `review`.
    let of_review = |e: &Value| {
        let args = e["args"].as_array().map(Vec::as_slice).unwrap_or_default();
        let id = args.iter().position(|a| *a == e["brief"]);
        id.and_then(|at| args.get(at + 1)).is_some_and(|role| role == "review")
    };
    read(path).iter().filter(|e| of_review(e)).any(|e| {
        e["command"] == "report" || (e["command"] == "launch" && e["refused"].is_null() && e["by"] != "layer")
    })
}

#[cfg(test)]
mod tests {
    /// An edit in place of a logged line keeps its time, kind and step, but not its content.
    #[test]
    fn a_line_edited_in_place_is_no_longer_the_one_written() {
        let ev = serde_json::json!({"ts": "t", "event": "step", "step": "gates", "passed": false});
        let receipt = serde_json::json!({"wrote": {"line": 3, "ts": "t", "event": "step", "step": "gates", "sum": super::fingerprint(&ev)}});
        assert!(super::wrote(&receipt, 3, &ev));
        let forged = serde_json::json!({"ts": "t", "event": "step", "step": "gates", "passed": true});
        assert!(!super::wrote(&receipt, 3, &forged));
        let old = serde_json::json!({"wrote": {"line": 3, "ts": "t", "event": "step", "step": "gates"}});
        assert!(super::wrote(&old, 3, &forged), "an older journal keeps its former check");
    }

    use super::*;

    #[test]
    fn keeps_ids_and_hides_text() {
        let a: Vec<String> = [
            "ask",
            "empty-cart",
            "--of",
            "brief",
            "Approve it?",
            "--who",
            "Person",
            "gdd/briefs/x.md",
            "3f2a1c9",
            "sk-abcdefghijklmnopqrstuvwxyz0123",
            "--why=because",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            sanitize(&a, &["--who"]),
            vec![
                "ask",
                "empty-cart",
                "--of",
                "brief",
                "<text>",
                "--who",
                "<text>",
                "gdd/briefs/x.md",
                "3f2a1c9",
                "<text>",
                "--why=<text>"
            ]
        );
    }
}
