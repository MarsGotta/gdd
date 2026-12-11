//! The figures the blueprint's `adjust` names: once a change ships and one is crossed, the layer
//! adds an adjustment proposal to the backlog, with the numbers (decision 144). Nothing changes
//! the blueprint here: the item says what crossed, and what it becomes is the person's to approve.

use super::*;

/// Match names of agents who coordinated the change, including names in older step records.
fn coordinated(entries: &[Entry], agent: &str) -> bool {
    entries.iter().filter_map(Entry::event).any(|event| {
        same_identity(str_of(event, "orchestrator"), agent)
            || log::is_step(event, "brief") && named_agent(event, agent)
    })
}

fn same_identity(a: &str, b: &str) -> bool {
    let surrounding = |c: char| !c.is_alphanumeric();
    let name = a.trim_matches(surrounding);
    !a.trim().is_empty() && (log::same_name(a, b)
        || !name.is_empty() && log::same_name(name, b.trim_matches(surrounding)))
}

fn named_agent(event: &Value, agent: &str) -> bool {
    ["agent", "by", "who"].iter().any(|key| same_identity(str_of(event, key), agent))
        || launched_as(&event["report"], agent)
        || ["by", "who"].iter().any(|key| same_identity(str_of(&event["report"], key), agent))
}

fn launched_as(launch: &Value, agent: &str) -> bool {
    ["environment", "model", "agent"].iter().any(|key| same_identity(str_of(launch, key), agent))
}

fn seat_command(id: &str) -> String {
    format!("gdd seat {id} --agent \"<independent agent>\" --who \"<person>\" --why \"<their words>\"")
}

pub(super) fn participated(l: &Loaded, agent: &str) -> bool {
    participated_in(&l.project, &l.state.id, &l.entries, agent)
}

fn participated_in(project: &Project, id: &str, entries: &[Entry], agent: &str) -> bool {
    coordinated(entries, agent) || entries.iter().filter_map(Entry::event)
        .any(|event| matches!(log::kind(event), "step" | "question") && named_agent(event, agent))
        || crate::journal::read(&project.journal_path(id)).iter()
            .filter(|call| matches!(str_of(call, "command"), "launch" | "judge")
                && call["launch"]["role"] != "seat")
            .any(|call| launched_as(&call["launch"], agent) || launched_as(&call["resume_attempt"]["launch"], agent))
}

fn check_independent(l: &Loaded, id: &str, agent: &str) -> R<()> {
    if participated(l, agent) {
        return Err(Fail::refuse(
            "seat-participant", format!("{agent} took part in {id}"),
            format!("ask the person to decide, or seat an agent who has taken no part: {}", seat_command(id)),
        ));
    }
    Ok(())
}

pub(super) fn check_own_decision(l: &Loaded, id: &str, who: &str) -> R<()> {
    check_participant(&l.project, id, &l.entries, who)
}

pub(super) fn check_participant(project: &Project, id: &str, entries: &[Entry], who: &str) -> R<()> {
    if !who.trim().is_empty() && participated_in(project, id, entries, who) {
        return Err(Fail::refuse(
            "own-decision", format!("{who} took part in {id} and cannot make this decision"),
            "ask the person to decide and record it in their name",
        ));
    }
    Ok(())
}

fn check_reversible(ctx: &Ctx, l: &Loaded, id: &str) -> R<()> {
    let p = &l.state.progress;
    let mut paths = p.paths.clone();
    if let (Some(start), Some(head)) = (p.start.as_deref(), l.state.git.head.as_deref()) {
        paths.extend(touched(ctx, start, head)?);
    }
    let path = color::irreversible_path(&ctx.root, &l.bp, &paths).map_err(Fail::usage)?;
    let why = if let Some(path) = path {
        format!("{id} touches {path}, which the plan marks irreversible")
    } else if p.undoing.as_ref().is_some_and(|u| u["no_way_back"].is_string()) {
        format!("{id} has no way back in its brief")
    } else {
        return Ok(());
    };
    Err(Fail::refuse("seat-irreversible", why, "ask the person to decide"))
}

pub fn seat(ctx: &Ctx, id: &str, agent: &str, who: &str, why: &str) -> Out {
    run_change(ctx, id, "seat", |out| {
        check_product_id(id)?;
        let (agent, who, why) = (agent.trim(), who.trim(), why.trim());
        if [agent, who, why].iter().any(|s| s.is_empty() || s.contains(['\n', '\r']))
            || same_identity(agent, who)
            || !agent.bytes().any(|b| b.is_ascii_alphanumeric())
            || !agent.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_. ".contains(&b))
        {
            return Err(Fail::refuse("bad-seat", "a seat needs the person, their reason and a distinct agent named with ASCII letters, digits, spaces, hyphens, underscores or periods", seat_command(id)));
        }
        let l = load(ctx, id)?;
        check_own_decision(&l, id, who)?;
        check_independent(&l, id, agent)?;
        check_reversible(ctx, &l, id)?;
        let ev = new_event(id, "seat", &time::now_string(),
            obj(vec![("action", json!("assigned")), ("agent", json!(agent)), ("who", json!(who)), ("why", json!(why))]));
        let line = write(&l, id, &ev)?;
        out.say(format!("{agent} sits in {who}'s seat for {id}, line {line}"));
        out.fact("line", line);
        Ok(())
    })
}

pub(super) fn leave_seated_out_of_work(l: &Loaded, id: &str, agent: &str) -> R<()> {
    if l.state.progress.seat.as_ref().is_some_and(|(_, seated, _)| same_identity(seated, agent)) {
        return Err(Fail::refuse(
            "seat-participant", format!("{agent} sits in the person's seat for {id}"),
            "give the role to an agent outside the seat",
        ));
    }
    Ok(())
}

pub(super) fn seat_for_launch<'a>(ctx: &Ctx, l: &'a Loaded, id: &str) -> R<&'a str> {
    let p = &l.state.progress;
    let Some((_, agent, _)) = &p.seat else {
        return Err(Fail::refuse("seat-missing", "this change has no assigned seat", seat_command(id)));
    };
    if p.shipped.is_some() || p.brief_stopped.is_some() {
        return Err(Fail::refuse("seat-out-of-order", "the seat can only act while its change is open", way_on(l, id)));
    }
    check_independent(l, id, agent)?;
    check_reversible(ctx, l, id)?;
    Ok(agent)
}

/// Record the decision with its delegation and the person it represents.
pub(super) fn use_seat(ctx: &Ctx, l: &Loaded, id: &str, event: &mut Value, action: &str) -> R<bool> {
    let Some((line, agent, who)) = l.state.progress.seat.as_ref().filter(|(_, agent, _)| {
        same_identity(str_of(event, "who"), agent)
    }) else {
        return Ok(false);
    };
    check_independent(l, id, agent)?;
    check_reversible(ctx, l, id)?;
    if action == "yes" && !matches!(event["of"].as_str(), Some("brief" | "change")) {
        return Err(Fail::refuse("seat-scope", "this decision belongs to the person", "ask the person to decide"));
    }
    let gate = str_of(event, "gate");
    if action == "waiver" && (
        !limits::is_cap_waiver(event)
        || matches!(gate, super::shipping::UNDOING | crate::ship::UNJUDGED)
        || l.bp.check(gate).is_some()
    ) {
        return Err(Fail::refuse(
            "seat-scope",
            "the seat can raise a cap. Waiving a gate, including for an emergency, belongs to the person",
            "ask the person to give the waiver in their own name",
        ));
    }
    event["event"] = json!("seat");
    event["action"] = json!(action);
    event["agent"] = json!(agent);
    event["who"] = json!(who);
    event["seat"] = json!(line);
    Ok(true)
}

/// A figure crossed, as an item of the backlog.
struct Crossed {
    id: String,
    what: String,
}

/// The change logs in the order they started, each with its color and its events.
fn changes(project: &Project) -> Vec<(String, String, Vec<Value>)> {
    let mut all: Vec<(i64, String, String, Vec<Value>)> = project
        .log_ids()
        .into_iter()
        .filter(|id| log_kind(id) == LogKind::Change)
        .filter_map(|id| {
            let entries = project.read_log(&id);
            let p = state::Progress::of(&id, &entries);
            let color = p.color.clone()?;
            let events: Vec<Value> = log::events(&entries).into_iter().map(|(_, v)| v.clone()).collect();
            let first = events.iter().find_map(log::ts).unwrap_or(0);
            Some((first, id, color, events))
        })
        .collect();
    all.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    all.into_iter().map(|(_, id, c, e)| (id, c, e)).collect()
}

/// "1 change", "3 changes": how many, said as a person would.
fn changes_said(n: usize) -> String {
    format!("{n} change{}", if n == 1 { "" } else { "s" })
}

fn strings_of(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect()
}

/// How a proposal ends when it could reduce a check, and the layer never proposes a weaker red:
/// `reduce` where red doesn't ask for the check, the same only on the colors below red where one
/// of them asks for it too, and no reduction at all where only red does.
pub(super) fn or_reduce(bp: &Blueprint, check: &str, reduce: &str) -> String {
    if !bp.color_asks("red", check) {
        return format!(", or {reduce}");
    }
    if ["green", "yellow"].iter().any(|c| bp.color_asks(c, check)) {
        return format!(", or {reduce} on the colors below red, never on red");
    }
    ": only red asks for it, and nothing proposes a weaker red".into()
}

fn sent_back(v: &Value) -> bool {
    matches!(step(v), "review" | "gates")
        && matches!(v["fix_role"].as_str(), Some("checks" | "checks-then-build"))
}

/// When the person approved a change's brief, the last time they did, and whether it came with no
/// correction. `None` while that approval hasn't been given: a question that still waits
/// corrected nothing, and approved nothing either. `None` too when nobody was asked.
fn approved(events: &[Value]) -> Option<(i64, bool)> {
    let of_brief = |v: &&Value| log::kind(v) == "approval" && str_of(v, "of") == "brief";
    let at = events.iter().rev().find(of_brief).and_then(log::ts)?;
    let numbered: Vec<(usize, &Value)> = events.iter().enumerate().collect();
    let corrections = crate::metrics::brief_corrections(&numbered).as_u64()?;
    Some((at, corrections == 0))
}

fn crossed(project: &Project, bp: &Blueprint) -> Vec<Crossed> {
    let figure = |key: &str| bp.adjust_figure(key);
    let all = changes(project);
    // Each figure counts what came after Adjust last looked: a record resets it.
    let adjusted: Vec<(i64, String)> = log::events(&project.read_log("blueprint"))
        .into_iter()
        .filter(|(_, v)| log::is_step(v, "adjust"))
        .filter_map(|(_, v)| Some((log::ts(v)?, str_of(v, "expected_gate").to_string())))
        .collect();
    let since = adjusted.iter().map(|(t, _)| *t).max().unwrap_or(i64::MIN);
    let mut out = vec![];
    for color in ["green", "yellow", "red"] {
        let mine: Vec<&(String, String, Vec<Value>)> = all.iter().filter(|c| c.1 == color).collect();
        // Changes of one color whose tests came back to whoever wrote them.
        if let Some(n) = figure("sent_back") {
            let back = mine
                .iter()
                .filter(|c| c.2.iter().any(|v| sent_back(v) && log::ts(v).is_some_and(|t| t > since)))
                .count();
            if back >= n {
                out.push(Crossed {
                    id: format!("adjust-tests-{color}"),
                    what: format!("{} of {color} came back to whoever wrote their checks, against a figure of {n}: read what sent them back and propose stronger tests or a gate that plants faults", changes_said(back)),
                });
            }
        }
        // Briefs of one color approved in a row, the latest ones, with no correction, in the order
        // their approvals were given. Never red: the layer doesn't nudge toward a weaker red.
        if let Some(n) = figure("approved_unchanged").filter(|_| color != "red") {
            let mut given: Vec<(i64, bool)> = mine
                .iter()
                .filter_map(|c| approved(&c.2))
                .filter(|(at, _)| *at > since)
                .collect();
            given.sort_by_key(|(at, _)| *at);
            let streak = given.iter().rev().take_while(|(_, unchanged)| *unchanged).count();
            if streak >= n {
                out.push(Crossed {
                    id: format!("adjust-approval-{color}"),
                    what: format!("the last {streak} {color} briefs were approved with no correction, against a figure of {n}: propose keeping or taking brief-approval out of {color}, with what those yeses cost"),
                });
            }
        }
    }
    // Changes that touched a zone and shipped since it was last explored (decision 147).
    if let Some(n) = figure("explore_after") {
        let explored: Vec<(String, i64)> = log::events(&project.read_log("blueprint"))
            .into_iter()
            .filter(|(_, v)| log::is_step(v, "explore"))
            .filter_map(|(_, v)| Some((str_of(v, "zone").to_string(), log::ts(v)?)))
            .collect();
        for zone in bp.zones() {
            if !crate::valid_id(&zone.id) {
                continue;
            }
            let since = explored
                .iter()
                .filter(|(z, _)| *z == zone.id)
                .map(|(_, t)| *t)
                .max()
                .unwrap_or(i64::MIN);
            let touched = all
                .iter()
                .filter(|(_, _, events)| {
                    let zones: Vec<String> = events
                        .iter()
                        .rev()
                        .find(|v| step(v) == "brief" && v["color"]["zones"].is_array())
                        .map(|v| strings_of(&v["color"]["zones"]))
                        .unwrap_or_default();
                    let shipped = events.iter().find(|v| step(v) == "ship").and_then(log::ts);
                    zones.contains(&zone.id) && shipped.is_some_and(|t| t > since)
                })
                .count();
            if touched >= n {
                out.push(Crossed {
                    id: format!("explore-{}", zone.id),
                    what: format!("{} touched {} since it was last explored, against a figure of {n}: explore it with a charter, as gdd-adjust's references/exploring.md says", changes_said(touched), zone.id),
                });
            }
        }
    }
    // A check that only reports, and caught something the builder then fixed: it earned blocking.
    for check in bp.checks().into_iter().filter(|c| c.reports()) {
        let caught = all
            .iter()
            .filter(|(_, _, events)| {
                let results: Vec<bool> = events
                    .iter()
                    .filter(|v| step(v) == "gates")
                    .flat_map(|v| v["gates"].as_array().into_iter().flatten())
                    .filter(|g| str_of(g, "gate") == check.id)
                    .map(|g| str_of(g, "result") == "pass")
                    .collect();
                results.iter().position(|p| !p).is_some_and(|i| results[i..].contains(&true))
            })
            .count();
        if caught > 0 {
            out.push(Crossed {
                id: format!("adjust-blocks-{}", check.id),
                what: format!("{} only reports, and in {} it failed and then the builder made it pass: propose making it block", check.id, changes_said(caught)),
            });
        }
    }
    // Runs in a row of a check that rejected nothing, the latest ones. A check that only reports
    // passes once its report is made, whatever the report says: its silence says nothing.
    if let Some(n) = figure("silent_runs") {
        let mut runs: Vec<(i64, String, bool)> = vec![];
        for (_, _, events) in &all {
            for v in events.iter().filter(|v| step(v) == "gates") {
                let t = log::ts(v).unwrap_or(0);
                // A run that only reported, as one in quarantine does, is no run of a check that
                // blocks: it is left out while the quarantine lasts.
                for g in v["gates"].as_array().into_iter().flatten().filter(|g| g["reports"] != true) {
                    runs.push((t, str_of(g, "gate").to_string(), str_of(g, "result") != "pass"));
                }
            }
        }
        runs.sort();
        for check in bp.checks().into_iter().filter(|c| c.kind == "machine" && c.id != "seal" && !c.reports()) {
            let looked = adjusted
                .iter()
                .filter(|(_, c)| *c == check.id)
                .map(|(t, _)| *t)
                .max()
                .unwrap_or(i64::MIN);
            let silent = runs
                .iter()
                .rev()
                .filter(|r| r.1 == check.id && r.0 > looked)
                .take_while(|r| !r.2)
                .count();
            if silent >= n {
                out.push(Crossed {
                    id: format!("adjust-silent-{}", check.id),
                    what: format!("{} ran {silent} times in a row and rejected nothing, against a figure of {n}: plant its bad example to see it still rejects it, then propose keeping it{}", check.id, or_reduce(bp, &check.id, "relaxing or retiring it")),
                });
            }
        }
    }
    out
}

/// An item's id as the layer writes it now: `harden-<rest>` is how older layers wrote
/// `adjust-<rest>`, and a backlog may still hold items of theirs.
fn id_now(id: &str) -> String {
    match id.strip_prefix("harden-") {
        Some(rest) => format!("adjust-{rest}"),
        None => id.to_string(),
    }
}

/// The id an item of this proposal takes: the bare one, or the next `<id>-<n>` once every earlier
/// one is done; none while one of them is still to do.
fn free_id(base: &str, items: &[backlog::Item]) -> Option<String> {
    let same: Vec<&backlog::Item> = items
        .iter()
        .filter(|i| {
            let id = id_now(&i.id);
            id == base
                || id
                    .strip_prefix(base)
                    .and_then(|rest| rest.strip_prefix('-'))
                    .is_some_and(|n| n.parse::<u32>().is_ok())
        })
        .collect();
    if same.iter().any(|i| i.state != "done") {
        return None;
    }
    Some(match same.len() {
        0 => base.to_string(),
        n => format!("{base}-{}", n + 1),
    })
}

/// One adjustment proposal the layer found by itself, added to the backlog unless it holds it.
pub(super) fn add(root: &Path, bp: &Blueprint, id: &str, what: &str, out: &mut Out) {
    let found = vec![Crossed {
        id: id.into(),
        what: what.into(),
    }];
    add_all(root, bp, found, "the layer found something to adjust", out);
}

/// After a ship: each figure crossed whose item the backlog doesn't hold yet goes there, in the
/// color a change to the blueprint takes.
pub(super) fn open(root: &Path, bp: &Blueprint, out: &mut Out) {
    let found = crossed(&Project::open(root), bp);
    add_all(root, bp, found, "a figure of the blueprint's adjust crossed", out);
}

fn add_all(root: &Path, bp: &Blueprint, found: Vec<Crossed>, why: &str, out: &mut Out) {
    if found.is_empty() {
        return;
    }
    let path = if bp.split() { crate::blueprint::PLAN_FILES[0] } else { crate::blueprint::MARKDOWN };
    let color = color::color_of(root, bp, &[path.to_string()], None, None, "")
        .map(|c| c.color)
        .unwrap_or_else(|_| "red".into());
    let mut added = vec![];
    let written = change_backlog(root, |text| {
        let mut text = text.to_string();
        for mut c in found {
            // An item still to do holds it back; one done leaves room for the next, `<id>-2` on.
            let Some(id) = free_id(&c.id, &backlog::items(&text)) else {
                continue;
            };
            c.id = id;
            let item = backlog::Item {
                id: c.id.clone(),
                what: c.what.clone(),
                color: color.clone(),
                state: "todo".into(),
                ..backlog::Item::default()
            };
            if let Ok(t) = backlog::add(&text, &item) {
                text = t;
                added.push(c);
            }
        }
        Ok((!added.is_empty()).then_some(text))
    });
    // Said once they are written: a backlog that is missing or can't be written gets none.
    if written.is_err() || added.is_empty() {
        return;
    }
    for c in &added {
        out.say(format!(
            "{why}: added {} to the backlog. {} Propose it with gdd-adjust when the person takes it up: what it becomes is theirs to approve",
            c.id, c.what
        ));
    }
    out.fact("adjust_opened", json!(added.iter().map(|c| &c.id).collect::<Vec<_>>()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proposal_never_reduces_a_check_on_red() {
        let bp = Blueprint::parse(
            "---\ncolors:\n  green:\n    checks: [lint, tests]\n  yellow:\n    checks: [tests]\n  red:\n    checks: [tests, audit]\n---\n",
        )
        .unwrap();
        let ends = |check: &str| or_reduce(&bp, check, "retiring it");
        assert_eq!(ends("lint"), ", or retiring it");
        assert_eq!(ends("tests"), ", or retiring it on the colors below red, never on red");
        // Below red nothing asks for it, so there is nowhere to reduce it.
        assert_eq!(ends("audit"), ": only red asks for it, and nothing proposes a weaker red");
    }
}
