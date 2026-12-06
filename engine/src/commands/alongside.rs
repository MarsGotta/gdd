//! Changes open at once: how many the blueprint's `parallel` lets in, and whether a new one shares
//! a planned path with one already open (decision 135).

use super::*;

/// A change briefed and neither shipped nor stopped, with the paths its brief planned.
pub(super) struct Open {
    pub id: String,
    pub paths: Vec<String>,
}

/// Whether a change is open: briefed, and neither shipped nor stopped.
pub(super) fn is_open(p: &state::Progress) -> bool {
    p.briefs > 0 && p.shipped.is_none() && p.brief_stopped.is_none()
}

fn cleaned(paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter_map(|p| color::clean_path(p).ok())
        .collect()
}

/// Two planned paths collide when they are the same, or one is a folder that holds the other: a
/// brief's paths are literal, so this needs no git.
fn collide(a: &str, b: &str) -> bool {
    a == b || a.starts_with(&format!("{b}/")) || b.starts_with(&format!("{a}/"))
}

pub(super) fn open_changes(ctx: &Ctx, except: Option<&str>) -> Vec<Open> {
    let project = Project::open(&ctx.root);
    project
        .log_ids()
        .into_iter()
        .filter(|id| log_kind(id) == LogKind::Change && Some(id.as_str()) != except)
        .filter_map(|id| {
            let p = state::Progress::of(&id, &project.read_log(&id));
            is_open(&p).then(|| Open {
                paths: cleaned(&p.paths),
                id,
            })
        })
        .collect()
}

pub(super) fn warn_touched(ctx: &Ctx, id: &str, paths: &[String], out: &mut Out) {
    if paths.is_empty() {
        return;
    }
    let project = Project::open(&ctx.root);
    let main = git::branch_ref(&git::main_branch(&ctx.root));
    for other in project.log_ids().into_iter().filter(|other| other != id && log_kind(other) == LogKind::Change) {
        let entries = project.read_log(&other);
        let p = state::Progress::of(&other, &entries);
        if !is_open(&p) {
            continue;
        }
        let start = if p.checks_only() {
            p.base.as_deref()
        } else if p.sealed_any {
            p.start.as_deref()
        } else {
            Some(main.as_str())
        };
        let head = if p.checks_only() {
            git::commit_of(&ctx.root, &format!("refs/heads/gdd-seal/{other}"))
        } else {
            git::change_branch(&ctx.root, &other).and_then(|branch| git::commit_of(&ctx.root, &git::branch_ref(&branch)))
        };
        let theirs = start.zip(head).and_then(|(start, head)| super::brief::round_paths(ctx, &p, start, &head).ok())
            .unwrap_or_else(|| {
                entries.iter().rev().filter_map(Entry::event).find_map(|event| {
                    let paths = event["round_color"]["paths"].as_array().or_else(|| event["touched"].as_array())?;
                    Some(paths.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                }).unwrap_or_default()
            });
        let overlap: Vec<_> = paths.iter().filter(|path| theirs.contains(path)).cloned().collect();
        if !overlap.is_empty() {
            out.say(format!("this round touched {} also touched by open change {}. Run the gates on the combined change at merge.", overlap.join(", "), other));
        }
    }
}

/// The open changes that plan a path these paths collide with, each with the paths they share.
fn shared(open: &[Open], paths: &[String]) -> Vec<(String, Vec<String>)> {
    let mine = cleaned(paths);
    open.iter()
        .filter_map(|o| {
            let both: Vec<String> = mine
                .iter()
                .filter(|m| o.paths.iter().any(|p| collide(m, p)))
                .cloned()
                .collect();
            (!both.is_empty()).then(|| (o.id.clone(), both))
        })
        .collect()
}

fn full(open: &[Open], most: usize) -> String {
    let ids: Vec<&str> = open.iter().map(|o| o.id.as_str()).collect();
    format!(
        "{} changes are open and the blueprint's parallel allows {most}: {}",
        open.len(),
        ids.join(", ")
    )
}

/// A new change, or one taken up again after a stop, starts alongside the open ones only while
/// the blueprint's `parallel` has room. Without `parallel`, nothing is held back.
pub(super) fn room_for(ctx: &Ctx, bp: &Blueprint, id: &str) -> R<()> {
    let Some(most) = bp.parallel() else {
        return Ok(());
    };
    let open = open_changes(ctx, Some(id));
    if open.len() >= most {
        let plan = bp.config_path();
        return Err(Fail::refuse(
            "parallel-full",
            full(&open, most),
            format!(
                "{id} starts once one of them ships or stops (gdd next <id>; a change the person dropped: gdd brief <id> --stop \"<their words>\"), or the person raises parallel in {plan}"
            ),
        ));
    }
    Ok(())
}

/// `gdd next <id>` for a change that isn't open yet, while the blueprint's `parallel` has no room:
/// it waits, and nobody is asked anything.
pub(super) fn no_room(
    ctx: &Ctx,
    bp: &Blueprint,
    id: &str,
    p: &state::Progress,
) -> Option<state::Next> {
    let most = bp.parallel()?;
    if is_open(p) {
        return None;
    }
    let open = open_changes(ctx, Some(id));
    (open.len() >= most).then(|| state::Next {
        step: "wait".into(),
        blocked: Some("parallel-full".into()),
        say: format!("{}: {id} starts once one of them ships or stops", full(&open, most)),
        command: format!("gdd next {}", open[0].id),
    })
}

/// What `gdd next` and `gdd color` say about running alongside the open changes. A change already
/// open is held back by nothing, so nothing is said for it.
pub(super) fn say(ctx: &Ctx, bp: &Blueprint, id: Option<&str>, paths: &[String], out: &mut Out) {
    let Some(most) = bp.parallel() else {
        return;
    };
    let project = Project::open(&ctx.root);
    if let Some(i) = id
        && is_open(&state::Progress::of(i, &project.read_log(i)))
    {
        return;
    }
    let open = open_changes(ctx, id);
    // While the project's gates are set up, one change goes alongside them, whatever `parallel`
    // allows (decision 140).
    if let Some(first) = open.first()
        && bp.gate_key() == "checks"
        && super::brief::standing_pending(ctx).unwrap_or(false)
    {
        out.fact("parallel", json!({"allows": most, "open": open.len(), "room": 0}));
        out.say(format!(
            "no room for another change while the project's gates are set up: one goes alongside them, and {} is that one",
            first.id
        ));
        return;
    }
    let room = most.saturating_sub(open.len());
    out.fact("parallel", json!({"allows": most, "open": open.len(), "room": room}));
    if paths.is_empty() {
        out.say(if room == 0 {
            format!(
                "no room for another change: {} open, and the blueprint's parallel allows {most}",
                open.len()
            )
        } else {
            format!(
                "room for {room} more change{} at once: {} open, and the blueprint's parallel allows {most}",
                if room == 1 { "" } else { "s" },
                open.len()
            )
        });
        return;
    }
    for (other, files) in shared(&open, paths) {
        out.say(format!(
            "it shares {} with the open change {other}: rerun the gates on the combined change at merge",
            files.join(", ")
        ));
    }
    if room == 0 {
        out.say(format!(
            "no room alongside: {} open, and the blueprint's parallel allows {most}",
            open.len()
        ));
    }
}

/// The change in whose bookkeeping the backlog first got this change's row: a gap its review or
/// its orchestrator left for later, which this change may be fixing. In the one project measured,
/// it named both fixes and nothing else, where the paths two changes share named eight of thirteen
/// (decision 143). It is said, never decided: whether it fixes something is the orchestrator's to
/// tell from the request.
pub(super) fn say_may_fix(ctx: &Ctx, id: Option<&str>, out: &mut Out) {
    let Some(id) = id else {
        return;
    };
    let project = Project::open(&ctx.root);
    if state::Progress::of(id, &project.read_log(id)).fixes.is_some() {
        return;
    }
    let row = format!("| {id} |");
    let Ok(subjects) = git::out(
        &ctx.root,
        &["log", "--reverse", "--format=%s", "-S", &row, "--", "gdd/backlog.md"],
    ) else {
        return;
    };
    let Some(first) = subjects.lines().next() else {
        return;
    };
    let from = first
        .strip_prefix("Bookkeeping of ")
        .and_then(|s| s.split(':').next())
        .or_else(|| first.strip_prefix("Log the ship of "))
        .map(str::trim);
    let Some(other) = from.filter(|o| *o != id && log_kind(o) == LogKind::Change) else {
        return;
    };
    if state::Progress::of(other, &project.read_log(other)).shipped.is_none() {
        return;
    }
    out.say(format!(
        "{id} was left in the backlog when {other} shipped: if it fixes something {other} shipped, brief it with --fixes {other}"
    ));
    out.fact("may_fix", json!([other]));
}
