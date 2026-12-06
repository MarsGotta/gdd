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
    for (line, count) in unittest_counts {
        if count == 0 || count > unittest.len() {
            unknown.insert(line.to_owned());
        }
    }
    if ids.is_empty() && unknown.is_empty() && !custom_ids {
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

        let tree = git::out(&ctx.root, &["ls-tree", "-r", "--name-only", "-z", &head]).map_err(Fail::usage)?;
        let tracked: Vec<_> = tree.split_terminator('\0').map(str::to_owned).collect();
        let paths: Vec<_> = tracked.iter().map(String::as_str).collect();
        let outputs = super::gating::runs_dir(&ctx.root, "blueprint", "inventory", out)?;
        let mut proposals = Vec::new();
        let mut debt = Vec::new();
        for (id, command) in candidates {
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
                let mut details = BTreeSet::new();
                if !ran.passed {
                    let bytes = std::fs::read(&output).unwrap_or_default();
                    let text = String::from_utf8_lossy(&bytes);
                    let custom_ids = l.bp.check(&id).is_some_and(|gate| gate.custom_failure_ids);
                    let (ids, unknown) = failure_lines(&text, custom_ids);
                    failures.extend(ids);
                    details.extend(unknown);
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
                "passes": passes, "seconds": seconds, "same_twice": same_twice
            });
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
        out.fact("baselines", json!(baselines));
        for piece in &pieces {
            out.say(format!("Piece {}. Gates {}. Missing scenarios {}. Missing checks {}. Existing failures {}.",
                str_of(piece, "piece"), piece["gates"], piece["missing_scenarios"], piece["missing_checks"], piece["failures"]));
        }
        out.fact("pieces", json!(pieces));
        Ok(())
    })
}
