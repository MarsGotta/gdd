//! The color of some paths, and the zones of the blueprint tried on the repository.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn split_blueprint(ctx: &Ctx, old: &Path, text: &str, before: &Blueprint, out: &mut Out) -> Result<(), String> {
    use crate::blueprint::{PLAN_FILES, split_files};
    use std::io::Write;

    let paths = PLAN_FILES.map(|path| ctx.root.join(path));
    for path in &paths {
        if path.symlink_metadata().is_ok() {
            return Err(format!("{} already exists. Move it out of the way before splitting", path.display()));
        }
    }
    let files = split_files(text)?;
    let after = Blueprint::from_files(|path| Ok(PLAN_FILES.iter().position(|file| *file == path)
        .map(|index| files[index].clone())))?.ok_or("the split plan has no configuration")?;
    let mut staged = Vec::new();
    for content in &files {
        let mut file = tempfile::NamedTempFile::new_in(old.parent().unwrap()).map_err(|e| e.to_string())?;
        file.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
        staged.push(file);
    }
    let mut created = Vec::new();
    let publish = || -> std::io::Result<()> {
        for (file, path) in staged.into_iter().zip(&paths) {
            file.persist_noclobber(path)?;
            created.push(path);
        }
        if std::fs::read_to_string(old)? != text {
            return Err(std::io::Error::other("the Markdown blueprint changed during the split"));
        }
        std::fs::remove_file(old)
    };
    if let Err(error) = publish() {
        for path in created {
            let _ = std::fs::remove_file(path);
        }
        return Err(error.to_string());
    }
    if !crate::journal::disabled() {
        let _ = std::fs::create_dir_all(ctx.root.join("gdd/log"));
    }
    out.say(format!("replaced gdd/blueprint.md with {}", PLAN_FILES.join(", ")));
    show_upgrade_gates(ctx, before, &after, out);
    if files[2].contains("# Rule:") {
        out.say("The old green zones are provisional. A person can activate a candidate in gdd/trust.feature by uncommenting it and adding a date and a reason.");
    }
    let approve = APPROVE_BLUEPRINT.replace("gdd/blueprint.md", &PLAN_FILES.join(" "));
    out.act(format!("the split plan needs the person's approval like any edit. {approve}"));
    out.fact("upgraded", true);
    out.fact("files", json!(PLAN_FILES));
    Ok(())
}

/// Git can exclude files from either a zone or a check's pathspecs.
fn show_gaps(
    out: &mut Out,
    bp: &Blueprint,
    scope: &str,
    matching: impl Fn(&[String]) -> Result<Vec<String>, String>,
) -> R<()> {
    if bp.split() {
        // Split zones say who looks. Gate path filters apply independently.
        out.fact("gaps", json!([]));
        return Ok(());
    }
    let mut zones = Vec::new();
    for zone in bp.zones().into_iter().filter(|z| !z.paths.is_empty()) {
        let files = matching(&zone.paths).map_err(Fail::usage)?;
        if !files.is_empty() {
            zones.push((zone, files));
        }
    }
    let mut gaps = Vec::new();
    for check in bp.checks() {
        if check.kind != "machine" || check.when.is_empty() {
            continue;
        }
        let asking: Vec<_> = zones
            .iter()
            .filter(|(z, _)| bp.color_asks(&z.color, &check.id))
            .collect();
        if asking.is_empty() {
            continue;
        }
        let watched: BTreeSet<_> = matching(&check.when)
            .map_err(Fail::usage)?
            .into_iter()
            .collect();
        for (z, files) in asking {
            if !files.iter().any(|p| watched.contains(p)) {
                out.say(format!(
                    "  zone {} ({}): {}'s when matches no {scope} file in this zone",
                    z.id, z.color, check.id
                ));
                gaps.push(
                    json!({"zone": z.id, "color": z.color, "gate": check.id, "when": check.when}),
                );
            }
        }
    }
    out.fact("gaps", json!(gaps));
    Ok(())
}

/// The machine gates a change would run, from the files its paths name: what its color asks, the
/// checks of the standing gates of the zones it touches, and each `when` against those files. Also
/// the reviewer and person checks its color asks.
pub(super) fn plan_for(
    out: &mut Out,
    root: &Path,
    bp: &Blueprint,
    sample: &color::Colored,
    files: &[String],
) -> R<(Vec<gates::Planned>, Vec<String>)> {
    let root = root.canonicalize().map_err(|e| crate::out::io(root, e))?;
    let mut extra = Vec::new();
    for z in bp.zones() {
        let Some(file) = z.gates.filter(|_| sample.zones.contains_key(&z.id)) else {
            continue;
        };
        match gate_feature(&root, &file)? {
            Some(text) => extra.extend(gates::zone_gate_checks(&text)),
            None => out.say(format!("  zone {}: {file} is unavailable in the project, so its own gates could not be previewed", z.id)),
        }
    }
    let matching = |when: &[String]| git::match_paths(&root, files, when);
    let mut other = Vec::new();
    let mut matched = Vec::new();
    for c in bp.checks() {
        let path_selects = bp.gate_key() == "gates" && c.kind == "machine";
        if !path_selects && !bp.color_asks(&sample.color, &c.id) && !extra.contains(&c.id) {
            continue;
        }
        match c.kind.as_str() {
            "machine" if !matching(&c.when).map_err(Fail::usage)?.is_empty() => {
                matched.push(c.when)
            }
            "person" | "reviewer" => other.push(c.id),
            _ => {}
        }
    }
    let touched = |gate: &crate::blueprint::Check| matched.contains(&gate.when);
    let mut plan = gates::plan(bp, &sample.color, &touched, &extra);
    if bp.gate_key() == "gates" && plan.iter().any(|gate| bp.mutates_tests(&gate.check)) {
        let declared = crate::judged::declared_tests(&root, bp, files).map_err(Fail::usage)?;
        let tests = files.iter().filter(|path| !path.ends_with(".feature")
            && (crate::judged::test_path(path) || declared.contains(path))).cloned().collect::<Vec<_>>();
        for gate in plan.iter_mut().filter(|gate| bp.mutates_tests(&gate.check)) {
            let hits = gates::paths_for(&root, &tests, &gate.looks_at).map_err(Fail::usage)?;
            gate.skipped = hits.is_empty().then(|| gates::NO_TOUCHED_TESTS.into());
        }
    }
    Ok((plan, other))
}

/// The text of a zone's gates feature, when it is a file inside the project (`root`, canonical).
fn gate_feature(root: &Path, file: &str) -> R<Option<String>> {
    let path = root.join(color::clean_path(file).map_err(Fail::usage)?);
    match path.canonicalize() {
        Ok(p) if p.starts_with(root) && p.is_file() => {
            Ok(Some(std::fs::read_to_string(&p).map_err(|e| crate::out::io(&p, e))?))
        }
        _ => Ok(None),
    }
}

fn preview(
    out: &mut Out,
    root: &Path,
    bp: &Blueprint,
    sample: &color::Colored,
    files: &[String],
) -> R<(Vec<gates::Planned>, Vec<String>)> {
    let (plan, other) = plan_for(out, root, bp, sample, files)?;
    let root = root.canonicalize().map_err(|e| crate::out::io(root, e))?;
    show_gaps(out, bp, "sampled", |when: &[String]| git::match_paths(&root, files, when))?;
    show_plan(out, &plan, &[]);
    if !other.is_empty() {
        out.say(format!("  reviewer or person: {}", other.join(", ")));
    }
    out.fact("other_gates", json!(other));
    Ok((plan, other))
}

/// The front matter of a change's brief and the rows of its Gates table, for these paths, as the
/// layer computes them, for the orchestrator to paste and correct (decision 217). Its color is the
/// floor and what the log holds: raising it by judgment is still the orchestrator's, with `--color`.
fn draft_of(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    bp: &Blueprint,
    c: &color::Colored,
    (plan, other): (&[gates::Planned], &[String]),
) -> R<(String, String)> {
    let p = &l.state.progress;
    let version = if p.brief_line.is_some() { p.version.unwrap_or(1) + 1 } else { 1 };
    let ids = super::brief::tagged_ids(&ctx.root, id);
    let scenarios = if ids.is_empty() {
        "<ids of the scenarios it adds or changes>".to_string()
    } else {
        ids.join(", ")
    };
    let item = l.project.brief(id).and_then(|(f, _)| f["backlog"].as_str().map(str::to_string)).filter(|b| crate::valid_id(b));
    let item = item.or_else(|| {
        let (_, text) = read_backlog(ctx).ok()?;
        backlog::items(&text).into_iter().find(|i| i.id == id).map(|i| i.id)
    });
    let contract = bp.contract().unwrap_or_else(|| crate::OLD_CONTRACT.into());
    let front = format!(
        "---\ncontract: {contract}\nid: {id}\nversion: {version}\nscenarios: [{scenarios}]\nbacklog: {}\n---\n",
        item.as_deref().unwrap_or("<item id>"),
    );
    let applying: Vec<&str> = plan.iter().filter(|p| p.skipped.is_none()).map(|p| p.check.as_str()).collect();
    let listed = |checks: Vec<&str>| if checks.is_empty() { "none".to_string() } else { checks.join(", ") };
    let cell = |s: &str| s.chars().filter(|c| !c.is_control()).collect::<String>().replace('|', "\\|");
    let context = |of: &dyn Fn(&str) -> bool| {
        let names: Vec<String> = bp
            .context()
            .into_iter()
            .filter(|x| x.targets.iter().any(|t| of(t)))
            .map(|x| cell(&if x.kind == "file" { x.name } else { format!("{} {}", x.kind, x.name) }))
            .collect();
        if names.is_empty() { "none".to_string() } else { names.join(", ") }
    };
    let mut table = format!(
        "| Scope | Gates | Context |\n|---|---|---|\n| its own scenarios | {} | {} |\n",
        listed(applying.clone()),
        context(&|t| c.zones.contains_key(t))
    );
    let root = ctx.root.canonicalize().map_err(|e| crate::out::io(&ctx.root, e))?;
    for z in bp.zones().into_iter().filter(|z| c.zones.contains_key(&z.id)) {
        let Some(text) = z.gates.as_deref().map(|f| gate_feature(&root, f)).transpose()?.flatten() else {
            continue;
        };
        for (rule, checks) in gates::zone_gate_rules(&text) {
            let checks = checks.iter().map(String::as_str).filter(|k| applying.contains(k) || other.iter().any(|o| o == k));
            let own = format!("{}/{rule}", z.id);
            table.push_str(&format!(
                "| {}/{} | {} | {} |\n",
                z.id,
                cell(&rule),
                listed(checks.collect()),
                context(&|t| t == z.id || t == own)
            ));
        }
    }
    Ok((front, table))
}

/// The kinds of file, by extension, and the checks that look only at some paths which look at
/// each; and those that only the gates that look at everything do. What a gate's command really
/// checks the layer can't tell: it is said, and stops nothing.
fn show_kinds(out: &mut Out, root: &Path, bp: &Blueprint) -> R<()> {
    let watching: Vec<_> = bp.checks().into_iter().filter(|c| c.kind == "machine" && !c.when.is_empty()).collect();
    let mut unwatched = vec![];
    if !watching.is_empty() {
        let listed = |specs: &[String]| git::ls_files(root, specs).map_err(|e| Fail::missing("the tracked files", e));
        let own = |f: &str| f.starts_with(".gdd/") || super::sealing::SEALED_ROOTS.iter().any(|r| f == *r || f.starts_with(&format!("{r}/")));
        let mut looked: Vec<(String, BTreeSet<String>)> = vec![];
        for c in &watching {
            looked.push((c.id.clone(), listed(&c.when)?.into_iter().collect()));
        }
        let mut kinds: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
        for f in listed(&[])?.iter().filter(|f| !own(f)) {
            let kind = Path::new(f).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
            let entry = kinds.entry(kind).or_default();
            entry.0 += 1;
            for (id, files) in &looked {
                if files.contains(f) && !entry.1.contains(id) {
                    entry.1.push(id.clone());
                }
            }
        }
        let mut kinds: Vec<_> = kinds.into_iter().collect();
        kinds.sort_by_key(|(kind, (n, _))| (std::cmp::Reverse(*n), kind.is_empty(), kind.clone()));
        let said = |kind: &str, n: usize| {
            let name = if kind.is_empty() { "no extension" } else { kind };
            format!("{name} ({n} file{})", if n == 1 { "" } else { "s" })
        };
        let mut seen = vec![];
        for (kind, (n, checks)) in &kinds {
            if checks.is_empty() {
                seen.push(said(kind, *n));
                unwatched.push(json!({"kind": kind, "files": n}));
            } else {
                out.say(format!("  {}: {}", said(kind, *n), checks.join(", ")));
            }
        }
        if !seen.is_empty() {
            out.say(format!("looked at only by the gates that look at everything: {}", seen.join(", ")));
            out.say("  a warning that stops nothing, since the layer can't tell what a gate's command really checks: a question for Prepare, not a gap it found");
        }
    }
    out.fact("unwatched_kinds", json!(unwatched));
    Ok(())
}

pub(super) fn show_plan(out: &mut Out, plan: &[gates::Planned], by_touch: &[String]) {
    let skipped = gating::show_skipped(plan, &[], &[], out);
    let checks: Vec<_> = plan
        .iter()
        .filter(|p| p.skipped.is_none())
        .map(|p| p.check.as_str())
        .collect();
    if checks.is_empty() && by_touch.is_empty() {
        out.say("  no machine gates apply");
    } else if !checks.is_empty() {
        out.say(format!(
            "  machine gates that apply: {}",
            checks.join(", ")
        ));
    }
    if !by_touch.is_empty() {
        out.say(format!("  machine gates chosen from what the change touches: {}", by_touch.join(", ")));
        out.fact("gates_by_touch", json!(by_touch));
    }
    out.fact("gates", json!(checks));
    out.fact("skipped", json!(skipped));
}

pub(super) fn warn_default_protection(bp: &Blueprint, out: &mut Out) {
    if color::uses_default_protection(bp) {
        let instead = if bp.split() {
            "Write gdd/protected with the paths and their owners."
        } else {
            "Run gdd upgrade-blueprint --split and write gdd/protected with the paths and their owners."
        };
        out.say(format!("No protection list is configured. The default protects the plan, CI, gate configuration, migrations, deploy and secrets. {instead}"));
        out.fact("default_protection", true);
    }
}

pub(super) fn warn_gate_plan(root: &Path, bp: &Blueprint, start: Option<&str>, out: &mut Out) {
    if bp.gate_key() == "gates" {
        let older: Vec<_> = bp.checks().into_iter()
            .filter(|gate| gate.kind == "machine" && gate.id != "seal" && (gate.scope.is_empty() || gate.why.is_none()))
            .map(|gate| gate.id).collect();
        if !older.is_empty() {
            out.say(format!("Warning. These older gates are missing scope or why. {}", older.join(", ")));
            out.fact("unscoped_gates", json!(older));
        }
        let project = Project::open(root);
        if !crate::ship::floor_complete(&crate::ship::floor_gates(bp)) && crate::ship::has_shipped_new(&project, None) {
            out.say("Warning. This plan already shipped a new change. Its form and start gates are missing or incomplete.");
            out.fact("floor_missing", true);
        }
    }
    if let Ok(unprotected) = gates::commands_without_paths(root, bp, start)
        && !unprotected.is_empty()
    {
        out.say(format!("Warning. These gate commands name no tracked file for the seal to protect. For each one, name the tool's configuration in the command. {}", unprotected.join(", ")));
        out.fact("unprotected_gates", json!(unprotected));
    }
}

pub fn color_cmd(ctx: &Ctx, id: Option<&str>, paths: &[String], draft: bool) -> Out {
    run("color", |out| {
        if draft && (id.is_none_or(|i| log_kind(i) != LogKind::Change) || paths.is_empty()) {
            return Err(Fail::usage(
                "--draft drafts the brief of a change: give its id and the paths it will touch, gdd color <id> --paths <path>... --draft",
            ));
        }
        if let Some(id) = id.filter(|id| log_kind(id) != LogKind::Setup) {
            check_product_id(id)?;
        }
        let change = id.map(|i| load(ctx, i)).transpose()?;
        let progress = change.as_ref().map(|l| &l.state.progress);
        // After ship the live branch can move or disappear, and Close reads today's blueprint.
        let judged = change.as_ref()
            .filter(|l| l.state.progress.shipped.is_some() && paths.is_empty()
                && ctx.head.is_none() && ctx.branch.is_none())
            .and_then(shipping::judged_commit)
            .filter(|(start, _)| !start.is_empty());
        let bp = match (change.as_ref(), &judged) {
            (Some(l), Some((start, _))) => &match l.project.checked_blueprint_at(start)? {
                Some(bp) => bp,
                None => {
                    out.say(format!("<start> {} holds no readable blueprint. Using the working copy as the gates do.", git::short(start)));
                    l.project.blueprint()?
                }
            },
            (Some(l), None) => &l.bp,
            (None, _) => {
                out.say("preview with the working-copy blueprint");
                &Project::open(&ctx.root).blueprint()?
            }
        };
        warn_default_protection(bp, out);
        let gate_start = judged.as_ref().map(|(start, _)| start.as_str())
            .or_else(|| progress.and_then(|progress| progress.start.as_deref()));
        warn_gate_plan(&ctx.root, bp, gate_start, out);
        let (on, list, start, head) = if !paths.is_empty() {
            ("planned", paths.to_vec(), None, None)
        } else if let Some((start, head)) = &judged {
            ("touched", touched(ctx, start, head)?, Some(start.as_str()), Some(head.as_str()))
        } else {
            let l = change.as_ref().ok_or(Fail::usage(
                "give an id, for what it touched, or --paths, for what it will",
            ))?;
            let id = &l.state.id;
            let start = l.state.progress.start.as_deref().ok_or(Fail::refuse(
                "out-of-order",
                format!("{id} has no brief step: no <start>"),
                format!("gdd brief {id} ..."),
            ))?;
            let head = l.state.git.head.as_deref().ok_or(Fail::missing(
                format!("the branch of {id}"),
                format!("no branch for {id} (work/{id}, gdd-build/{id} or build/{id}): pass --branch or --head"),
            ))?;
            ("touched", touched(ctx, start, head)?, Some(start), Some(head))
        };
        let logged = if bp.gate_key() == "gates" {
            progress.and_then(|p| p.planned.clone())
        } else {
            progress.and_then(|p| p.color.clone())
        };
        // What its last review found holds too: the color never comes back under it.
        let held = progress.and_then(|p| p.color_now());
        let actual = if on == "touched" && judged.is_none() && bp.gate_key() == "gates" {
            match &change {
                Some(l) => super::brief::actual_color(ctx, l)?,
                None => None,
            }
        } else {
            None
        };
        let c = match actual {
            Some(color) => color,
            None => {
                let at = start.or_else(|| progress.and_then(|p| p.start.as_deref()))
                    .or_else(|| change.as_ref().and_then(|l| l.state.git.main_tip.as_deref()));
                let preview = if at.is_none() { git::commit_of(&ctx.root, "HEAD") } else { None };
                color::color_of_at(&ctx.root, bp, &list, None, held, "", at.or(preview.as_deref()))
                    .map_err(Fail::usage)?
            }
        };
        let rose = logged
            .as_deref()
            .is_some_and(|l| crate::color_rank(&c.color) > crate::color_rank(l));
        out.say(format!(
            "{on}: {} (floor {}){}",
            c.color,
            c.floor,
            if rose && bp.gate_key() == "gates" {
                format!(", above the original {} brief", logged.clone().unwrap_or_default())
            } else if rose {
                format!(
                    ", higher than the {} logged: back to Brief",
                    logged.clone().unwrap_or_default()
                )
            } else {
                String::new()
            }
        ));
        if on == "touched" && bp.gate_key() == "gates" && let Some(l) = &change {
            out.fact("next_command", l.state.next.command.as_str());
        }
        if let (Some(s), Some(h)) = (start, head) {
            out.say(format!(
                "what changed from {} to {}",
                git::short(s),
                git::short(h)
            ));
        }
        for (z, ps) in &c.zones {
            if z == color::GATE_JUDGES {
                for path in ps {
                    out.say(format!("  {path} judges a gate"));
                }
            } else {
                out.say(format!("  zone {z}: {}", ps.join(", ")));
            }
        }
        if !c.uncovered.is_empty() {
            let paths = c.uncovered.join(", ");
            out.say(if bp.gate_key() == "gates" && !bp.uncovered_is_red() {
                format!("  provisional (yellow): {paths}")
            } else {
                format!("  no zone covers: {paths} (never green)")
            });
        }
        if !paths.is_empty() {
            let mut files: Vec<_> = color::planned_paths(&ctx.root, paths)
                .map_err(Fail::usage)?
                .into_iter()
                .flat_map(|(_, files)| files)
                .collect();
            files.sort();
            files.dedup();
            let planned = preview(out, &ctx.root, bp, &c, &files)?;
            if draft && let (Some(i), Some(l)) = (id, change.as_ref()) {
                let (front, gates) = draft_of(ctx, l, i, bp, &c, (&planned.0, &planned.1))?;
                out.say(format!("A draft of gdd/briefs/{i}.md from these paths, to paste and correct; nothing was written. Its front matter:"));
                out.say(front.trim_end());
                out.say("The rows of its Gates table:");
                out.say(gates.trim_end());
                out.fact("draft", json!({"front_matter": front, "gates": gates}));
            }
            if super::brief::provisional_colors(ctx, bp).contains(&c.color) {
                out.say(format!(
                    "{}: {}, before its brief",
                    super::brief::provisional_said(&c.color),
                    super::brief::provisional_way(&c.color)
                ));
                out.fact("provisional", true);
            }
            super::alongside::say(ctx, bp, id, paths, out);
            // Whether the request is one thing or parts is decided before its brief is written.
            if let (Some(i), Some(p)) = (id, progress)
                && log_kind(i) == LogKind::Change
                && p.brief_line.is_none()
                && c.color != "green"
            {
                if let Some(open) = p.open_ask().filter(|a| a.of == "parts") {
                    out.act(format!("the question of parts of line {} waits for the person: record their answer, whatever it is, before you write its brief: gdd answer {i} \"<their words>\"", open.line));
                    out.fact("parts", "waiting");
                } else if !p.asks.iter().any(|a| a.of == "parts" && a.answered) {
                    out.act(super::brief::parts_first(i));
                    out.fact("parts", "undecided");
                }
            }
            if id.is_none_or(|i| log_kind(i) == LogKind::Change) {
                super::alongside::say_may_fix(ctx, id, out);
            }
            // Before the project's gates hold, a try with no change, as Prepare's, has nothing to
            // go ahead of; a change going alongside them does (decision 140).
            let trying = id.is_none() && super::brief::standing_pending(ctx).unwrap_or(false);
            if id.is_none_or(|i| log_kind(i) == LogKind::Change) && !trying {
                super::brief::setup_ahead(ctx, bp, &c, &files, out);
            }
        }
        out.fact("on", on);
        out.fact("paths", json!(c.paths));
        out.fact("zones", json!(c.zones.keys().collect::<Vec<_>>()));
        out.fact("uncovered", json!(c.uncovered));
        out.fact("floor", json!(c.floor));
        out.fact("color", json!(c.color));
        out.fact("logged", json!(logged));
        out.fact("rose", rose);
        Ok(())
    })
}

pub fn zones_cmd(ctx: &Ctx) -> Out {
    run("zones", |out| {
        let project = Project::open(&ctx.root);
        let bp = project.blueprint()?;
        need_repo(ctx, "zones are matched by git")?;
        let r = color::zones(&ctx.root, &bp)
            .map_err(|e| Fail::missing("the files the zones' pathspecs match", e))?;
        for (z, spec, n) in &r.counts {
            let does = if color::excludes(spec) { "leaves out" } else { "matches" };
            out.say(format!("zone {z}: {spec} {does} {n} tracked files"));
        }
        for (z, spec) in &r.empty {
            out.say(format!("the zone {z}'s {spec} matches no tracked file: a path that doesn't exist, or a pattern written wrong"));
        }
        let uncovered_color = if bp.uncovered_is_red() { "red" } else { "provisional (yellow)" };
        if !r.uncovered.is_empty() {
            out.say(format!(
                "{} tracked files are {uncovered_color}:",
                r.uncovered.len()
            ));
            for f in r.uncovered.iter().take(30) {
                out.say(format!("  {f}"));
            }
            if r.uncovered.len() > 30 {
                out.say(format!("  and {} more", r.uncovered.len() - 30));
            }
        }
        out.fact(
            "empty",
            json!(
                r.empty
                    .iter()
                    .map(|(z, s)| json!({"zone": z, "pathspec": s}))
                    .collect::<Vec<_>>()
            ),
        );
        out.fact("uncovered", json!(r.uncovered));
        out.say(format!(
            "{} pathspecs match no tracked files and {} tracked files are {uncovered_color}",
            r.empty.len(),
            r.uncovered.len()
        ));
        show_gaps(out, &bp, "tracked", |specs| git::ls_files(&ctx.root, specs))?;
        show_kinds(out, &ctx.root, &bp)?;
        Ok(())
    })
}
