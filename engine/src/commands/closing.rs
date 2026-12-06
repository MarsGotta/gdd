//! Close: what a change in use was expected to give, and the person's verdict on it.

use super::*;
use crate::closing::{self, Standing};

pub(super) fn undo_follow_up(project: &Project, target: &str, out: &mut Out) {
    let id = format!("undo-check-{target}");
    let what = format!("Which check was missing for {target}?");
    let item = backlog::Item {
        id: id.clone(), what: what.clone(), color: "yellow".into(), state: "todo".into(),
        ..backlog::Item::default()
    };
    let mut opened = false;
    let written = change_backlog(&project.root, |text| {
        if backlog::items(text).iter().any(|item| item.id == id) {
            return Ok(None);
        }
        opened = true;
        backlog::add(text, &item).map(Some).map_err(Fail::usage)
    });
    if written.is_ok() {
        if opened {
            out.say(format!("Opened {id} in the backlog. {what}"));
        }
        out.fact("undo_follow_up", id);
    } else {
        out.act(format!("The undo recorded its open question. Add it to the board with gdd backlog add {id} --what {} --color yellow.", gates::quote(&what)));
    }
}

pub struct CloseArgs<'a> {
    /// `yes`, `not-yet` or `no`; without it the command only shows what to look at.
    pub verdict: Option<&'a str>,
    pub who: Option<&'a str>,
    pub place: Option<&'a str>,
    pub saw: Option<&'a str>,
    pub missing_gate: Option<&'a str>,
    /// What comes next, when the person already said it: a backlog item, `adjust` or `none`.
    pub then: Option<&'a str>,
}

/// Refuse a change that isn't in use, or that is already closed.
fn in_use(l: &Loaded, id: &str) -> R<Standing> {
    match l.state.standing.clone() {
        None => Err(Fail::refuse(
            "out-of-order",
            format!("{id} isn't a change in use: a change is closed once it has shipped"),
            way_on(l, id),
        )),
        Some(Standing::Closed(how)) => Err(Fail::refuse(
            "out-of-order",
            format!("{id} is closed, {how}"),
            "what comes next is a new change, with an id of its own (gdd brief <new id> --paths <path>...); if something slipped through it, load gdd-adjust",
        )),
        Some(s) => Ok(s),
    }
}

/// A line of the person's, as a flag gives it: one line, and no placeholder left in it, read as
/// a brief file's lines are (`gates::unfilled`).
pub(super) fn one_line(flag: &str, value: Option<&str>) -> R<Option<String>> {
    let Some(value) = value.map(str::trim) else {
        return Ok(None);
    };
    if value.is_empty() || value.contains('\n') || gates::unfilled(value).is_some() {
        return Err(Fail::usage(format!(
            "{flag} is one line, with no placeholder left in it"
        )));
    }
    Ok(Some(value.to_string()))
}

/// Who gives the verdict: whoever the blueprint names, or the change's author.
fn verdict_owner(l: &Loaded) -> String {
    l.bp.closing_who()
        .unwrap_or_else(|| "the change's author".into())
}

fn verdict_fields(verdict: &str, a: &CloseArgs) -> R<Vec<(&'static str, Value)>> {
    if !closing::VERDICTS.contains(&verdict) {
        return Err(Fail::usage(format!(
            "--verdict is one of {}",
            closing::VERDICTS.join(", ")
        )));
    }
    let mut fields = vec![("verdict", json!(verdict))];
    for (flag, key, value) in [
        ("--who", "who", a.who),
        ("--where", "where", a.place),
        ("--saw", "saw", a.saw),
    ] {
        let Some(value) = one_line(flag, value)? else {
            return Err(Fail::usage(format!(
                "{flag} is missing: who gave the verdict, where, and what they saw"
            )));
        };
        fields.push((key, json!(value)));
    }
    if let Some(gate) = one_line("--missing-gate", a.missing_gate)? {
        fields.push(("missing_gate", json!(gate)));
    } else if verdict != "yes" {
        return Err(Fail::refuse("missing-gate", format!("a {verdict} verdict needs the person's answer about which gate was missing"),
            "repeat gdd close with --missing-gate <their answer>. Use --missing-gate none if no gate was missing"));
    }
    if let Some(then) = one_line("--then", a.then)? {
        fields.push(("then", json!(then)));
    }
    Ok(fields)
}

/// Without a verdict: what the brief expected and how to gather what is seen. With one: the
/// `close` event, in the person's words.
pub fn close(ctx: &Ctx, id: &str, a: &CloseArgs) -> Out {
    if crate::valid_id(id) {
        let project = Project::open(&ctx.root);
        let entries = project.read_log("blueprint");
        let p = state::Progress::of(id, &project.read_log(id));
        let linked = p.goal.as_ref().and_then(|g| g["id"].as_str());
        let target = if super::brief::recorded_goal(&entries, id).is_some() || linked == Some(id) {
            Some(id)
        } else {
            let main = git::branch_ref(&git::main_branch(&ctx.root));
            linked.filter(|_| project.blueprint_at(&main).or_else(|| project.blueprint().ok())
                .is_some_and(|bp| bp.gate_key() == "gates"))
        };
        if let Some(goal) = target {
            return close_goal(ctx, goal, a);
        }
    }

    let Some(verdict) = a.verdict else {
        return run("close", |out| {
            if a.who.or(a.place).or(a.saw).or(a.then).or(a.missing_gate).is_some() {
                return Err(Fail::usage(
                    "--who, --where, --saw, --missing-gate and --then go with --verdict: without it, gdd close only shows what to look at",
                ));
            }
            look(&load(ctx, id)?, id, out)
        });
    };
    run_change(ctx, id, "close", |out| {
        let mut fields = verdict_fields(verdict, a)?;
        let l = load(ctx, id)?;
        super::thresholds::check_own_decision(&l, id, a.who.unwrap_or_default())?;
        // A yes says it helped whoever uses it, and until a release holds it nobody does.
        let standing = in_use(&l, id)?;
        if matches!(standing, Standing::Unadjusted(_)) {
            return Err(Fail::refuse("out-of-order", "the fix needs an adjustment record before it closes", way_on(&l, id)));
        }
        if standing == Standing::RolledBack && verdict == "yes" {
            return Err(Fail::refuse(
                "out-of-order",
                format!("a yes for {id}, which the last release doesn't hold: it was rolled back, and nobody uses it"),
                "a not yet or a no is taken now; a yes once a release holds it again",
            ));
        }
        if standing == Standing::Reverted && verdict == "yes" {
            return Err(Fail::refuse(
                "out-of-order",
                format!("a yes for {id}, which was reverted before any release held it: nobody used it"),
                "a not yet or a no is taken now",
            ));
        }
        if standing == Standing::Unreleased && verdict == "yes" {
            return Err(Fail::refuse(
                "out-of-order",
                format!("a yes while no release holds {id}: nobody uses it yet"),
                format!(
                    "once what the main branch holds is in use: {}; a not yet or a no is taken now",
                    closing::RELEASE
                ),
            ));
        }
        if let Some(ask) = l.state.progress.open_ask().filter(|q| q.of == "close") {
            fields.push(("ask", json!(ask.line)));
        }
        let before_use = verdict == "no" && l.bp.closes_from_release()
            && l.state.released.since.is_none() && !l.state.released.rolled_back;
        if before_use {
            fields.push(("before_use", json!(true)));
        }
        let ev = new_event(id, "close", &time::now_string(), obj(fields));
        let line = write(&l, id, &ev)?;
        let p = &l.state.progress;
        let owes = p.owes();
        out.say(match verdict {
            "yes" => format!("wrote their yes, line {line}: {id} is closed"),
            // What an emergency left keeps it open, whatever the person said of it.
            "no" if !owes.is_empty() => format!(
                "wrote their no, line {line}: the verdict is kept, and {id} still owes {}: run gdd gates {id}, and then it is closed",
                p.left_said(&owes)
            ),
            "no" => format!(
                "wrote their no, line {line}: {id} is closed, and nothing more is built on it"
            ),
            _ => format!(
                "wrote their not yet, line {line}: {id} stays in use and in sight. Nothing else to do, and don't ask again until they come back to it"
            ),
        });
        if before_use {
            out.say("No release had put this change in use. The summary counts it as withdrawn before use.");
        } else if verdict == "no" {
            out.say("A no has two ways out. Propose the one you'd take, for a yes, and do nothing before it:");
            out.say("  it works as written but didn't help: a new request in the backlog (gdd backlog add <item> --what \"<what the person gets>\" --color <color>), or nothing, if they accept it as it is");
            out.say("  it broke a rule or did harm: the fix is a normal change (load gdd-brief), and an adjustment proposal, because a gate should have caught it (load gdd-adjust)");
        }
        out.fact("line", line);
        out.fact("verdict", json!(verdict));
        Ok(())
    })
}

/// What to look at, for the orchestrator that gathers it: nothing is written.
fn look(l: &Loaded, id: &str, out: &mut Out) -> R<()> {
    let standing = in_use(l, id)?;
    let p = &l.state.progress;
    let now = time::now();
    out.say(match l.state.since {
        Some(since) => format!("{id}: in use for {}", time::waited(now - since)),
        None => format!(
            "{id}: shipped {} ago, and no release holds it yet",
            time::waited(now - p.shipped_at.unwrap_or(now))
        ),
    });
    if let Some(said) = l.state.released.places_said() {
        out.say(said);
        out.fact("in_use_at", json!(l.state.released.at));
    }
    // A revert is something seen, from where whoever built it can't write alone.
    if let Some(u) = &l.state.undone {
        out.say(format!(
            "what it shipped was reverted in the main branch {} ago, in {}: say it to the person with the rest",
            time::waited(now - u.at),
            git::short(&u.by)
        ));
        out.fact("undone", json!(u.by));
    }
    // What an emergency left: what the change still owes, or how its run went once it shipped.
    if let Standing::Owing(what) = &standing {
        out.say(format!(
            "it owes {what}: gdd gates {id} runs it on the commit its gates judged. Until then it doesn't close by itself, and takes a not yet or a no, never a yes"
        ));
        out.next = Some(l.state.next.clone());
        return Ok(());
    }
    if let Some(said) = closing::owed_said(id, p) {
        out.say(said);
    }
    // Nobody uses it yet: there is nothing to look at, and nothing to ask.
    if matches!(standing, Standing::Unreleased | Standing::Reverted | Standing::RolledBack) {
        out.say("nobody uses it, so there is nothing to look at: it takes a not yet or a no, never a yes");
        out.next = Some(l.state.next.clone());
        return Ok(());
    }
    let who = verdict_owner(l);
    out.fact("closing", p.closing.clone().unwrap_or(Value::Null));
    // What nobody had checked when it was briefed is the first thing to look at once it is in use.
    if !p.unchecked.is_empty() {
        out.say("The change took these as true of something outside the product, and nobody had checked them. Look at each one first, and say what you saw, with its source and its date:");
        out.lines
            .extend(p.unchecked.iter().map(|title| format!("unchecked: {title}")));
    }
    if let Some(look) = closing::last_look(p, now) {
        out.say(look);
    }
    // A question already out waits for its answer: nothing to gather or ask again.
    if p.open_ask().is_some_and(|a| a.of == "close") {
        out.next = Some(l.state.next.clone());
        return Ok(());
    }
    let why = match standing {
        Standing::Quiet(until) => {
            let why = p.closing.as_ref().map_or("", |c| str_of(c, "nothing"));
            out.say(format!(
                "nothing to close{}{why}: it closes by itself in {} unless something is recorded against it",
                if why.is_empty() { "" } else { ", " },
                time::waited(until - now)
            ));
            out.say(format!(
                "{who} can still give a verdict: {}",
                closing::verdict_command(id)
            ));
            return Ok(());
        }
        Standing::Waiting(why) => why,
        // What let the failure through is looked at first, with gdd-adjust (decision 143).
        Standing::Unadjusted(fixed) => {
            out.say(format!(
                "it fixed what {fixed} shipped, and it closes once an adjustment record names {fixed}, with what should have caught it, even none: propose that record to the person with gdd-adjust first"
            ));
            out.next = Some(l.state.next.clone());
            return Ok(());
        }
        Standing::Closed(_) => unreachable!("in_use refuses a closed change"),
        Standing::Owing(_) => unreachable!("what it owes was said above"),
        Standing::Unreleased | Standing::Reverted | Standing::RolledBack => unreachable!("that no release holds it was said above"),
    };
    let Some(c) = p
        .closing
        .as_ref()
        .filter(|_| closing::expected(p).is_some())
    else {
        // It promised nothing: there is no signal to gather, only the person to ask.
        out.say(format!("{why}: there is nothing written to gather."));
        out.say(format!(
            "The verdict belongs to {who}, never to you: ask whether it helped, propose no verdict."
        ));
        out.next = Some(ask_step(
            id,
            "<why it waits>. Did it help: yes, not yet or no?",
        ));
        return Ok(());
    };
    for key in ["expected", "signal", "where"] {
        out.say(format!("{key}: {}", str_of(c, key)));
    }
    out.say("Gather what is seen there, each fact with its source and its date. Never from the builder's report, the change's own tests or anything the change wrote about itself. If you can't reach that place, say so and ask the person to look.");
    out.say(format!(
        "The verdict belongs to {who}, never to you: put what was expected next to what is seen, propose no verdict, and ask."
    ));
    out.next = Some(ask_step(
        id,
        "<what was expected>. <What is seen, with where and when>. <What couldn't be seen, if anything>. Did it help: yes, not yet or no?",
    ));
    Ok(())
}

/// The changes the release written at this line of the blueprint's log put in use: those it was
/// the first to hold, or to hold again, and that no verdict had closed. By its line, since two
/// releases may be written in the same second. A log that sets up checks ships too, and is never in use.
fn put_in_use(project: &Project, bp: &Blueprint, line: usize) -> R<Vec<String>> {
    let mut ids = vec![];
    let mut reconcile = |text: &str| {
        let blueprint_log = project.read_log("blueprint");
        let reverts = git::Reverts::read(&project.root);
        let items = backlog::items(text);
        let mut board = text.to_string();
        for id in project.log_ids().into_iter().filter(|id| log_kind(id) == LogKind::Change) {
            let entries = project.read_log(&id);
            let p = state::Progress::of(&id, &entries);
            if closing::maintenance(&p) {
                continue;
            }
            let Some((ship_line, _)) = p.shipped.as_ref() else { continue };
            let withdrawn = reverts.as_ref().and_then(|r| closing::withdrawn(r, &entries));
            let held = released(&project.root, bp, &blueprint_log, &entries, withdrawn.as_ref());
            let recorded = entries.iter().find(|e| e.line == *ship_line).and_then(Entry::event)
                .and_then(|ship| ship["backlog"].as_str());
            let item = items.iter().find(|i| match recorded {
                Some(named) => i.id == named,
                None => i.brief == id || (i.brief.is_empty() && i.id == id),
            });
            if let Some(item) = item
                && matches!(item.state.as_str(), "integrated" | "done")
            {
                let state = if held.since.is_some() { "done" } else { "integrated" };
                if item.state != state {
                    board = backlog::set(&board, &item.id, "state", state)
                        .map_err(|e| Fail::missing("gdd/backlog.md", e))?;
                }
            }
            let goal_closed = p.goal.as_ref().and_then(|g| g["id"].as_str())
                .is_some_and(|goal| closing::goal_verdict(&blueprint_log, goal, &id).is_some());
            if held.line == Some(line) && p.closed_by().is_none() && !goal_closed {
                ids.push(id);
            }
        }
        Ok((board != text).then_some(board))
    };
    if project.path("gdd/backlog.md").is_file() {
        change_backlog(&project.root, reconcile)?;
    } else {
        reconcile("")?;
    }
    Ok(ids)
}

/// `gdd release`: what the main branch holds at its head, or held at the commit `--at` names, is
/// in use, written as a `release` step in the blueprint's log. Where the blueprint's `closing.from` is `release`,
/// the changes that shipped and that head holds are in use from here on.
pub fn release(ctx: &Ctx, place: Option<&str>, at: Option<&str>) -> Out {
    run_change(ctx, "blueprint", "release", |out| {
        let place = one_line("--where", place)?;
        let l = load(ctx, "blueprint")?;
        need_repo(ctx, "a release names a commit of the main branch")?;
        let main = git::main_branch(&ctx.root);
        let tip = git::commit_of(&ctx.root, &git::branch_ref(&main)).ok_or(Fail::missing(
            format!("refs/heads/{main}"),
            format!("there is no {main} branch"),
        ))?;
        // What is out may be older than the tip: a tag deployed while the main branch went on.
        let head = match at {
            None => tip.clone(),
            Some(at) => {
                let named = git::commit_of(&ctx.root, at);
                let commit = named.ok_or(Fail::missing(at.to_string(), format!("--at {at} names no commit here")))?;
                if !git::is_ancestor(&ctx.root, &commit, &tip) {
                    return Err(Fail::refuse(
                        "not-in-main",
                        format!(
                            "{} is no commit {main} holds: what is out is something the main branch held",
                            git::short(&commit)
                        ),
                        format!("gdd release --at <a commit or a ref of {main}>"),
                    ));
                }
                commit
            }
        };
        let holds = if head == tip { "holds" } else { "held" };
        let due = super::items::show_project_checks(&l.project, out, true, false);
        let mut m = obj(vec![("step", json!("release")), ("head", json!(head))]);
        if !due.is_empty() {
            m.insert("checks_due".into(), json!(due));
        }
        if let Some(place) = &place {
            m.insert("where".into(), json!(place));
        }
        if !log::events(&l.entries).iter().any(|(_, event)| step(event) == "release") {
            let signal = git::show(&ctx.root, &head, "gdd/constitution.md").as_deref().and_then(closing::product_signal);
            if let Some(signal) = signal {
                let id = (1..).map(|n| if n == 1 { "first-version".into() } else { format!("first-version-{n}") })
                    .find(|id: &String| !l.project.has_log(id) && super::brief::recorded_goal(&l.entries, id).is_none())
                    .unwrap();
                m.insert("goal".into(), json!({"id": id, "what": "Find out whether the first version serves its users",
                    "know": signal, "where": place.as_deref().unwrap_or("the first release")}));
            } else {
                out.say("The released constitution has no filled 'How we'll know it serves' product line. There is no first-version goal to follow.");
            }
        }
        let ev = new_event("blueprint", "step", &time::now_string(), m);
        let line = write(&l, "blueprint", &ev)?;
        out.say(format!(
            "wrote the release step to gdd/log/blueprint.jsonl, line {line}: what {main} {holds} at {} is in use{}",
            git::short(&head),
            place.map_or(String::new(), |p| format!(", {p}"))
        ));
        if let Some(goal) = ev.get("goal") {
            super::brief::show_goal(out, goal);
        }
        // Whether a release is what puts a change in use is the main branch's blueprint to say.
        let own = l.project.blueprint_at(&git::branch_ref(&main)).unwrap_or_else(|| l.bp.clone());
        if own.closes_from_release() {
            let held = put_in_use(&l.project, &own, line)?;
            out.say(if held.is_empty() {
                "no change that shipped waited for a release".to_string()
            } else {
                format!(
                    "in use from now: {}. Their days count from here, and each takes its verdict",
                    held.join(", ")
                )
            });
            out.fact("in_use", json!(held));
        } else {
            out.say("the blueprint counts a change in use from its ship, so this changes nothing: its closing.from says release where a release is what puts a change in use");
        }
        out.fact("line", line);
        out.fact("head", json!(head));
        Ok(())
    })
}

fn ask_step(id: &str, question: &str) -> state::Next {
    state::Next {
        step: "ask".into(),
        say: "record the question, then send your message".into(),
        command: format!("gdd ask {id} --of close \"{question}\""),
        blocked: None,
    }
}

struct GoalMember {
    id: String,
    progress: state::Progress,
    held: closing::Held,
    since: Option<i64>,
    undone: Option<git::Undone>,
    closed: bool,
    unadjusted: bool,
}

struct GoalUse<'a> {
    goal: Value,
    members: Vec<GoalMember>,
    release: Option<(usize, &'a Value)>,
    release_closed: bool,
}

impl GoalUse<'_> {
    fn waiting_since(&self) -> Option<i64> {
        self.members.iter().filter(|m| !m.closed && m.undone.is_none())
            .filter_map(|m| m.since)
            .chain(self.open_release().and_then(|(_, release)| log::ts(release)))
            .min()
    }

    fn open_release(&self) -> Option<(usize, &Value)> {
        self.release.filter(|_| !self.release_closed)
    }
}

fn goals_in_use<'a>(project: &Project, bp: &Blueprint, entries: &'a [Entry], now: i64) -> std::collections::BTreeMap<String, GoalUse<'a>> {
    let mut goals = std::collections::BTreeMap::new();
    if let Some((line, release)) = closing::release_goal(entries) {
        let id = str_of(&release["goal"], "id");
        let closed = log::events(entries).iter().any(|(_, event)| log::kind(event) == "close"
            && event["goal_id"] == id && event["release"] == line as u64
            && matches!(event["verdict"].as_str(), Some("yes" | "no")));
        goals.insert(id.into(), GoalUse { goal: release["goal"].clone(), members: Vec::new(),
            release: Some((line, release)), release_closed: closed });
    }
    let mut reverts = None;
    let named = closing::named(entries);
    for id in project.log_ids().into_iter().filter(|id| log_kind(id) == LogKind::Change) {
        let change = project.read_log(&id);
        let p = state::Progress::of(&id, &change);
        if p.shipped.is_none() {
            continue;
        }
        let Some(goal) = &p.goal else { continue };
        let Some(goal_id) = goal["id"].as_str().filter(|g| crate::valid_id(g)) else { continue };
        let r = reverts.get_or_insert_with(|| git::Reverts::read(&project.root)).as_ref();
        let withdrawn = r.and_then(|r| closing::withdrawn(r, &change));
        let held = released(&project.root, bp, entries, &change, withdrawn.as_ref());
        let since = closing::since(&p, bp, held.since, now);
        let unadjusted = p.fix_adjusted(&named).is_some_and(|(_, adjusted)| !adjusted);
        let closed = !unadjusted && (p.closed_by().is_some()
            || closing::goal_verdict(entries, goal_id, &id).is_some());
        let in_use = goals.entry(goal_id.to_owned()).or_insert_with(|| GoalUse {
            goal: super::brief::recorded_goal(entries, goal_id).unwrap_or(goal).clone(),
            members: Vec::new(),
            release: None,
            release_closed: false,
        });
        in_use.members.push(GoalMember { id, progress: p, held, since, undone: r.and_then(|r| closing::undone(r, &change)), closed, unadjusted });
    }
    goals
}

pub(super) fn say_open_goals(project: &Project, bp: &Blueprint, now: i64, out: &mut Out) -> usize {
    if let Some(rows) = out.facts.get("open_goals").and_then(Value::as_array) {
        return rows.len();
    }
    let main = git::branch_ref(&git::main_branch(&project.root));
    let committed = project.blueprint_at(&main);
    let bp = committed.as_ref().unwrap_or(bp);
    let entries = project.read_log("blueprint");
    let goals = goals_in_use(project, bp, &entries, now);
    let mut waiting: Vec<_> = goals.iter().filter_map(|(id, used)| Some((used.waiting_since()?, id, used))).collect();
    waiting.sort_by_key(|(since, id, _)| (*since, *id));
    let rows: Vec<_> = waiting.iter().map(|(since, id, used)| {
        let goal = &used.goal;
        out.say(format!("Goal {id} has been in use for {} and waits for a verdict. {}. Run gdd close {id}.",
            time::waited(now - since), str_of(goal, "what")));
        json!({"id": id, "goal": goal, "since": time::format(*since), "seconds": now - since,
            "changes": used.members.iter().map(|m| &m.id).collect::<Vec<_>>(),
            "release": used.release.map(|(line, _)| line)})
    }).collect();
    if let Some(cap) = bp.front["open_goals"].as_u64().or_else(|| bp.front["limits"]["open_goals"].as_u64())
        && rows.len() as u64 > cap
    {
        out.say(format!("Warning. The open_goals cap is {cap} and {} goals wait for a verdict.", rows.len()));
        out.fact("open_goals_cap", cap);
    }
    let count = rows.len();
    out.fact("open_goals", json!(rows));
    count
}

fn close_goal(ctx: &Ctx, id: &str, a: &CloseArgs) -> Out {
    run("close", |out| {
        let l = load(ctx, "blueprint")?;
        let main = git::branch_ref(&git::main_branch(&ctx.root));
        let bp = l.project.blueprint_at(&main).unwrap_or_else(|| l.bp.clone());
        let now = time::now();
        let all = goals_in_use(&l.project, &bp, &l.entries, now);
        let used = all.get(id).ok_or_else(|| {
            let instead = if bp.closes_from_release() {
                format!("ship a change that serves the goal, then record when it is in use with {}", closing::RELEASE)
            } else {
                "put a change that serves the goal in use with gdd ship <change>".into()
            };
            Fail::refuse("out-of-order", format!("Goal {id} is out of use. No change that serves it has shipped."), instead)
        })?;
        if used.open_release().is_none() && used.members.iter().all(|m| m.closed) {
            return Err(Fail::refuse("out-of-order", format!("Goal {id} is closed"), "run gdd waiting for the goals that still need a verdict"));
        }
        let out_of_use = used.open_release().is_none()
            && used.members.iter().all(|m| m.closed || m.since.is_none() || m.undone.is_some());
        out.fact("goal_id", id);
        if out_of_use && a.verdict.is_none() {
            out.say(format!("Goal {id}. {}", str_of(&used.goal, "what")));
            out.fact("goal", used.goal.clone());
        } else {
            super::brief::show_goal(out, &used.goal);
        }
        if let Some((line, release)) = used.release {
            out.say(format!("First release at {}, blueprint log line {line}.", git::short(str_of(release, "head"))));
            out.fact("release", line);
        }
        let evidence: Vec<_> = used.members.iter().map(|m| {
            let p = &m.progress;
            let (line, place) = p.shipped.as_ref().unwrap();
            let exposure = m.since.filter(|_| m.undone.is_none()).map_or_else(
                || "currently out of use".to_owned(), |since| format!("in use for {}", time::waited(now - since)),
            );
            out.say(format!("{} shipped via {place}, log line {line}, and is {exposure}.", m.id));
            if let Some(undo) = &m.undone {
                out.say(format!("{} was reverted in {}.", m.id, git::short(&undo.by)));
            }
            if let Some(places) = m.held.places_said() {
                out.say(places);
            }
            if m.unadjusted {
                out.say(format!("{} still needs an adjustment record. Run gdd next {}.", m.id, m.id));
            }
            if let Some(owing) = closing::owed_said(&m.id, p) {
                out.say(owing);
            }
            for item in &p.unchecked {
                out.say(format!("Unchecked for {}. {item}", m.id));
            }
            if (!out_of_use || a.verdict.is_some()) && let Some(expected) = closing::expected(p) {
                out.say(format!("{} expected {expected}. Look for {} in {}.", m.id,
                    str_of(p.closing.as_ref().unwrap(), "signal"), str_of(p.closing.as_ref().unwrap(), "where")));
            }
            json!({"id": m.id, "ship_line": line, "where": place, "commit": p.shipped_in,
                "since": m.since.map(time::format), "in_use_at": m.held.at, "unchecked": p.unchecked,
                "closing": p.closing, "owes": p.owes(), "undone": m.undone.as_ref().map(|u| &u.by)})
        }).collect();
        out.fact("changes", json!(evidence));
        let Some(verdict) = a.verdict else {
            if a.who.or(a.place).or(a.saw).or(a.then).or(a.missing_gate).is_some() {
                return Err(Fail::usage("--who, --where, --saw, --missing-gate and --then go with --verdict"));
            }
            if out_of_use {
                if bp.closes_from_release() && used.members.iter().any(|m| !m.closed && m.undone.is_none()) {
                    out.act(format!("Goal {id} is out of use. Record a release that holds its changes when they are in use with {}.", closing::RELEASE));
                } else {
                    out.act(format!("Goal {id} is out of use. Check what puts its changes back in use with gdd next <change>."));
                }
                return Ok(());
            }
            if let Some((_, last)) = log::events(&l.entries).into_iter().rfind(|(_, v)| v["goal_id"] == id) {
                out.say(format!("{} last said {} after seeing {}.", str_of(last, "who"), str_of(last, "verdict"), str_of(last, "saw")));
            }
            out.act(format!("Gather what is visible at the places listed above. Give each fact its date and source. Ask {} whether the goal helped and which gate was missing, then record their answer with {}.",
                bp.closing_who().unwrap_or_else(|| "the person who owns the goal".into()), closing::verdict_command(id)));
            return Ok(());
        };
        let mut fields = verdict_fields(verdict, a)?;
        for change in l.project.log_ids().into_iter().filter(|change| log_kind(change) == LogKind::Change) {
            let entries = l.project.read_log(&change);
            let progress = state::Progress::of(&change, &entries);
            if progress.goal.as_ref().is_some_and(|goal| goal["id"] == id) {
                super::thresholds::check_participant(&l.project, &change, &entries, a.who.unwrap_or_default())?;
            }
        }
        let eligible: Vec<_> = used.members.iter()
            .filter(|m| !m.closed && !m.unadjusted && m.undone.is_none() && m.since.is_some())
            .collect();
        let release = used.open_release().map(|(line, _)| line);
        if eligible.is_empty() && release.is_none()
            || verdict == "yes" && eligible.iter().any(|m| !m.progress.owes().is_empty()) {
            return Err(Fail::refuse(
                "out-of-order", "a goal verdict needs a change in use with its adjustment recorded, and a yes needs its owed gates paid",
                format!("run gdd close {id} to see which changes are in use, or gdd next <change> for the work it still needs"),
            ));
        }
        let change_ctx = Ctx { head: None, branch: None, ..ctx.clone() };
        for member in &eligible {
            let change = load(&change_ctx, &member.id)?;
            super::thresholds::check_own_decision(&change, &member.id, a.who.unwrap_or_default())?;
        }
        let members: Vec<_> = eligible.iter().map(|m| m.id.as_str()).collect();
        fields.push(("goal_id", json!(id)));
        fields.push(("changes", json!(members)));
        if let Some(release) = release {
            fields.push(("release", json!(release)));
        }
        let event = new_event("blueprint", "close", &time::now_string(), obj(fields));
        let line = write(&l, "blueprint", &event)?;
        out.fact("line", line);
        out.fact("verdict", verdict);
        out.say(if verdict == "not-yet" {
            format!("The goal stays in use awaiting a verdict. Recorded at blueprint log line {line}.")
        } else if members.is_empty() {
            format!("Recorded {verdict} for goal {id} at blueprint log line {line}.")
        } else {
            format!("Recorded {verdict} for goal {id} and {} at blueprint log line {line}.", members.join(", "))
        });
        if verdict != "yes" && event["then"] != "none" {
            super::items::goal_follow_up(&l.project, id, line, &event, out);
        }
        Ok(())
    })
}
