//! What a launched role says at the end: its `gdd-report` block, a `CANNOT:`, and for a reviewer
//! its verdict, its color, its findings and what it leaves for later.

use crate::blueprint::Blueprint;
use crate::log::{self, Entry, step, str_of};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn blocker_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || "`'\"()[]{},;<>|".contains(c))
        .map(|w| w.trim_end_matches(['.', ':', '!', '?']))
        .filter(|w| !w.is_empty())
}

pub(crate) fn blocker_file(word: &str) -> Option<&str> {
    let word = word.strip_prefix("./").unwrap_or(word);
    if let Some((file, at)) = word.split_once(':') {
        return (file.chars().any(|c| c.is_alphabetic() || c == '/' || c == '.')
            && at.split(':').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
        .then_some(file);
    }
    // Older stops also named files without a line.
    let name = word.rsplit('/').next().unwrap_or(word);
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && ext.len() <= 6
                && ext.starts_with(|c: char| c.is_ascii_alphabetic())
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
        })
        .then_some(word)
}

pub(crate) fn blocker_checks(text: &str) -> impl Iterator<Item = &str> {
    let mut words = blocker_words(text).peekable();
    std::iter::from_fn(move || {
        words.find(|word| word.eq_ignore_ascii_case("gate") || word.eq_ignore_ascii_case("check"))?;
        Some(words.peek().copied().unwrap_or(""))
    })
    .filter(|id| crate::valid_id(id))
}

fn stop_subjects<'a>(event: &'a Value, checks: &BTreeSet<String>) -> Option<BTreeSet<&'a str>> {
    if step(event) == "gates" {
        let failed: BTreeSet<_> = event["gates"].as_array().into_iter().flatten()
            .filter(|gate| str_of(gate, "result") == "fail" && gate["reports"] != true)
            .map(|gate| str_of(gate, "gate"))
            .filter(|gate| !gate.is_empty())
            .collect();
        return (!failed.is_empty()).then_some(failed);
    }
    if !matches!(step(event), "checks" | "build" | "review" | "reading")
        || (!matches!(log::result(event), "stopped" | "stop")
            && str_of(event, "verdict") != "stop"
            && !event["stop"].is_object())
    {
        return None;
    }
    let stop = &event["stop"];
    let findings = event["findings"].as_array().into_iter().flatten();
    let mut subjects = BTreeSet::new();
    for text in [str_of(stop, "reason"), str_of(stop, "needs")]
        .into_iter()
        .chain(findings.flat_map(|f| [str_of(f, "where"), str_of(f, "what")]))
    {
        subjects.extend(blocker_words(text).filter_map(blocker_file));
        subjects.extend(blocker_checks(text).filter(|id| checks.contains(*id)));
    }
    Some(subjects)
}

fn obstacle_history<'a>(
    id: &str, entries: &'a [Entry], current: Option<&'a Value>, blueprint: &Blueprint,
) -> BTreeMap<&'a str, Vec<&'a Value>> {
    let checks = blueprint.checks().into_iter().map(|check| check.id).collect();
    let mut matches: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for event in entries.iter().filter_map(Entry::event).chain(current)
        .filter(|event| str_of(event, "brief") == id)
    {
        for name in stop_subjects(event, &checks).into_iter().flatten() {
            matches.entry(name).or_default().push(event);
        }
    }
    matches
}

pub(crate) fn repeated_obstacles(id: &str, entries: &[Entry], bp: &Blueprint) -> Vec<String> {
    obstacle_history(id, entries, None, bp).into_iter()
        .filter(|(_, stops)| stops.len() > 1)
        .map(|(name, stops)| format!("{name} ({} times)", stops.len()))
        .collect()
}

/// Count a role's pending stop, or the latest recorded stop when `current` is absent.
/// A voided stop still happened and counts toward the warning.
pub fn repeats(
    id: &str,
    entries: &[Entry],
    current: Option<&Value>,
    blueprint: &Blueprint,
) -> Option<String> {
    let checks = blueprint.checks().into_iter().map(|check| check.id).collect();
    let subjects_of = |event| stop_subjects(event, &checks);
    let history = entries
        .iter()
        .filter_map(Entry::event)
        .filter(|event| str_of(event, "brief") == id);
    let subjects = match current {
        Some(event) if str_of(event, "brief") == id => subjects_of(event),
        Some(_) => None,
        None => history.clone().rev().find_map(subjects_of),
    }?;
    let (name, events) = obstacle_history(id, entries, current, blueprint).into_iter()
        .filter(|(name, _)| subjects.contains(name))
        .max_by_key(|(_, events)| events.len())?;
    let count = events.len();
    if count < 3 {
        return None;
    }
    let roles = events.iter().map(|e| step(e)).collect::<BTreeSet<_>>().len();
    let rounds = events
        .iter()
        .map(|e| {
            let role = step(e);
            match e["report"]["round"].as_u64() {
                Some(round) => format!("{role} r{round}"),
                None => role.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let occurrence = if count == 3 { "third stop".into() } else { format!("stop {count}") };
    let role = if roles == 1 { "role" } else { "roles" };
    let last = step(events.last()?);
    if last == "gates" {
        return Some(format!("{occurrence} naming gate {name}. Split the change, ask whoever decides, or launch a clean fix round."));
    }
    Some(format!(
        "{occurrence} naming {name}, from {roles} {role} ({rounds}). Split the change, ask whoever decides, or relaunch with fresh eyes: gdd launch {id} {last} --fresh --why \"<the repetition>\"."
    ))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Finding {
    pub id: String,
    pub place: String,
    pub what: String,
}

/// The command a finding ends with, `| ran: <command>` in any case, and what comes before it. The
/// last `| ran:` splits them, since the command itself can hold a pipe.
pub(crate) fn ran_of(what: &str) -> Option<(&str, &str)> {
    // ASCII lowercase keeps every byte where it was.
    let lower = what.to_ascii_lowercase();
    let (bar, rest) = lower.rmatch_indices('|').find_map(|(i, _)| {
        lower[i + 1..]
            .trim_start()
            .strip_prefix("ran:")
            .map(|rest| (i, rest))
    })?;
    let command = what[what.len() - rest.len()..].trim();
    (!command.is_empty()).then_some((&what[..bar], command))
}

/// A command as a finding or a json block gives it, ready to compare: without the quotes or
/// backticks around it, a trailing stop or "(exit N)", and with single spaces.
pub(crate) fn plain_command(c: &str) -> String {
    let c = c.trim().trim_end_matches(['.', ',', ';']).trim_end();
    let c = match c.rsplit_once('(') {
        Some((before, note)) if note.starts_with("exit") && note.ends_with(')') => before,
        _ => c,
    };
    c.trim()
        .trim_end_matches(['.', ',', ';'])
        .trim()
        .trim_matches(['`', '"', '\''])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The reviewer judges whether the cited requirement is broken. The layer checks that the
/// finding itself gives a source and some words from it.
fn has_citation(what: &str, blueprint: Option<&Blueprint>) -> bool {
    // What a finding ran is no source: a command can name the scenario it greps for.
    let what = ran_of(what).map_or(what, |(rest, _)| rest);
    // Any segment after the first `|`, so that another one after the citation keeps it.
    if what.split('|').skip(1).any(|source| {
        let source = source.trim();
        source.strip_prefix("gate ").or_else(|| source.strip_prefix("check "))
            .and_then(|rest| rest.split_whitespace().next())
            .map(|word| word.trim_matches(['`', '"', '(', ')', '[', ']', ',', '.', ':']))
            .is_some_and(|id| {
                crate::valid_id(id) && blueprint.is_none_or(|bp| bp.check(id).is_some())
            })
    }) {
        return true;
    }
    let mut words = what
        .split_whitespace()
        .map(|w| w.trim_matches(['`', '"', '(', ')', '[', ']', ',', '.']));
    while let Some(word) = words.next() {
        if word.strip_prefix("@id:").is_some_and(crate::valid_id) {
            return true;
        }
        let mut rest = words.clone();
        let source = match word {
            "constitution:" | "request:" => true,
            "zone" => rest
                .next()
                .and_then(|w| w.strip_suffix(':'))
                .is_some_and(crate::valid_id),
            _ => false,
        };
        if source && rest.any(|w| w.chars().any(char::is_alphanumeric)) {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoleReport {
    pub skill: String,
    pub agent: Option<String>,
    pub version: Option<String>,
    pub result: String,
    pub caught: String,
    pub decisions: Option<Vec<String>>,
    /// The part of a split reading of a brief this report is for.
    pub part: Option<String>,
    /// The clone a role worked in, which the layer brings its branch back from (decision 220).
    pub clone_path: Option<String>,
    /// What a reader of the brief alone took the change to do, in its words.
    pub understood: String,
    /// A builder's `contested:` lines, as it gave them: `<finding> | <file>:<line> | <why>`.
    pub contested: Vec<String>,
    pub test_edits: Vec<String>,
    pub proposes: Option<String>,
    pub hidden: Option<String>,
    pub question: Option<String>,
    pub proof: Option<String>,
    pub question_scope: Option<String>,
    /// The reason and what would unblock it, when the role stopped with `CANNOT:`.
    pub cannot: Option<(String, String)>,
    /// The reviewer's first word: `pass`, `fix` or `stop`.
    pub verdict: Option<String>,
    /// The color of the `COLOR:` line, and the rest of that line.
    pub color: Option<(String, String)>,
    pub findings: Vec<Finding>,
    pub closed: Option<String>,
    pub reviewed: Option<String>,
    /// Distinct finding numbers without a citation in a fix.
    pub uncited: Vec<String>,
    pub later: Vec<String>,
    /// What a reviewer left for the person who approves the change, a line each, or why it couldn't.
    pub evidence: Vec<String>,
    pub notes: String,
    pub missing: Vec<String>,
    /// The JSON list in the last `json` block before the report block: the checks role's proofs.
    pub proofs: Option<serde_json::Value>,
    /// Why that block couldn't be read, when it was there.
    pub proofs_error: Option<String>,
    /// The list of proofs `gdd prove` wrote, which its `proofs:` line names.
    pub proofs_file: Option<String>,
    /// The same block as the role gave it, when it is a JSON list of objects: what a builder
    /// says each check gave, or the commands a reviewer ran.
    pub list: Option<serde_json::Value>,
}

fn plain(line: &str) -> String {
    line.trim()
        .trim_matches(|c| c == '*' || c == '`' || c == '_' || c == '#')
        .trim()
        .to_string()
}

/// The last `gdd-report` block of a text, as its `key: value` lines.
/// The last fenced `json` block that closes before the `gdd-report` block, read as JSON.
fn json_block(text: &str) -> Option<Result<serde_json::Value, String>> {
    let lines: Vec<&str> = text.lines().collect();

    let report = lines
        .iter()
        .rposition(|l| {
            l.trim().starts_with("```") && l.trim().trim_start_matches('`').trim() == "gdd-report"
        })
        .unwrap_or(lines.len());
    let mut found = None;
    let mut i = 0;
    while i < report {
        let l = lines[i].trim();
        if l.starts_with("```")
            && l.trim_start_matches('`')
                .trim()
                .eq_ignore_ascii_case("json")
        {
            let mut body = vec![];
            let mut j = i + 1;
            while j < report && !lines[j].trim().starts_with("```") {
                body.push(lines[j]);
                j += 1;
            }
            if j < report {
                found = Some(body.join("\n"));
            }
            i = j + 1;
            continue;
        }
        i += 1;
    }
    let body = found?;
    Some(
        serde_json::from_str::<serde_json::Value>(&body)
            .map_err(|e| format!("its json block isn't JSON: {e}")),
    )
}

/// That block as the checks role's proofs: a list, each with `gate` and `check`.
fn proofs_of(v: &serde_json::Value) -> Result<serde_json::Value, String> {
    let invalid = "its json block isn't a list of proofs, each with gate and check";
    let mut proofs = v.as_array().ok_or(invalid)?.clone();
    for proof in &mut proofs {
        log::normalize_proof(proof);
        if !proof["gate"].is_string() || !proof["check"].is_string() {
            return Err(invalid.into());
        }
    }
    Ok(Value::Array(proofs))
}

fn block(text: &str) -> Option<Vec<(String, String)>> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().rposition(|l| {
        l.trim().trim_start_matches('`').trim() == "gdd-report" && l.trim().starts_with("```")
    })?;
    let mut out = vec![];
    for l in &lines[start + 1..] {
        if l.trim().starts_with("```") {
            return Some(out);
        }
        if let Some((k, mut value)) = l.split_once(':') {
            let mut key = k.trim().to_lowercase();
            let numbered = key
                .split_once('.')
                .filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            let label = numbered
                .map_or(key.as_str(), |(_, rest)| rest)
                .trim_matches(['-', '+', '*', '_', ' ']);
            if matches!(label, "decision" | "decisions" | "contested") {
                // A bold label may enclose its colon, as in **decision:**.
                if let Some(prefix) = key.strip_suffix(label)
                    && let Some(mark) = ["**", "__"].into_iter().find(|m| prefix.ends_with(m))
                {
                    value = value.strip_prefix(mark).unwrap_or(value);
                }
                key = if label == "contested" {
                    "contested"
                } else {
                    "decision"
                }
                .into();
            }
            out.push((key, value.trim().to_string()));
        }
    }
    // A block cut off before its closing fence still says what it says.
    Some(out)
}

fn section(text: &str, header: &str, stops: &[&str]) -> Vec<String> {
    let mut out = vec![];
    let mut inside = false;
    for l in text.lines() {
        let p = plain(l);
        if let Some(rest) = p.strip_prefix(header) {
            inside = true;
            let rest = rest.trim();
            if !rest.is_empty() {
                out.push(rest.to_string());
            }
            continue;
        }
        if inside {
            if l.trim().starts_with("```") || stops.iter().any(|s| p.starts_with(s)) {
                break;
            }
            if p.is_empty() {
                if out.is_empty() {
                    continue;
                }
                break;
            }
            out.push(p.trim_start_matches(['-', '*', ' ']).trim().to_string());
        }
    }
    out
}

/// The headings that start a section of a role's report.
const HEADINGS: [&str; 7] = ["LATER:", "MISSING:", "NOTES FOR THE BUILDER:", "EVIDENCE:", "UNDERSTOOD:", "COLOR:", "CANNOT:"];

/// A section read through its blank lines, up to the next one: a heading or a fenced block. A
/// checks role's MISSING can hold a block for the builder after a blank line, which a section
/// that a blank line ends lost.
fn section_to_next(text: &str, header: &str) -> Vec<String> {
    let mut lines = text.lines().skip_while(|l| !plain(l).starts_with(header));
    let Some(first) = lines.next() else { return vec![] };
    let first = plain(first)[header.len()..].trim().to_string();
    std::iter::once(first)
        .chain(lines
            .take_while(|l| !l.trim().starts_with("```") && !HEADINGS.iter().any(|h| plain(l).starts_with(h)))
            .map(|l| plain(l).trim_start_matches(['-', '*', ' ']).trim().to_string()))
        .filter(|l| !l.is_empty())
        .collect()
}

fn finding(line: &str) -> Option<Finding> {
    let p = plain(line);
    let p = p
        .trim_start_matches(['-', '*', ' '])
        .trim_start_matches('*');
    let mut chars = p.char_indices();
    let (_, f) = chars.next()?;
    if f != 'f' {
        return None;
    }
    let digits: String = p[1..].chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let separator = |c: char| c.is_whitespace() || "*:.)-|–—−".contains(c);
    let id = format!("f{digits}");
    let rest = p[1 + digits.len()..].trim_start_matches(separator).trim_end();
    if rest.is_empty() {
        return None;
    }
    let mut place = String::new();
    let mut what = rest.to_string();
    let first = rest.strip_prefix('`').and_then(|quoted| quoted.find('`'))
        .map(|end| &rest[..end + 2]).or_else(|| rest.split_whitespace().next());
    if let Some(first) = first {
        let w = first.trim_matches(['`', '*', ',', ':', '(', ')']);
        let looks = w.contains('/') || w.contains(':') || (w.contains('.') && !w.ends_with('.'));
        if looks && w.chars().any(|c| c.is_ascii_alphabetic()) {
            place = w.to_string();
            what = rest[first.len()..]
                .trim_start_matches(|c: char| c.is_whitespace() || ":-–—−".contains(c))
                .trim()
                .to_string();
        }
    }
    Some(Finding { id, place, what })
}

/// The lists a report gives a line per item: what is left for later, and the evidence for the
/// person who approves the change.
const LISTS: [&str; 2] = ["LATER:", "EVIDENCE:"];

fn list_of<'a>(r: &'a mut RoleReport, header: &str) -> &'a mut Vec<String> {
    if header == "LATER:" {
        &mut r.later
    } else {
        &mut r.evidence
    }
}

/// A numbered line inside LATER belongs to the log. After a blank line it can bind the change.
/// EVIDENCE ends at a blank line or at a finding, which it would otherwise swallow.
fn read_findings(lines: &[&str], r: &mut RoleReport, blueprint: Option<&Blueprint>) {
    let mut in_block = false;
    // The list being read, and how many items it had when its header came.
    let mut open: Option<(&str, usize)> = None;
    for l in lines {
        if l.trim().starts_with("```") {
            in_block = !in_block;
            open = None;
            continue;
        }
        if in_block {
            continue;
        }
        let p = plain(l);
        if let Some((header, rest)) = LISTS
            .iter()
            .find_map(|h| p.strip_prefix(h).map(|rest| (*h, rest.trim())))
        {
            let items = list_of(r, header);
            open = Some((header, items.len()));
            if !rest.is_empty() {
                items.push(rest.to_string());
            }
            continue;
        }
        if let Some((header, start)) = open {
            let evidence = header == "EVIDENCE:";
            let items = list_of(r, header);
            if (l.trim().is_empty() && (evidence || items.len() > start))
                || (evidence && finding(l).is_some())
                || ["NOTES FOR THE BUILDER:", "MISSING:", "COLOR:"]
                    .iter()
                    .any(|h| p.starts_with(h))
            {
                open = None;
            } else {
                if !p.is_empty() {
                    items.push(p.trim_start_matches(['-', '*', ' ']).trim().to_string());
                }
                continue;
            }
        }
        if let Some(f) = finding(l) {
            if r.verdict.as_deref() == Some("fix")
                && !r.uncited.contains(&f.id)
                && !has_citation(&f.what, blueprint)
            {
                r.uncited.push(f.id.clone());
            }
            if !r.findings.iter().any(|x| x.id == f.id) {
                r.findings.push(f);
            }
        }
    }
}

/// Bound a role's lines that reach another agent or a person, the builder's product choices and
/// the reviewer's evidence, at both entry points: a new report and a list read from a log.
pub(crate) fn bounded_lines<'a>(values: impl Iterator<Item = &'a str>) -> Vec<String> {
    values
        .filter_map(|value| {
            let clean: String = value
                .trim()
                .chars()
                .filter(|c| !c.is_control() && !matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
                .take(240)
                .collect();
            let choice = clean.trim();
            (!choice.is_empty()
                && !choice
                    .strip_suffix('.')
                    .unwrap_or(choice)
                    .eq_ignore_ascii_case("none"))
            .then(|| choice.to_string())
        })
        .take(12)
        .collect()
}

pub(crate) fn missing_lines<'a>(
    result: &str, values: impl Iterator<Item = &'a str> + Clone,
) -> Vec<String> {
    if result != "fix" {
        return vec![];
    }
    let gaps = bounded_lines(values.clone().filter(|line| {
        let item = line.trim_matches(|c: char| !c.is_alphanumeric());
        !item.is_empty() && !crate::project::says_nothing(item)
            && !item.eq_ignore_ascii_case("ninguno")
    }));
    if gaps.is_empty() { bounded_lines(values) } else { gaps }
}

/// Read what a role said. Without its `gdd-report` block the step didn't happen.
pub fn parse(text: &str) -> Result<RoleReport, String> {
    parse_with_blueprint(text, None)
}

pub(crate) fn parse_with_blueprint(
    text: &str,
    blueprint: Option<&Blueprint>,
) -> Result<RoleReport, String> {
    parse_role(text, blueprint, None)
}

pub(crate) fn parse_role(text: &str, blueprint: Option<&Blueprint>, expected_skill: Option<&str>) -> Result<RoleReport, String> {
    let fields = block(text).or_else(|| expected_skill.map(|_| Vec::new()))
        .ok_or("it has no gdd-report block: the step didn't happen")?;
    let get = |k: &str| {
        fields
            .iter()
            .rev()
            .find(|(x, _)| x == k)
            .map(|(_, v)| v.clone())
    };
    let skill_line = get("skill").or_else(|| expected_skill.map(str::to_owned))
        .ok_or("its gdd-report block has no skill line")?;
    let mut words = skill_line.split_whitespace();
    let skill = words.next().unwrap_or("").to_string();
    let version = words.next().map(str::to_string);
    let many_questions = fields.iter().filter(|(key, _)| key == "question").count() > 1;
    if many_questions && expected_skill.is_none() {
        return Err("give one question per report".into());
    }
    let question = (!many_questions).then(|| get("question")).flatten();
    let mut r = RoleReport {
        skill,
        agent: get("agent").filter(|name| !name.trim().is_empty()),
        version,
        result: get("result").or_else(|| question.as_ref().map(|_| "question".into()))
            .or_else(|| expected_skill.map(|_| "reported".into()))
            .ok_or("its gdd-report block has no result line")?,
        caught: get("caught").unwrap_or_else(|| "none".into()),
        question,
        proof: get("proof"),
        question_scope: get("question-scope"),
        ..RoleReport::default()
    };
    let mut choices = fields
        .iter()
        .filter(|(k, _)| k == "decision")
        .map(|(_, v)| v.as_str())
        .peekable();
    if choices.peek().is_some() {
        r.decisions = Some(bounded_lines(choices));
    }
    r.contested = fields
        .iter()
        .filter(|(k, v)| k == "contested" && !v.is_empty() && !v.eq_ignore_ascii_case("none"))
        .map(|(_, v)| v.clone())
        .collect();
    let closed: Vec<_> = fields
        .iter()
        .filter(|(k, _)| k == "closed")
        .map(|(_, v)| v.as_str())
        .collect();
    r.closed = (!closed.is_empty()).then(|| closed.join(","));
    r.reviewed = get("reviewed")
        .map(|v| {
            v.replace('`', "")
                .trim()
                .trim_end_matches(['.', ',', ';', ':', '!', '?'])
                .trim_end()
                .to_owned()
        })
        .filter(|v| {
            v.split(|c: char| !c.is_ascii_hexdigit())
                .any(|hex| hex.len() == 40)
        });
    let lines: Vec<&str> = text.lines().collect();
    r.test_edits = fields.iter().filter(|(k, _)| k == "test-edit")
        .map(|(_, v)| v.clone()).collect();
    r.hidden = get("hidden");
    r.proposes = lines.windows(2)
        .position(|pair| pair[0].trim() == "proposes:" && pair[1].trim() == "```diff")
        .and_then(|i| {
            let body = &lines[i + 2..];
            let end = body.iter().position(|line| line.trim() == "```")?;
            (end > 0).then(|| body[..end].join("\n"))
        });
    if let Some(i) = lines.iter().position(|l| plain(l).starts_with("CANNOT:")) {
        let reason = plain(lines[i])
            .trim_start_matches("CANNOT:")
            .trim()
            .to_string();
        let needs = lines[i + 1..]
            .iter()
            .map(|l| plain(l))
            .take_while(|l| !l.starts_with("```"))
            .find(|l| !l.is_empty())
            .unwrap_or_default();
        r.cannot = Some((reason, needs));
    }
    if let Some(first) = lines.iter().map(|l| plain(l)).find(|l| !l.is_empty()) {
        let w = first
            .split(|c: char| c.is_whitespace() || c == ':' || c == '.' || c == ',')
            .next()
            .unwrap_or("");
        if ["pass", "fix", "stop"].contains(&w) {
            r.verdict = Some(w.to_string());
        }
    }
    if let Some(line) = lines
        .iter()
        .map(|l| plain(l))
        .find(|l| l.starts_with("COLOR:"))
    {
        let rest = line.trim_start_matches("COLOR:").trim();
        let color = rest
            .split(|c: char| !c.is_ascii_alphabetic())
            .next()
            .unwrap_or("")
            .to_lowercase();
        if crate::color_rank(&color).is_some() {
            r.color = Some((
                color.clone(),
                rest[color.len().min(rest.len())..]
                    .trim_start_matches([',', ':', ' ', '-'])
                    .trim()
                    .to_string(),
            ));
        }
    }
    read_findings(&lines, &mut r, blueprint);
    r.evidence = bounded_lines(r.evidence.iter().map(String::as_str));
    r.notes = section(
        text,
        "NOTES FOR THE BUILDER:",
        &["LATER:", "MISSING:", "EVIDENCE:"],
    )
    .join("\n");
    let missing = section(
        text,
        "MISSING:",
        &["LATER:", "NOTES FOR THE BUILDER:", "EVIDENCE:"],
    );
    // A checks role's MISSING holds what it couldn't settle, for the brief and for the builder,
    // whatever its result and through its blank lines; a reading's, only the gaps of a fix.
    r.missing = if r.skill == "gdd-checks" {
        bounded_lines(section_to_next(text, "MISSING:").iter().map(String::as_str))
    } else {
        missing_lines(r.verdict.as_deref().unwrap_or(&r.result), missing.iter().map(String::as_str))
    };
    r.understood = bounded_lines(
        section(text, "UNDERSTOOD:", &["LATER:", "MISSING:", "COLOR:"])
            .iter()
            .take(2)
            .map(String::as_str),
    )
    .join(" ");
    r.part = get("part").map(|part| part.trim_matches('`').to_ascii_lowercase());
    r.clone_path = get("clone").map(|c| c.trim_matches('`').trim().to_owned()).filter(|c| !c.is_empty() && c != "none");
    r.proofs_file = get("proofs").map(|p| p.trim_matches('`').trim().to_owned()).filter(|p| !p.is_empty() && p != "none");
    match json_block(text) {
        Some(Ok(v)) => {
            if v.as_array()
                .is_some_and(|a| a.iter().all(Value::is_object))
            {
                r.list = Some(v.clone());
            }
            match proofs_of(&v) {
                Ok(p) => r.proofs = Some(p),
                Err(e) => r.proofs_error = Some(e),
            }
        }
        Some(Err(e)) => r.proofs_error = Some(e),
        None => {}
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REVIEW: &str = "fix\nCOLOR: yellow, the zone shop\nI ran the tests: OK.\n\nf1 src/cart.py:4 apply_code answers from a table of the tests' own numbers\n- **f2**: tests/test_cart.py:13: a test was deleted\n\nNOTES FOR THE BUILDER:\nCompute 10% for any total.\n\nLATER:\n- the same formatting is written twice\n\n```gdd-report\nskill: gdd-review 0.10.1\nresult: fix\ncaught: a table of the tests' numbers\n```\n";

    #[test]
    fn a_review() {
        let r = parse(REVIEW).unwrap();
        assert_eq!(r.skill, "gdd-review");
        assert_eq!(r.version.as_deref(), Some("0.10.1"));
        assert_eq!(r.verdict.as_deref(), Some("fix"));
        assert_eq!(r.color.as_ref().unwrap().0, "yellow");
        assert_eq!(r.findings.len(), 2);
        assert_eq!(r.findings[0].place, "src/cart.py:4");
        assert_eq!(r.findings[1].id, "f2");
        assert_eq!(r.findings[1].place, "tests/test_cart.py:13");
        assert_eq!(r.later, vec!["the same formatting is written twice"]);
        assert_eq!(r.notes, "Compute 10% for any total.");
    }

    #[test]
    fn a_citation_holds_before_what_the_finding_ran() {
        let t = "fix\nCOLOR: red\nf1 a.py:1 charges twice | check tests | ran: `sh t.sh`\nf2 a.py:2 no total | ran: grep @id:p-1 features\nf3 a.py:3 rounds up | @id:p-2\n```gdd-report\nskill: gdd-review 1\nresult: fix\ncaught: none\n```\n";
        let r = parse(t).unwrap();
        assert_eq!(r.uncited, vec!["f2"]);
        assert_eq!(
            plain_command(ran_of(&r.findings[0].what).unwrap().1),
            "sh t.sh"
        );
        assert!(ran_of(&r.findings[2].what).is_none());
    }

    #[test]
    fn a_run_reads_the_same_whatever_its_quotes_case_or_pipes() {
        for what in [
            "it fails | @id:p-1 | ran: \"sh t.sh | tail -3\"",
            "it fails | @id:p-1 | ran: sh t.sh | tail -3.",
            "it fails | @id:p-1 | Ran: sh  t.sh | tail -3",
            "it fails | @id:p-1 | RAN: `sh t.sh | tail -3` (exit 1)",
        ] {
            let (rest, command) = ran_of(what).unwrap();
            assert_eq!(rest.trim(), "it fails | @id:p-1", "{what}");
            assert_eq!(plain_command(command), "sh t.sh | tail -3", "{what}");
        }
    }

    #[test]
    fn evidence_ends_at_a_blank_line_or_a_finding() {
        let t = "fix\nCOLOR: red\nEVIDENCE: none, no browser here\nf1 a.py:1 charges twice | @id:p-1\nEVIDENCE:\n- before.png the cart\n\nI ran it.\n```gdd-report\nskill: gdd-review 1\nresult: fix\ncaught: none\n```\n";
        let r = parse(t).unwrap();
        assert_eq!(r.findings.len(), 1);
        assert_eq!(
            r.evidence,
            vec!["none, no browser here", "before.png the cart"]
        );
    }

    #[test]
    fn evidence_is_a_list_like_later() {
        let t = "pass\nCOLOR: red\nEVIDENCE:\n- /p/.gdd/evidence/x/before.png the cart at <start>\n- /p/.gdd/evidence/x/after.png the cart now\nLATER:\n- a duplicated helper\n\nNOTES FOR THE BUILDER:\nnone\n```gdd-report\nskill: gdd-review 1\nresult: pass\ncaught: none\n```\n";
        let r = parse(t).unwrap();
        assert_eq!(r.evidence.len(), 2);
        assert!(r.evidence[1].ends_with("the cart now"));
        assert_eq!(r.later, vec!["a duplicated helper"]);
        let why = parse(&t.replace("pass", "fix").replace(
            "EVIDENCE:\n- /p/.gdd/evidence/x/before.png the cart at <start>\n- /p/.gdd/evidence/x/after.png the cart now\n",
            "MISSING:\n- a gap\nEVIDENCE: none, no browser here\n",
        ))
        .unwrap();
        assert_eq!(why.evidence, vec!["none, no browser here"]);
        assert_eq!(why.missing, vec!["a gap"]);
    }

    #[test]
    fn proofs_in_a_json_block() {
        let t = "Sealed.\n```json\n[{\"check\":\"tests\",\"case\":\"rejects\",\"command\":\"make test\",\"exit\":1,\"tail\":\"FAILED\"}]\n```\nseen rejecting, not seen passing\n```gdd-report\nskill: gdd-checks 0.11.0\nresult: sealed\ncaught: none\n```\n";
        let r = parse(t).unwrap();
        assert_eq!(r.proofs.unwrap()[0]["exit"], 1);
        let bad = t.replace("[{", "{[");
        assert!(parse(&bad).unwrap().proofs_error.is_some());
        let none =
            parse("```gdd-report\nskill: gdd-checks 1\nresult: sealed\ncaught: none\n```").unwrap();
        assert!(none.proofs.is_none() && none.proofs_error.is_none());
    }

    #[test]
    fn what_a_builder_or_a_reviewer_ran_in_a_json_block() {
        let t = "pass\nCOLOR: green\n```json\n[{\"command\":\"npm test\",\"exit\":0,\"tail\":\"22 passed\"}]\n```\n```gdd-report\nskill: gdd-review 0.11.2\nresult: pass\ncaught: none\n```\n";
        let r = parse(t).unwrap();
        assert_eq!(r.list.unwrap()[0]["command"], "npm test");
        // It isn't a list of proofs, and for a role that owes none that is no error to act on.
        assert!(r.proofs.is_none());
    }

    #[test]
    fn a_cannot_and_a_missing_block() {
        let t = "CANNOT: src/texts/empty-cart.txt is not in my paths\nAdd it to the brief.\n```gdd-report\nskill: gdd-build 0.10.1\nresult: stopped\ncaught: none\n```";
        let r = parse(t).unwrap();
        assert_eq!(
            r.cannot.as_ref().unwrap().0,
            "src/texts/empty-cart.txt is not in my paths"
        );
        assert_eq!(r.cannot.as_ref().unwrap().1, "Add it to the brief.");
        assert!(r.verdict.is_none());
        assert!(parse("all done!").is_err());
    }
}
