//! The integrity of the logs, for CI.

use super::*;

pub fn verify_cmd(ctx: &Ctx, ids: &[String], all: bool, no_git: bool) -> Out {
    run("verify", |out| {
        let use_git = !no_git && git::is_repo(&ctx.root);
        if use_git && git::out(&ctx.root, &["rev-parse", "--is-shallow-repository"]).as_deref() == Ok("true") {
            let why = "this checkout is shallow. Fetch the full history and run verify again. In GitHub Actions, set fetch-depth: 0 in actions/checkout";
            out.fact("logs", 0);
            out.fact("git", true);
            out.fact("errors", 1);
            out.fact("warnings", 0);
            out.fact("blueprint_warnings", json!([]));
            out.fact("findings", json!([{"code":"shallow-repository","level":"error","log":null,"line":null,"what":why}]));
            return Err(Fail::refuse("verify-failed", why, ""));
        }
        let project = Project::open(&ctx.root);
        let bp = if project.has_blueprint() {
            Some(project.blueprint()?)
        } else {
            None
        };
        if bp.is_none() {
            out.say("there is no GDD plan: the order of colors can't be checked");
        }
        let ids: Vec<String> = if all || ids.is_empty() {
            project.log_ids()
        } else {
            ids.to_vec()
        };
        for id in &ids {
            check_id(id)?;
            if !project.has_log(id) {
                return Err(Fail::missing(
                    format!("gdd/log/{id}.jsonl"),
                    format!("gdd/log/{id}.jsonl is missing"),
                ));
            }
        }
        if !no_git && !use_git {
            out.say("not a git repository: checking the logs alone, as with --no-git");
        }
        let main = git::main_branch(&ctx.root);
        let mut found = vec![];
        for id in &ids {
            let entries = project.read_log(id);
            let journal = crate::journal::read(&project.journal_path(id));
            let layer = crate::journal::lines_written(&journal, &entries);
            // A log is read under the plan it started from, as a live change is: a plan the
            // person approves later asks nothing of a change already under way (decision 415).
            // Only a start the layer wrote, at a plan the person approved, counts; any other
            // log is read under today's plan (decision 418).
            let started = entries.iter()
                .find(|entry| entry.event().is_some_and(|v| v["color"]["base"].is_string()))
                .filter(|entry| use_git && layer.contains(&entry.line))
                .and_then(|entry| entry.event()?["color"]["base"].as_str().map(str::to_owned))
                .and_then(|base| project.approved_blueprint_at(&base));
            found.extend(verify::check_log(id, started.as_ref().or(bp.as_ref()), &entries, &layer));
            found.extend(verify::check_seat_launches(id, &entries, &journal));
            for entry in &entries {
                let Some(event) = entry.event().filter(|event| crate::limits::is_cap_waiver(event)) else { continue };
                let origin = journal.iter().filter(|call| {
                    (call["command"] == "waiver" || crate::journal::seat_answer_receipt(call, event))
                        && call["cap_waiver"] == *event && crate::journal::wrote(call, entry.line, event)
                })
                    .find_map(|call| {
                        if call["git_hook_origin"] == true {
                            Some(("cap-waiver-from-git-hook", "a Git commit hook"))
                        } else if matches!(call["role_origin"].as_str(), Some("role" | "judge")) {
                            Some(("cap-waiver-without-person", "a role process without a person present"))
                        } else {
                            None
                        }
                    });
                if let Some((code, origin)) = origin {
                    found.push(verify::Finding {
                        log: id.clone(), line: entry.line, level: "error", code,
                        what: format!("the journal records a cap increase from {origin}. Have the person review the increase and correct the log with gdd correct"),
                    });
                }
            }
            if use_git {
                found.extend(verify::check_git(&ctx.root, id, bp.as_ref(), &entries, &main));
            }
        }
        // The same event written in two logs.
        if ids.len() > 1 {
            let mut seen: std::collections::BTreeMap<String, (String, usize)> = Default::default();
            for id in &ids {
                for e in project.read_log(id) {
                    let Some(v) = e.event() else { continue };
                    let key = format!(
                        "{}|{}|{}|{}|{}|{}",
                        str_of(v, "ts"),
                        log::kind(v),
                        step(v),
                        str_of(v, "of"),
                        v["version"],
                        v["files"]
                    );
                    if let Some((other, line)) = seen.get(&key) {
                        if other != id {
                            found.push(verify::Finding {
                                log: id.clone(),
                                line: e.line,
                                level: "warning",
                                code: "written-twice",
                                what: format!("the same event as gdd/log/{other}.jsonl:{line}, written in two logs"),
                            });
                        }
                    } else {
                        seen.insert(key, (id.clone(), e.line));
                    }
                }
            }
        }
        let errors = found.iter().filter(|f| f.level == "error").count();
        for f in &found {
            out.say(format!(
                "{} gdd/log/{}.jsonl:{}: {} ({})",
                f.level, f.log, f.line, f.what, f.code
            ));
        }
        // What the blueprint itself is warned about, when the whole project is verified: it
        // stops nothing, and no log is wrong for it.
        let whole = all || ids.len() == project.log_ids().len();
        let about_blueprint = bp.as_ref().filter(|_| whole).map_or(vec![], Blueprint::warnings);
        if let Some(bp) = &bp {
            for w in &about_blueprint {
                out.say(format!("warning {}: {w} (blueprint)", bp.config_path()));
            }
        }
        let warnings = found.len() - errors + about_blueprint.len();
        out.fact("blueprint_warnings", json!(about_blueprint));
        out.say(format!(
            "{} logs, {errors} errors, {warnings} warnings{}",
            ids.len(),
            if use_git { "" } else { ", without git" }
        ));
        out.fact("logs", ids.len());
        out.fact("errors", errors);
        out.fact("warnings", warnings);
        out.fact("git", use_git);
        out.fact(
            "findings",
            json!(found.iter().map(|f| f.to_json()).collect::<Vec<_>>()),
        );
        if errors > 0 {
            out.code = 1;
            out.refused = Some("verify-failed".into());
        }
        Ok(())
    })
}
