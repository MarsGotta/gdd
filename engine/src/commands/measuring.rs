//! The metrics of the logs.

use super::*;

pub struct MetricsArgs<'a> {
    pub ids: &'a [String],
    pub format: &'a str,
    pub out: Option<&'a Path>,
    pub summary: bool,
    pub observations: Option<&'a Path>,
}

/// A separate reading for the whole session, including the orchestrator.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Reading {
    source: String,
    environment_tokens: Option<u64>,
    active_minutes: Option<f64>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    over_changes: std::num::NonZeroUsize,
    source: String,
    environment_tokens: Option<u64>,
    active_minutes: Option<f64>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Observations {
    changes: std::collections::BTreeMap<String, Reading>,
    setup: Option<Setup>,
}

impl Observations {
    fn read(path: &Path, project: &Project) -> R<Self> {
        let file = std::fs::File::open(path).map_err(|e| crate::out::io(path, e))?;
        let data: Self = serde_json::from_reader(file)
            .map_err(|e| Fail::usage(format!("{}: {e}", path.display())))?;
        let validate = |id: &str, source: &str, tokens: Option<u64>, minutes: Option<f64>| {
            if source.trim().is_empty() || minutes.is_some_and(|m| m < 0.0) || (tokens.is_none() && minutes.is_none()) {
                Err(Fail::usage(format!("{id}: give the source and at least one nonnegative reading")))
            } else {
                Ok(())
            }
        };
        for (id, r) in &data.changes {
            check_id(id)?;
            if log_kind(id) != LogKind::Change {
                return Err(Fail::usage(format!("{id}: setup costs belong under setup")));
            }
            if !project.has_log(id) {
                return Err(Fail::usage(format!("{id}: no change log matches this observation")));
            }
            validate(id, &r.source, r.environment_tokens, r.active_minutes)?;
        }
        if let Some(s) = &data.setup {
            validate("setup", &s.source, s.environment_tokens, s.active_minutes)?;
            if data.changes.len() > s.over_changes.get() {
                return Err(Fail::usage("setup.over_changes must cover the changes receiving a share"));
            }
        }
        Ok(data)
    }

    fn add_to(&self, t: &mut metrics::Tables) {
        for row in &mut t.changes {
            let reading = row["change"].as_str().and_then(|id| self.changes.get(id));
            let setup = reading.and(self.setup.as_ref());
            row.insert("measurement_source".into(), json!(reading.map(|r| &r.source)));
            row.insert("environment_tokens".into(), json!(reading.and_then(|r| r.environment_tokens)));
            row.insert("active_minutes".into(), json!(reading.and_then(|r| r.active_minutes)));
            row.insert("setup_source".into(), json!(setup.map(|s| &s.source)));
            row.insert("setup_over_changes".into(), json!(setup.map(|s| s.over_changes.get())));
            row.insert("setup_tokens_per_change".into(), json!(setup.and_then(|s| Some(s.environment_tokens? as f64 / s.over_changes.get() as f64))));
            row.insert("setup_active_minutes_per_change".into(), json!(setup.and_then(|s| Some(s.active_minutes? / s.over_changes.get() as f64))));
        }
    }
}

/// The blueprint a change obeyed, which its caps in the tables come from, never the copy's, where
/// an edit nobody committed would rewrite history: the one every other command reads for it, and
/// once it shipped, the one the main branch held where it went in, whatever it holds since. `None`
/// where git holds none, as for a blueprint never committed.
fn obeyed(ctx: &Ctx, project: &Project, id: &str, entries: &[Entry], p: &state::Progress) -> Option<Blueprint> {
    if p.shipped.is_some() {
        let landed = crate::closing::shipped_in(entries).and_then(|commit| project.blueprint_at(&commit));
        return landed.or_else(|| main_blueprint(ctx));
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
            out.say("there is no gdd/blueprint.md: the tables have no caps and no tiers");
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
            let obeyed = use_git.then(|| obeyed(ctx, &project, id, &entries, &p)).flatten();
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
        let mut t = metrics::tables(&bp, &inputs, &named, time::now());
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
            Observations::read(path, &project)?.add_to(&mut t);
        }
        let counts: Map<String, Value> = metrics::TABLES
            .iter()
            .map(|n| (n.to_string(), json!(t.get(n).len())))
            .collect();
        match (a.format, a.out) {
            (f, Some(dir)) => {
                std::fs::create_dir_all(dir).map_err(|e| crate::out::io(dir, e))?;
                for name in metrics::TABLES {
                    let (file, text) = match f {
                        "csv" => (format!("{name}.csv"), metrics::csv(t.get(name))),
                        "jsonl" => (format!("{name}.jsonl"), metrics::jsonl(&t, name)),
                        _ => (format!("{name}.json"), serde_json::to_string_pretty(&json!({"schema": metrics::SCHEMA, "table": name, "rows": t.get(name)})).unwrap_or_default()),
                    };
                    std::fs::write(dir.join(&file), text)
                        .map_err(|e| crate::out::io(&dir.join(&file), e))?;
                }
                out.say(format!(
                    "wrote {} tables as {f} in {}",
                    metrics::TABLES.len(),
                    dir.display()
                ));
            }
            ("csv", None) => {
                if !a.summary {
                    for name in metrics::TABLES {
                        out.say(format!("# {name}"));
                        for l in metrics::csv(t.get(name)).lines() {
                            out.say(l.to_string());
                        }
                    }
                }
            }
            ("jsonl", None) => {
                if !a.summary {
                    for name in metrics::TABLES {
                        for l in metrics::jsonl(&t, name).lines() {
                            out.say(l.to_string());
                        }
                    }
                }
            }
            (_, None) => {
                if !a.summary {
                    out.say(
                        serde_json::to_string_pretty(&metrics::json_all(&t)).unwrap_or_default(),
                    );
                }
            }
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
