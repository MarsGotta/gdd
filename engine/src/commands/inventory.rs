//! Measure commands a project already runs, on clean copies of its current commit.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

struct Candidate {
    id: String,
    command: String,
    hint: String,
}

impl Candidate {
    fn new(id: impl Into<String>, command: impl Into<String>) -> Self {
        let (id, command) = (id.into(), command.into());
        Self { hint: format!("{id} {command}"), id, command }
    }
}

fn candidates(root: &Path, head: &str, given: &[String]) -> R<Vec<Candidate>> {
    if !given.is_empty() {
        let mut ids = BTreeSet::new();
        return given
            .iter()
            .map(|one| {
                let (id, command) = one
                    .split_once('=')
                    .ok_or_else(|| Fail::usage("use --command '<id>=<cmd>'"))?;
                check_id(id)?;
                if id == "seal" || command.trim().is_empty() || !ids.insert(id) {
                    return Err(Fail::usage(format!(
                        "{id}: give each command a distinct id other than seal and a command to run"
                    )));
                }
                Ok(Candidate::new(id, command))
            })
            .collect();
    }
    let mut found = BTreeMap::new();
    if let Some(package) = git::show(root, head, "package.json")
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    {
        for (name, script) in package["scripts"].as_object().into_iter().flatten() {
            if !(name.starts_with("test") || name.starts_with("lint") || name == "typecheck") {
                continue;
            }
            let Some(script) = script.as_str() else { continue };
            let id = name.to_ascii_lowercase().replace([':', '_', '.'], "-");
            if crate::valid_id(&id) {
                let mut candidate = Candidate::new(format!("npm-{id}"), format!("npm run {}", gates::quote(name)));
                candidate.hint.push_str(&format!(" {script}"));
                found.insert(candidate.id.clone(), candidate);
            }
        }
    }
    if git::show(root, head, "Cargo.toml").is_some() {
        found.insert("cargo-test".into(), Candidate::new("cargo-test", "cargo test"));
    }
    if let Some(makefile) = git::show(root, head, "Makefile") {
        for name in makefile
            .lines()
            .filter_map(|line| line.split_once(':').map(|(target, _)| target))
        {
            if name.starts_with("test") && crate::valid_id(name) {
                let candidate = Candidate::new(format!("make-{name}"), format!("make {name}"));
                found.insert(candidate.id.clone(), candidate);
            }
        }
    }
    Ok(found.into_values().collect())
}

fn ci_id(text: &str) -> String {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty())
        .collect::<Vec<_>>().join("-").to_ascii_lowercase()
}

fn ci_script(script: &Value) -> Box<dyn Iterator<Item = &str> + '_> {
    match script {
        Value::String(line) => Box::new(std::iter::once(line.as_str())),
        Value::Array(lines) => Box::new(lines.iter().flat_map(ci_script)),
        _ => Box::new(std::iter::empty()),
    }
}

fn ci_proposals(root: &Path, head: &str, tracked: &[String], skipped: &mut Vec<Value>) -> Vec<Value> {
    let mut proposals = Vec::new();
    let mut ids = BTreeSet::new();
    for file in tracked {
        let gitlab = file == ".gitlab-ci.yml";
        let github = Path::new(file).parent() == Some(Path::new(".github/workflows"))
            && matches!(Path::new(file).extension().and_then(|ext| ext.to_str()), Some("yml" | "yaml"));
        if !gitlab && !github {
            continue;
        }
        let Some(text) = git::show(root, head, file) else { continue };
        let Ok(ci) = crate::blueprint::read_yaml(&text) else {
            skipped.push(json!({"file": file, "why": "could not read CI YAML"}));
            continue;
        };
        let jobs = if gitlab { &ci } else { &ci["jobs"] };
        for (job_name, job) in jobs.as_object().into_iter().flatten() {
            if gitlab && (job_name.starts_with('.') || matches!(job_name.as_str(),
                "default" | "variables" | "workflow" | "include" | "spec"))
            {
                continue;
            }
            // GitLab's script scalars/array entries have the same unit of inventory as Actions' run blocks.
            let scripts: Vec<_> = if gitlab {
                ci_script(&job["script"]).enumerate()
                    .map(|(index, command)| (index + 1, &Value::Null, command)).collect()
            } else {
                job["steps"].as_array().into_iter().flatten().enumerate()
                    .filter_map(|(index, step)| Some((index + 1, step, step["run"].as_str()?))).collect()
            };
            for (position, step, script) in scripts {
                let step_name = step["name"].as_str().or_else(|| step["id"].as_str());
                if script.trim().is_empty() {
                    continue;
                }
                let base = format!("ci-{}-{}-{position}", ci_id(file), ci_id(job_name));
                let mut id = base.clone();
                let mut suffix = 2;
                while !ids.insert(id.clone()) {
                    id = format!("{base}-{suffix}");
                    suffix += 1;
                }
                let (scope, reason) = scope_hint(&format!("{} {script}", step_name.unwrap_or_default()))
                    .or_else(|| job["name"].as_str().and_then(scope_hint))
                    .unwrap_or_else(|| guessed_scope(job_name));
                let name = step_name.unwrap_or(job_name);
                proposals.push(json!({
                    "id": id, "type": "machine", "command": script, "on": "touch",
                    "scope": scope, "scope_guess": true, "scope_reason": reason, "measured": false,
                    "source": {"file": file, "job": job_name, "step": position, "name": name},
                }));
            }
        }
    }
    proposals
}

const SCOPES: [&str; 4] = ["form", "piece", "together", "whole"];

fn scope_hint(hint: &str) -> Option<(&'static str, String)> {
    let words = format!("-{}-", ci_id(hint));
    for (scope, signals) in [
        ("whole", &["e2e", "end-to-end", "smoke", "startup", "start", "boot", "browser", "system"][..]),
        ("together", &["integration", "integrations", "contract-between", "cross-component"]),
        ("form", &["lint", "format", "formatting", "fmt", "typecheck", "type-check", "static", "boundaries"]),
        ("piece", &["unit", "component", "isolated"]),
    ] {
        if let Some(signal) = signals.iter().find(|signal| words.contains(&format!("-{signal}-"))) {
            return Some((scope, format!("The command or its name contains {signal:?}.")));
        }
    }
    None
}

fn guessed_scope(hint: &str) -> (&'static str, String) {
    scope_hint(hint).unwrap_or_else(|| ("piece", "The command and its name give no clear scope. Starting guess for review.".into()))
}

fn failure_word(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphabetic()).any(|word| {
        matches!(word.to_ascii_lowercase().as_str(),
            "error" | "errors" | "failed" | "fail" | "failure" | "failures")
    }) || line.starts_with("not ok ")
}

fn unittest_id(line: &str) -> Option<String> {
    let name = line.strip_prefix("FAIL: ").or_else(|| line.strip_prefix("ERROR: "))
        .or_else(|| line.strip_suffix(" ... FAIL")).or_else(|| line.strip_suffix(" ... ERROR"))?;
    let (test, qualified) = name.split_once(" (")?;
    let qualified = qualified.strip_suffix(')')?;
    if test.is_empty() || test.contains(char::is_whitespace) || qualified.is_empty() {
        return None;
    }
    Some(if qualified.rsplit('.').next() == Some(test) {
        qualified.to_owned()
    } else {
        format!("{qualified}.{test}")
    })
}

/// Collect runner IDs and keep unfamiliar failure lines visible even when some IDs parse.
pub(super) fn failure_lines(text: &str, custom_ids: bool) -> (BTreeSet<String>, BTreeSet<String>) {
    parse_failure_lines(text, custom_ids, true)
}

fn parse_failure_lines(text: &str, custom_ids: bool, fallback: bool) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut ids = BTreeSet::new();
    let mut unknown = BTreeSet::new();
    let mut summaries = Vec::new();
    let mut cargo = BTreeSet::new();
    let mut pytest_errors = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let mut cargo_test = None;
    let mut unittest_counts = Vec::new();
    let mut unittest = BTreeSet::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(summary) = line.strip_prefix("FAILED (").and_then(|s| s.strip_suffix(')')) {
            unittest_counts.push((line, summary.split(", ").filter_map(|field| {
                let (name, count) = field.split_once('=')?;
                matches!(name, "failures" | "errors" | "unexpected successes")
                    .then(|| count.parse::<usize>().ok()).flatten()
            }).sum::<usize>()));
        } else if let Some(id) = unittest_id(line) {
            unittest.insert(id.clone());
            ids.insert(id);
        } else if let Some(id) = line.strip_prefix("gdd-failure:") {
            if custom_ids && !id.trim().is_empty() {
                ids.insert(id.trim().to_owned());
            } else {
                unknown.insert(line.to_owned());
            }
        } else if let Some(id) = line.strip_prefix("test ").and_then(|line| line.strip_suffix(" ... FAILED")) {
            cargo.insert(id);
            ids.insert(id.to_owned());
        } else if let Some(rest) = line.strip_prefix("FAILED ").or_else(|| line.strip_prefix("ERROR ")) {
            let id = rest.split(" - ").next().unwrap_or(rest).trim();
            if path_in(id).is_some() || !fallback && id.contains("::")
                || line.starts_with("FAILED ") && !id.is_empty() && !id.contains(' ')
            {
                ids.insert(id.to_owned());
                if line.starts_with("ERROR ") {
                    pytest_errors.insert(id);
                }
            } else {
                unknown.insert(line.to_owned());
            }
        } else if let Some(id) = line.strip_prefix("---- ").and_then(|s| s.strip_suffix(" stdout ----")) {
            cargo_test = Some(id);
        } else if line == "failures:" {
            cargo_test = None;
        } else if line.starts_with("assertion ") && line.contains(" failed") && cargo_test.is_some() {
            diagnostics.push((cargo_test.unwrap(), line));
        } else if line.starts_with("test result: FAILED.") || line.starts_with('=') && line.ends_with('=') {
            summaries.push(line);
        } else if line.starts_with('_') && line.ends_with('_') && line.contains(" ERROR ") {
            let heading = line.trim_matches('_').trim();
            diagnostics.push((heading.split_whitespace().last().unwrap_or_default(), line));
        } else if failure_word(line) {
            unknown.insert(line.to_owned());
        }
    }
    for (id, line) in diagnostics {
        let pytest = pytest_errors.iter().any(|test| test.rsplit("::").next() == Some(id));
        if !cargo.contains(id) && !pytest {
            unknown.insert(line.to_owned());
        }
    }
    for line in summaries {
        let summary = line.trim_matches('=').trim();
        if matches!(summary, "FAILURES" | "ERRORS") {
            if summary == "FAILURES" && ids.is_empty() || summary == "ERRORS" && pytest_errors.is_empty() {
                unknown.insert(line.to_owned());
            }
            continue;
        }
        let words: Vec<_> = summary.split_whitespace().collect();
        let counts: Vec<usize> = words.windows(2).filter_map(|pair| {
            let label = pair[1].trim_end_matches([';', ',']);
            if matches!(label, "failed" | "error" | "errors") { pair[0].parse().ok() } else { None }
        }).collect();
        if counts.iter().sum::<usize>() > ids.len() || counts.is_empty() && failure_word(summary) {
            unknown.insert(line.to_owned());
        } else if line.starts_with("test result: FAILED.") && !cargo.is_empty() {
            unknown.retain(|line| !line.starts_with("error: test failed, to rerun pass "));
        }
    }
    for (line, count) in unittest_counts {
        if count == 0 || count > unittest.len() {
            unknown.insert(line.to_owned());
        }
    }
    if fallback && ids.is_empty() && unknown.is_empty() && !custom_ids {
        ids.extend(text.lines().map(str::trim).filter(|line| {
            !line.is_empty() && !line.starts_with("Ran ") && *line != "OK"
                && !line.trim_matches(['=', '-']).is_empty()
                && !line.split_whitespace().next().is_some_and(|word| {
                    word.parse::<usize>().is_ok()
                        && line.split_whitespace().nth(1).is_some_and(|label| matches!(label, "passed" | "skipped" | "deselected"))
                })
        }).map(str::to_owned));
    }
    (ids, unknown)
}

/// A console ID can name a file and nested test groups where the report uses a dotted class.
fn report_spelling(id: &str) -> Option<String> {
    let (file, name) = id.split_once("::")?;
    let file = color::clean_path(path_in(file)?).ok()?;
    let (module, _) = file.rsplit_once('.')?;
    let module = module.replace('/', ".");
    let unparameterized = name.split_once('[').map_or(name, |(stem, _)| stem);
    let (groups, test) = unparameterized.rfind("::").map_or(("", name), |at| (&name[..at], &name[at + 2..]));
    let groups = groups.replace("::", ".");
    let class = if groups.is_empty() { module } else { format!("{module}.{groups}") };
    Some(format!("{class}::{test}"))
}

/// Recognize a whole runner summary, so a count embedded in an error message cannot excuse it.
fn summary_counts(line: &str) -> Option<gates::FailureCounts> {
    let summary = line.trim_matches('=').trim();
    let unittest = summary.strip_prefix("FAILED (").and_then(|line| line.strip_suffix(')'));
    let summary = unittest.unwrap_or_else(|| summary.strip_prefix("test result: FAILED.").unwrap_or(summary));
    let summary = if let Some((counts, duration)) = summary.split_once("; finished in ").or_else(|| summary.split_once(" in ")) {
        let seconds = if let Some((seconds, clock)) = duration.split_once(" (") {
            if !clock.strip_suffix(')')?.bytes().all(|byte| byte.is_ascii_digit() || byte == b':') {
                return None;
            }
            seconds
        } else {
            duration
        };
        seconds.strip_suffix('s')?.parse::<f64>().ok()?;
        counts
    } else {
        summary
    };
    let mut failed = None;
    let mut errors = None;
    for field in summary.trim().trim_end_matches(';').split([',', ';']).map(str::trim) {
        let (label, count) = if unittest.is_some() {
            field.split_once('=')?
        } else {
            let (count, label) = field.split_once(' ')?;
            (label.trim_start(), count)
        };
        let count = count.parse::<usize>().ok()?;
        let slot = match label {
            "failed" | "failures" => &mut failed,
            "error" | "errors" => &mut errors,
            "passed" | "ignored" | "measured" | "filtered out" | "skipped" | "deselected"
            | "xfailed" | "xpassed" | "warning" | "warnings" | "expected failures" => continue,
            "unexpected successes" if count == 0 => continue,
            _ => return None,
        };
        if slot.replace(count).is_some() {
            return None;
        }
    }
    (failed.is_some() || errors.is_some()).then_some(gates::FailureCounts {
        failed: failed.unwrap_or_default(),
        errors: errors.unwrap_or_default(),
    })
}

/// The report supplies case IDs and counts. Keep console failures it cannot account for.
pub(super) fn junit_diagnostics(
    text: &str, custom_ids: bool, reported: &BTreeSet<String>, counts: gates::FailureCounts, exit: i32,
) -> BTreeSet<String> {
    let (printed, mut unknown) = parse_failure_lines(text, custom_ids, false);
    unknown.extend(printed.into_iter().filter(|id| {
        !reported.contains(id) && report_spelling(id).is_none_or(|alias| !reported.contains(&alias))
    }));
    for line in text.lines().map(str::trim) {
        if let Some(summary) = summary_counts(line) {
            if summary == counts {
                unknown.remove(line);
            } else {
                unknown.insert(line.to_owned());
            }
        }
    }
    if exit != 0 && reported.is_empty() {
        unknown.insert(format!("JUnit report has no failed or errored cases despite exit {exit}"));
    }
    unknown
}

pub(super) fn failed_files(
    root: &Path, base: &str, failures: &BTreeSet<String>, text: &str, gate: &gates::Planned, ran: &gates::Ran,
) -> Option<Vec<String>> {
    let (printed, _) = parse_failure_lines(text, gate.custom_failure_ids, false);
    let mut paths = BTreeSet::new();
    for id in failures {
        let path = ran.junit_files.get(id).map(String::as_str)
            .or_else(|| path_in(id).filter(|path| git::blob_at(root, base, path).is_some()))
            .or_else(|| printed.iter().find_map(|printed| {
                (printed == id || report_spelling(printed).as_ref() == Some(id))
                    .then(|| path_in(printed)).flatten()
            }))?;
        let path = color::clean_path(path).ok()?;
        git::blob_at(root, base, &path)?;
        paths.insert(path);
    }
    (!paths.is_empty()).then(|| paths.into_iter().collect())
}

/// Read the report from this invocation, including when the runner exits successfully.
/// Keep pre-existing reports in place in copies supplied through `--at`.
pub(super) fn with_junit(
    dir: &Path, report: Option<&str>, output: &Path, run: impl FnOnce() -> gates::Ran,
) -> gates::Ran {
    let Some(report) = report else { return run() };
    let path = Path::new(report);
    let resolve = || -> Result<(PathBuf, std::fs::Metadata), String> {
        use std::path::Component;
        if path.as_os_str().is_empty() || path.components().any(|part| {
            match part {
                Component::CurDir => false,
                Component::Normal(name) => name.eq_ignore_ascii_case(".git"),
                _ => true,
            }
        }) {
            return Err("give a file path relative to the gate's copy".into());
        }
        let root = dir.canonicalize().map_err(|why| why.to_string())?;
        let file = root.join(path).canonicalize().map_err(|why| why.to_string())?;
        let metadata = file.metadata().map_err(|why| why.to_string())?;
        if !file.starts_with(&root) || !metadata.is_file() {
            return Err("expected a regular file inside the gate's copy".into());
        }
        Ok((file, metadata))
    };
    let previous = resolve().ok();
    let mut ran = run();
    let results = resolve().and_then(|(file, metadata)| {
        if previous.is_some_and(|(old, before)| {
            old == file && before.len() == metadata.len() && before.modified().ok() == metadata.modified().ok()
        }) {
            return Err("the command left a pre-existing report unchanged".into());
        }
        let xml = std::fs::read_to_string(file).map_err(|why| why.to_string())?;
        let report = read_junit(&xml).ok_or("invalid JUnit XML or failures without test case IDs")?;
        let copy = output.with_extension("xml");
        crate::runs::write_new(&copy, xml.as_bytes())
            .map_err(|why| format!("cannot keep the report in {}: {why}", copy.display()))?;
        Ok(report)
    });
    let why = match results {
        Ok(report) => {
            let count = report.failures.len();
            ran.junit_failures = Some(report.failures);
            ran.junit_files = report.files;
            ran.junit_counts = report.counts;
            (count > 0).then(|| format!("{count} failed or errored test case IDs"))
        }
        Err(why) => Some(why),
    };
    ran.failing_for(why.map(|why| format!("JUnit report {report}: {why}")).as_ref())
}

fn xml_value(mut text: &str) -> Option<String> {
    let mut value = String::new();
    while let Some((before, rest)) = text.split_once('&') {
        value.push_str(before);
        let (entity, after) = rest.split_once(';')?;
        value.push(match entity {
            "amp" => '&',
            "apos" => '\'',
            "gt" => '>',
            "lt" => '<',
            "quot" => '"',
            _ => {
                let code = entity.strip_prefix('#')?;
                let number = match code.strip_prefix('x') {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => code.parse().ok()?,
                };
                char::from_u32(number).filter(|ch| *ch != '\0')?
            }
        });
        text = after;
    }
    value.push_str(text);
    Some(value)
}

#[derive(Default)]
struct JunitElement<'a> {
    tag: &'a str,
    name: Option<String>,
    classname: Option<String>,
    file: Option<String>,
    failed: bool,
    errored: bool,
    cases_before: usize,
    expected_failures: usize,
}

fn junit_element(tag: &str, cases_before: usize) -> Option<JunitElement<'_>> {
    let (name, mut rest) = tag.split_at(tag.find(char::is_whitespace).unwrap_or(tag.len()));
    if name.is_empty() || name.contains(['<', '/', '\'', '"', '=']) {
        return None;
    }
    let mut element = JunitElement { tag: name, cases_before, ..Default::default() };
    while !rest.trim_start().is_empty() {
        rest = rest.trim_start();
        let end = rest.find(|ch: char| ch.is_whitespace() || ch == '=')?;
        let key = &rest[..end];
        let value = rest[end..].trim_start().strip_prefix('=')?.trim_start();
        let quote = value.chars().next().filter(|ch| matches!(ch, '\'' | '"'))?;
        let (value, after) = value[1..].split_once(quote)?;
        if key.is_empty() || key.contains(['<', '/', '\'', '"']) || value.contains('<')
            || (!after.is_empty() && !after.starts_with(char::is_whitespace))
        {
            return None;
        }
        match (name, key) {
            ("testcase" | "testsuite", "name") => element.name = Some(xml_value(value)?),
            ("testcase", "classname") => element.classname = Some(xml_value(value)?),
            ("testcase", "file") => element.file = Some(xml_value(value)?),
            ("testsuite" | "testsuites", "failures" | "errors") => {
                element.expected_failures = element.expected_failures.saturating_add(value.parse().ok()?);
            }
            _ => {}
        }
        rest = after;
    }
    Some(element)
}

#[derive(Default)]
struct JunitReport {
    failures: BTreeSet<String>,
    files: BTreeMap<String, String>,
    counts: gates::FailureCounts,
}

// Follow the suite/case nesting and ignore extensions and test output. Still require a complete
// document so a truncated report or a suite error without a case cannot look like success.
fn read_junit(xml: &str) -> Option<JunitReport> {
    let mut rest = xml.trim_start_matches('\u{feff}');
    let mut stack: Vec<JunitElement<'_>> = Vec::new();
    let mut root = false;
    let mut failed_cases = 0;
    let mut report = JunitReport::default();
    while let Some((text, markup)) = rest.split_once('<') {
        if stack.is_empty() && !text.trim().is_empty() {
            return None;
        }
        if let Some((prefix, suffix)) = [("!--", "-->"), ("?", "?>"), ("![CDATA[", "]]>")]
            .into_iter().find(|(prefix, _)| markup.starts_with(prefix))
        {
            if prefix == "![CDATA[" && stack.is_empty() {
                return None;
            }
            rest = markup[prefix.len()..].split_once(suffix)?.1;
            continue;
        }
        if markup.starts_with('!') {
            return None;
        }
        let mut quote = None;
        let end = markup.char_indices().find(|&(_, ch)| match quote {
            Some(open) if ch == open => { quote = None; false }
            Some(_) => false,
            None if matches!(ch, '\'' | '"') => { quote = Some(ch); false }
            None => ch == '>',
        })?.0;
        rest = &markup[end + 1..];
        let tag = &markup[..end];
        if let Some(closing) = tag.strip_prefix('/') {
            let element = stack.pop()?;
            if element.tag != closing.trim_end() || element.expected_failures > failed_cases - element.cases_before {
                return None;
            }
            if element.tag == "testcase" && (element.failed || element.errored) {
                let name = element.name.as_deref().map(str::trim).filter(|name| !name.is_empty())?;
                let nonempty = |name| Some(str::trim(name)).filter(|name| !name.is_empty());
                let class = element.classname.as_deref().and_then(nonempty)
                    .or_else(|| stack.last().and_then(|suite| suite.name.as_deref()).and_then(nonempty));
                let id = class.map_or_else(|| name.to_owned(), |class| format!("{class}::{name}"));
                if let Some(file) = element.file.filter(|file| !file.trim().is_empty()) {
                    report.files.insert(id.clone(), file);
                }
                report.failures.insert(id);
                report.counts.failed += usize::from(element.failed);
                report.counts.errors += usize::from(element.errored);
                failed_cases += 1;
            }
            continue;
        }
        let empty = tag.ends_with('/');
        let element = junit_element(tag.strip_suffix('/').unwrap_or(tag), failed_cases)?;
        if stack.is_empty() {
            if root || !matches!(element.tag, "testsuites" | "testsuite") {
                return None;
            }
            root = true;
        }
        if matches!(element.tag, "failure" | "error") && let Some(parent) = stack.last_mut() {
            match parent.tag {
                "testcase" => {
                    parent.failed |= element.tag == "failure";
                    parent.errored |= element.tag == "error";
                }
                "testsuite" | "testsuites" => return None,
                _ => {}
            }
        }
        if !empty {
            stack.push(element);
        } else if element.expected_failures > 0 {
            return None;
        }
    }
    (root && stack.is_empty() && rest.trim().is_empty()).then_some(report)
}

fn path_in(text: &str) -> Option<&str> {
    let path = text.split(':').next()?.trim_matches(['\'', '"', '`', '(', ')', '[', ']', ',']);
    let (name, ext) = path.rsplit_once('.')?;
    (!name.is_empty() && !path.starts_with(['/', ':']) && !path.contains("..")
        && ext.chars().all(|c| c.is_ascii_alphanumeric()) && !ext.is_empty())
        .then_some(path)
}

fn unittest_path<'a>(id: &str, tracked: &'a [&str]) -> Option<&'a str> {
    let (class, _) = id.rsplit_once('.')?;
    let (module, _) = class.rsplit_once('.')?;
    let module = module.replace('.', "/");
    let file = format!("{module}.py");
    let package = format!("{module}/__init__.py");
    let mut matched = tracked.iter().copied().filter(|path| [file.as_str(), package.as_str()].iter()
        .any(|suffix| path.strip_suffix(suffix).is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('/'))));
    let path = matched.next()?;
    matched.next().is_none().then_some(path)
}

fn inventory_pieces(l: &Loaded, head: &str, tracked: &[String], candidates: &[Value], failures: &[Value]) -> R<Vec<Value>> {
    let root = &l.project.root;
    let mut scopes: BTreeMap<String, Vec<String>> = l.bp.checks().into_iter()
        .filter(|gate| gate.id != "seal" && gate.command.is_some())
        .map(|gate| (gate.id, gate.when)).collect();
    let has_scopes = !scopes.is_empty();
    for gate in candidates {
        scopes.entry(str_of(gate, "id").into()).or_default();
    }
    let text = git::show(root, head, "gdd/debt.md").unwrap_or_default();
    let mut pieces: BTreeSet<String> = backlog::debt_rows(&text).into_iter().map(|row| row.piece).collect();
    let at = git::branch_ref(&git::main_branch(root));
    let mut debt: Vec<Value> = backlog::debt(&l.project, &at).iter().map(backlog::Debt::record).collect();
    debt.extend(failures.iter().filter(|row| row["piece"].is_string()).cloned());
    pieces.extend(debt.iter().filter_map(|row| row["piece"].as_str().map(str::to_owned)));
    pieces.extend(scopes.values().flatten().filter(|path| !color::excludes(path)).cloned());
    if pieces.is_empty() && has_scopes {
        pieces.insert(".".into());
    }
    let mut result = Vec::new();
    for piece in pieces {
        let paths = git::match_paths(root, tracked, std::slice::from_ref(&piece)).map_err(Fail::usage)?;
        let mut looks = Vec::new();
        for (gate, scope) in &scopes {
            if scope.is_empty() || !gates::paths_for(root, &paths, scope).map_err(Fail::usage)?.is_empty() {
                looks.push(gate);
            }
        }
        let missing = |kind: &str| {
            debt.iter().filter(|row| row["piece"] == piece && row["kind"] == kind)
                .map(|row| str_of(row, "what")).collect::<BTreeSet<_>>()
        };
        let mut checks = missing("checks");
        if looks.is_empty() {
            checks.insert("No machine gate looks at this piece");
        }
        let failures: BTreeSet<_> = debt.iter().filter(|row| row["piece"] == piece && row["kind"] == "failures")
            .map(|row| (str_of(row, "gate"), str_of(row, "what"))).collect();
        result.push(json!({"piece": piece, "gates": looks, "missing_scenarios": missing("scenarios"),
            "missing_checks": checks, "failures": failures.into_iter()
                .map(|(gate, what)| json!({"gate": gate, "what": what})).collect::<Vec<_>>()}));
    }
    Ok(result)
}

pub fn inventory(ctx: &Ctx, given: &[String]) -> Out {
    run("inventory", |out| {
        need_repo(ctx, "inventory runs on the current commit")?;
        let head = git::commit_of(&ctx.root, "HEAD").ok_or_else(|| {
            Fail::missing("HEAD", "commit the project files, then run gdd inventory")
        })?;
        let project = Project::open(&ctx.root);
        let bp = project
            .checked_blueprint_at(&head)?
            .unwrap_or_else(|| Blueprint::parse("---\ncontract: gdd/2\n---\n").unwrap());
        let entries = project.read_log("blueprint");
        let state = state::derive(
            "blueprint",
            &bp,
            &entries,
            &[],
            GitView::default(),
            &Default::default(),
            None,
            Default::default(),
            time::now(),
        );
        let l = Loaded {
            project,
            bp,
            entries,
            state,
            fresh_launch: None,
        };

        let tree = git::out(&ctx.root, &["ls-tree", "-r", "--name-only", "-z", &head]).map_err(Fail::usage)?;
        let tracked: Vec<_> = tree.split_terminator('\0').map(str::to_owned).collect();
        let paths: Vec<_> = tracked.iter().map(String::as_str).collect();
        let mut skipped = Vec::new();
        let candidates = candidates(&ctx.root, &head, given)?;
        let mut proposals = if given.is_empty() {
            ci_proposals(&ctx.root, &head, &tracked, &mut skipped)
        } else {
            Vec::new()
        };
        if !proposals.is_empty() {
            out.say("CI commands are listed for review. Pick which to measure with gdd inventory --command \"<id>=<command>\".");
            for entry in &proposals {
                let source = &entry["source"];
                out.say(format!("{} job {} step {} ({}), proposal {}.",
                    source["file"], source["job"], source["step"], source["name"], entry["id"]));
            }
        }
        for entry in &skipped {
            let file = str_of(entry, "file");
            let where_ = entry["step"].as_u64().map(|step| {
                format!(" job {} step {step} {}", str_of(entry, "job"), str_of(entry, "name"))
            }).unwrap_or_default();
            out.say(format!("Skipped {file}{where_}. {}", str_of(entry, "why")));
        }
        let outputs = super::gating::runs_dir(&ctx.root, "blueprint", "inventory", out)?;
        let mut debt = Vec::new();
        for Candidate { id, command, hint } in candidates {
            let (scope, reason) = guessed_scope(&hint);
            let gate = l.bp.check(&id);
            let junit = gate.as_ref().and_then(|gate| gate.junit.as_deref());
            let mut attempts = Vec::new();
            let mut named_paths = BTreeSet::new();
            let mut unittest_paths = BTreeMap::new();
            for attempt in 1..=2 {
                let tmp = tempfile::Builder::new()
                    .prefix("gdd-inventory-")
                    .tempdir()
                    .map_err(|e| {
                        Fail::missing("a temporary folder for inventory", e.to_string())
                    })?;
                let dir = tmp.path().join("tree");
                git::clone_at(&ctx.root, &dir, &head)
                    .map_err(|e| Fail::missing(format!("a clean clone of {head}"), e))?;
                let output = outputs.join(format!("{id}-{attempt}.out"));
                eprintln!(
                    "inventory {id}, run {attempt}, output in {}",
                    output.display()
                );
                let mut ran = with_junit(&dir, junit, &output, || gates::run_check(
                    (&dir, &l.bp.env()),
                    &id,
                    &command,
                    &output,
                    5,
                    crate::blueprint::CHECK_TIMEOUT,
                    gates::PAST_ITS_TIMEOUT,
                ));
                let policy_failed = gate.as_ref().is_some_and(|gate| ran.failing_on(&output, &gate.fails_on));
                let mut failures = BTreeSet::new();
                let mut details = BTreeSet::new();
                if !ran.passed {
                    let custom_ids = gate.as_ref().is_some_and(|gate| gate.custom_failure_ids);
                    if policy_failed {
                        details.extend(ran.tail.lines().last().map(str::to_owned));
                    }
                    let bytes = std::fs::read(&output).unwrap_or_default();
                    let text = String::from_utf8_lossy(&bytes);
                    if let Some(ids) = &ran.junit_failures {
                        failures.extend(ids.iter().cloned());
                        if let Some(exit) = ran.exit {
                            details.extend(junit_diagnostics(&text, custom_ids, ids, ran.junit_counts, exit));
                        }
                        for detail in &details {
                            out.say(format!("{id}, run {attempt}. {detail}"));
                        }
                    } else if junit.is_none() {
                        let (ids, unknown) = failure_lines(&text, custom_ids);
                        failures.extend(ids);
                        details.extend(unknown);
                    } else if let Some(why) = ran.tail.lines().last() {
                        out.say(format!("{id}, run {attempt}. {why}"));
                    }
                    for id in text.lines().filter_map(|line| unittest_id(line.trim())) {
                        let path = unittest_path(&id, &paths);
                        unittest_paths.insert(id, path);
                    }
                    named_paths.extend(text.split_whitespace().filter_map(path_in)
                        .filter(|path| git::blob_at(&ctx.root, &head, path).is_some())
                        .map(str::to_owned));
                    if failures.is_empty() && details.is_empty() {
                        details.insert(
                            ran.tail
                                .lines()
                                .last()
                                .filter(|s| !s.is_empty())
                                .map_or_else(
                                    || format!("exit {}", ran.exit.unwrap_or(-1)),
                                    str::to_owned,
                                ),
                        );
                    }
                }
                attempts.push((ran, failures, details));
            }
            let [(a, first, first_details), (b, second, second_details)] = attempts.as_slice() else {
                unreachable!()
            };
            let passes = a.passed && b.passed;
            let seconds = (a.seconds.unwrap_or_default() + b.seconds.unwrap_or_default()) / 2.0;
            let same_twice = a.exit == b.exit && first == second && first_details == second_details;
            let mut proposal = json!({
                "id": id, "type": "machine", "command": command, "on": "touch",
                "passes": passes, "seconds": seconds, "same_twice": same_twice,
                "scope": scope, "scope_guess": true, "scope_reason": reason
            });
            if let Some(path) = junit {
                proposal["junit"] = json!(path);
            }
            if !passes {
                proposal["state"] = json!("reports");
                debt.extend(first.union(second).map(|failure| {
                    let path = unittest_paths.get(failure).copied()
                        .unwrap_or_else(|| path_in(failure).filter(|path| !path.contains(' ')))
                        .or_else(|| (named_paths.len() == 1).then(|| named_paths.first().unwrap().as_str()));
                    json!({
                        "piece": path.map(|path| format!(":(literal){path}")),
                        "kind": "failures", "gate": id, "what": failure
                    })
                }));
            }
            proposals.push(proposal);
        }
        let pyramid = Value::Object(SCOPES.into_iter().map(|scope| {
            let at_scope = || proposals.iter().filter(|gate| gate["scope"] == scope);
            let seconds = at_scope().filter_map(|gate| gate["seconds"].as_f64()).sum::<f64>();
            (scope.into(), json!({"candidates": at_scope().count(), "seconds": seconds}))
        }).collect());
        let pieces = inventory_pieces(&l, &head, &tracked, &proposals, &debt)?;
        let baselines = backlog::debt_baselines(&git::show(&ctx.root, &head, "gdd/debt.md").unwrap_or_default());
        let ev = new_event(
            "blueprint",
            "step",
            &time::now_string(),
            obj(vec![
                ("step", json!("inventory")),
                ("head", json!(head)),
                ("proposals", json!(proposals)),
                ("debt", json!(debt)),
                ("pieces", json!(pieces)),
                ("baselines", json!(baselines)),
                ("skipped", json!(skipped)),
                ("pyramid", pyramid.clone()),
            ]),
        );
        let line = write(&l, "blueprint", &ev)?;
        if proposals.is_empty() {
            out.say("No candidate commands found. Give each command with --command '<id>=<cmd>'.");
        } else {
            out.say(format!("Proposed YAML for {}.", l.bp.gate_key()));
            out.say(format!("{}:", l.bp.gate_key()));
            for gate in &proposals {
                // JSON strings quote shell commands and are valid YAML scalars.
                for (i, (key, value)) in gate.as_object().unwrap().iter()
                    .filter(|(key, _)| !matches!(key.as_str(), "scope_guess" | "scope_reason" | "source" | "measured"))
                    .enumerate()
                {
                    out.say(format!(
                        "  {} {key}: {value}",
                        if i == 0 { "-" } else { " " }
                    ));
                    if key == "scope" {
                        out.say(format!("    # Guess. {}", str_of(gate, "scope_reason")));
                    }
                }
            }
        }
        for item in &debt {
            if item["piece"].is_null() {
                out.say(format!("{} failed without a path. Identify its piece before recording debt. {}", item["gate"], item["what"]));
            }
        }
        out.say(format!(
            "Recorded inventory of {} in the blueprint log at line {line}. Outputs in {}.",
            git::short(&head),
            outputs.display()
        ));
        out.fact("line", line);
        out.fact("head", head);
        out.fact("gates", json!(proposals));
        out.fact("debt", json!(debt));
        out.fact("skipped", json!(skipped));
        out.fact("baselines", json!(baselines));
        for piece in &pieces {
            out.say(format!("Piece {}. Gates {}. Missing scenarios {}. Missing checks {}. Existing failures {}.",
                str_of(piece, "piece"), piece["gates"], piece["missing_scenarios"], piece["missing_checks"], piece["failures"]));
        }
        out.fact("pieces", json!(pieces));
        out.say("Pyramid based on the proposed scopes. Seconds cover measured commands. Review each guess before approval.");
        for scope in SCOPES {
            out.say(format!("{scope}: {} candidates, {:.2} s", pyramid[scope]["candidates"],
                pyramid[scope]["seconds"].as_f64().unwrap_or_default()));
        }
        out.fact("pyramid", pyramid);
        Ok(())
    })
}
