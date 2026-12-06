//! The backlog's items.

use super::*;
use std::collections::BTreeSet;

pub fn backlog_list(ctx: &Ctx) -> Out {
    run("backlog", |out| {
        let (_, text) = read_backlog(ctx)?;
        let b = backlog::read_in(&text, Some(&ctx.root));
        let items = &b.items;
        for i in items {
            out.say(format!(
                "{:<8} {:<20} {:<7} {}",
                i.state, i.id, i.color, waiting_check(i)
            ));
        }
        if let Some(n) = backlog::next(items) {
            out.say(format!("next: {}", n.id));
        }
        out.fact("items", json!(items.iter().map(|i| json!({"id": i.id, "color": i.color, "phase": i.phase, "brief": i.brief, "state": i.state, "when": i.when})).collect::<Vec<_>>()));
        // What can't be read is said, never skipped: an item missed is a change nobody builds.
        for p in &b.problems {
            out.say(format!("can't read {}", p.say()));
        }
        if !b.problems.is_empty() {
            out.fact(
                "problems",
                json!(
                    b.problems
                        .iter()
                        .map(|p| json!({"line": p.line, "what": p.what}))
                        .collect::<Vec<_>>()
                ),
            );
            out.say("fix those lines in gdd/backlog.md as its table asks (Id, What, Color, Phase, Brief and State), then gdd backlog list again");
            out.code = 1;
            out.refused = Some("unreadable".into());
        }
        Ok(())
    })
}

fn waiting_check(item: &backlog::Item) -> String {
    match &item.when {
        Some(when) => format!("{} ({when})", item.what),
        None => item.what.clone(),
    }
}

fn waiting_checks(root: &Path) -> Vec<backlog::Item> {
    let board = std::fs::read_to_string(root.join("gdd/backlog.md")).unwrap_or_default();
    backlog::read_in(&board, Some(root)).items.into_iter().filter(|item| item.state == "todo" && item.when.is_some()).collect()
}

fn touched_check(root: &Path, item: &backlog::Item, change: &str, paths: &[String]) -> bool {
    item.when.as_deref().and_then(backlog::touch_pattern).is_some_and(|pattern| {
        item.touched_by.as_deref().is_none_or(|first| first == change)
            && git::match_paths(root, paths, &[pattern.to_string()]).is_ok_and(|paths| !paths.is_empty())
    })
}

fn show_due(items: impl Iterator<Item = backlog::Item>, out: &mut Out) -> Vec<Value> {
    let due: Vec<_> = items.map(|item| {
        out.say(format!("Waiting check {}. {} The person decides whether to add it.", item.id, waiting_check(&item)));
        json!({"id": item.id, "what": item.what, "when": item.when})
    }).collect();
    if !due.is_empty() {
        out.fact("checks_due", json!(due));
    }
    due
}

pub(super) fn show_project_checks(project: &Project, out: &mut Out, releasing: bool) -> Vec<Value> {
    let items = waiting_checks(&project.root);
    let entries = if items.iter().any(|item| item.when.as_deref() == Some("release")) {
        project.read_log("blueprint")
    } else {
        Vec::new()
    };
    let announced: BTreeSet<_> = log::events(&entries).into_iter().filter(|(_, event)| log::is_step(event, "release"))
        .flat_map(|(_, event)| event["checks_due"].as_array().into_iter().flatten())
        .filter_map(|item| item["id"].as_str()).collect();
    show_due(items.into_iter().filter(|item| {
        if item.when.as_deref() == Some("release") {
            !announced.contains(item.id.as_str())
        } else {
            !releasing && item.touched_by.is_some()
        }
    }), out)
}

pub(super) fn show_touch_checks(root: &Path, change: &str, paths: &[String], out: &mut Out) {
    if !paths.is_empty() {
        show_due(waiting_checks(root).into_iter().filter(|item| touched_check(root, item, change, paths)), out);
    }
}

pub(super) fn note_touch_checks(ctx: &Ctx, l: &Loaded, id: &str, out: &mut Out) {
    let waiting = waiting_checks(&ctx.root);
    if !waiting.iter().any(|item| item.when.as_deref().is_some_and(|when| when.starts_with("touch:"))
        && item.touched_by.as_deref().is_none_or(|first| first == id))
    {
        return;
    }
    let Ok(Some((paths, _))) = super::brief::touched_color(ctx, l) else { return };
    let due: Vec<_> = waiting.into_iter().filter(|item| touched_check(&ctx.root, item, id, &paths)).collect();
    if due.iter().any(|item| item.touched_by.is_none()) {
        // The backlog lock settles concurrent handoffs on the first change recorded for the check.
        let result = change_backlog(&ctx.root, |text| {
            let mut board = text.to_string();
            for item in backlog::items(text).into_iter().filter(|item| item.state == "todo" && item.touched_by.is_none()) {
                if due.iter().any(|matched| matched.id == item.id && matched.when == item.when) {
                    board = backlog::pin_waiting_check(&board, item, id).map_err(Fail::usage)?;
                }
            }
            Ok((board != text).then_some(board))
        });
        if let Err(fail) = result {
            out.say(format!("The waiting check could not be tied to {id}. {}", fail.why));
        }
    }
    show_touch_checks(&ctx.root, id, &paths, out);
}

pub fn backlog_add(ctx: &Ctx, id: &str, what: &str, color: &str, phase: &str, setup: bool, when: Option<&str>) -> Out {
    run("backlog", |out| {
        check_id(id)?;
        if crate::color_rank(color).is_none() {
            return Err(Fail::usage("--color is green, yellow or red"));
        }
        // What the layer proposes itself it adds itself, when a figure is crossed: added by hand
        // and then dropped, it would never be proposed.
        if state::is_proposal(id) {
            return Err(Fail::refuse(
                "out-of-order",
                format!("{id} is an item the layer proposes itself, and adds when it does: nobody adds it by hand"),
                "gdd next, which says what the layer proposed; another item takes an id of its own: gdd backlog add <item> --what \"<what the person gets>\" --color <color>",
            ));
        }
        if setup {
            if log_kind(id) != LogKind::Setup {
                return Err(Fail::usage("--setup needs standing-checks, standing-checks-<gate> or gates-<zone>"));
            }
        } else {
            check_product_id(id)?;
        }
        let when = one_line("--when", when)?;
        if when.is_some() && !backlog::waiting_check_id(id) {
            return Err(Fail::usage("--when needs a backlog id of its own"));
        }
        if let Some(trigger) = &when && trigger != "release" {
            let pattern = backlog::touch_pattern(trigger)
                .ok_or_else(|| Fail::usage("--when is release or touch:<pathspec>"))?;
            git::ls_files(&ctx.root, &[pattern.to_string()])
                .map_err(|why| Fail::usage(format!("invalid touch pathspec: {why}")))?;
        }
        let item = backlog::Item {
            id: id.into(),
            what: what.into(),
            when,
            color: color.into(),
            phase: phase.into(),
            state: "todo".into(),
            ..backlog::Item::default()
        };
        change_backlog(&ctx.root, |text| {
            // The trial of a check that waits for what it watches comes after the first item that
            // brings it something to judge. The backlog's order is the order of the work: added
            // before any item of the product, the trial would be next, with nothing to try the
            // check on.
            if id.starts_with("standing-checks-")
                && !backlog::items(text)
                    .iter()
                    .any(|i| log_kind(&i.id) == LogKind::Change)
            {
                return Err(Fail::refuse(
                    "out-of-order",
                    format!(
                        "{id} is the trial of a gate that waits for what it watches, and the backlog holds no item of the product yet: it would come next, with nothing to try the gate on"
                    ),
                    "add first the item that brings it something to judge, then this one: gdd backlog add <that item> --what \"<what the person gets>\" --color <color>",
                ));
            }
            let added = backlog::add(text, &item)
                .map_err(|e| Fail::refuse("exists", e, "pick another id, or gdd backlog list"))?;
            Ok(Some(added))
        })?;
        // Said once it is written, never before.
        out.say(format!("added {id} to the backlog, {color}, todo"));
        if let Some(when) = item.when {
            out.fact("when", when);
        }
        Ok(())
    })
}

/// The open change that builds an item, when there is one: the change of its id, the one its
/// `Brief` names, or one whose brief names the item as its `backlog`.
fn under_way(ctx: &Ctx, item: &backlog::Item) -> Option<String> {
    let project = Project::open(&ctx.root);
    let builds = |change: &str| {
        let named = project.brief(change).map(|(front, _)| front["backlog"] == item.id.as_str());
        change == item.id || change == item.brief || named == Some(true)
    };
    let open = super::alongside::open_changes(ctx, None);
    open.into_iter().map(|o| o.id).find(|change| builds(change))
}

/// Why a person dropped the item of this id, in their words, when they did. Asking for it by its
/// id is no change of mind: nothing takes it up again but a new item.
pub(super) fn dropped(ctx: &Ctx, id: &str) -> Option<String> {
    let text = std::fs::read_to_string(ctx.root.join("gdd/backlog.md")).ok()?;
    let item = backlog::items(&text).into_iter().find(|i| i.id == id && i.state == "dropped")?;
    Some(drop_reason(&item))
}

fn drop_reason(item: &backlog::Item) -> String {
    match backlog::dropped(&item.what) {
        Some((_, Some(who), why)) => format!("by {who}, in their words: {why}"),
        Some((_, None, why)) => format!("in the person's words: {why}"),
        None => format!("as its item says: {}", item.what.trim()),
    }
}

/// What `gdd next` and a refused brief say of a dropped item, and the one way to take it up again.
pub(super) fn dropped_said(id: &str, why: &str) -> (String, String) {
    (
        format!("{id} was dropped, {why}. Nothing takes it for work to do"),
        "if the person takes it up again, it is a new item, with an id of its own: gdd backlog add <new item> --what \"<what the person gets>\" --color <color>".into(),
    )
}

/// A person decided not to build an item: its state becomes `dropped`, and its `What` keeps why,
/// in their words. One that was never in the backlog is added as dropped, with what it was.
/// Nothing takes a dropped item for work to do.
pub fn backlog_drop(ctx: &Ctx, id: &str, who: &str, why: &str, what: Option<&str>) -> Out {
    run("backlog", |out| {
        check_id(id)?;
        let Some(why) = super::closing::one_line("--why", Some(why))? else {
            return Err(Fail::usage("--why is the person's reason, in their words"));
        };
        let Some(who) = super::closing::one_line("--who", Some(who))? else {
            return Err(Fail::usage("--who is the person who dropped it"));
        };
        let what = super::closing::one_line("--what", what)?;
        let again = format!("gdd backlog drop {id} --who <person> --why \"<their words>\"");
        let out_of_order = |said: String, way: String| Fail::refuse("out-of-order", said, way);
        let mut added = false;
        let mut kept = String::new();
        change_backlog(&ctx.root, |text| {
            // What it was, without the reason of an earlier drop, and then why it was dropped.
            let dropped = |was: &str| {
                let was = backlog::dropped(was).map_or(was, |(was, ..)| was);
                format!("{}{} by {who}: {why}", was.trim().trim_end_matches('.'), backlog::DROPPED)
            };
            let Some(item) = backlog::items(text).into_iter().find(|i| i.id == id) else {
                // What the layer proposes or holds itself is in the backlog once it is made.
                if log_kind(id) == LogKind::Setup || state::is_proposal(id) {
                    return Err(out_of_order(
                        format!("{id} is an item the layer proposes or holds itself, and the backlog doesn't have it: nobody drops a proposal before it is made"),
                        format!("once the backlog has it: {again}"),
                    ));
                }
                check_product_id(id)?;
                let Some(was) = &what else {
                    return Err(Fail::refuse(
                        "no-item",
                        format!("the backlog has no item {id}: say what it was, and it is added as dropped"),
                        format!("{again} --what \"<what it was>\""),
                    ));
                };
                (added, kept) = (true, dropped(was));
                let item = backlog::Item {
                    id: id.into(),
                    what: kept.clone(),
                    state: "dropped".into(),
                    ..backlog::Item::default()
                };
                let new = backlog::add(text, &item);
                return new.map(Some).map_err(|e| Fail::missing("gdd/backlog.md", e));
            };
            // The one item every change's gates wait for: dropped, they would wait for ever.
            if id == "standing-checks" && item.state != "done" {
                return Err(out_of_order(
                    "standing-checks holds before every change's gates: it is set up, never dropped".into(),
                    "gdd next standing-checks".into(),
                ));
            }
            if matches!(item.state.as_str(), "integrated" | "done") {
                return Err(out_of_order(
                    format!("{id} is {}: what is built is not dropped", item.state),
                    "if it has to go, that is a new change, with an item of its own: gdd backlog add <item> --what \"<what the person gets>\" --color <color>".into(),
                ));
            }
            if let Some(change) = under_way(ctx, &item) {
                return Err(out_of_order(
                    format!("the change {change} is under way and builds {id}: it is stopped first"),
                    format!("gdd brief {change} --stop \"<their words>\", then {again}"),
                ));
            }
            kept = dropped(what.as_deref().unwrap_or(&item.what));
            let set = |text: &str, column: &str, value: &str| {
                backlog::set(text, id, column, value).map_err(|e| Fail::missing("gdd/backlog.md", e))
            };
            Ok(Some(set(&set(text, "what", &kept)?, "state", "dropped")?))
        })?;
        out.say(if added {
            format!("added {id} to the backlog as dropped: {kept}")
        } else {
            format!("dropped {id} in the backlog: {kept}")
        });
        out.say("nothing takes it for work to do from here on; if the person takes it up again, it is a new item, with an id of its own");
        out.fact("dropped", json!(id));
        Ok(())
    })
}

/// The description a waiver gives the follow-up it opens. Older waivers kept only these words.
pub(super) fn waiver_what(id: &str, waiver: &Value) -> String {
    let check = str_of(waiver, "gate");
    if check == super::shipping::UNDOING && waiver["limit"].is_null() {
        format!("{id} ships with no way to undo it written, as {} decided", str_of(waiver, "who"))
    } else if check == crate::ship::UNJUDGED && waiver["limit"].is_null() {
        format!("Go through what {id} brought into main that nobody judged, which {} kept", str_of(waiver, "who"))
    } else {
        format!("Go through what {id} left for afterwards: {}", waiver["limit"].as_str().unwrap_or(check))
    }
}

/// Only proposals and follow-ups a waiver opened can be acknowledged by hand.
fn administrative_item(project: &Project, item: &backlog::Item) -> R<bool> {
    let mut owns_item = state::is_proposal(&item.id);
    let mut pending = None;
    for id in project.log_ids() {
        let entries = project.read_log(&id);
        let p = state::Progress::of(&id, &entries);
        for (_, w) in log::events(&entries).into_iter().filter(|(_, v)| log::decision_kind(v) == "waiver" && v["backlog"] == item.id) {
            owns_item |= w["opened_backlog"].as_bool().unwrap_or_else(|| item.what == waiver_what(&id, w));
            let check = str_of(w, "gate");
            // Only a check the gates left is paid by a run: a person's decision is acknowledged.
            if w["limit"].is_null() && check != super::shipping::UNDOING && check != crate::ship::UNJUDGED
                && !p.owed_runs.iter().any(|r| r.check == check && r.passed)
            {
                pending = Some((id.clone(), check.to_owned()));
            }
        }
    }
    if owns_item && let Some((id, check)) = pending {
        return Err(Fail::refuse("out-of-order",
            format!("{} still tracks {check} for {id}: no owed run passed it", item.id),
            format!("gdd next {id}")));
    }
    Ok(owns_item)
}

enum ItemHistory {
    Unrecorded,
    Recorded(String),
    InUse(String),
}

/// Find the change behind an item, including a stale row whose ship and release can restore it.
fn item_history(ctx: &Ctx, project: &Project, item: &backlog::Item) -> R<ItemHistory> {
    let mut history = ItemHistory::Unrecorded;
    let main = git::branch_ref(&git::main_branch(&ctx.root));
    let named_item = |text: String| {
        let (front, _) = crate::blueprint::split_front_matter(&text)?;
        crate::blueprint::read_yaml(front).ok()?["backlog"].as_str().map(str::to_owned)
    };
    for id in project.log_ids() {
        let entries = project.read_log(&id);
        let events = log::events(&entries);
        let path = format!("gdd/briefs/{id}.md");
        let recorded_item = || {
            let (_, brief) = events.iter().rfind(|(_, v)| log::is_step(v, "brief"))?;
            let (_, blob) = brief["files"].as_object()?.iter()
                .find(|(file, _)| file.trim_start_matches("./") == path)?;
            git::blob_text(&ctx.root, blob.as_str()?).and_then(named_item)
        };
        if id == item.id || id == item.brief || recorded_item().as_deref() == Some(&item.id) {
            history = ItemHistory::Recorded(id.clone());
        }
        let Some((_, ship)) = events.iter().rfind(|(_, v)| log::is_step(v, "ship")) else { continue };
        let landed = crate::closing::shipped_in(&entries).or_else(|| {
            ship["where"].as_str().filter(|w| log::is_hash(w)).map(str::to_owned)
        });
        let named = ship["backlog"].as_str().map(str::to_owned).or_else(|| {
            // Older ships didn't name their item. Read the brief as it landed.
            git::show(&ctx.root, landed.as_deref()?, &path).and_then(named_item)
        });
        if named.as_deref().unwrap_or(&id) != item.id {
            continue;
        }
        history = ItemHistory::Recorded(id.clone());
        if !landed.is_some_and(|at| git::is_ancestor(&ctx.root, &at, &main)) {
            continue;
        }
        let shipped = load(ctx, &id)?;
        if log_kind(&id) == LogKind::Setup
            || shipped.state.since.is_some()
            || crate::closing::maintenance(&shipped.state.progress) && shipped.state.undone.is_none()
        {
            return Ok(ItemHistory::InUse(id));
        }
    }
    Ok(history)
}

pub fn backlog_set(ctx: &Ctx, id: &str, state: &str, brief: Option<&str>, external: Option<(&str, &str)>) -> Out {
    run("backlog", |out| {
        let no_item = |e| Fail::refuse("no-item", e, "gdd backlog list");
        change_backlog(&ctx.root, |text| {
            let items = backlog::items(text);
            let item = items.iter().find(|i| i.id == id)
                .ok_or_else(|| no_item(format!("the backlog has no item {id}")))?;
            if item.state == "dropped" {
                let (said, way) = dropped_said(id, &drop_reason(item));
                return Err(Fail::refuse("out-of-order", said, way));
            }
            if let Some(brief) = brief {
                check_product_id(id)?;
                check_product_id(brief)?;
            }
            if item.state == "done" && state == "done" {
                return Ok(None);
            }
            let project = Project::open(&ctx.root);
            let mut recovered = None;
            let mut updated = backlog::set(text, id, "state", state).map_err(no_item)?;
            let needs_ship = |change: &str| Fail::refuse(
                "out-of-order",
                format!("{id} is {}: ship records integration, and the blueprint says when it is in use", item.state),
                format!("gdd next {change}"),
            );
            if state == "done" && !administrative_item(&project, item)? {
                match item_history(ctx, &project, item)? {
                    ItemHistory::InUse(change) => recovered = Some(change),
                    ItemHistory::Recorded(change) => return Err(needs_ship(&change)),
                    ItemHistory::Unrecorded if state::product_id(id) => {
                        let Some((who, why)) = external else {
                            return Err(Fail::refuse("out-of-order",
                                format!("{id} has no change log"),
                                format!("gdd next {id}, or for work delivered outside GDD: gdd backlog done {id} --who <person> --why \"<their words>\"")));
                        };
                        super::closing::one_line("--who", Some(who))?;
                        super::closing::one_line("--why", Some(why))?;
                        let what = format!("{}. Done outside GDD by {}: {}", item.what.trim_end_matches('.'), who.trim(), why.trim());
                        // Keep the person's punctuation when the table or list renders.
                        let what = match &item.form {
                            backlog::Form::Table(_) => what.replace('|', "&#124;"),
                            backlog::Form::List => what.replace('(', "&#40;").replace(')', "&#41;"),
                        };
                        updated = backlog::set(&updated, id, "what", &what).map_err(no_item)?;
                    }
                    ItemHistory::Unrecorded => return Err(needs_ship(id)),
                }
            } else if state != "done" && matches!(item.state.as_str(), "done" | "integrated") {
                return Err(needs_ship(id));
            }
            if let Some(b) = brief.or(recovered.as_deref().filter(|change| *change != id)) {
                updated = backlog::set(&updated, id, "brief", b).map_err(no_item)?;
            }
            Ok(Some(updated))
        })?;
        out.say(format!("{id} is {state} in the backlog"));
        Ok(())
    })
}

pub(super) fn goal_follow_up(project: &Project, goal: &str, line: usize, event: &Value, out: &mut Out) {
    let action = if event["verdict"] == "not-yet" { "Revisit" } else { "Follow up on" };
    let then = str_of(event, "then");
    let id = format!("goal-follow-up-{line}");
    let item = backlog::Item {
        id: id.clone(),
        what: format!("{action} goal {goal} after the verdict at blueprint log line {line}. {}",
            if then.is_empty() { "Bring the evidence to the person.".into() } else { then.replace('|', "&#124;") }),
        color: "yellow".into(),
        state: "todo".into(),
        ..backlog::Item::default()
    };
    let opened = change_backlog(&project.root, |text| {
        let items = backlog::items(text);
        let existing = items.iter().find(|i| i.id == then || i.id == id).or_else(|| {
            if event["verdict"] != "not-yet" {
                return None;
            }
            // Read the related verdicts while holding the backlog lock. Another verdict may
            // have recorded its item first, even if its log line is later than this one.
            let entries = project.read_log("blueprint");
            let related = log::events(&entries).into_iter()
                .filter(|(_, v)| log::kind(v) == "close" && v["goal_id"] == goal
                    && v["verdict"] == "not-yet" && v["then"] != "none")
                .flat_map(|(line, v)| [format!("goal-follow-up-{line}"), str_of(v, "then").to_owned()])
                .collect::<BTreeSet<_>>();
            items.iter().find(|item| related.contains(&item.id))
        });
        if let Some(existing) = existing {
            out.fact("follow_up", existing.id.as_str());
            return Ok(None);
        }
        let added = backlog::add(text, &item).map_err(Fail::usage)?;
        Ok(Some(added))
    });
    match opened {
        Ok(()) if !out.facts.contains_key("follow_up") => {
            out.say(format!("Opened {id} in the backlog."));
            out.fact("follow_up", id);
        }
        Ok(()) => {}
        Err(_) => out.act(format!("The verdict is recorded. Open its follow-up with gdd backlog add {id} --what \"<what comes next>\" --color yellow.")),
    }
}
