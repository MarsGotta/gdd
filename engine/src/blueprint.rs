//! Read the three plan files or the YAML front matter of a Markdown blueprint.
//! Internal names like `Check` and `color_checks` still refer to gates.

use serde_json::Value;
use serde_saphyr::granit_parser::{Event, Parser, Span, StructureStyle};
use std::ops::Range;

#[derive(Debug, Clone)]
pub struct Blueprint {
    pub front: Value,
    pub body: String,
    pub(crate) split_zones: Option<Vec<Zone>>,
    pub(crate) default_protection: bool,
}

pub(crate) const MARKDOWN: &str = "gdd/blueprint.md";
pub(crate) const PLAN_FILES: [&str; 3] = ["gdd/gates.yaml", "gdd/protected", "gdd/trust.feature"];
pub(crate) const CODEOWNERS: &str = ".github/CODEOWNERS";
pub(crate) const PLAN_CONFLICT: &str = "both gdd/blueprint.md and gdd/gates.yaml exist";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Scope {
    Form,
    Piece,
    Together,
    Whole,
}

impl Scope {
    fn parse(value: &Value) -> Option<Self> {
        Some(match value.as_str()? {
            "form" => Self::Form,
            "piece" => Self::Piece,
            "together" => Self::Together,
            "whole" => Self::Whole,
            _ => return None,
        })
    }

    fn list(value: &Value) -> Option<Vec<Self>> {
        if let Some(items) = value.as_array().filter(|items| !items.is_empty()) {
            items.iter().map(Self::parse).collect()
        } else {
            Some(vec![Self::parse(value)?])
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub id: String,
    /// `machine`, `reviewer` or `person`.
    pub kind: String,
    pub(crate) scope: Vec<Scope>,
    pub(crate) why: Option<String>,
    pub command: Option<String>,
    pub run_whole: Option<String>,
    /// `touch`, `schedule` or `after-ship`.
    pub on: Vec<String>,
    pub after: Vec<String>,
    /// `each round` or `before review`; a check without `runs` runs each round.
    pub runs: String,
    /// What the gate looks at, read from `looks_at` or the older `when`.
    pub when: Vec<String>,
    pub checks_each_change: bool,
    /// Who a failure goes back to: `build`, the builder, or `checks`, whoever wrote the change's
    /// checks, as with a check of planted faults whose survivor is a test too weak (decision 142).
    pub fails_to: String,
    /// `blocks`, the default, or `reports`: it runs and its result is written, and a failure
    /// stops nothing, except on red (decision 145).
    pub state: String,
    /// The seconds it may run before the layer stops it, with everything it started.
    pub timeout: u64,
    /// Literal strings that make it fail when its output holds one, whatever its exit: how a
    /// project says that `Ran 0 tests` is no pass. Its `passes` is words for people.
    pub fails_on: Vec<String>,
    pub custom_failure_ids: bool,
    pub junit: Option<String>,
}

/// The seconds a check may run when it gives no `timeout` of its own: an hour. Nothing is left
/// going round, and a check that waits on the network would hold the gates for ever.
pub const CHECK_TIMEOUT: u64 = 3600;

/// A check's `fails_on` as the layer reads it: a list of strings with something in each.
fn fails_on_of(check: &Value) -> Option<Vec<String>> {
    let strings = check["fails_on"].as_array()?.iter().map(|v| v.as_str().map(str::to_string));
    strings.collect::<Option<Vec<_>>>().filter(|all| all.iter().all(|one| !one.trim().is_empty()))
}

/// The longest a check may be given: a week. Past it a timeout is no limit anyone meant.
pub const LONGEST_TIMEOUT: i64 = 604_800;

/// A check's `timeout` as the layer reads it: a whole number of seconds from 1 to a week.
fn timeout_of(check: &Value) -> Option<u64> {
    whole(&check["timeout"]).filter(|n| (1..=LONGEST_TIMEOUT).contains(n)).map(|n| n as u64)
}

impl Check {
    pub(crate) fn triggered_by(&self, trigger: &str) -> bool {
        self.on.iter().any(|on| on == trigger)
    }

    pub fn before_review(&self) -> bool {
        self.runs == "before review"
    }

    /// Whether its failure goes back to whoever wrote the change's checks.
    pub fn fails_to_checks(&self) -> bool {
        self.fails_to == "checks"
    }

    /// Whether the blueprint has it report and not block. The seal always blocks.
    pub fn reports(&self) -> bool {
        self.state == "reports" && self.id != "seal"
    }

    /// Whether a quarantine can take it: never the seal, nor the tests of a change's own scenarios,
    /// which judge the change itself (decision 145).
    pub fn quarantinable(&self) -> bool {
        self.id != "seal" && !self.checks_each_change
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    pub id: String,
    pub color: String,
    pub paths: Vec<String>,
    pub gates: Option<String>,
    /// Who answers for what can go wrong here, when the zone names someone.
    pub who: Option<String>,
    pub(crate) owners: Vec<String>,
    pub(crate) irreversible: bool,
    pub(crate) trusted_on: Option<String>,
    pub(crate) trust_reason: Option<String>,
}

impl Zone {
    pub(crate) fn owner_choices(&self) -> &[String] {
        if self.owners.is_empty() { self.who.as_slice() } else { &self.owners }
    }
}

/// A person a key of the blueprint names: a line of words, and not the template's placeholder.
fn person(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|w| !w.is_empty() && !w.starts_with('<'))
        .map(str::to_string)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextItem {
    /// `file` or `mcp`.
    pub kind: String,
    pub name: String,
    pub targets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Models {
    pub launch: Option<String>,
    /// The launch of a role that only reads, such as the reading of a brief: the same command,
    /// with what keeps it from writing or running anything.
    pub read_only: Option<String>,
    pub light: Option<String>,
    pub standard: Option<String>,
    pub deep: Option<String>,
}

impl Models {
    pub fn of(&self, level: &str) -> Option<&str> {
        match level {
            "light" => self.light.as_deref(),
            "standard" => self.standard.as_deref(),
            "deep" => self.deep.as_deref(),
            _ => None,
        }
    }
}

/// The parts of a split reading of a brief, in the order they are read: what a reader took the
/// change to do, what it can break, and what it could spare.
pub const READING_PARTS: [&str; 3] = ["understood", "breaks", "spare"];

/// One agents' environment of `levels`, named by its command.
#[derive(Debug, Clone, PartialEq)]
pub struct Environment {
    pub name: String,
    pub models: Models,
    pub reviewer: Option<Models>,
}

/// The name blueprints written for older layers give the figures of `adjust`. It is read only
/// where `adjust` isn't there.
const OLD_ADJUST: &str = "harden";

/// The cap keys the counter knows, in the order it prints them.
pub const CAP_KEYS: [&str; 7] = [
    "rounds_per_change",
    "fix_rounds_per_gate",
    "minutes_per_change",
    "runs_before_review",
    "tokens_per_change",
    "seconds_each_round",
    "seconds_before_review",
];

fn s(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn list(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().filter_map(s).collect(),
        Value::String(x) => vec![x.clone()],
        _ => vec![],
    }
}

/// The ids of a list of ids, or `None` for anything else: a list that holds something that is
/// no id is read as a whole, and lists nothing.
fn list_of_ids(v: &Value) -> Option<Vec<String>> {
    let ids = v.as_array()?.iter().map(|id| id.as_str().map(str::to_string));
    ids.collect()
}

/// A cap as the counter reads it: a whole number, never a placeholder.
fn whole(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64))
            .filter(|n| *n >= 0),
        _ => None,
    }
}

/// Split a Markdown file into its YAML front matter and its body. The front matter starts on the
/// first line, `---`, and ends at the next line that is `---`.
pub fn split_front_matter(text: &str) -> Option<(&str, &str)> {
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    None
}

/// A name a shell takes for a variable.
fn env_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A value of `env` with each `$NAME` or `${NAME}` taken from the layer's own environment.
fn expand(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let (name, next) = match after.strip_prefix('{').and_then(|inner| inner.split_once('}')) {
            Some(braced) => braced,
            None => after.split_at(after.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(after.len())),
        };
        if env_name(name) {
            out.push_str(&std::env::var(name).unwrap_or_default());
        } else {
            out.push('$');
        }
        rest = if env_name(name) { next } else { after };
    }
    out.push_str(rest);
    out
}

/// Read YAML into JSON values, failing loudly with the reader's own message.
pub fn read_yaml(text: &str) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Ok(Value::Object(Default::default()));
    }
    serde_saphyr::from_str::<Value>(text).map_err(|e| e.to_string())
}

fn protected_zones(text: &str, strict: bool) -> Result<Vec<Zone>, String> {
    let mut zones = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let comment = line.char_indices().find_map(|(i, c)| {
            (c == '#' && line[..i].ends_with(char::is_whitespace)).then_some(i)
        });
        let (entry, comment) = comment.map_or((line, ""), |i| (&line[..i], &line[i + 1..]));
        let mut words = entry.split_whitespace();
        let Some(pattern) = words.next() else { continue };
        let mut owners: Vec<String> = words.filter(|word| *word != "irreversible").map(str::to_string).collect();
        let invalid = if pattern.starts_with('!') {
            Some("uses negation, which CODEOWNERS patterns do not support")
        } else if pattern.starts_with("\\#") {
            Some("starts with an escaped #, which CODEOWNERS patterns do not support")
        } else if pattern.contains(['[', ']']) {
            Some("uses a bracket pattern, which CODEOWNERS patterns do not support")
        } else {
            None
        };
        if strict && let Some(why) = invalid.or_else(|| owners.is_empty().then_some("needs at least one owner")) {
            return Err(format!("{}:{}: {pattern:?} {why}", PLAN_FILES[1], index + 1));
        }
        if invalid.is_some() {
            continue;
        }
        let owner = comment.trim().strip_prefix("owner=")
            .or_else(|| comment.split_once(" owner=").map(|(_, owner)| owner));
        if let Some(owner) = owner.map(|s| s.trim_end_matches(" irreversible"))
            .and_then(|owner| serde_json::from_str::<String>(owner).ok())
        {
            owners = vec![owner];
        }
        let id = comment.split_whitespace().find_map(|word| {
            word.strip_prefix("zone=").filter(|id| crate::valid_id(id))
        }).unwrap_or(pattern);
        zones.push(Zone {
            id: id.into(),
            color: "red".into(),
            paths: vec![pattern.into()],
            gates: None,
            who: (!owners.is_empty()).then(|| owners.join(" or ")),
            owners,
            irreversible: entry.split_whitespace().skip(1).chain(comment.split_whitespace())
                .any(|word| word == "irreversible"),
            trusted_on: None,
            trust_reason: None,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    zones.reverse();
    zones.retain(|zone| seen.insert(zone.paths[0].clone()));
    zones.reverse();
    Ok(zones)
}

fn date_in(text: &str) -> Option<&str> {
    text.split(|c: char| !c.is_ascii_digit() && c != '-')
        .find(|word| word.len() == 10 && crate::time::parse(&format!("{word}T00:00:00Z"))
            .is_some_and(|date| crate::time::format(date).starts_with(word)))
}

fn trusted_zones(text: &str) -> Result<Vec<Zone>, String> {
    let lines: Vec<_> = text.lines().map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(['#', '@']))
        .collect();
    let mut zones = Vec::<Zone>::new();
    for rule in lines.split(|line| line.starts_with("Feature:")) {
        let mut start = 0;
        while let Some(i) = rule[start..].iter().position(|line| line.starts_with("Rule:")) {
            let i = start + i;
            let title = rule[i]["Rule:".len()..].trim();
            start = rule[i + 1..].iter().position(|line| line.starts_with("Rule:"))
                .map_or(rule.len(), |next| i + 1 + next);
            let mut scenarios = rule[i + 1..start].split(|line| line.starts_with("Scenario:"));
            let description = scenarios.next().unwrap_or_default().join(" ");
            let context = format!("{title} {description}");
            let problem = |why: &str| format!("gdd/trust.feature, Rule {title:?}: {why}");
            let date = date_in(&context).ok_or_else(|| problem("give the rule a date in YYYY-MM-DD form"))?;
            if title.is_empty() || zones.iter().any(|z| z.id == title) {
                return Err(problem("each rule needs a unique title"));
            }
            if context.replace(date, "").trim_matches(|c: char| !c.is_alphanumeric()).is_empty() {
                return Err(problem("give the rule a reason as well as a date"));
            }
            let mut paths = Vec::new();
            for scenario in scenarios {
                let path = scenario.iter().find_map(|line| line.strip_prefix("Given a change that touches "))
                    .and_then(|quoted| serde_json::from_str::<String>(quoted).ok())
                    .filter(|path| !path.trim().is_empty())
                    .ok_or_else(|| problem("each scenario needs Given a change that touches \"<pattern>\""))?;
                if !scenario.contains(&"Then its color is green") {
                    return Err(problem("each scenario needs Then its color is green"));
                }
                paths.push(path);
            }
            if paths.iter().all(|path| crate::color::excludes(path)) {
                return Err(problem("add at least one Scenario"));
            }
            zones.push(Zone { id: title.into(), color: "green".into(), paths, gates: None,
                who: None, owners: vec![], irreversible: false, trusted_on: Some(date.into()),
                trust_reason: Some(if description.is_empty() { title.replace(date, "").trim().into() } else { description }) });
        }
    }
    Ok(zones)
}

/// Convert supported legacy red pathspecs to CODEOWNERS patterns. A lossy conversion can
/// change who judges a path, so leave the original in place when a pattern needs rewriting.
fn protected_pattern(path: &str) -> Result<String, String> {
    let simple = path.strip_prefix(":(glob)").or_else(|| path.strip_prefix(":(glob,top)"))
        .or_else(|| path.strip_prefix(":(top,glob)"));
    let pattern = simple.unwrap_or(path).trim_start_matches('/');
    if pattern.is_empty() || pattern.starts_with([':', '#', '!']) || pattern.contains(['[', ']', '\\'])
        || pattern.chars().any(char::is_whitespace)
        || simple.is_none() && pattern.strip_suffix("/**").unwrap_or(pattern).contains(['*', '?'])
    {
        return Err(format!("red pathspec {path:?} needs an equivalent CODEOWNERS pattern before splitting"));
    }
    Ok(format!("/{pattern}"))
}

fn migrate_plan(front: &mut Value, split: bool) {
    for gate in front.get_mut("gates").and_then(Value::as_array_mut).into_iter().flatten() {
        let mutation = [&gate["id"], &gate["command"]].into_iter().filter_map(Value::as_str)
            .flat_map(|text| text.split(|c: char| !c.is_alphanumeric()))
            .any(|word| {
                let word = word.to_lowercase();
                ["mutat", "mutant", "mutaci", "mutmut", "stryker"].iter().any(|stem| word.starts_with(stem))
            });
        if gate["type"] == "machine" && gate.get("mutates").is_none()
            && !list(&gate["on"]).iter().any(|on| on == "schedule") && mutation
        {
            gate["mutates"] = Value::String("touched-tests".into());
        }
    }

    let machine: std::collections::BTreeSet<_> = front["gates"].as_array().into_iter()
        .flatten().filter(|gate| gate["type"] == "machine").filter_map(|gate| s(&gate["id"]))
        .chain(["seal".to_owned()]).collect();
    let mut limits = front["limits"].as_object().cloned().unwrap_or_default();
    let mut moved_limits = false;
    for color in ["green", "yellow", "red"] {
        let Some(row) = front.get_mut("colors").and_then(|v| v.get_mut(color)).and_then(Value::as_object_mut) else {
            continue;
        };
        row.shift_remove("level");
        if let Some(own) = row.get_mut("limits").and_then(Value::as_object_mut) {
            for key in CAP_KEYS.into_iter().chain(["lines_per_change"]) {
                if let Some(cap) = own.get(key).and_then(whole) {
                    own.shift_remove(key);
                    let strictest = limits.get(key).and_then(whole).map_or(cap, |top| top.min(cap));
                    limits.insert(key.into(), Value::from(strictest));
                    moved_limits = true;
                }
            }
            if own.is_empty() {
                row.shift_remove("limits");
            }
        }
        if split && let Some(ids) = row.get_mut("gates") {
            let removed = list(ids).into_iter().filter(|id| !machine.contains(id)).collect::<Vec<_>>();
            *ids = serde_json::json!(removed);
        }
    }
    if moved_limits {
        front["limits"] = Value::Object(limits);
    }
}

pub(crate) fn split_files(text: &str) -> Result<[String; 3], String> {
    let original = Blueprint::parse(text)?.contract().unwrap_or_else(|| "Markdown".into());
    let upgraded = upgrade(text)?;
    let mut bp = Blueprint::parse(upgraded.as_deref().unwrap_or(text))?;
    let mut protected = String::new();
    let mut red_patterns: Vec<(String, String)> = Vec::new();
    let mut trust = String::from("Feature: Trusted zones\n");
    let mut zone_gates = serde_json::Map::new();
    for zone in bp.zones().into_iter().filter(|z| !z.paths.is_empty()) {
        if matches!(zone.color.as_str(), "red" | "green") && let Some(file) = zone.gates {
            zone_gates.insert(zone.id.clone(), Value::String(file));
        }
        match zone.color.as_str() {
            "red" => {
                let who = zone.who.as_deref().unwrap_or("@owner");
                let mut note = format!("zone={}", zone.id);
                let owner = if who.chars().any(char::is_whitespace) {
                    note.push_str(&format!(" owner={}", serde_json::to_string(who).unwrap()));
                    "@owner"
                } else { who };
                if zone.irreversible {
                    note.push_str(" irreversible");
                }
                for path in &zone.paths {
                    let pattern = protected_pattern(path)?;
                    if let Some((earlier, approver)) = red_patterns.iter().find(|(earlier, approver)| {
                        approver.to_lowercase() != who.to_lowercase()
                            && crate::color::protected_patterns_overlap(earlier, &pattern)
                    }) {
                        return Err(format!(
                            "red pattern {pattern:?} ({who}) overlaps {earlier:?} ({approver}). The last matching line would drop an approver"
                        ));
                    }
                    protected.push_str(&format!("{pattern} {owner} # {note}\n"));
                    red_patterns.push((pattern, who.into()));
                }
            }
            "green" => {
                let title = zone.id.replace(['\n', '\r'], " ");
                trust.push_str(&format!(
                    "\n  # Rule: {title}\n  #   painted green by hand in the {original} blueprint; no gate facts yet\n",
                ));
                for (i, path) in zone.paths.iter().enumerate() {
                    let path = serde_json::to_string(path).unwrap();
                    trust.push_str(&format!("  #   Scenario: Path {}\n  #     Given a change that touches {path}\n  #     Then its color is green\n", i + 1));
                }
            }
            _ => {}
        }
    }
    migrate_plan(&mut bp.front, true);
    bp.front.as_object_mut().unwrap().shift_remove("zones");
    if !zone_gates.is_empty() {
        bp.front["zone_gates"] = Value::Object(zone_gates);
    }
    let mut gates = serde_saphyr::to_string(&bp.front).map_err(|why| why.to_string())?;
    if let Some((front, _)) = split_front_matter(upgraded.as_deref().unwrap_or(text)) {
        for stop in front.lines().filter(|line| line.starts_with("# gdd/1 stop ")) {
            gates.push_str(stop);
            gates.push('\n');
        }
    }
    if !bp.body.trim().is_empty() {
        gates.push_str("\n# Notes from gdd/blueprint.md\n");
        for line in bp.body.trim().lines() {
            gates.push_str(&format!("# {line}\n"));
        }
    }
    let files = [gates, protected, trust];
    Blueprint::from_files(|path| Ok(PLAN_FILES.iter().position(|f| *f == path).map(|i| files[i].clone())))?;
    Ok(files)
}

/// Change only the named YAML keys and the old stops. Keep the Markdown and the rest of the
/// YAML as written, including comments and block scalars.
pub(crate) fn upgrade(text: &str) -> Result<Option<String>, String> {
    let bp = Blueprint::parse(text)?;
    let mixed = bp.mixed_gate_keys();
    if !mixed.is_empty() {
        return Err(mixed.join(". "));
    }
    match bp.contract().as_deref() {
        Some(crate::CONTRACT) => return Ok(None),
        Some(crate::OLD_CONTRACT) => {}
        _ => return Err("the blueprint must name contract gdd/1 or gdd/2".into()),
    }
    let (front, body) = split_front_matter(text).unwrap();
    let mut parser = Parser::new_from_str(front);
    let mut nodes = Vec::new();
    let mut comments = Vec::new();
    while let Some(event) = parser.next_event() {
        let (event, span) = event.map_err(|e| e.to_string())?;
        if event.is_node() || matches!(event, Event::MappingEnd | Event::SequenceEnd) {
            nodes.push((event, span));
        } else if matches!(event, Event::Comment(..)) && let Some(range) = span.byte_range() {
            comments.push(range);
        }
    }
    let mut documentation = String::new();
    let mut edits = Vec::new();
    let mut stops = None;
    let unsupported = "could not locate the old keys in the YAML source";
    let mut top = std::collections::BTreeMap::new();
    let root = upgrade_node(&mut nodes.iter().peekable(), &[], front, &mut edits, &mut stops, &mut top)
        .ok_or(unsupported)?;
    if let Some((remove, insert)) = stops {
        let newline = if text.starts_with("---\r\n") { "\r\n" } else { "\n" };
        comments.sort_by_key(|span| span.start);
        for comment in comments.iter().filter(|span| remove.contains(&span.start)) {
            let line_start = front[..comment.start].rfind('\n').map_or(0, |i| i + 1);
            let indent = &front[line_start..comment.start];
            if indent.trim().is_empty() {
                documentation.push_str(indent);
            }
            documentation.push_str(&front[comment.clone()]);
            documentation.push_str(newline);
        }
        for stop in bp.front["gates"].as_array().into_iter().flatten() {
            let id = s(&stop["id"]).unwrap_or_else(|| "(unnamed)".into());
            let mut note = format!("# gdd/1 stop {id}");
            if let Some(spec) = s(&stop["spec"]) {
                note.push_str(&format!(": {spec}"));
            }
            let gates = list(&stop["checks"]);
            if !gates.is_empty() {
                note.push_str(&format!(" ({})", gates.join(", ")));
            }
            note.push_str(", kept as documentation");
            documentation.push_str(&note.replace(['\n', '\r'], " "));
            documentation.push_str(newline);
        }
        if insert == remove.start {
            edits.push((remove, documentation.as_str()));
        } else {
            edits.push((remove, ""));
            edits.push((insert..insert, documentation.as_str()));
        }
    }
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut updated = front.to_string();
    for (span, replacement) in &edits {
        updated.replace_range(span.clone(), replacement);
    }
    // Verify that editing the source preserved every other value, even with aliases or keys
    // that overlap with the new names.
    let mut expected = bp.front;
    expected["contract"] = Value::String(crate::CONTRACT.into());
    expected.as_object_mut().unwrap().shift_remove("gates");
    crate::log::rename_key(&mut expected, "checks", "gates");
    for gate in expected.get_mut("gates").and_then(Value::as_array_mut).into_iter().flatten() {
        crate::log::rename_key(gate, "cases", "checks");
    }
    if let Some(colors) = expected.get_mut("colors").and_then(Value::as_object_mut) {
        for color in colors.values_mut() {
            crate::log::rename_key(color, "checks", "gates");
        }
    }
    if read_yaml(&updated)? != expected {
        return Err("the renamed YAML would change other values. Resolve overlapping keys or aliases and try again".into());
    }
    let mut migrated = expected.clone();
    migrate_plan(&mut migrated, false);
    if migrated != expected {
        let flow = matches!(nodes[0].0, Event::MappingStart(StructureStyle::Flow, ..));
        let newline = if text.starts_with("---\r\n") { "\r\n" } else { "\n" };
        let mut edits = edits.into_iter().map(|(range, value)| (range, value.to_owned())).collect::<Vec<_>>();
        for (old, key) in [("checks", "gates"), ("colors", "colors"), ("limits", "limits")] {
            if migrated[key] == expected[key] {
                continue;
            }
            let value = &migrated[key];
            let replacement = if flow || !value.is_object() && !value.is_array() {
                format!(": {value}")
            } else {
                let yaml = serde_saphyr::to_string(value).map_err(|why| why.to_string())?;
                format!(":{newline}{}", yaml.trim_end().lines().map(|line| format!("  {line}")).collect::<Vec<_>>().join(newline))
            };
            if let Some(range) = top.get(old) {
                edits.retain(|(edit, _)| edit.start < range.start || edit.end > range.end);
                let mut replacement = replacement;
                for comment in comments.iter().filter(|comment| range.contains(&comment.start)) {
                    if flow {
                        replacement.push_str(&format!("{newline}{}{newline}", &front[comment.clone()]));
                    } else {
                        replacement.push_str(&format!("{newline}  {}", &front[comment.clone()]));
                    }
                }
                edits.push((range.clone(), replacement));
            } else if flow {
                edits.push((root.end - 1..root.end - 1, format!(", {key}{replacement}")));
            } else {
                edits.push((front.len()..front.len(), format!("{key}{replacement}{newline}")));
            }
        }
        edits.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
        updated = front.to_string();
        for (span, replacement) in edits {
            updated.replace_range(span, &replacement);
        }
        if read_yaml(&updated)? != migrated {
            return Err("the migrated YAML would change other values. Resolve overlapping keys or aliases and try again".into());
        }
    }
    let offset = text.find('\n').unwrap() + 1;
    let close = &text[offset + front.len()..text.len() - body.len()];
    Ok(Some(format!("{}{updated}{close}{body}", &text[..offset])))
}

fn upgrade_node<'a>(
    nodes: &mut std::iter::Peekable<impl Iterator<Item = &'a (Event<'a>, Span)>>,
    path: &[&str],
    front: &str,
    edits: &mut Vec<(Range<usize>, &str)>,
    stops: &mut Option<(Range<usize>, usize)>,
    top: &mut std::collections::BTreeMap<String, Range<usize>>,
) -> Option<Range<usize>> {
    let (event, span) = nodes.next()?;
    let mut range = span.byte_range()?;
    match event {
        Event::MappingStart(style, ..) => {
            let mut first = true;
            while !matches!(nodes.peek()?.0, Event::MappingEnd) {
                let (Event::Scalar(key, ..), span) = nodes.next()? else { return None };
                let key_range = span.byte_range()?;
                let child = [path, &[key.as_ref()]].concat();
                let value = upgrade_node(nodes, &child, front, edits, stops, top)?;
                let previous_end = range.end;
                range.end = value.end;
                if path.is_empty() {
                    top.insert(key.to_string(), key_range.end..value.end);
                }
                let renamed = match (path, key.as_ref()) {
                    ([], "checks") | (["colors", _], "checks") => Some("gates"),
                    (["checks", ""], "cases") => Some("checks"),
                    _ => None,
                };
                if let Some(name) = renamed {
                    edits.push((key_range, name));
                } else if path.is_empty() && key == "contract" {
                    edits.push((value, crate::CONTRACT));
                } else if path.is_empty() && key == "gates" {
                    let start = key_range.start;
                    let end = value.end.max(key_range.end);
                    if *style == StructureStyle::Block {
                        let start = front[..start].rfind('\n').map_or(0, |i| i + 1);
                        let end = if front[..end].ends_with('\n') { end } else {
                            front[end..].find('\n').map_or(front.len(), |i| end + i + 1)
                        };
                        *stops = Some((start..end, start));
                    } else {
                        // The separator is between the previous value and this key, or between
                        // this value and the next key when the stops came first.
                        let remove = if first {
                            start..nodes.peek()?.1.byte_range()?.start
                        } else {
                            previous_end..end
                        };
                        let insert = front[..range.start].rfind('\n').map_or(0, |i| i + 1);
                        *stops = Some((remove, insert));
                    }
                }
                first = false;
            }
            if *style == StructureStyle::Flow {
                range.end = nodes.peek()?.1.byte_range()?.end;
            }
            nodes.next();
        }
        Event::SequenceStart(style, ..) => {
            let child = [path, &[""]].concat();
            while !matches!(nodes.peek()?.0, Event::SequenceEnd) {
                range.end = upgrade_node(nodes, &child, front, edits, stops, top)?.end;
            }
            if *style == StructureStyle::Flow {
                range.end = nodes.peek()?.1.byte_range()?.end;
            }
            nodes.next();
        }
        _ => {}
    }
    Some(range)
}

impl Blueprint {
    /// The plan of a project that has none yet, with no gate, zone or launch: Prepare asks about
    /// the product and looks things up before it writes one.
    pub(crate) fn unwritten() -> Self {
        Blueprint {
            front: serde_json::json!({"contract": crate::CONTRACT}),
            body: String::new(),
            split_zones: Some(vec![]),
            default_protection: false,
        }
    }

    pub fn parse(text: &str) -> Result<Blueprint, String> {
        let (front, body) = split_front_matter(text)
            .ok_or("it has no front matter between two lines of `---` at its start")?;
        let front = read_yaml(front)?;
        if !front.is_object() {
            return Err("its front matter is not a mapping".into());
        }
        Ok(Blueprint {
            front,
            body: body.to_string(),
            split_zones: None,
            default_protection: false,
        })
    }

    pub(crate) fn from_files(
        mut read: impl FnMut(&str) -> Result<Option<String>, String>,
    ) -> Result<Option<Self>, String> {
        let markdown = read(MARKDOWN)?;
        let Some(gates) = read(PLAN_FILES[0])? else {
            return markdown.as_deref().map(Self::parse).transpose();
        };
        if markdown.is_some() {
            return Err(PLAN_CONFLICT.into());
        }
        let front = read_yaml(&gates).map_err(|why| format!("{}: {why}", PLAN_FILES[0]))?;
        if front["contract"] != crate::CONTRACT || front.get("zones").is_some() {
            return Err("gdd/gates.yaml must name contract gdd/2 and keep zones in gdd/protected and gdd/trust.feature".into());
        }
        let protection = read(PLAN_FILES[1])?;
        let owners = if protection.is_none() { read(CODEOWNERS)? } else { None };
        let default_protection = protection.is_none() && owners.is_none();
        let mut zones = match protection {
            Some(text) => protected_zones(&text, true)?,
            None => protected_zones(&owners.unwrap_or_default(), false)?,
        };
        let trust = read(PLAN_FILES[2])?.unwrap_or_default();
        let trusted = trusted_zones(&trust)?;
        if let Some(duplicate) = trusted.iter().find(|rule| zones.iter().any(|zone| zone.id == rule.id)) {
            return Err(format!("gdd/trust.feature: Rule {:?} has the same name as a protected pattern", duplicate.id));
        }
        zones.extend(trusted);
        for zone in &mut zones {
            zone.gates = front["zone_gates"][&zone.id].as_str().map(str::to_string);
        }
        Ok(Some(Self { front, body: String::new(), split_zones: Some(zones), default_protection }))
    }

    pub(crate) fn split(&self) -> bool {
        self.split_zones.is_some()
    }

    pub(crate) fn config_path(&self) -> &'static str {
        if self.split() { PLAN_FILES[0] } else { MARKDOWN }
    }

    pub fn contract(&self) -> Option<String> {
        s(&self.front["contract"])
    }

    pub(crate) fn gate_key(&self) -> &'static str {
        if self.front["contract"] == crate::CONTRACT { "gates" } else { "checks" }
    }

    /// What `install`, `affected` and every gate's command get in their environment besides the
    /// layer's own, such as a `PATH` that puts the toolchain the project pins first. A `$NAME` or
    /// `${NAME}` in a value is the layer's own variable, empty when it has none.
    pub fn env(&self) -> Vec<(String, String)> {
        let Value::Object(vars) = &self.front["env"] else { return vec![] };
        vars.iter().filter_map(|(name, value)| Some((name.clone(), expand(value.as_str()?)))).collect()
    }

    /// The command that gives a fresh copy of the repository what the checks need, such as the
    /// project's dependencies. The gates run it in their fresh copy before any check.
    pub fn install(&self) -> Option<String> {
        s(&self.front["install"]).filter(|c| !c.trim().is_empty())
    }

    pub(crate) fn affected(&self) -> Option<&str> {
        (self.gate_key() == "gates").then(|| self.front["affected"].as_str()).flatten()
    }

    pub fn color_names(&self) -> Vec<String> {
        match &self.front["colors"] {
            Value::Object(m) => m.keys().cloned().collect(),
            _ => vec![],
        }
    }

    pub fn color_checks(&self, color: &str) -> Vec<String> {
        list(&self.front["colors"][color][self.gate_key()])
    }

    pub fn color_asks(&self, color: &str, check: &str) -> bool {
        self.color_checks(color).iter().any(|c| c == check)
    }

    /// Whether a color's changes get a reviewer only when something is left for one to judge:
    /// its `reviewer` is `when-needed`. `always`, the default, launches one after the gates of
    /// every change, as before the key.
    pub fn reviewer_when_needed(&self, color: &str) -> bool {
        self.front["colors"][color]["reviewer"] == "when-needed"
    }

    /// A check a color asks for that is no machine gate, when it asks for one: there a reviewer
    /// or a person always judges, whatever its `reviewer` says.
    pub fn judged_by_someone(&self, color: &str) -> Option<String> {
        let machine = |id: &String| self.check(id).is_some_and(|c| c.kind == "machine");
        self.color_checks(color).into_iter().find(|id| !machine(id))
    }

    /// Whether a color has the reading of its brief split in its three parts, each with a reader
    /// of its own: its `readings` is 3. One reading is the default.
    pub fn splits_reading(&self, color: &str) -> bool {
        whole(&self.front["colors"][color]["readings"]) == Some(3)
    }

    /// How many changes may be open at once, from `parallel`; none where the blueprint doesn't say,
    /// and then the layer holds no change back for another (decision 135).
    pub fn parallel(&self) -> Option<usize> {
        whole(&self.front["parallel"])
            .filter(|n| *n >= 1)
            .map(|n| n as usize)
    }

    /// The colors whose checks, level and limits are still the template's proposal, which the person
    /// decides when a change of that color first comes (decision 141). Red is never among them.
    pub fn provisional(&self) -> Vec<String> {
        let v = &self.front["provisional"];
        let named = list(v);
        if !v.is_array() || named.iter().any(|c| crate::color_rank(c).is_none()) {
            return vec![];
        }
        named.into_iter().filter(|c| c != "red").collect()
    }

    /// How many changes a check that passed and failed on the same commit reports instead of
    /// blocking, the person's rule approved once: none where the blueprint doesn't say (decision 145).
    pub fn quarantine(&self) -> Option<usize> {
        whole(&self.front["quarantine"])
            .filter(|n| *n >= 1)
            .map(|n| n as usize)
    }

    /// The key that holds the figures: `adjust`, or its old name where `adjust` isn't there.
    fn figures_key(&self) -> &'static str {
        if self.front.get("adjust").is_none() && self.front.get(OLD_ADJUST).is_some() {
            OLD_ADJUST
        } else {
            "adjust"
        }
    }

    /// A figure of `adjust` that opens an adjustment proposal once it is crossed: a whole number
    /// from 1 on, or none (decision 144).
    pub fn adjust_figure(&self, key: &str) -> Option<usize> {
        whole(&self.front[self.figures_key()][key])
            .filter(|n| *n >= 1)
            .map(|n| n as usize)
    }

    pub fn color_level(&self, color: &str) -> Option<String> {
        s(&self.front["colors"][color]["level"])
    }

    /// A cap that holds for every color, written directly under `limits`.
    pub fn cap_all(&self, key: &str) -> Option<i64> {
        whole(&self.front["limits"][key])
    }

    /// A cap of one color, under `colors.<color>.limits`.
    pub fn cap_own(&self, color: &str, key: &str) -> Option<i64> {
        whole(&self.front["colors"][color]["limits"][key])
    }

    /// The cap of a color, its own before the one for every color.
    pub fn cap(&self, color: &str, key: &str) -> Option<i64> {
        if !color.is_empty()
            && let Some(c) = self.cap_own(color, key)
        {
            return Some(c);
        }
        self.cap_all(key)
    }

    /// Old plans cap builder retries. A new plan counts each pass that judged the change.
    pub(crate) fn counts_judged_rounds(&self) -> bool {
        self.front["contract"] == crate::CONTRACT
            && ["green", "yellow", "red"].iter().all(|color| self.front["colors"][color].get("limits").is_none())
            && ["fix_rounds_per_gate", "runs_before_review"].iter().all(|key| self.cap_all(key).is_none())
    }

    pub(crate) fn cheap_seconds(&self) -> Option<f64> {
        (self.gate_key() == "gates").then(|| self.front["cheap_seconds"].as_f64().unwrap_or(120.0))
    }

    pub(crate) fn mutates_tests(&self, id: &str) -> bool {
        id != "seal" && self.front[self.gate_key()].as_array().into_iter().flatten()
            .any(|gate| gate["id"] == id && gate["mutates"] == "touched-tests")
    }

    pub fn checks(&self) -> Vec<Check> {
        let Value::Array(items) = &self.front[self.gate_key()] else {
            return vec![];
        };
        let legacy = self.gate_key() == "checks";
        let check_key = if legacy { "cases" } else { "checks" };
        items
            .iter()
            .filter_map(|c| {
                Some(Check {
                    id: s(&c["id"])?,
                    kind: s(&c["type"]).unwrap_or_default(),
                    scope: if legacy { vec![] } else { Scope::list(&c["scope"]).unwrap_or_default() },
                    why: (!legacy).then(|| s(&c["why"]).filter(|why| !why.trim().is_empty())).flatten(),
                    command: s(&c["command"]),
                    run_whole: s(&c["run_whole"]),
                    on: c.get("on").map(list).unwrap_or_else(|| vec!["touch".into()]),
                    after: list(&c["after"]),
                    runs: s(&c["runs"])
                        .map(|r| r.trim().to_string())
                        .unwrap_or_else(|| "each round".into()),
                    when: list(c.get("looks_at").unwrap_or(&c["when"])),
                    checks_each_change: c[check_key] == "each change",
                    fails_to: s(&c["fails_to"])
                        .filter(|v| v == "checks")
                        .unwrap_or_else(|| "build".into()),
                    state: s(&c["state"])
                        .filter(|v| v == "reports")
                        .unwrap_or_else(|| "blocks".into()),
                    timeout: timeout_of(c).unwrap_or(CHECK_TIMEOUT),
                    custom_failure_ids: c["failure_ids"] == "gdd-failure",
                    junit: c.get("junit").map(|path| path.as_str().unwrap_or_default().into()),
                    fails_on: fails_on_of(c).unwrap_or_default(),
                })
            })
            .collect()
    }

    pub fn check(&self, id: &str) -> Option<Check> {
        self.checks().into_iter().find(|c| c.id == id)
    }

    pub(crate) fn gate_problem(&self) -> Option<(String, &'static str)> {
        if self.gate_key() == "gates" && !self.front["cheap_seconds"].is_null()
            && self.front["cheap_seconds"].as_f64().is_none_or(|seconds| !seconds.is_finite() || seconds < 0.0)
        {
            return Some(("cheap_seconds must be a nonnegative number".into(), "set cheap_seconds in seconds, or use the default of 120"));
        }
        if self.gate_key() == "gates" && self.front.get("affected").is_some()
            && self.affected().is_none_or(|command| !command.contains("<touched>") && !command.contains("<since>"))
        {
            return Some(("affected needs a command with <touched> or <since>".into(),
                "write the dependency map command in affected, or remove that key"));
        }
        if !self.front["hidden"].is_null()
            && self.front["hidden"].as_str().is_none_or(|path| path.trim().is_empty())
        {
            return Some((
                "hidden must name the Git repository holding the hidden examples".into(),
                "give hidden a repository path that only the judge can read",
            ));
        }
        for gate in self.front[self.gate_key()].as_array().into_iter().flatten() {
            let Some(on) = gate.get("on") else { continue };
            let triggers = list(on);
            let values = ["touch", "schedule", "after-ship"];
            if triggers.is_empty()
                || on.as_array().is_some_and(|items| items.len() != triggers.len())
                || triggers.iter().any(|trigger| !values.contains(&trigger.as_str()))
            {
                let id = gate["id"].as_str().unwrap_or("(unnamed)");
                return Some((
                    format!("gate {id} has an invalid trigger value for on: {on}"),
                    "give the gate one trigger or a list under on, using touch, schedule or after-ship",
                ));
            }
        }
        self.dependency_problem()
    }

    fn dependency_problem(&self) -> Option<(String, &'static str)> {
        let gates = self.checks();
        let instead = "correct the after lists so machine gates follow known prerequisites without a cycle";
        for gate in self.front[self.gate_key()].as_array().into_iter().flatten() {
            let Some(after) = gate.get("after") else { continue };
            let id = gate["id"].as_str().unwrap_or("(unnamed)");
            let Some(ids) = list_of_ids(after) else {
                return Some((format!("gate {id} needs a list of gate ids under after"), instead));
            };
            if id == "seal" && !ids.is_empty() {
                return Some(("the seal must run first, so it cannot depend on another gate".into(), instead));
            }
            if let Some(unknown) = ids.iter().find(|id| {
                !(id.as_str() == "seal" && self.gate_key() == "gates"
                    || gates.iter().any(|gate| gate.id == **id && gate.kind == "machine"))
            }) {
                return Some((format!("gate {id} depends on an unknown gate or a non-machine gate {unknown:?}"), instead));
            }
        }
        let mut pending: Vec<_> = gates.iter().filter(|gate| gate.kind == "machine" || !gate.after.is_empty()).collect();
        let mut scopes = std::collections::BTreeMap::new();
        while !pending.is_empty() {
            let Some(ready) = pending.iter().position(|gate| {
                gate.after.iter().all(|id| pending.iter().all(|other| other.id != *id))
            }) else {
                let ids = pending.iter().map(|gate| gate.id.as_str()).collect::<Vec<_>>().join(", ");
                return Some((format!("the after lists contain a dependency cycle among {ids}"), instead));
            };
            let gate = pending.swap_remove(ready);
            let prerequisite = gate.after.iter().filter_map(|id| scopes.get(id.as_str())).copied().max();
            let declared = gate.scope.iter().copied().max();
            if gate.id != "seal" && declared.is_some_and(|scope| prerequisite > Some(scope)) {
                return Some((format!("gate {} depends on a higher scope", gate.id),
                    "give the gate prerequisites at its scope or lower in its after list"));
            }
            if gate.id != "seal" && let Some(scope) = declared.or(prerequisite) {
                scopes.insert(gate.id.as_str(), scope);
            }
        }
        None
    }

    pub(crate) fn irreversible_gate_problem(
        &self,
        root: &std::path::Path,
        files: impl FnOnce() -> Result<Vec<String>, String>,
    ) -> Result<Option<String>, String> {
        if self.color_asks("red", "brief-approval") || self.color_asks("red", "person-review") {
            return Ok(None);
        }
        let gates = self.checks();
        let machine = || gates.iter().filter(|gate| gate.kind == "machine" && gate.id != "seal");
        let late: Vec<_> = machine().filter(|gate| gate.id != "hidden" && gate.triggered_by("after-ship")).collect();
        let zones: Vec<_> = self.zones().into_iter()
            .filter(|zone| zone.color == "red" && zone.irreversible && !zone.paths.is_empty()).collect();
        if late.is_empty() || zones.is_empty() {
            return Ok(None);
        }
        let early: Vec<_> = machine().filter(|gate| gate.command.is_some() && gate.triggered_by("touch")
            && (self.gate_key() == "gates" || self.color_asks("red", &gate.id))).collect();
        if early.iter().any(|gate| gate.when.is_empty()) {
            return Ok(None);
        }
        let mut files = files()?;
        // Check the tracked files and representative paths for protected patterns that are new.
        // Git still decides whether any given path matches the rule and its exclusions.
        let zone_specs: Vec<_> = zones.iter().map(|zone| {
            if self.split() { crate::color::codeowners_pathspecs(&zone.paths[0]) } else { zone.paths.clone() }
        }).collect();
        for spec in zone_specs.iter().flatten().chain(late.iter().flat_map(|gate| &gate.when)) {
            let path = spec.strip_prefix(":(").and_then(|spec| spec.split_once(')'))
                .map_or(spec.as_str(), |(_, path)| path)
                .trim_start_matches("./").trim_end_matches('/')
                .replace("**/", "").replace('*', "gdd-path").replace('?', "x");
            if !path.is_empty() && path.split('/').all(|part| !matches!(part, "" | "." | ".." | ".git"))
                && !files.iter().any(|file| file == &path
                    || file.strip_prefix(&path).is_some_and(|suffix| suffix.starts_with('/'))
                    || path.strip_prefix(file).is_some_and(|suffix| suffix.starts_with('/')))
            {
                files.push(path);
            }
        }
        for specs in zone_specs {
            let protected = crate::git::match_paths(root, &files, &specs)?;
            let mut watched = std::collections::BTreeSet::new();
            for gate in &late {
                watched.extend(crate::gates::paths_for(root, &protected, &gate.when)?.iter().cloned());
            }
            for gate in &early {
                for path in crate::git::match_paths(root, &protected, &gate.when)? {
                    watched.remove(&path);
                }
            }
            if let Some(path) = watched.first() {
                return Ok(Some(format!(
                    "the irreversible path {path:?} has an after-ship gate and no gate that can stop it before shipping. A gate after shipping cannot stop what cannot be undone"
                )));
            }
        }
        Ok(None)
    }

    pub fn zones(&self) -> Vec<Zone> {
        if let Some(zones) = &self.split_zones {
            return zones.clone();
        }
        let Value::Array(items) = &self.front["zones"] else {
            return vec![];
        };
        items
            .iter()
            .filter_map(|z| {
                Some(Zone {
                    id: s(&z["id"])?,
                    color: s(&z["color"]).unwrap_or_default(),
                    paths: list(&z["paths"]),
                    gates: s(&z["gates"]),
                    who: person(&z["who"]),
                    owners: vec![],
                    irreversible: z["irreversible"] == true,
                    trusted_on: None,
                    trust_reason: None,
                })
            })
            .collect()
    }

    pub fn context(&self) -> Vec<ContextItem> {
        let Value::Array(items) = &self.front["context"] else {
            return vec![];
        };
        items
            .iter()
            .filter_map(|c| {
                let (kind, name) = if let Some(f) = s(&c["file"]) {
                    ("file", f)
                } else {
                    ("mcp", s(&c["mcp"])?)
                };
                Some(ContextItem {
                    kind: kind.into(),
                    name,
                    targets: list(&c["for"]),
                })
            })
            .collect()
    }

    /// Each agents' environment of `levels`. A blueprint from before 0.4, with the three levels
    /// directly under `levels`, has one environment, named `default`.
    pub fn environments(&self) -> Vec<Environment> {
        let Value::Object(levels) = &self.front["levels"] else {
            return vec![];
        };
        let models = |v: &Value| Models {
            launch: s(&v["launch"]),
            read_only: s(&v["read_only"]),
            light: s(&v["light"]),
            standard: s(&v["standard"]),
            deep: s(&v["deep"]),
        };
        if ["light", "standard", "deep"]
            .iter()
            .any(|k| levels.get(*k).is_some_and(|v| v.is_string()))
        {
            return vec![Environment {
                name: "default".into(),
                models: models(&self.front["levels"]),
                reviewer: None,
            }];
        }
        levels
            .iter()
            .filter(|(_, v)| v.is_object())
            .map(|(name, v)| Environment {
                name: name.clone(),
                models: models(v),
                reviewer: v.get("reviewer").filter(|r| r.is_object()).map(models),
            })
            .collect()
    }

    /// The days in use after which a change that promised nothing closes by itself. A blueprint
    /// without them was written before version 0.16 and reads as before: such a change is closed
    /// when it ships.
    pub fn closing_days(&self) -> i64 {
        whole(&self.front["closing"]["days"]).unwrap_or(0)
    }

    /// Whether a change is in use from the first release that holds it, and not from its ship: the
    /// blueprint's `closing.from` is `release`. From its ship is the default, where taking a
    /// change into the main branch puts it in front of whoever uses the product.
    pub fn closes_from_release(&self) -> bool {
        self.front["closing"]["from"] == "release"
    }

    /// Who gives the verdict on a change in use, when the blueprint names someone.
    pub fn closing_who(&self) -> Option<String> {
        person(&self.front["closing"]["who"])
    }

    /// Who opens the emergency gate, when the blueprint names someone.
    pub fn emergency_who(&self) -> Option<String> {
        person(&self.front["emergency"]["who"])
    }

    /// Who answers for what can go wrong in each of these zones, those that name someone, in the
    /// blueprint's order: where a change that touches them waits for a person, they are named.
    pub fn who_answers(&self, zones: &[String]) -> Vec<(String, String)> {
        self.answering_zones(zones).map(|z| (z.id, z.who.unwrap())).collect()
    }

    pub(crate) fn answering_zones<'a>(&self, zones: &'a [String]) -> impl Iterator<Item = Zone> + 'a {
        let mut seen = std::collections::BTreeSet::new();
        self.zones().into_iter().filter(move |z| {
            zones.contains(&z.id) && z.who.is_some()
                && seen.insert((z.id.clone(), z.owner_choices().to_vec()))
        })
    }

    /// The checks an urgent change may leave for afterwards, from `emergency.may_leave`: machine
    /// checks of the blueprint, never the seal. A blueprint without them has no emergency gate.
    pub fn may_leave(&self) -> Vec<String> {
        list_of_ids(&self.front["emergency"]["may_leave"])
            .unwrap_or_default()
            .into_iter()
            .filter(|id| self.cannot_leave(id).is_none())
            .collect()
    }

    /// Why an emergency never leaves a check, when it doesn't.
    fn cannot_leave(&self, id: &str) -> Option<&'static str> {
        match self.check(id) {
            None => Some("which the blueprint does not list as a gate"),
            Some(_) if id == "seal" => Some("and the seal is never left"),
            Some(c) if c.kind != "machine" => {
                Some("which is no machine gate: the review and a person's approval are never left")
            }
            Some(_) => None,
        }
    }

    /// A blueprint from before 0.5 may say that what no zone covers counts as red. That is prose of
    /// its body, not a field, so it is read from the words.
    pub fn uncovered_is_red(&self) -> bool {
        let body = self.body.to_lowercase();
        body.contains("no zone covers counts as red")
            || body.contains("no zone covers is red")
            || body.contains("no zone covers count as red")
    }

    /// What in the blueprint is worth a person's look and stops nothing, a line each: a higher
    /// color whose checks leave out one a lower color asks for, a color whose `reviewer:
    /// when-needed` changes nothing because it asks for a check that is no machine gate, and a
    /// color with no cap on its rounds, its minutes or its tokens, since a cap the blueprint
    /// leaves out is no cap.
    pub fn warnings(&self) -> Vec<String> {
        let said = |words: &[String]| match words {
            [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => words.concat(),
        };
        let has = |color: &&str| self.front["colors"][*color].is_object();
        let colors: Vec<&str> = crate::COLORS.into_iter().filter(has).collect();
        let mut w = vec![];
        for (i, higher) in colors.iter().enumerate() {
            let asks = self.color_checks(higher);
            let mut left: Vec<String> = vec![];
            for check in colors[..i].iter().flat_map(|lower| self.color_checks(lower)) {
                if !asks.contains(&check) && !left.contains(&check) {
                    left.push(check);
                }
            }
            if !left.is_empty() {
                w.push(format!(
                    "{higher} leaves out {}, which a lower color asks for: more risk usually asks for at least the same gates",
                    said(&left)
                ));
            }
        }
        for color in colors.iter().filter(|c| self.reviewer_when_needed(c)) {
            if let Some(check) = self.judged_by_someone(color) {
                w.push(format!(
                    "{color} has reviewer when-needed and asks for {check}, which is no machine gate: its changes always get a reviewer"
                ));
            }
        }
        for (name, key) in [
            ("rounds", "rounds_per_change"),
            ("minutes", "minutes_per_change"),
            ("tokens", "tokens_per_change"),
        ] {
            if self.counts_judged_rounds() {
                if self.cap_all(key).is_none() {
                    w.push(format!("the plan has no per-change cap on {name} ({key})"));
                }
                continue;
            }
            let none = |color: &&&str| self.cap(color, key).is_none();
            let without: Vec<String> = colors.iter().filter(none).map(|c| c.to_string()).collect();
            if !without.is_empty() {
                let have = if without.len() == 1 { "has" } else { "have" };
                w.push(format!(
                    "{} {have} no cap on {name} ({key}): a cap the blueprint leaves out is no cap",
                    said(&without)
                ));
            }
        }
        w
    }

    /// Keys from the other contract can hide gates or their checks, so readers refuse them.
    pub(crate) fn mixed_gate_keys(&self) -> Vec<String> {
        let (contract, wrong_color_key, wrong_flag, flag) = match self.front["contract"].as_str() {
            Some(crate::CONTRACT) => (crate::CONTRACT, "checks", "cases", "checks"),
            Some(crate::OLD_CONTRACT) => (crate::OLD_CONTRACT, "gates", "checks", "cases"),
            _ => return vec![],
        };
        let gate_key = self.gate_key();
        let mut problems = vec![];
        if contract == crate::CONTRACT && self.front.get("checks").is_some() {
            problems.push("top-level checks uses the wrong key for gdd/2. Use gates".into());
        }
        for color in self.color_names() {
            if self.front["colors"][&color].get(wrong_color_key).is_some() {
                problems.push(format!(
                    "colors.{color}.{wrong_color_key} uses the wrong key for {contract}. Use colors.{color}.{gate_key}"
                ));
            }
        }
        if let Some(gates) = self.front[gate_key].as_array() {
            for gate in gates {
                let wrong = gate.get(wrong_flag).is_some_and(|value| contract == crate::CONTRACT || value == "each change");
                if wrong {
                    let id = gate["id"].as_str().unwrap_or("(unnamed)");
                    problems.push(format!(
                        "gate {id} has {wrong_flag}: {contract} uses {flag}: each change"
                    ));
                }
            }
        }
        problems
    }

    /// What in the front matter the layer can't use as the contract says, a line each.
    pub fn problems(&self) -> Vec<String> {
        let mut p = self.mixed_gate_keys();
        if let Some((why, _)) = self.gate_problem() {
            p.push(why);
        }
        match &self.front["env"] {
            Value::Null => {}
            Value::Object(vars) if vars.iter().all(|(name, value)| env_name(name) && value.is_string()) => {}
            _ => p.push("env is not a map of variable names to text: the gates run without it".into()),
        }
        match self.contract().as_deref() {
            Some(crate::CONTRACT | crate::OLD_CONTRACT) => {}
            Some(other) => p.push(format!("its contract is {other}. The layer reads gdd/1 and gdd/2")),
            None => p.push("it names no contract".into()),
        }
        let provisional = &self.front["provisional"];
        if !provisional.is_null() {
            let named = list(provisional);
            if !provisional.is_array() || named.iter().any(|c| crate::color_rank(c).is_none()) {
                p.push("provisional is not a list of colors: every color counts as decided".into());
            }
            if named.iter().any(|c| c == "red") {
                p.push("provisional names red: what can't be undone is decided with the first yes, so red counts as decided".into());
            }
        }
        // The problems name the key the file has.
        let figures_key = self.figures_key();
        if figures_key == "adjust" && self.front.get(OLD_ADJUST).is_some() {
            p.push(format!("{OLD_ADJUST} is the old name of adjust: only adjust is read"));
        }
        if let Value::Object(figures) = &self.front[figures_key] {
            for (key, v) in figures {
                if !["sent_back", "approved_unchanged", "silent_runs", "explore_after", "trust_after"].contains(&key.as_str()) {
                    p.push(format!("{figures_key} has {key}, which the layer doesn't count: it opens nothing"));
                } else if self.adjust_figure(key).is_none() && !v.is_null() {
                    p.push(format!("{figures_key}.{key} is not a whole number from 1 on: it opens nothing"));
                }
            }
        } else if !self.front[figures_key].is_null() {
            p.push(format!("{figures_key} is not a map of figures: nothing opens a proposal by itself"));
        }
        if !self.front["quarantine"].is_null() && self.quarantine().is_none() {
            p.push("quarantine is not a whole number of changes from 1 on: a flaky gate keeps blocking".into());
        }
        let parallel = &self.front["parallel"];
        if !parallel.is_null() && self.parallel().is_none() {
            p.push("parallel is not a whole number of changes from 1 on: no change is held back for another".into());
        }
        let closing = &self.front["closing"];
        if !closing.is_null() {
            let days = &closing["days"];
            if !closing.is_object() || !days.is_null() && whole(days).is_none() {
                p.push("closing.days is not a whole number of days: what promised nothing closes when it ships".into());
            }
            if !closing["who"].is_null() && self.closing_who().is_none() {
                p.push("closing.who names nobody: the change's author gives the verdict".into());
            }
            let from = &closing["from"];
            if !from.is_null() && from != "ship" && from != "release" {
                p.push("closing.from is neither ship nor release: a change is in use from its ship".into());
            }
        }
        let emergency = &self.front["emergency"];
        let may_leave = &emergency["may_leave"];
        if !emergency.is_null() && !emergency.is_object() {
            p.push("emergency is not a map of who and may_leave: there is no emergency gate".into());
        } else if !may_leave.is_null() && list_of_ids(may_leave).is_none() {
            p.push("emergency.may_leave is not a list of gate ids: an urgent change leaves nothing".into());
        }
        for id in list_of_ids(may_leave).unwrap_or_default() {
            if let Some(why) = self.cannot_leave(&id) {
                p.push(format!("emergency.may_leave has {id:?}, {why}"));
            }
        }
        let colors = self.color_names();
        for c in &colors {
            if crate::color_rank(c).is_none() {
                p.push(format!(
                    "colors has {c:?}, which is not green, yellow or red"
                ));
            }
        }
        for color in &colors {
            let reviewer = &self.front["colors"][color]["reviewer"];
            if !reviewer.is_null() && reviewer != "always" && reviewer != "when-needed" {
                let said = reviewer.as_str().map_or(reviewer.to_string(), str::to_string);
                p.push(format!(
                    "color {color} has reviewer {said}, neither always nor when-needed: its changes always get a reviewer"
                ));
            }
            let readings = &self.front["colors"][color]["readings"];
            if !readings.is_null() && !matches!(whole(readings), Some(1 | 3)) {
                p.push(format!(
                    "color {color} has readings {readings}, which is neither 1 nor 3: its brief gets one reading"
                ));
            }
        }
        if let Value::Array(items) = &self.front[self.gate_key()] {
            for c in items {
                let id = s(&c["id"]).unwrap_or_default();
                if let Some(v) = s(&c["fails_to"]).filter(|v| v != "build" && v != "checks") {
                    p.push(format!("gate {id} has fails_to {v}, neither build nor checks: its failures go to the builder"));
                }
                if let Some(v) = s(&c["state"]).filter(|v| v != "blocks" && v != "reports") {
                    p.push(format!("gate {id} has state {v}, neither blocks nor reports: it blocks"));
                }
                if id == "seal" && s(&c["state"]).as_deref() == Some("reports") {
                    p.push("gate seal has state reports: the seal always blocks".into());
                }
                if !c["fails_on"].is_null() && fails_on_of(c).is_none() {
                    p.push(format!(
                        "gate {id} has a fails_on that is no list of strings with something in each: nothing in its output fails it"
                    ));
                }
                if !c["timeout"].is_null() && timeout_of(c).is_none() {
                    p.push(format!(
                        "gate {id} has timeout {}, which is not a whole number of seconds from 1 to {LONGEST_TIMEOUT}, a week: it is stopped after {CHECK_TIMEOUT}",
                        c["timeout"]
                    ));
                }
            }
        }
        let ids: Vec<String> = self.checks().into_iter().map(|c| c.id).collect();
        for color in &colors {
            for c in self.color_checks(color) {
                if !ids.contains(&c) {
                    p.push(format!(
                        "color {color} asks for {c:?}, which the blueprint does not list as a gate"
                    ));
                }
            }
        }
        for check in self.checks() {
            if check.kind == "machine" && check.command.is_none() {
                p.push(format!("the machine gate {} has no command", check.id));
            }
            if check.runs != "each round" && check.runs != "before review" {
                p.push(format!(
                    "the gate {} runs {:?}: it is `each round` or `before review`",
                    check.id, check.runs
                ));
            }
        }
        if let Value::Array(zones) = &self.front["zones"] {
            for z in zones.iter().filter(|z| !z["who"].is_null() && person(&z["who"]).is_none()) {
                let id = s(&z["id"]).unwrap_or_default();
                p.push(format!("the zone {id} has a who that names nobody: nobody is named where a change that touches it waits for a person"));
            }
        }
        for z in self.zones() {
            if crate::color_rank(&z.color).is_none() {
                p.push(format!("the zone {} has the color {:?}", z.id, z.color));
            }
            if z.paths.is_empty() {
                p.push(format!("the zone {} has no paths", z.id));
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template() -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/legacy-blueprint.md"),
        )
        .unwrap()
    }

    #[test]
    fn reads_the_legacy_markdown_blueprint() {
        let b = Blueprint::parse(&template()).unwrap();
        assert_eq!(b.contract().as_deref(), Some("gdd/2"));
        assert_eq!(b.cap_all("lines_per_change"), Some(400));
        assert_eq!(
            b.cap_all("tokens_per_change"),
            None,
            "a placeholder is no cap"
        );
        assert_eq!(b.cap("yellow", "minutes_per_change"), Some(45));
        assert_eq!(b.provisional(), vec!["green", "yellow"]);
        assert_eq!(b.cap("green", "seconds_each_round"), Some(120));
        assert_eq!(b.cap("", "minutes_per_change"), None);
        let seal = b.check("seal").unwrap();
        assert!(seal.command.as_deref().unwrap().contains("':(exclude)gdd/log'"));
        assert!(seal.triggered_by("touch"));
        assert_eq!(
            b.color_checks("red"),
            vec!["brief-approval", "review", "person-review"]
        );
        assert_eq!(b.color_level("green").as_deref(), Some("light"));
        assert!(b.color_asks("yellow", "brief-approval"));
        assert!(!b.color_asks("green", "brief-approval"));
        assert_eq!(
            b.zones()[0].paths,
            vec!["':(glob)<pattern>'".replace('\'', "")]
        );
        assert_eq!(b.environments().len(), 1);
        assert!(!b.uncovered_is_red());
    }

    #[test]
    fn fails_loudly() {
        assert!(Blueprint::parse("no front matter").is_err());
        assert!(Blueprint::parse("---\na: b: c\n---\n").is_err());
        assert!(Blueprint::parse("---\na: 1\na: 2\n---\n").is_err());
        assert!(Blueprint::parse("---\nlevels: [unclosed\n---\n").is_err());
    }

    #[test]
    fn old_levels_and_old_limits() {
        let b = Blueprint::parse(
            "---\nlevels:\n  light: a\n  standard: b\n  deep: c\nlimits:\n  rounds_per_change: 6\n---\nAnything no zone covers counts as red until the person classifies it.\n",
        )
        .unwrap();
        let e = b.environments();
        assert_eq!(e[0].name, "default");
        assert_eq!(e[0].models.of("deep"), Some("c"));
        assert_eq!(b.cap("yellow", "rounds_per_change"), Some(6));
        assert!(b.uncovered_is_red());
    }

    #[test]
    fn a_check_runs_each_round_unless_it_says() {
        let b = Blueprint::parse(
            "---\nchecks:\n  - id: e2e\n    type: machine\n    command: x\n    runs: before review  # once the rest pass\n    when: [':(glob)src/texts/**']\n  - id: t\n    type: machine\n    command: y\n---\n",
        )
        .unwrap();
        let c = b.checks();
        assert!(c[0].before_review());
        assert_eq!(c[0].when, vec![":(glob)src/texts/**"]);
        assert_eq!(c[1].runs, "each round");
    }

    #[test]
    fn a_check_runs_an_hour_at_most_unless_it_says() {
        let b = |timeout: &str| {
            let checks = format!("checks:\n  - id: e2e\n    type: machine\n    command: x\n{timeout}");
            Blueprint::parse(&format!("---\ncontract: gdd/1\n{checks}---\n")).unwrap()
        };
        assert_eq!(b("").check("e2e").unwrap().timeout, 3600);
        let own = b("    timeout: 90\n");
        assert_eq!(own.check("e2e").unwrap().timeout, 90);
        assert!(own.problems().is_empty(), "{:?}", own.problems());
        for wrong in ["0", "-5", "1.5", "soon", "[30]"] {
            let w = b(&format!("    timeout: {wrong}\n"));
            assert_eq!(w.check("e2e").unwrap().timeout, 3600, "{wrong}");
            assert!(w.problems()[0].starts_with("gate e2e has timeout "), "{:?}", w.problems());
        }
    }

    #[test]
    fn a_change_is_in_use_from_its_ship_unless_the_blueprint_says_from_a_release() {
        let b = |closing: &str| Blueprint::parse(&format!("---\ncontract: gdd/1\n{closing}---\n")).unwrap();
        assert!(!b("").closes_from_release());
        assert!(!b("closing:\n  days: 7\n").closes_from_release());
        for (from, release) in [("ship", false), ("release", true)] {
            let said = b(&format!("closing:\n  days: 7\n  from: {from}\n"));
            assert_eq!(said.closes_from_release(), release);
            assert!(said.problems().is_empty(), "{:?}", said.problems());
        }
        let wrong = b("closing:\n  days: 7\n  from: deploy\n");
        assert!(!wrong.closes_from_release());
        assert_eq!(wrong.problems(), vec!["closing.from is neither ship nor release: a change is in use from its ship"]);
    }

    #[test]
    fn provisional_names_the_colors_still_to_decide_and_never_red() {
        let b = |front: &str| Blueprint::parse(&format!("---\ncontract: gdd/1\n{front}\n---\n")).unwrap();
        let some = b("provisional: [green, yellow]");
        assert_eq!(some.provisional(), vec!["green", "yellow"]);
        assert!(some.problems().is_empty(), "{:?}", some.problems());
        let red = b("provisional: [yellow, red]");
        assert_eq!(red.provisional(), vec!["yellow"]);
        assert!(red.problems().iter().any(|p| p.contains("provisional names red")));
        for wrong in ["provisional: yellow", "provisional: [yellow, blue]"] {
            let w = b(wrong);
            assert!(w.provisional().is_empty(), "{wrong}");
            assert!(w.problems().iter().any(|p| p.contains("not a list of colors")), "{wrong}");
        }
        assert!(b("parallel: 2").provisional().is_empty());
    }

    #[test]
    fn adjust_names_the_figures_that_open_a_proposal() {
        let b = |front: &str| Blueprint::parse(&format!("---\ncontract: gdd/1\n{front}\n---\n")).unwrap();
        let ok = b("adjust:\n  sent_back: 3\n  silent_runs: 50");
        assert_eq!((ok.adjust_figure("sent_back"), ok.adjust_figure("silent_runs")), (Some(3), Some(50)));
        assert_eq!(ok.adjust_figure("approved_unchanged"), None);
        assert!(ok.problems().is_empty(), "{:?}", ok.problems());
        let wrong = b("adjust:\n  sent_back: 0\n  escapes: 2");
        assert!(wrong.problems().iter().any(|p| p.contains("adjust.sent_back is not a whole number")));
        assert!(wrong.problems().iter().any(|p| p.contains("adjust has escapes")));
    }

    #[test]
    fn the_old_name_of_adjust_is_read_where_adjust_is_not_there() {
        let b = |front: &str| Blueprint::parse(&format!("---\ncontract: gdd/1\n{front}\n---\n")).unwrap();
        let old = b("harden:\n  sent_back: 3\n  silent_runs: 0");
        assert_eq!(old.adjust_figure("sent_back"), Some(3));
        // Its problems name the key the file has.
        assert_eq!(old.problems(), vec!["harden.silent_runs is not a whole number from 1 on: it opens nothing"]);
        let both = b("adjust:\n  sent_back: 5\nharden:\n  sent_back: 3\n  silent_runs: 50");
        assert_eq!((both.adjust_figure("sent_back"), both.adjust_figure("silent_runs")), (Some(5), None));
        assert_eq!(both.problems(), vec!["harden is the old name of adjust: only adjust is read"]);
    }
}
