//! Measure commands a project already runs, on clean copies of its current commit.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn candidates(root: &Path, head: &str, given: &[String]) -> R<Vec<(String, String)>> {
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
                Ok((id.into(), command.into()))
            })
            .collect();
    }
    let mut found = BTreeMap::new();
    if let Some(package) = git::show(root, head, "package.json")
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    {
        for (name, script) in package["scripts"].as_object().into_iter().flatten() {
            if (name.starts_with("test") || name.starts_with("lint") || name == "typecheck")
                && script.is_string()
            {
                let id = name.to_ascii_lowercase().replace([':', '_', '.'], "-");
                if crate::valid_id(&id) {
                    found.insert(
                        format!("npm-{id}"),
                        format!("npm run {}", gates::quote(name)),
                    );
                }
            }
        }
    }
    if git::show(root, head, "Cargo.toml").is_some() {
        found.insert("cargo-test".into(), "cargo test".into());
    }
    if let Some(makefile) = git::show(root, head, "Makefile") {
        for name in makefile
            .lines()
            .filter_map(|line| line.split_once(':').map(|(target, _)| target))
        {
            if name.starts_with("test") && crate::valid_id(name) {
                found.insert(format!("make-{name}"), format!("make {name}"));
            }
        }
    }
    Ok(found.into_iter().collect())
}

fn failure_word(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphabetic()).any(|word| {
        matches!(word.to_ascii_lowercase().as_str(),
            "error" | "errors" | "failed" | "fail" | "failure" | "failures")
    }) || line.starts_with("not ok ")
}

/// Collect runner IDs and keep unfamiliar failure lines visible even when some IDs parse.
pub(super) fn failure_lines(text: &str, custom_ids: bool) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut ids = BTreeSet::new();
    let mut unknown = BTreeSet::new();
    let mut summaries = Vec::new();
    let mut cargo = BTreeSet::new();
    let mut pytest_errors = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let mut cargo_test = None;
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(id) = line.strip_prefix("gdd-failure:") {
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
            if path_in(id).is_some() || line.starts_with("FAILED ") && !id.is_empty() && !id.contains(' ') {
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
    if ids.is_empty() && unknown.is_empty() && !custom_ids {
        ids.extend(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned));
    }
    (ids, unknown)
}

fn path_in(text: &str) -> Option<&str> {
    let path = text.split(':').next()?.trim_matches(['\'', '"', '`', '(', ')', '[', ']', ',']);
    let (name, ext) = path.rsplit_once('.')?;
    (!name.is_empty() && !path.starts_with(['/', ':']) && !path.contains("..")
        && ext.chars().all(|c| c.is_ascii_alphanumeric()) && !ext.is_empty())
        .then_some(path)
}

pub fn inventory(ctx: &Ctx, given: &[String]) -> Out {
    run("inventory", |out| {
        need_repo(ctx, "inventory runs on the current commit")?;
        let head = git::commit_of(&ctx.root, "HEAD").ok_or_else(|| {
            Fail::missing("HEAD", "commit the project files, then run gdd inventory")
        })?;
        let candidates = candidates(&ctx.root, &head, given)?;
        let project = Project::open(&ctx.root);
        let bp = project
            .checked_blueprint_at(&head)?
            .unwrap_or_else(|| Blueprint::parse("---\ncontract: gdd/2\n---\n").unwrap());
        let entries = project.read_log("blueprint");
        let state = state::derive(
            "blueprint",
            &bp,
            &entries,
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

        let outputs = super::gating::runs_dir(&ctx.root, "blueprint", "inventory", out)?;
        let mut proposals = Vec::new();
        let mut debt = Vec::new();
        for (id, command) in candidates {
            let mut attempts = Vec::new();
            let mut named_paths = BTreeSet::new();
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
                let ran = gates::run_check(
                    &dir,
                    &id,
                    &command,
                    &output,
                    5,
                    crate::blueprint::CHECK_TIMEOUT,
                    gates::PAST_ITS_TIMEOUT,
                );
                let mut failures = BTreeSet::new();
                if !ran.passed {
                    let bytes = std::fs::read(&output).unwrap_or_default();
                    let text = String::from_utf8_lossy(&bytes);
                    let custom_ids = l.bp.check(&id).is_some_and(|gate| gate.custom_failure_ids);
                    let (ids, unknown) = failure_lines(&text, custom_ids);
                    failures.extend(ids);
                    failures.extend(unknown);
                    named_paths.extend(text.split_whitespace().filter_map(path_in)
                        .filter(|path| git::blob_at(&ctx.root, &head, path).is_some())
                        .map(str::to_owned));
                    if failures.is_empty() {
                        failures.insert(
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
                attempts.push((ran, failures));
            }
            let [(a, first), (b, second)] = attempts.as_slice() else {
                unreachable!()
            };
            let passes = a.passed && b.passed;
            let seconds = (a.seconds.unwrap_or_default() + b.seconds.unwrap_or_default()) / 2.0;
            let same_twice = a.exit == b.exit && first == second;
            let mut proposal = json!({
                "id": id, "type": "machine", "command": command, "on": "touch",
                "passes": passes, "seconds": seconds, "same_twice": same_twice
            });
            if !passes {
                proposal["state"] = json!("reports");
                debt.extend(first.union(second).map(|failure| {
                    let path = path_in(failure).filter(|path| !path.contains(' '))
                        .or_else(|| (named_paths.len() == 1).then(|| named_paths.first().unwrap().as_str()));
                    json!({
                        "piece": path.map(|path| format!(":(literal){path}")),
                        "kind": "failures", "gate": id, "what": failure
                    })
                }));
            }
            proposals.push(proposal);
        }
        let ev = new_event(
            "blueprint",
            "step",
            &time::now_string(),
            obj(vec![
                ("step", json!("inventory")),
                ("head", json!(head)),
                ("proposals", json!(proposals)),
                ("debt", json!(debt)),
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
                for (i, (key, value)) in gate.as_object().unwrap().iter().enumerate() {
                    out.say(format!(
                        "  {} {key}: {value}",
                        if i == 0 { "-" } else { " " }
                    ));
                }
            }
        }
        for item in &debt {
            if item["piece"].is_null() {
                out.say(format!("{} failed without a path. Identify its piece before recording debt. {}", item["gate"], item["what"]));
            } else {
                out.say(format!("Proposed failure debt for {} on {}. {}", item["gate"], item["piece"], item["what"]));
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
        Ok(())
    })
}
