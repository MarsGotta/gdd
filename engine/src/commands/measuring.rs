//! The metrics of the logs.

use super::*;

pub(super) const PROOF: &str =
    r#"{"what":"<measurement>","commit":"<commit hash>","result":"<result>","command":"<command>","output":"<path>"}"#;

const FIELDS: [&str; 5] = ["what", "commit", "result", "command", "output"];

pub(super) fn measurement(l: &Loaded, text: Option<&str>, red: bool, instead: &str) -> R<(Value, Option<String>)> {
    if !log::agile(&l.entries) {
        return proof(&l.project.root, text, instead).map(|value| (value, None));
    }
    let Some(text) = text.filter(|text| !text.trim().is_empty() && *text != "none") else {
        return Ok((Value::Null, Some("no measurement supplied".into())));
    };
    if !red {
        return Ok((json!(text), None));
    }
    let value = serde_json::from_str::<Value>(text).ok().filter(Value::is_object);
    let Some(value) = value else {
        return Ok((json!({"raw": text}), Some("red measurement expected a JSON object".into())));
    };
    let missing: Vec<_> = FIELDS.into_iter().filter(|key| field(&value, key).is_none()).collect();
    check_references(&l.project.root, &value)
        .map_err(|why| Fail::refuse("measurement", why, instead))?;
    let warning = (!missing.is_empty()).then(|| format!("red measurement is missing {}", missing.join(", ")));
    Ok((value, warning))
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value[key].as_str().filter(|s| !s.trim().is_empty() && !s.trim().starts_with('<'))
}

pub(super) fn proof(root: &Path, text: Option<&str>, instead: &str) -> R<Value> {
    let value = text.and_then(|text| serde_json::from_str::<Value>(text).ok()).unwrap_or_default();
    let fail = |why: String| Fail::refuse("measurement", why, format!("{instead}. Use {PROOF}"));
    for key in FIELDS {
        if field(&value, key).is_none() {
            return Err(fail(format!("the proof must supply {key}")));
        }
    }
    check_references(root, &value).map_err(fail)?;
    Ok(value)
}

fn check_references(root: &Path, value: &Value) -> Result<(), String> {
    if let Some(commit) = field(value, "commit") {
        if !log::is_hash(commit) {
            return Err("the proof's commit must be a full Git commit hash".into());
        }
        if git::commit_of(root, commit).as_deref().is_none_or(|resolved| !resolved.eq_ignore_ascii_case(commit)) {
            return Err(format!("the proof's commit {commit} does not name a commit in this repository"));
        }
    }
    if let Some(output) = field(value, "output")
        && !root.join(output).exists()
    {
        return Err(format!("the proof's output path {output} does not exist"));
    }
    Ok(())
}

pub struct MetricsArgs<'a> {
    pub ids: &'a [String],
    pub format: &'a str,
    pub out: Option<&'a Path>,
    pub summary: bool,
    pub observations: Option<&'a Path>,
}

/// Check the object at each level of an external observations file. A misspelt measurement
/// would otherwise disappear from the report as if nobody had measured it.
fn observation_fields(id: &str, value: &Value, names: &[&str]) -> R<()> {
    let fields = value.as_object().ok_or_else(|| Fail::usage(format!("{id}: expected a JSON object")))?;
    if let Some(extra) = fields.keys().find(|key| !names.contains(&key.as_str())) {
        return Err(Fail::usage(format!("{id}: unknown field {extra}")));
    }
    Ok(())
}

fn check_reading(id: &str, reading: &Value, fields: &[&str]) -> R<()> {
    observation_fields(id, reading, fields)?;
    let tokens = &reading["environment_tokens"];
    let minutes = &reading["active_minutes"];
    if !reading["source"].as_str().is_some_and(|s| !s.trim().is_empty())
        || !(tokens.is_null() || tokens.is_u64())
        || !(minutes.is_null() || minutes.as_f64().is_some_and(|n| n >= 0.0))
        || tokens.is_null() && minutes.is_null()
    {
        return Err(Fail::usage(format!("{id}: give the source and at least one nonnegative reading; tokens must be a whole number")));
    }
    Ok(())
}

/// Join external session measurements only to the rows of the changes they name.
fn add_observations(path: &Path, project: &Project, tables: &mut metrics::Tables) -> R<()> {
    let file = std::fs::File::open(path).map_err(|e| crate::out::io(path, e))?;
    let data: Value = serde_json::from_reader(file)
        .map_err(|e| Fail::usage(format!("{}: {e}", path.display())))?;
    observation_fields("observations", &data, &["changes", "setup"])?;
    let changes = data["changes"].as_object().ok_or_else(|| Fail::usage("observations.changes must be an object keyed by change id"))?;
    for (id, reading) in changes {
        check_id(id)?;
        if log_kind(id) != LogKind::Change {
            return Err(Fail::usage(format!("{id}: setup costs belong under setup")));
        }
        if !project.has_log(id) {
            return Err(Fail::usage(format!("{id}: no change log matches this observation")));
        }
        check_reading(id, reading, &["source", "environment_tokens", "active_minutes"])?;
    }
    let setup = &data["setup"];
    let denominator = if setup.is_null() {
        None
    } else {
        check_reading("setup", setup, &["source", "environment_tokens", "active_minutes", "over_changes"])?;
        let n = setup["over_changes"].as_u64().and_then(|n| usize::try_from(n).ok());
        Some(n.filter(|n| *n > 0 && *n >= changes.len())
            .ok_or_else(|| Fail::usage("setup.over_changes must be a positive whole number covering the changes receiving a share"))?)
    };
    for row in &mut tables.changes {
        let reading = row["change"].as_str().and_then(|id| changes.get(id)).unwrap_or(&Value::Null);
        let share = denominator.filter(|_| !reading.is_null());
        row.insert("measurement_source".into(), reading["source"].clone());
        row.insert("environment_tokens".into(), reading["environment_tokens"].clone());
        row.insert("active_minutes".into(), json!(reading["active_minutes"].as_f64()));
        row.insert("setup_source".into(), json!(share.map(|_| &setup["source"])));
        row.insert("setup_over_changes".into(), json!(share));
        row.insert("setup_tokens_per_change".into(), json!(share.and_then(|n| Some(setup["environment_tokens"].as_u64()? as f64 / n as f64))));
        row.insert("setup_active_minutes_per_change".into(), json!(share.and_then(|n| Some(setup["active_minutes"].as_f64()? / n as f64))));
    }
    Ok(())
}

/// The blueprint a change obeyed, which its caps in the tables come from, never the copy's, where
/// an edit nobody committed would rewrite history: the one every other command reads for it, and
/// once it shipped, the one the main branch held where it went in, whatever it holds since. `None`
/// where git holds none, as for a blueprint never committed.
fn obeyed(ctx: &Ctx, project: &Project, id: &str, entries: &[Entry], p: &state::Progress) -> R<Option<Blueprint>> {
    if p.shipped.is_some() {
        if let Some(commit) = crate::closing::shipped_in(entries)
            && let Some(bp) = project.checked_blueprint_at(&commit)?
        {
            return Ok(Some(bp));
        }
        return project.checked_blueprint_at(&git::branch_ref(&git::main_branch(&ctx.root)));
    }
    judging_blueprint(ctx, project, id, entries, &GitView::of(&ctx.root, id, None, None))
}

pub fn metrics_cmd(ctx: &Ctx, a: &MetricsArgs) -> Out {
    run("metrics", |out| {
        let project = Project::open(&ctx.root);
        // Without a blueprint, the tables still come out, with no caps and no tiers.
        let bp = if project.has_blueprint() {
            project.blueprint()?
        } else {
            out.say("there is no plan in gdd/gates.yaml or gdd/blueprint.md. The tables have no caps or tiers.");
            Blueprint::parse("---\n---\n").map_err(|e| Fail::missing("an empty blueprint", e))?
        };
        let ids: Vec<String> = if a.ids.is_empty() {
            project.log_ids()
        } else {
            a.ids.to_vec()
        };
        let use_git = git::is_repo(&ctx.root);
        let reverts = use_git.then(|| git::Reverts::read(&ctx.root)).flatten();
        let blueprint_log = project.read_log("blueprint");
        // Without git, the first release written after a ship is taken to hold it.
        let holds = |commit: &str, head: &str| !use_git || git::is_ancestor(&ctx.root, commit, head);
        let mut stash = vec![];
        for id in &ids {
            check_id(id)?;
            let entries = project.read_log(id);
            let journal = crate::journal::read(&project.journal_path(id));
            let p = state::Progress::of(id, &entries);
            let mut cg = metrics::ChangeGit::default();
            let obeyed = if use_git { obeyed(ctx, &project, id, &entries, &p)? } else { None };
            if use_git {
                let head = p
                    .last_gates
                    .as_ref()
                    .and_then(|g| g.head.clone())
                    .or_else(|| GitView::of(&ctx.root, id, None, None).head);
                if let (Some(s), Some(h)) = (&p.start, head)
                    && let Some((f, ad, de)) = git::shortstat(&ctx.root, s, &h)
                {
                    cg = metrics::ChangeGit {
                        files: Some(f),
                        added: Some(ad),
                        deleted: Some(de),
                        ..Default::default()
                    };
                }
            }
            if p.shipped.is_some()
                && let Some(reverts) = &reverts
            {
                cg.reverted = Some(crate::closing::undone(reverts, &entries));
            }
            if bp.closes_from_release() {
                let withdrawn = reverts.as_ref().and_then(|r| crate::closing::withdrawn(r, &entries));
                // Without git nothing says which release holds what: only one written after its
                // ship is taken to.
                let after_ship = |e: &&Entry| use_git || e.event().and_then(log::ts) >= p.shipped_at;
                let releases: Vec<Entry> = blueprint_log.iter().filter(after_ship).cloned().collect();
                cg.released = crate::closing::released(&releases, &entries, withdrawn.as_ref(), holds);
            }
            let seal = p.start.as_deref()
                .filter(|_| use_git && p.sealed_any)
                .and_then(|start| git::commit_of(&ctx.root, start));
            let scenarios = super::brief::scenarios(&p, id, |file| match &seal {
                Some(start) => git::show(&ctx.root, start, file),
                None => std::fs::read_to_string(project.path(file)).ok(),
            }).map(|cases| cases.len() as i64);
            stash.push((id.clone(), entries, journal, cg, scenarios, obeyed));
        }
        let named = crate::closing::named(&blueprint_log);
        let inputs: Vec<metrics::Input> = stash
            .iter()
            .map(|(id, e, j, g, s, o)| metrics::Input {
                id,
                entries: e,
                journal: j,
                git: g.clone(),
                scenarios: *s,
                obeyed: o.as_ref(),
            })
            .collect();
        let mut t = metrics::tables_in(&bp, &inputs, &named, time::now(), use_git.then_some(&ctx.root), &blueprint_log);
        metrics::add_assistant_usage(&project, &mut t);
        // Journals of ids with no log of their own, such as blueprint.engine.jsonl, or a call
        // refused before its change wrote anything: every call of the layer is in `engine`.
        if a.ids.is_empty() {
            for extra in project.journal_ids() {
                let extra = extra.as_str();
                if !ids.iter().any(|i| i == extra) {
                    let j = crate::journal::read(&project.journal_path(extra));
                    let more = metrics::tables(
                        &bp,
                        &[metrics::Input {
                            id: extra,
                            entries: &[],
                            journal: &j,
                            git: Default::default(),
                            scenarios: None,
                            obeyed: None,
                        }],
                        &named,
                        time::now(),
                    );
                    t.engine.extend(more.engine);
                }
            }
        }
        if let Some(path) = a.observations {
            add_observations(path, &project, &mut t)?;
        }
        let counts: Map<String, Value> = metrics::TABLES
            .iter()
            .map(|n| (n.to_string(), json!(t.get(n).len())))
            .collect();
        match (a.format, a.out) {
            (f, Some(dir)) => {
                use std::io::Write;
                let local = crate::project::output_project(&ctx.root, dir).map_err(|e| crate::out::io(dir, e))?;
                if local.is_none() {
                    std::fs::create_dir_all(dir).map_err(|e| crate::out::io(dir, e))?;
                }
                let root = local.as_deref().unwrap_or(dir);
                let extension = match f { "csv" => "csv", "jsonl" => "jsonl", _ => "json" };
                for name in metrics::TABLES {
                    let path = dir.join(format!("{name}.{extension}"));
                    crate::project::write_path(root, &path, false).map_err(|e| crate::out::io(&path, e))?;
                }
                for name in metrics::TABLES {
                    let path = dir.join(format!("{name}.{extension}"));
                    let text = match f {
                        "csv" => metrics::csv(t.get(name)),
                        "jsonl" => metrics::jsonl(&t, name),
                        _ => serde_json::to_string_pretty(&json!({"schema": metrics::SCHEMA, "table": name, "rows": t.get(name)})).unwrap_or_default(),
                    };
                    let options = &mut std::fs::OpenOptions::new();
                    options.write(true).create(true).truncate(false);
                    crate::project::open_write(root, &path, options, true)
                        .and_then(|mut file| {
                            file.set_len(0)?;
                            file.write_all(text.as_bytes())
                        })
                        .map_err(|e| crate::out::io(&path, e))?;
                }
                out.say(format!(
                    "wrote {} tables as {f} in {}",
                    metrics::TABLES.len(),
                    dir.display()
                ));
            }
            (f, None) if !a.summary => {
                let tables: String = match f {
                    "csv" => metrics::TABLES
                        .iter()
                        .map(|name| format!("# {name}\n{}", metrics::csv(t.get(name))))
                        .collect(),
                    "jsonl" => metrics::TABLES.iter().map(|name| metrics::jsonl(&t, name)).collect(),
                    _ => serde_json::to_string_pretty(&metrics::json_all(&t)).unwrap_or_default() + "\n",
                };
                out.data = Some(tables);
            }
            (_, None) => {}
        }
        if a.summary {
            if a.observations.is_none() {
                out.say("whole-environment tokens, active human minutes and setup share: unknown (supply --observations)");
            } else {
                for r in t.changes.iter().filter(|r| r["kind"] == "change") {
                    let show = |field: &str| r[field].as_f64().map(|n| n.to_string()).unwrap_or_else(|| "unknown".into());
                    out.say(format!(
                        "{}: {} environment tokens, {} active minutes; setup share over {} changes: {} tokens, {} active minutes",
                        r["change"].as_str().unwrap_or_default(), show("environment_tokens"), show("active_minutes"),
                        show("setup_over_changes"), show("setup_tokens_per_change"), show("setup_active_minutes_per_change")
                    ));
                }
            }
            for l in metrics::summary(&t) {
                out.say(l);
            }
        }
        out.fact("schema", json!(metrics::SCHEMA));
        out.fact("rows", Value::Object(counts));
        out.fact("git", use_git);
        Ok(())
    })
}
