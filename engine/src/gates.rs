//! Which gates apply, in which order, and running each one with
//! its command, its exit code, its seconds by the clock and its last lines. Nothing paraphrased.

use crate::blueprint::{Blueprint, Check, Scope};
use crate::log::{self, Entry};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

pub const SEAL_COMMAND: &str = "git diff --exit-code <start> HEAD -- gdd features AGENTS.md CLAUDE.md .agents .claude .github/CODEOWNERS <sealed paths> ':(exclude)gdd/log' ':(exclude)gdd/backlog.md'";

pub(crate) fn paths_for<'a>(root: &Path, touched: &'a [String], looks_at: &[String]) -> Result<std::borrow::Cow<'a, [String]>, String> {
    if looks_at.is_empty() {
        Ok(std::borrow::Cow::Borrowed(touched))
    } else {
        crate::git::match_paths(root, touched, looks_at).map(std::borrow::Cow::Owned)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub check: String,
    pub command: String,
    pub looks_at: Vec<String>,
    pub after: Vec<String>,
    pub(crate) scope: Option<Scope>,
    pub(crate) selected_by: Vec<String>,
    /// `each round` or `before review`.
    pub tier: String,
    /// Why it doesn't run, when it doesn't: its `when` wasn't touched, or it isn't a machine gate.
    pub skipped: Option<String>,
    /// The seconds it may run, from its `timeout` in the blueprint.
    pub timeout: u64,
    /// What in its output makes it fail whatever its exit, from its `fails_on` in the blueprint.
    pub fails_on: Vec<String>,
    pub custom_failure_ids: bool,
    pub junit: Option<String>,
    /// Why it fails whatever its command gives, when the layer saw what the command can't: for
    /// the seal, a path that differs only by case from one it protects.
    pub fails_for: Option<String>,
}

impl Planned {
    pub(crate) fn machine(check: Check, touched: &dyn Fn(&[String]) -> bool) -> Self {
        let skipped = if !check.when.is_empty() && !touched(&check.when) {
            Some(format!("{NOT_TOUCHED} {}", check.when.join(" ")))
        } else if check.id != "seal" && check.command.is_none() {
            Some("it has no command".into())
        } else {
            None
        };
        Self {
            check: check.id,
            command: check.command.unwrap_or_default(),
            looks_at: check.when,
            after: check.after,
            scope: check.scope.iter().copied().max(),
            selected_by: vec![],
            tier: check.runs,
            skipped,
            timeout: check.timeout,
            fails_on: check.fails_on,
            custom_failure_ids: check.custom_failure_ids,
            junit: check.junit,
            fails_for: None,
        }
    }

    pub(crate) fn seal(bp: &Blueprint) -> Self {
        if let Some(gate) = bp.check("seal").filter(|c| c.kind == "machine") {
            return Self::machine(gate, &|_| true);
        }
        Self {
            check: "seal".into(),
            command: SEAL_COMMAND.into(),
            looks_at: vec![],
            after: vec![],
            scope: None,
            selected_by: vec![],
            tier: "each round".into(),
            skipped: None,
            timeout: crate::blueprint::CHECK_TIMEOUT,
            fails_on: vec![],
            custom_failure_ids: false,
            junit: None,
            fails_for: None,
        }
    }

    fn tier_order(&self) -> u8 {
        if self.check == "seal" {
            0
        } else if self.tier == "before review" {
            2
        } else {
            1
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FailureCounts {
    pub failed: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    pub check: String,
    pub command: String,
    pub exit: Option<i32>,
    pub seconds: Option<f64>,
    pub tail: String,
    pub passed: bool,
    /// Whether it only reports in this run, by its `state` or in quarantine: what it rejects
    /// stops nothing.
    pub reports: bool,
    pub junit_failures: Option<std::collections::BTreeSet<String>>,
    pub(crate) junit_files: BTreeMap<String, String>,
    pub(crate) junit_counts: FailureCounts,
    pub(crate) debt_clear: bool,
}

impl Ran {
    /// How the check came out, the one word the log, the facts and the screen all give: `pass`,
    /// `fail`, or `reported` for what a check that only reports rejected, which nobody counts as
    /// a failure.
    pub fn result(&self) -> &'static str {
        match (self.passed, self.reports) {
            (true, _) => "pass",
            (false, true) => "reported",
            (false, false) => "fail",
        }
    }

    /// Whether it stops the change: it failed, and it doesn't only report.
    pub fn blocks(&self) -> bool {
        self.result() == "fail"
    }

    /// Mark a plan-defined failure even when the runner has already failed.
    /// The caller can keep this failure out of debt comparison.
    pub fn failing_on(&mut self, output: &Path, fails_on: &[String]) -> bool {
        if fails_on.is_empty() {
            return false;
        }
        // Output that is no UTF-8 is read both ways, with a mark for each stray byte and byte by
        // byte as Latin-1: a string with an accent matches the reading that kept it.
        let bytes = std::fs::read(output).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        let latin1: String = match &text {
            std::borrow::Cow::Owned(_) => bytes.iter().map(|byte| *byte as char).collect(),
            std::borrow::Cow::Borrowed(_) => String::new(),
        };
        let holds = |one: &&String| text.contains(one.as_str()) || latin1.contains(one.as_str());
        if let Some(held) = fails_on.iter().find(holds) {
            // Keep the existing diagnostic on an ordinary nonzero exit. With a JUnit report,
            // explain why the console match also keeps the failure out of debt comparison.
            if self.passed || self.junit_failures.is_some() {
                let why = format!("its output holds {held:?}, which the blueprint's fails_on says is no pass");
                self.tail = if self.tail.is_empty() { why } else { format!("{}\n{why}", self.tail) };
            }
            self.passed = false;
            return true;
        }
        false
    }

    /// The same run, failed for what the layer saw and its command can't, said at the end of its
    /// tail.
    pub fn failing_for(mut self, why: Option<&String>) -> Ran {
        if let Some(why) = why {
            self.tail = if self.tail.is_empty() { why.clone() } else { format!("{}\n{why}", self.tail) };
            self.passed = false;
        }
        self
    }

    pub fn to_json(&self) -> serde_json::Value {
        let mut entry = serde_json::json!({
            "gate": self.check,
            "seconds": self.seconds,
            "command": self.command,
            "exit": self.exit,
            "tail": self.tail,
            "result": self.result(),
        });
        if let Some(ids) = &self.junit_failures {
            entry["failure_ids"] = serde_json::json!(ids);
        }
        if self.reports {
            entry["reports"] = true.into();
        }
        if self.debt_clear {
            entry["debt_clear"] = true.into();
        }
        entry
    }
}

/// Quote a word for `sh`.
pub fn quote(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:@+=,".contains(c))
    {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

pub(crate) fn quote_words<'a>(words: impl IntoIterator<Item = &'a String>) -> String {
    words
        .into_iter()
        .map(|word| quote(word))
        .collect::<Vec<_>>()
        .join(" ")
}

fn path_arguments(paths: &[String]) -> String {
    paths.iter().map(|path| {
        if path.starts_with('-') {
            quote(&format!("./{path}"))
        } else {
            quote(path)
        }
    }).collect::<Vec<_>>().join(" ")
}

/// Values for a gate's command. Hashes can be used inside the command's own quotes.
/// Each path in `<touched>` and `<sealed paths>` receives its own shell quoting.
#[derive(Debug, Clone, Copy)]
pub struct Fill<'a> {
    pub start: &'a str,
    pub since: &'a str,
    pub base: Option<&'a str>,
    pub sealed: &'a [String],
    pub touched: &'a [String],
}

/// Fill a check's command, or say which placeholder it still holds, which the layer doesn't
/// fill: run as written, it would fail on every change, or judge nothing.
pub fn fill(command: &str, f: &Fill) -> Result<String, String> {
    let mut template = std::borrow::Cow::Borrowed(command);
    for (marker, hash) in [("<start>", Some(f.start)), ("<since>", Some(f.since)), ("<base>", f.base)] {
        if let Some(hash) = hash.filter(|hash| crate::log::is_hash(hash)) && template.contains(marker) {
            template = std::borrow::Cow::Owned(template.replace(marker, hash));
        }
    }
    // A template phrase can contain a known placeholder of its own. Check for the phrase
    // after expanding hashes and before inserting filenames that happen to contain angle brackets.
    let syntax = template.replace("<sealed paths>", "paths").replace("<touched>", "paths");
    if let Some(held) = placeholder(&syntax) {
        return Err(held);
    }
    let mut filled = String::new();
    let mut from = 0;
    for (at, marker) in placeholders(&template) {
        filled.push_str(&template[from..at]);
        match marker {
            "<sealed paths>" if f.sealed.is_empty() && filled.ends_with(' ') => {
                filled.pop();
            }
            "<sealed paths>" => filled.push_str(&path_arguments(f.sealed)),
            "<touched>" => filled.push_str(&path_arguments(f.touched)),
            _ => return Err(marker.to_string()),
        }
        from = at + marker.len();
    }
    filled.push_str(&template[from..]);
    Ok(filled)
}

/// The first `<...>` in a command that reads as a placeholder nobody filled: a phrase, as the
/// blueprint's template writes them (`<the command that runs the tests>`), or a value the layer
/// supplies, such as `<start>` or `<since>`, when there was nothing to put there. A
/// phrase is a letter after `<`, then three words or more, as all the template's are, with the
/// punctuation of a sentence and no `.` or `/`, which a shell redirection to a file would have.
/// One word or two are the command's own, such as the tags in `grep -F '<main>' index.html` and
/// `grep -F '<input disabled>' index.html`.
pub fn placeholder(command: &str) -> Option<String> {
    placeholders(command).find(|(_, marker)| *marker != "<sealed paths>").map(|(_, p)| p.to_string())
}

fn placeholders(command: &str) -> impl Iterator<Item = (usize, &str)> {
    let b = command.as_bytes();
    command.match_indices('<').filter_map(move |(i, _)| {
        // `<<EOF` is a heredoc, `<(` a process substitution, `< file` a redirection.
        if i > 0 && b[i - 1] == b'<' || !b.get(i + 1).is_some_and(u8::is_ascii_alphabetic) {
            return None;
        }
        let rest = &command[i + 1..];
        let end = rest.find(['>', '<'])?;
        if rest.as_bytes()[end] != b'>' {
            return None;
        }
        let inside = &rest[..end];
        if inside.trim_end() == inside
            && (inside.split_whitespace().count() >= 3
                || matches!(inside, "start" | "base" | "since" | "touched" | "sealed paths"))
            && inside
                .chars()
                .all(|c| c.is_alphanumeric() || " ,;:'`()_-".contains(c))
        {
            return Some((i, &command[i..i + end + 2]));
        }
        None
    })
}

/// Files explicitly named by a machine gate. The approved command can use shell operators and
/// quoted paths. Only literal words are considered, and only tracked files at the given start.
pub(crate) fn ci_path(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    matches!(path.as_str(), ".gitlab-ci.yml" | "jenkinsfile")
        || path.starts_with(".github/workflows/") || path.starts_with(".circleci/")
}

pub(crate) fn judge_paths(
    root: &std::path::Path, bp: &Blueprint, start: Option<&str>,
) -> Result<std::collections::BTreeSet<String>, String> {
    let candidates = bp.checks().into_iter().filter(|gate| gate.kind == "machine")
        .flat_map(|gate| [gate.command, gate.run_whole]).flatten()
        .chain(bp.affected().map(str::to_string))
        .flat_map(|command| command_paths(&command)).collect();
    tracked_paths(root, start, &candidates)
}

fn command_paths(command: &str) -> Vec<String> {
    let mut command = command.to_string();
    let markers: Vec<_> = placeholders(&command).map(|(at, marker)| (at, marker.len())).collect();
    for (at, len) in markers.into_iter().rev() {
        command.replace_range(at..at + len, " ");
    }
    crate::launch::shell_words(&command).unwrap_or_default().into_iter()
        .filter_map(|word| {
            let path = if word.starts_with('-') {
                word.split_once('=')?.1
            } else {
                &word
            };
            crate::color::clean_path(path).ok()
        })
        .collect()
}

fn tracked_paths(
    root: &Path, start: Option<&str>, candidates: &std::collections::BTreeSet<String>,
) -> Result<std::collections::BTreeSet<String>, String> {
    if candidates.is_empty() {
        return Ok(Default::default());
    }
    let tracked = if let Some(start) = start.filter(|commit| crate::log::is_hash(commit)) {
        crate::git::tree_paths(root, start, candidates)?
    } else {
        let paths = candidates.iter().map(|path| format!(":(literal){path}")).collect::<Vec<_>>();
        crate::git::ls_files(root, &paths)?
    };
    Ok(tracked.into_iter().filter(|path| candidates.contains(path)).collect())
}

pub(crate) fn commands_without_paths(root: &Path, bp: &Blueprint, start: Option<&str>) -> Result<Vec<String>, String> {
    let commands: Vec<_> = bp.checks().into_iter().filter(|gate| gate.kind == "machine" && gate.id != "seal")
        .filter_map(|gate| Some((gate.id, command_paths(gate.command.as_deref()?)))).collect();
    let candidates = commands.iter().flat_map(|(_, paths)| paths.iter().cloned()).collect();
    let tracked = tracked_paths(root, start, &candidates)?;
    Ok(commands.into_iter().filter(|(_, paths)| !paths.iter().any(|path| tracked.contains(path)))
        .map(|(id, _)| id).collect())
}

/// The placeholder a line of the person's still holds, read as a check's command is: what
/// `placeholder` finds, or a line that is nothing but one `<...>`, as the templates' shortest are
/// (`<why>`, `<how>`). The flags that take their words, a brief's `## Closing it` and its
/// `## Undoing it` all read it here, so a line that starts with `<` and says something, such as
/// `< 200 ms at the 95th percentile`, holds none.
pub fn unfilled(line: &str) -> Option<String> {
    let line = line.trim();
    let inside = line.strip_prefix('<').and_then(|l| l.strip_suffix('>'));
    let whole = inside.is_some_and(|i| i.starts_with(char::is_alphabetic) && !i.contains(['<', '>']));
    placeholder(line).or_else(|| whole.then(|| line.to_string()))
}

/// The `seal` check's command for a change, with its `<start>` and its sealed paths from the log,
/// each quoted for `sh`, which runs it.
pub fn seal_command(bp: &Blueprint, start: &str, sealed: &[String]) -> String {
    let template = bp
        .check("seal")
        .and_then(|c| c.command)
        .unwrap_or_else(|| SEAL_COMMAND.to_string());
    template
        .replace("<start>", &quote(start))
        .replace("<sealed paths>", &path_arguments(sealed))
        .replace("  ", " ")
}

/// Plan from the touched paths in `gdd/2`. In `gdd/1`, the color and zone lists also select
/// gates, and their tiers still govern their order.
pub(crate) fn product_touch_gate(bp: &Blueprint, gate: &Check) -> bool {
    gate.kind == "machine" && !matches!(gate.id.as_str(), "seal" | "hidden")
        && gate.triggered_by("touch") && !bp.mutates_tests(&gate.id)
        && gate.command.as_ref().is_some_and(|command| !command.trim().is_empty())
}

pub fn plan(
    bp: &Blueprint,
    color: &str,
    touched: &dyn Fn(&Check) -> bool,
    zone_checks: &[String],
) -> Vec<Planned> {
    if bp.gate_key() == "gates" {
        let mut out = vec![Planned::seal(bp)];
        out.extend(bp.checks().into_iter()
            .filter(|c| c.kind == "machine" && c.id != "seal" && c.triggered_by("touch"))
            .map(|c| {
                let applies = touched(&c);
                Planned::machine(c, &|_| applies)
            }));
        return out;
    }
    let mut wanted: Vec<String> = bp.color_checks(color);
    for c in zone_checks {
        if !wanted.contains(c) {
            wanted.push(c.clone());
        }
    }
    let mut out = vec![];
    for id in &wanted {
        let Some(check) = bp.check(id) else {
            out.push(Planned {
                check: id.clone(),
                command: String::new(),
                looks_at: vec![],
                after: vec![],
                scope: None,
                selected_by: vec![],
                tier: "each round".into(),
                skipped: Some("the blueprint does not list this gate".into()),
                timeout: crate::blueprint::CHECK_TIMEOUT,
                fails_on: vec![],
                custom_failure_ids: false,
                junit: None,
                fails_for: None,
            });
            continue;
        };
        if check.kind != "machine" || (check.id != "seal" && !check.triggered_by("touch")) {
            continue;
        }
        let applies = touched(&check);
        out.push(Planned::machine(check, &|_| applies));
    }
    // seal first, then each round, then before review, each in the blueprint's order.
    out.sort_by_key(Planned::tier_order);
    out
}

/// Passes that judged the change. Owed checks run after shipping, and probes live in the journal.
pub(crate) fn full_runs(entries: &[Entry]) -> impl DoubleEndedIterator<Item = &Value> {
    log::events(entries).into_iter().map(|(_, v)| v)
        .filter(|v| log::step(v) == "gates" && v["owed"] != true)
}

pub(crate) fn checks_in(run: &Value) -> impl Iterator<Item = &Value> {
    run["gates"].as_array().into_iter().flatten()
}

pub(crate) fn first_failure(run: &Value) -> Option<&Value> {
    checks_in(run).find(|c| c["result"] == "fail" && c["reports"] != true && c["gate"].is_string())
}

pub(crate) fn recorded_seconds(record: &Value) -> Option<f64> {
    record["seconds"].as_f64().filter(|s| s.is_finite() && *s >= 0.0)
}

/// Use the log to prioritize gates whose prerequisites have been placed.
pub(crate) fn order(plan: &mut [Planned], entries: &[Entry]) -> String {
    order_by_cost(plan, entries, None)
}

pub(crate) fn order_by_cost(plan: &mut [Planned], entries: &[Entry], cheap_seconds: Option<f64>) -> String {
    let mut runs = full_runs(entries);
    let last = runs.next_back();
    let failed = last.and_then(first_failure)
        .and_then(|c| c["gate"].as_str());
    let mut samples: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for check in runs.chain(last).flat_map(checks_in) {
        if let (Some(id), Some(seconds)) = (check["gate"].as_str(), recorded_seconds(check)) {
            samples.entry(id).or_default().push(seconds);
        }
    }
    let median: BTreeMap<_, _> = samples.into_iter().map(|(id, mut times)| {
        times.sort_by(f64::total_cmp);
        let middle = times.len() / 2;
        let seconds = if times.len() % 2 == 0 {
            times[middle - 1].midpoint(times[middle])
        } else {
            times[middle]
        };
        (id, seconds)
    }).collect();
    if let Some(cheap_seconds) = cheap_seconds {
        for gate in plan.iter_mut().filter(|gate| gate.check != "seal") {
            if median.get(gate.check.as_str()).is_some_and(|seconds| *seconds > cheap_seconds) {
                gate.tier = "before review".into();
            }
        }
    }
    // An older gate can follow a scoped prerequisite without moving that prerequisite ahead of a lower scope.
    loop {
        let scopes: BTreeMap<_, _> = plan.iter().filter(|gate| gate.check != "seal")
            .filter_map(|gate| Some((gate.check.clone(), gate.scope?))).collect();
        let mut changed = false;
        for gate in plan.iter_mut().filter(|gate| gate.check != "seal") {
            let needed = gate.after.iter().filter_map(|id| scopes.get(id)).copied().max();
            if needed > gate.scope {
                gate.scope = needed;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    if cheap_seconds.is_some() {
        // A cheap gate can only run after all its prerequisites. An expensive prerequisite
        // puts its dependents in the same tier.
        loop {
            let expensive: std::collections::BTreeSet<_> = plan.iter()
                .filter(|gate| gate.skipped.is_none() && gate.tier == "before review")
                .map(|gate| (gate.scope, gate.check.clone())).collect();
            let mut changed = false;
            for gate in plan.iter_mut().filter(|gate| gate.tier != "before review") {
                if gate.after.iter().any(|id| expensive.contains(&(gate.scope, id.clone()))) {
                    gate.tier = "before review".into();
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }
    let failed_last = |p: &Planned| Some(p.check.as_str()) == failed;
    let seconds = |p: &Planned| median.get(p.check.as_str()).copied().unwrap_or(f64::INFINITY);
    // The sort is stable, so ties and untimed checks follow the blueprint.
    plan.sort_by(|a, b| {
        (a.check != "seal").cmp(&(b.check != "seal"))
            .then_with(|| a.scope.cmp(&b.scope))
            .then_with(|| a.tier_order().cmp(&b.tier_order()))
            .then_with(|| failed_last(b).cmp(&failed_last(a)))
            .then_with(|| seconds(a).total_cmp(&seconds(b)))
    });
    for i in 0..plan.len() {
        let Some(ready) = plan[i..].iter().position(|gate| {
            gate.after.iter().all(|id| plan[i..].iter().all(|other| other.check != *id))
        }) else { break };
        plan[i..=i + ready].rotate_right(1);
    }
    plan.iter().filter(|p| p.skipped.is_none()).map(|p| {
        match p.check.as_str() {
            "seal" => "seal (always first)".into(),
            check if failed_last(p) => format!("{check} (failed last)"),
            check => match median.get(check) {
                Some(seconds) => format!("{check} {seconds:.1} s"),
                None => format!("{check} (blueprint order)"),
            },
        }
    }).collect::<Vec<_>>().join(", ")
}

/// The last `n` lines of an output, without trailing blank lines.
pub fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    let from = lines.len().saturating_sub(n);
    lines[from..].join("\n")
}

/// Seconds from the project's `gdd-gate` runner line or the older `gdd-check` line.
pub fn runner_seconds(text: &str) -> Option<f64> {
    text.lines().rev().find_map(|l| {
        let l = l.trim();
        let json = l.strip_prefix("gdd-gate ").or_else(|| l.strip_prefix("gdd-check "))?;
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        v.get("seconds")?.as_f64()
    })
}

/// The gates named in a zone's feature, including older `@check:<id>` tags.
pub fn zone_gate_checks(feature: &str) -> Vec<String> {
    let mut out = vec![];
    for word in feature.split_whitespace() {
        if let Some(id) = word.strip_prefix("@gate:").or_else(|| word.strip_prefix("@check:")) {
            let id = id.trim_end_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
            if !id.is_empty() && !out.iter().any(|x| x == id) {
                out.push(id.to_string());
            }
        }
    }
    out
}

/// The rules of a zone's feature, each with the gates its scenarios name (decision 217).
pub fn zone_gate_rules(feature: &str) -> Vec<(String, Vec<String>)> {
    let mut rules: Vec<(String, Vec<String>)> = vec![];
    for line in feature.lines().map(str::trim) {
        if let Some(rule) = line.strip_prefix("Rule:") {
            rules.push((rule.trim().to_string(), vec![]));
        } else if line.starts_with('@')
            && let Some((_, checks)) = rules.last_mut()
        {
            for id in zone_gate_checks(line) {
                if !checks.contains(&id) {
                    checks.push(id);
                }
            }
        }
    }
    rules
}

/// How the reason a check was left out starts when the change touched none of its `when`: it
/// didn't apply, which is no check that failed to run.
pub const NO_TOUCHED_TESTS: &str = "the change touched no tests this gate looks at";

pub const NOT_TOUCHED: &str = "the change touched none of";

/// The lines kept of a check that only reports, whose output is the reviewer's map: five would
/// keep the tool's closing table and lose what survived (decision 150).
pub const MAP_LINES: usize = 60;

/// How the output of a check stopped at its timeout ends, after the seconds: whose limit it was.
pub const PAST_ITS_TIMEOUT: &str = "it ran past its timeout, the gate's own key in the blueprint, in seconds (3600 where it gives none)";

/// The same for the blueprint's install, which has no key of its own.
pub const PAST_AN_INSTALL: &str = "the blueprint's install gets the time of a gate with no timeout";

/// The signals that tell the layer itself to stop: a key pressed, the end a tool asks for when
/// its time runs out, a terminal that went away. A check runs in a group of its own, which none of
/// them reaches, so while one runs the layer holds them: it stops the check and what it started,
/// and then goes as the signal asked.
#[cfg(unix)]
pub(crate) mod stop {
    use std::sync::atomic::{AtomicI32, Ordering};

    const SIGNALS: [libc::c_int; 4] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT];

    /// The signal that came while they were held, or 0.
    static TOLD: AtomicI32 = AtomicI32::new(0);

    extern "C" fn keep(signal: libc::c_int) {
        TOLD.store(signal, Ordering::SeqCst);
    }

    /// Take each signal with `handler`, leaving alone one the layer was started to ignore, as
    /// under `nohup`.
    fn take(handler: libc::sighandler_t) {
        for signal in SIGNALS {
            // SAFETY: `signal` swaps a handler, and `keep` only stores a number.
            unsafe {
                if libc::signal(signal, handler) == libc::SIG_IGN {
                    libc::signal(signal, libc::SIG_IGN);
                }
            }
        }
    }

    pub fn hold() {
        take(keep as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }

    pub fn told() -> bool {
        TOLD.load(Ordering::SeqCst) != 0
    }

    /// Give the signals back, and go as the one that came asked.
    pub fn release() {
        take(libc::SIG_DFL);
        let signal = TOLD.load(Ordering::SeqCst);
        if signal != 0 {
            // SAFETY: `raise` sends this process the signal, which it now takes as any other does.
            unsafe { libc::raise(signal) };
        }
    }
}

#[cfg(not(unix))]
pub(crate) mod stop {
    pub fn hold() {}
    pub fn told() -> bool {
        false
    }
    pub fn release() {}
}

/// Run a command to its end, or to `timeout` seconds: then it is stopped, with everything it
/// started, and there is no status. It is stopped too when the layer itself is told to stop, so
/// that a tool that ends `gdd` never leaves a check behind.
fn within(mut c: Command, timeout: u64) -> std::io::Result<Option<ExitStatus>> {
    // A group of its own, as a launched role has, so that stopping it stops what it started too.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    stop::hold();
    let ended = (|| {
        let mut child = c.spawn()?;
        let pid = child.id();
        let (ended, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || ended.send(child.wait()));
        // The seconds gone by are compared, and never added to: no timeout overflows a clock.
        let started = std::time::Instant::now();
        // Its end comes at once; the clock and a signal are looked at ten times a second.
        let status = loop {
            match wait.recv_timeout(Duration::from_millis(100)) {
                Ok(status) => break Some(status),
                Err(_) if stop::told() || started.elapsed().as_secs() >= timeout => break None,
                Err(_) => {}
            }
        };
        if status.is_none() {
            crate::launch::kill_group(pid);
            let _ = wait.recv();
        }
        status.transpose()
    })();
    stop::release();
    ended
}

/// What a check wrote, whatever its encoding: read as bytes and decoded with a mark for each one
/// that is no UTF-8. Read as text, a run that printed Latin-1 came out empty, and passed with
/// `Ran 0 tests` in it.
fn read_lossy(output: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(output).unwrap_or_default()).into_owned()
}

/// Run one check's command with `sh -c` in a directory, with the plan's `env` added to the layer's
/// own, standard input closed, its output to a file, and say what came out in its last `lines`
/// lines. One that runs past `timeout` seconds is stopped and has failed: its output ends saying
/// so, and `past` says whose limit that was.
pub fn run_check(
    (dir, env): (&Path, &[(String, String)]),
    check: &str,
    command: &str,
    output: &Path,
    lines: usize,
    timeout: u64,
    past: &str,
) -> Ran {
    let started = std::time::Instant::now();
    let ended = crate::runs::create_new(output).and_then(|f| {
        let mut c = Command::new("sh");
        c.arg("-c").arg(command).current_dir(dir).envs(env.iter().map(|(k, v)| (k, v))).stdin(Stdio::null());
        match f.try_clone() {
            Ok(e) => c.stderr(e),
            Err(_) => c.stderr(Stdio::null()),
        };
        c.stdout(f);
        within(c, timeout)
    });
    let clock = started.elapsed().as_secs_f64();
    let text = read_lossy(output);
    let seconds = runner_seconds(&text).unwrap_or((clock * 100.0).round() / 100.0);
    let mut t = tail(&text, lines);
    let exit = match ended {
        Ok(Some(status)) => status.code(),
        Ok(None) => {
            let stopped = format!("stopped after {timeout} seconds, with everything it started: {past}");
            t = if t.is_empty() { stopped } else { format!("{t}\n{stopped}") };
            None
        }
        Err(e) => {
            t = format!("it could not run: {e}");
            None
        }
    };
    Ran {
        check: check.into(),
        command: command.into(),
        exit,
        seconds: Some(seconds),
        tail: t,
        passed: exit == Some(0),
        reports: false,
        junit_failures: None,
        junit_files: BTreeMap::new(),
        junit_counts: FailureCounts::default(),
        debt_clear: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bp() -> Blueprint {
        Blueprint::parse(
            "---\nchecks:\n  - id: e2e\n    type: machine\n    command: python3 e2e.py\n    runs: before review\n    when: [':(glob)src/texts/**']\n  - id: tests\n    type: machine\n    command: make test\n  - id: seal\n    type: machine\n    command: \"git diff --exit-code <start> HEAD -- gdd features <sealed paths> ':(exclude)gdd/log'\"\n  - id: review\n    type: reviewer\ncolors:\n  green:\n    checks: [e2e, tests, seal, review]\n---\n",
        )
        .unwrap()
    }

    #[test]
    fn seal_goes_first_and_slow_checks_last() {
        let p = plan(&bp(), "green", &|_| true, &[]);
        let ids: Vec<&str> = p.iter().map(|x| x.check.as_str()).collect();
        assert_eq!(ids, vec!["seal", "tests", "e2e"]);
        let p = plan(&bp(), "green", &|_| false, &[]);
        assert!(p[2].skipped.as_ref().unwrap().contains("touched none"));
    }

    #[test]
    fn the_seal_command_takes_start_and_paths() {
        let c = seal_command(
            &bp(),
            "abc",
            &["tests/t one.py".into(), "gdd/briefs/x.md".into()],
        );
        assert_eq!(
            c,
            "git diff --exit-code abc HEAD -- gdd features 'tests/t one.py' gdd/briefs/x.md ':(exclude)gdd/log'"
        );
        // <start> reaches a shell: it is quoted like the paths.
        let c = seal_command(&bp(), "abc; touch pwned", &[]);
        assert!(
            c.starts_with("git diff --exit-code 'abc; touch pwned' HEAD --"),
            "{c}"
        );
    }

    #[test]
    fn every_command_is_filled_and_a_placeholder_left_is_named() {
        let h = "0123456789abcdef0123456789abcdef01234567";
        let f = Fill {
            start: h,
            since: h,
            base: Some(h),
            sealed: &["tests/a b.sh".into()],
            touched: &[],
        };
        assert_eq!(
            fill(
                "git rev-parse --verify --quiet \"<start>^{commit}\" > /dev/null && scan --log-opts=\"<start>..HEAD\" <base>",
                &f
            )
            .unwrap(),
            format!(
                "git rev-parse --verify --quiet \"{h}^{{commit}}\" > /dev/null && scan --log-opts=\"{h}..HEAD\" {h}"
            )
        );
        assert_eq!(
            fill("ls <sealed paths> 2>&1 < /dev/null", &f).unwrap(),
            "ls 'tests/a b.sh' 2>&1 < /dev/null"
        );
        assert_eq!(
            fill("x <the head commit>", &f).unwrap_err(),
            "<the head commit>",
            "a phrase is a placeholder nobody filled"
        );
        assert!(fill("<lint command from the constitution>", &f).is_err());
        // Not a hash, or no base: <start> and <base> stay, and are named.
        let bad = Fill {
            start: "main; rm -rf x",
            since: "",
            base: None,
            sealed: &[],
            touched: &[],
        };
        assert_eq!(fill("git diff <start>", &bad).unwrap_err(), "<start>");
        assert_eq!(fill("git diff <base> HEAD", &bad).unwrap_err(), "<base>");
        // One word or two that aren't the layer's to fill are the command's own: a tag, most often.
        for tags in ["grep -F '<main>' a.html", "grep '<div>' a.html", "grep '</main>' a.html", "x <head>", "grep -F '<input disabled>' a.html"] {
            assert_eq!(fill(tags, &f), Ok(tags.into()));
        }
        assert_eq!(fill("cat <<EOF > out", &f), Ok("cat <<EOF > out".into()));
        assert_eq!(placeholder("sort <in.txt >out.txt"), None);
    }

    #[test]
    fn a_line_of_the_persons_holds_a_placeholder_as_a_command_does_or_is_one() {
        for left in ["<why>", " <how it is undone> ", "it waits on <the service it calls first>", "<start>"] {
            assert!(unfilled(left).is_some(), "{left:?}");
        }
        for filled in ["< 200 ms at the 95th percentile", "<200 ms", "fewer than 5 calls, < 1 a day", "the <main> tag shows", "p95 < 200 and > 100"] {
            assert_eq!(unfilled(filled), None, "{filled:?}");
        }
    }

    #[test]
    fn tails_and_runner_lines() {
        assert_eq!(tail("a\nb\nc\nd\ne\nf\n\n", 5), "b\nc\nd\ne\nf");
        assert_eq!(
            runner_seconds("ok\ngdd-check {\"check\":\"tests\",\"seconds\":7,\"exit\":0}\n"),
            Some(7.0)
        );
        assert_eq!(
            zone_gate_checks(
                "@zone:pay\n  Rule: x\n    @check:prices\n    Scenario: y\n    @check:review\n"
            ),
            vec!["prices", "review"]
        );
    }

    #[test]
    fn runs_a_command() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("o.txt");
        let r = run_check((dir.path(), &[]), "x", "echo one; echo two >&2; exit 3", &out, 5, 60, "");
        assert_eq!(r.exit, Some(3));
        assert!(!r.passed);
        assert!(r.tail.contains("one") && r.tail.contains("two"));
    }

    #[test]
    fn stops_a_command_at_its_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("o.txt");
        let r = run_check((dir.path(), &[]), "x", "echo waiting; sleep 30", &out, 5, 2, PAST_ITS_TIMEOUT);
        assert_eq!((r.exit, r.passed), (None, false));
        assert!(r.seconds.unwrap() < 10.0, "{:?}", r.seconds);
        let (said, stopped) = r.tail.split_once('\n').unwrap();
        assert_eq!(said, "waiting");
        assert!(PAST_ITS_TIMEOUT.contains(&crate::blueprint::CHECK_TIMEOUT.to_string()));
        assert!(stopped.starts_with("stopped after 2 seconds") && stopped.contains("timeout"), "{stopped}");
    }
}
