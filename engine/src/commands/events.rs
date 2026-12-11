//! The events a person or the orchestrator gives: an ask, an answer, an approval, a waiver, a
//! lowering of a color, a correction.

use super::*;

/// The command that writes an event of the contract, and what to call that event. Every event
/// and every step of the contract has one, which checks what it records.
fn command_for(id: &str, ev: &str, st: &str) -> Option<(String, String)> {
    let (what, command) = match (ev, st) {
        ("approval", _) => (
            "an approval".to_string(),
            format!(
                "gdd approve {id} --of <kind> --version <n> --who <person> --where <where> <file>..."
            ),
        ),
        ("waiver", _) => (
            "a waiver".into(),
            format!(
                "gdd waiver {id} --who <person> --gate <gate or limit> --why \"<why>\" --backlog <item>"
            ),
        ),
        ("seat", _) => (
            "a seat".into(),
            format!("gdd seat {id} --agent \"<agent>\" --who \"<person>\" --why \"<their words>\""),
        ),
        ("lower", _) => (
            "a person's lowering of a color".into(),
            format!("gdd lower {id} --to <color> --who <person> --why \"<their words>\""),
        ),
        ("ask", _) => (
            "a question to the person".into(),
            format!("gdd ask {id} --of <kind> \"<the question>\""),
        ),
        ("question", _) => (
            "a role's question".into(),
            format!("gdd report {id} <role> <the role's last message>"),
        ),
        ("answer", _) => (
            "an answer".into(),
            format!("gdd answer {id} \"<their words>\""),
        ),
        ("close", _) => (
            "a person's verdict on a goal or change in use".into(),
            crate::closing::verdict_command(id),
        ),
        ("correction", _) => (
            "a correction".into(),
            format!("gdd correct {id} --line <n> \"<what was wrong>\""),
        ),
        ("goal", _) => (
            "a goal".into(),
            "gdd goal <goal-id> \"<what for>\" --know \"<how you will know it helped>\" --where \"<where you will look>\"".into(),
        ),
        ("confirm", _) => ("an observed scenario confirmation".into(), format!("gdd confirm {id} <scenario> --who <person>")),
        ("step", "judgment") => ("a judgment".into(), format!("gdd judge {id} <kind>")),
        ("step", "inventory") => ("an inventory step".into(), "gdd inventory [--command '<id>=<cmd>']".into()),
        ("seal", _) => (
            "a move of the seal".into(),
            format!("gdd seal {id} <file>..., or gdd seal {id} --merge-main"),
        ),
        ("step", "brief") => (
            "a brief step".into(),
            format!(
                "gdd brief {id} [<files>] [--goal <goal-id>] [--nature <nature>], or to drop the change: gdd brief {id} --stop \"<why>\""
            ),
        ),
        ("step", "checks" | "build" | "review" | "reading") => (
            format!("a {st} step"),
            format!(
                "gdd report {id} {st} <the role's last message>, or gdd launch {id} {st} --run"
            ),
        ),
        ("step", "gates") => ("a gates step".into(), format!("gdd gates {id}")),
        ("step", "ship") => (
            "a ship step".into(),
            format!("gdd ship {id} --merge, or gdd ship {id} --done <where>"),
        ),
        ("step", "prepare" | "adjust" | "exam") => (
            format!("{} {st} step", if st == "prepare" { "a" } else { "an" }),
            format!("gdd step blueprint {st} ..."),
        ),
        ("step", "release") => ("a release step".into(), crate::closing::RELEASE.into()),
        ("step", "research") => ("a research step".into(), RESEARCH.into()),
        _ => return None,
    };
    Some((what, command))
}

/// `gdd log` writes nothing. Every event of the contract has a command of its own, which checks
/// what it records, so an event an agent composes is refused, with the command that writes it.
/// An event composed by hand could move `<start>` or lower a color where no command would.
pub fn log_event(ctx: &Ctx, id: &str, json_text: &str) -> Out {
    run("log", |_out| {
        check_id(id)?;
        let v: Value = serde_json::from_str(json_text)
            .map_err(|e| Fail::usage(format!("the event isn't JSON: {e}")))?;
        let Value::Object(m) = v else {
            return Err(Fail::usage("the event isn't a JSON object"));
        };
        let ev = m.get("event").and_then(Value::as_str).unwrap_or("");
        let st = log::step_name(m.get("step").and_then(Value::as_str).unwrap_or(""));
        // A hash composed by hand is checked first, so the refusal says what was wrong with it too.
        if let Some(Value::Object(files)) = m.get("files") {
            for (p, h) in files {
                let now = git::hash_object(&ctx.root, p).map_err(|_| {
                    Fail::missing(p.to_string(), format!("{p} is not in the working copy"))
                })?;
                if h.as_str() != Some(now.as_str()) {
                    return Err(Fail::refuse(
                        "hash-mismatch",
                        format!("{p} is {now} in the working copy, not {h}"),
                        "leave the hashes to the layer: gdd approve and gdd brief compute them",
                    ));
                }
            }
        }
        Err(match command_for(id, ev, st) {
            Some((what, command)) => Fail::refuse(
                "use-the-command",
                format!(
                    "{what} has a command of its own, which checks what it records: gdd log writes nothing"
                ),
                command,
            ),
            None => Fail::refuse(
                "use-the-command",
                format!(
                    "{:?} is not an event of the contract, and each of its events has a command of its own: gdd log writes nothing",
                    if st.is_empty() { ev } else { st }
                ),
                format!("gdd next {id} names the command of the next step"),
            ),
        })
    })
}

/// The answer is kept in the person's own words. Its scope is the levels they saw.
pub(super) fn levels_answer<'a>(entries: &'a [Entry], bp: &Blueprint) -> Option<&'a str> {
    let events = log::events(entries);
    let (line, ask) = events
        .iter()
        .rev()
        .find(|(_, v)| log::kind(v) == "ask" && v["of"] == "levels")?;
    if ask.get("levels") != bp.front.get("levels") {
        return None;
    }
    let (_, answer) = events.iter().find(|(_, v)| {
        log::kind(v) == "answer" && v["of"] == "levels" && v["ask"].as_u64() == Some(*line as u64)
    })?;
    answer["what"].as_str()
}

/// What the person said the gates should read, in their words, from the last answered question.
fn context_answer(entries: &[Entry]) -> Option<&str> {
    let events = log::events(entries);
    events
        .iter()
        .rev()
        .filter(|(_, v)| log::kind(v) == "ask" && v["of"] == "context")
        .find_map(|(line, _)| {
            events.iter().find(|(_, v)| {
                log::kind(v) == "answer" && v["of"] == "context" && v["ask"].as_u64() == Some(*line as u64)
            })
        })
        .and_then(|(_, answer)| answer["what"].as_str())
}

fn check_levels_question(l: &Loaded, id: &str) -> R<()> {
    if id != "blueprint" {
        return Err(Fail::usage(
            "the deep level is a project decision: gdd ask blueprint --of levels",
        ));
    }
    if let Some(words) = levels_answer(&l.entries, &l.bp) {
        return Err(Fail::refuse(
            "already-answered",
            format!("the person answered for these levels: {words}"),
            "use their answer in gdd next",
        ));
    }
    if let Some(a) = l.state.progress.open_ask().filter(|a| a.of == "levels")
        && l.entries
            .get(a.line - 1)
            .and_then(Entry::event)
            .is_some_and(|v| v.get("levels") == l.bp.front.get("levels"))
    {
        return Err(Fail::refuse(
            "needs-person",
            "the levels question is already waiting",
            "gdd waiting",
        ));
    }
    Ok(())
}

pub(super) fn plan_context_answer(project: &Project) -> Option<String> {
    context_answer(&project.read_log("blueprint")).map(str::to_owned).or_else(|| {
        project.log_ids().iter().filter(|id| *id != "blueprint")
            .find_map(|id| context_answer(&project.read_log(id)).map(str::to_owned))
    })
}

fn before_checks_asks<'a>(events: &[(usize, &'a Value)]) -> impl DoubleEndedIterator<Item = (usize, &'a Value)> {
    events.iter().copied().filter(|(_, v)| log::kind(v) == "ask" && v["of"] == "before-checks")
}

fn before_checks_answer<'a>(events: &[(usize, &'a Value)], line: usize) -> Option<&'a Value> {
    events.iter().find(|(_, v)| {
        log::kind(v) == "answer" && v["of"] == "before-checks" && v["ask"].as_u64() == Some(line as u64)
    }).map(|(_, v)| *v)
}

/// What the gates read, as the person last said it: their words to a question before checks that
/// asked for it, or else to a question of context. A yes to a question before checks accepts what
/// it proposed, the context it names included, and its own words hold none of it: in one project
/// the question named the design, the person said yes, and the checks role got an earlier answer
/// without it. So a yes gives the question, beside what was said before, which it doesn't undo.
pub(super) fn gate_context(l: &Loaded) -> Option<String> {
    let events = log::events(&l.entries);
    let answered: Vec<_> = before_checks_asks(&events).rev()
        .filter_map(|(line, ask)| Some((ask, before_checks_answer(&events, line)?)))
        .collect();
    let accepted = |ask: &Value, answer: &Value| {
        format!("They said \"{}\" to the question before checks: \"{}\"", str_of(answer, "what"), str_of(ask, "what"))
    };
    let said = answered.iter().find(|(ask, _)| ask["gate_context"] == true)
        .map(|(ask, answer)| match answer["yes"] == true {
            true => accepted(ask, answer),
            false => str_of(answer, "what").to_owned(),
        })
        .or_else(|| context_answer(&l.entries).map(str::to_owned))
        .or_else(|| plan_context_answer(&l.project))?;
    // A later question that didn't ask for the context may still name it. Where nothing was said
    // of it before, a yes to that question is no answer about it.
    match answered.first() {
        Some((ask, answer)) if answer["yes"] == true && ask["gate_context"] != true => {
            Some(format!("{said}\n{}", accepted(ask, answer)))
        }
        _ => Some(said),
    }
}

fn before_checks_reply(id: &str) -> String {
    format!("if they explicitly accept the proposed values, gdd answer {id} --yes \"<their words>\". For a correction or a reply about gate context alone, gdd answer {id} \"<their words>\"")
}

/// What holds checks, and whether a new question needs gate context.
fn before_checks_hold(l: &Loaded, id: &str, adding_gate: bool) -> Option<(Fail, bool)> {
    let p = &l.state.progress;
    let brief_line = p.brief_line?;
    if l.bp.gate_key() != "gates" || log_kind(id) != LogKind::Change || p.brief_stopped.is_some() {
        return None;
    }
    let version = p.version.unwrap_or(1);
    let events = log::events(&l.entries);
    let previous = before_checks_asks(&events).rev().find(|(_, ask)| ask["version"].as_i64() == Some(version));
    let asked_brief = |ask: &Value| {
        let line = ask["brief_line"].as_u64()? as usize;
        events.iter().find(|(n, _)| *n == line).map(|(_, v)| *v)
    };
    let answered = before_checks_asks(&events).rev().find_map(|(line, ask)| {
        if previous.is_some_and(|(n, _)| n == line) {
            return None;
        }
        before_checks_answer(&events, line)?;
        asked_brief(ask)
    });
    let brief = l.entries.get(brief_line - 1)?.event()?;
    let behavior_covered = p.approved() || p.checks_line.is_some_and(|line| line > brief_line);
    let rules_for = |brief, prior| {
        if behavior_covered {
            Vec::new()
        } else {
            super::brief::assumed_rules(l, brief, prior)
        }
    };
    let setting_up_floor = !p.checks_done && super::reports::floor_due(l, id);
    let gate = (adding_gate || setting_up_floor) && gate_context(l).is_none();
    if let Some((line, ask)) = previous {
        if p.open_ask().is_some_and(|a| a.line == line) {
            return Some((Fail::refuse(
                "needs-person",
                format!("the question before checks for brief version {version} already waits for the person"),
                before_checks_reply(id),
            ), gate));
        }
        if !gate && let Some(answer) = before_checks_answer(&events, line)
            && let Some(asked) = asked_brief(ask)
        {
            let confirmed = (answer["yes"] == true).then_some(asked);
            if (confirmed.is_some() || rules_for(asked, answered).is_empty())
                && rules_for(brief, confirmed.or(answered)).is_empty()
            {
                return None;
            }
        }
        return Some((Fail::refuse(
            "before-checks-new-version",
            format!("brief version {version} already has a question before checks and still needs a decision"),
            format!("gdd brief {id} <files of the new sealed version>"),
        ), gate));
    }
    let rules = rules_for(brief, answered);
    let mut choices = Vec::new();
    if !rules.is_empty() {
        choices.push(format!("confirm the proposed behavior ({})", rules.join("; ")));
    }
    if gate {
        choices.push("ask what the new gate should read".into());
    }
    if choices.is_empty() {
        return None;
    }
    Some((Fail::refuse(
        "before-checks-unasked", format!("before checks for brief version {version}, {}", choices.join(" and ")),
        format!("gdd ask {id} --of before-checks \"<all proposed values and any new gate context, in one question>\""),
    ), gate))
}

pub(super) fn require_before_checks(l: &Loaded, id: &str, adding_gate: bool) -> R<()> {
    before_checks_hold(l, id, adding_gate).map_or(Ok(()), |(fail, _)| Err(fail))
}

fn ask_before_checks(ctx: &Ctx, l: &Loaded, id: &str) -> R<bool> {
    let p = &l.state.progress;
    if p.brief_line.is_none() || p.kind != Some(LogKind::Change) || l.bp.gate_key() != "gates"
        || p.brief_stopped.is_some() || p.shipped.is_some() || l.state.next.step == "reading" || p.gaps_open()
    {
        return Err(Fail::refuse(
            "out-of-order",
            "the question before checks needs a current brief ready for checks",
            way_on(l, id),
        ));
    }
    let adding_gate = super::reports::needs_gate_at_launch(ctx, l)?;
    match before_checks_hold(l, id, adding_gate) {
        Some((fail, gate)) if fail.reason == "before-checks-unasked" => Ok(gate),
        Some((fail, _)) => Err(fail),
        None => Err(Fail::refuse(
            "no-question",
            "the brief has no new proposed behavior or gate context to ask about",
            way_on(l, id),
        )),
    }
}

/// Keep approvals of previously written checks compatible with the earlier context question.
fn gate_context_answered(l: &Loaded, id: &str) -> R<()> {
    if l.state.progress.gate_plan().is_none() || l.state.progress.gate_plan_approved()
        || gate_context(l).is_some()
    {
        return Ok(());
    }
    let open = super::waiting::open_questions(&l.project).into_iter().find(|(_, a)| a.of == "context");
    Err(Fail::refuse(
        if open.is_some() { "needs-person" } else { "context-unasked" },
        "before approving the new gate, ask what it should read, such as a design, prototype or documents",
        if let Some((asked_in, _)) = open {
            format!("record their answer, even if they have nothing: gdd answer {asked_in} \"<their words>\"")
        } else {
            format!("gdd ask {id} --of context \"<the question, in a line>\". Then record their answer: gdd answer {id} \"<their words>\"")
        },
    ))
}

/// Both forms of the research step: what was looked up, or why nothing was.
pub(super) const RESEARCH: &str = "gdd step blueprint research --source gdd/sources/<file>..., each a copy of what was read with its source: and date:; or, when nothing needed looking up or no page would open, gdd step blueprint research --none \"<why nothing was looked up>\"";

/// Whether the blueprint's log still owes the research step: no approval of the blueprint in it,
/// a voided one not counting, and no `research` step.
pub(super) fn research_owed(entries: &[Entry]) -> bool {
    owed(entries, "research")
}

/// Whether the blueprint's log, with no approval of the blueprint in it, still lacks this step.
fn owed(entries: &[Entry], st: &str) -> bool {
    let events = log::events(entries);
    let approved = events.iter().any(|(_, v)| log::kind(v) == "approval" && str_of(v, "of") == "blueprint");
    !approved && !events.iter().any(|(_, v)| log::is_step(v, st))
}

/// How the proposal of the blueprint is recorded before the question of its first approval.
pub(super) const PROPOSAL: &str = "gdd step blueprint prepare --result proposed --file <each file you wrote>, with --probe and --levels once tried";

/// Whether the question of the blueprint's first approval still waits for the proposal it asks about.
pub(super) fn proposal_owed(entries: &[Entry]) -> bool {
    owed(entries, "prepare")
}

/// The first question of the blueprint's approval asks about a proposal the log holds, with its
/// files: the person approves what Prepare recorded, not what an agent says it wrote.
fn proposal_recorded(l: &Loaded) -> R<()> {
    if !proposal_owed(&l.entries) {
        return Ok(());
    }
    Err(Fail::refuse(
        "proposal-unrecorded",
        "the blueprint's log doesn't hold the proposal the person is asked to approve",
        format!("record it first: {PROPOSAL}. Then ask"),
    ))
}

/// The plan's proposal and approval need the plan: before it, only the context question and the
/// research step are recorded.
pub(super) fn plan_written(l: &Loaded) -> R<()> {
    if l.project.has_blueprint() {
        return Ok(());
    }
    Err(Fail::missing(
        crate::blueprint::PLAN_FILES[0],
        "there is no plan yet in gdd/gates.yaml: write it as gdd-prepare says, then run this command again",
    ))
}

/// Before the blueprint is first proposed or approved, Prepare recorded what it looked up about
/// what the product's sector asks, or why nothing was: what is proposed from memory is said. Once
/// the person approved a blueprint, an Adjust or a later Prepare goes on without it.
pub(super) fn research_recorded(l: &Loaded) -> R<()> {
    if l.state.progress.kind != Some(LogKind::Blueprint) || !research_owed(&l.entries) {
        return Ok(());
    }
    Err(Fail::refuse(
        "research-unrecorded",
        "the blueprint's log doesn't say what was looked up before proposing it (what the product's sector asks and the tools for its stack, as gdd-prepare's references/research.md says), nor why nothing was",
        format!("record it first: {RESEARCH}"),
    ))
}

fn check_question(l: &Loaded, id: &str, of: &str) -> R<()> {
    let p = &l.state.progress;
    let kind = log_kind(id);
    check_kind(l, id, of, kind)?;
    // One question at a time in a log: another kind would end the first without an answer.
    // Replace a pending Prepare context question with the plan approval. A gate's
    // context question can replace an approval asked before its context was known.
    match p
        .open_ask()
        .filter(|a| a.of != of
            && !(of == "blueprint" && a.of == "context")
            && !(of == "context" && a.of == "brief" && p.gate_plan().is_some()))
    {
        Some(open) => Err(Fail::refuse(
            "one-question",
            format!(
                "a question already waits for the person here ({}): {}",
                open.of, open.what
            ),
            format!(
                "one question at a time: record their answer first, with what its gdd ask printed or, when they said something else, gdd answer {id} \"<their words>\". Then ask this one"
            ),
        )),
        None => Ok(()),
    }
}

/// What each kind of question needs before it can be asked.
fn check_kind(l: &Loaded, id: &str, of: &str, kind: LogKind) -> R<()> {
    let p = &l.state.progress;
    match of {
        "brief" | "change" if kind == LogKind::Blueprint => check_product_id(id),
        "review-limit" if l.state.next.blocked.as_deref() != Some("review-limit")
            && !p.open_ask().is_some_and(|ask| ask.of == "review-limit") => Err(Fail::refuse(
                "out-of-order", "the review is not waiting for a decision at its limit", way_on(l, id))),
        "levels" => check_levels_question(l, id),
        "goals" if kind != LogKind::Blueprint => Err(Fail::usage(
            "first-version goals belong to the blueprint: gdd ask blueprint --of goals \"Do you approve these goals for the first version? <proposed goals>\"",
        )),
        "blueprint" if kind == LogKind::Blueprint => {
            research_recorded(l).and_then(|()| proposal_recorded(l))
        }
        "decision" | "waiver" if p.open_ask().is_some_and(|a| a.spent_limit) => Err(Fail::refuse(
            "needs-person",
            "one question about the spent limit is already waiting",
            crate::next::limit_reply(id, l.state.limits.agile),
        )),
        "close" => match &l.state.standing {
            Some(crate::closing::Standing::Closed(how)) => Err(Fail::refuse(
                "out-of-order",
                format!("{id} is closed, {how}: there is no verdict left to ask for"),
                way_on(l, id),
            )),
            Some(_) => Ok(()),
            None => Err(Fail::refuse(
                "out-of-order",
                format!("{id} isn't a change in use: the verdict is asked once it has shipped"),
                way_on(l, id),
            )),
        },
        "brief" if l.state.next.step == "reading" => Err(Fail::refuse(
            "out-of-order",
            "read the brief before asking the person to approve it",
            way_on(l, id),
        )),
        "brief" if p.gaps_open() => Err(Fail::refuse(
            "gaps-unanswered",
            format!(
                "the reading left {}: a new version of the brief comes before this question",
                crate::next::gaps_said(&p.gaps)
            ),
            way_on(l, id),
        )),
        // The person is asked about what the review passed: so every such question shows a commit.
        "change" if (p.brief_line.is_some() || kind == LogKind::Setup) && !review_passed(l) => Err(Fail::refuse(
            "out-of-order",
            format!(
                "the person is asked about what the review passed, and the review of {id} hasn't passed on the commit its gates judged"
            ),
            way_on(l, id),
        )),
        "brief" if kind == LogKind::Change && p.approved() && p.gate_plan_approved() => Err(Fail::refuse(
            "already-approved",
            "what has to pass still has the person's approval",
            way_on(l, id),
        )),
        "brief" | "change" if kind == LogKind::Change && p.brief_line.is_none() => {
            Err(Fail::refuse(
                "out-of-order",
                format!("no brief is logged for {id}: run gdd brief first"),
                format!(
                    "gdd brief {id} [<brief and scenario files>] [--goal <goal-id>] [--nature <nature>] [--request \"<their words>\", or --request-file <a file with them>]; a question before its brief goes with gdd ask {id} --of parts \"<the proposal, in a line>\" when it proposes parts, and with --of decision otherwise"
                ),
            ))
        }
        "parts" => parts_question(l, id, kind),
        "brief" if kind == LogKind::Setup => Err(Fail::refuse(
            "out-of-order",
            format!(
                "{id} sets up gates and has no brief: the person reviews it with --of change, once its trial passes"
            ),
            format!("gdd next {id}"),
        )),
        "brief" => gate_context_answered(l, id),
        _ => Ok(()),
    }
}

/// The question of parts the person answered in a log, its line and their words.
pub(super) fn parts_answer(l: &Loaded) -> Option<(usize, &str)> {
    let asked = l.state.progress.parts_answer()?;
    let words = log::events(&l.entries).into_iter().find_map(|(_, v)| {
        (log::kind(v) == "answer" && v["ask"].as_u64() == Some(asked.line as u64)).then(|| str_of(v, "what"))
    });
    Some((asked.line, words.unwrap_or_default()))
}

/// A question of parts goes in the log of the change whose request it would split.
fn parts_question(l: &Loaded, id: &str, kind: LogKind) -> R<()> {
    if kind != LogKind::Change {
        return Err(Fail::refuse(
            "out-of-order",
            format!("{id} is no change: a question of parts goes in the log of the change whose request it would split"),
            "gdd ask <the change's id> --of parts \"<the proposal, in a line>\"",
        ));
    }
    let p = &l.state.progress;
    if p.shipped.is_some() {
        return Err(Fail::refuse(
            "out-of-order",
            format!("{id} already shipped: a question of parts belongs to a change still under way"),
            way_on(l, id),
        ));
    }
    let already_answered = parts_answer(l).filter(|_| {
        p.brief_line.is_none() || p.parts_answer().is_some_and(|ask| ask.after_brief)
    });
    match already_answered {
        Some((line, words)) => Err(Fail::refuse(
            "already-answered",
            format!("the person answered the question of parts of line {line}: {words}. It is asked once"),
            way_on(l, id),
        )),
        None => Ok(()),
    }
}

/// The questions that wait in other logs, to name them: a new request doesn't wait for an old
/// question, but the person hears one at a time. The one about a change in use stops nothing and
/// may wait for days, so it isn't named.
fn waiting_elsewhere(ctx: &Ctx, id: &str) -> Vec<(String, state::Ask)> {
    super::waiting::open_questions(&Project::open(&ctx.root))
        .into_iter()
        .filter(|(other, a)| other != id && a.of != "close")
        .collect()
}

/// The words a message to the person may have where the layer counts them: the one that asks for
/// the first approval of the blueprint, which a person who gets 400 words approves without reading.
pub const APPROVAL_WORDS: usize = 250;

/// The words the message that asks for a brief's yes has at most: 250 on red, 200 elsewhere.
pub fn brief_words(color: &str) -> usize {
    if color == "red" { 250 } else { 200 }
}

/// A message the layer counts before it goes: what it is, its most words, whether the question
/// needs it, how to write it and how to cut it.
struct Counted {
    what: String,
    most: usize,
    needed: bool,
    way: String,
    cut: String,
}

/// What counts the message of this question: the first approval of the blueprint, and a brief's,
/// which the color of the change bounds and needs where that color asks for the brief's approval.
fn counted_for(l: &Loaded, id: &str, of: &str, first_approval: bool) -> Option<Counted> {
    if first_approval {
        return Some(Counted {
            what: "the message that asks for the first approval of the blueprint".into(),
            most: APPROVAL_WORDS,
            needed: true,
            way: "write the whole message to a file, such as .gdd/approval.txt, which is never committed, and give it: gdd ask blueprint --of blueprint \"<the question, in a line>\" --message .gdd/approval.txt".into(),
            cut: "cut what is in the files, never the words that join the ideas, as gdd-prepare's assets/approval.md says, and ask again with the same --message".into(),
        });
    }
    if of != "brief" || log_kind(id) != LogKind::Change {
        return None;
    }
    let color = l.state.progress.color_now().unwrap_or("green");
    let lines = super::brief::approval_lines(l, id)
        .map(|lines| format!(". The lines: {}", lines.join(" | ")))
        .unwrap_or_default();
    Some(Counted {
        what: format!("the message that asks for the approval of a {color} brief"),
        most: brief_words(color),
        needed: l.bp.color_asks(color, "brief-approval"),
        way: format!("write the whole message to a file, such as .gdd/approval.txt, which is never committed: the lines the layer printed for the approval, each said in the person's words, and one question they can answer with a yes; what is in the files stays there. Then: gdd ask {id} --of brief \"<the question, in a line>\" --message .gdd/approval.txt{lines}"),
        cut: "cut what is in the files, which stays there, never a line the layer printed for the approval, and ask again with the same --message".into(),
    })
}

/// The message a question goes in, read from its file, and how many words it has, held to what
/// counts it, when something does.
fn counted_message(path: Option<&str>, counted: Option<&Counted>, warn: bool, out: &mut Out) -> R<Option<usize>> {
    let Some(path) = path else {
        return match counted.filter(|c| c.needed) {
            Some(c) if warn => {
                out.act(format!("Show the person what their approval covers. {}", c.way));
                out.fact("message_warning", "message-uncounted");
                Ok(None)
            }
            Some(c) => Err(Fail::refuse(
                "message-uncounted",
                format!("{} is counted before it is sent, and none was given", c.what),
                c.way.clone(),
            )),
            None => Ok(None),
        };
    };
    let text = std::fs::read(path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| {
            let way = counted.map(|c| format!(". {}", c.way)).unwrap_or_default();
            Fail::missing(path, format!("{path}: the message can't be read: {e}{way}"))
        })?;
    let words = text.split_whitespace().count();
    if let Some(c) = counted.filter(|c| words > c.most) {
        let why = format!("{path} has {words} words, and {} has {} at most", c.what, c.most);
        if warn {
            out.say(format!("warning: {why}. {}", c.cut));
            out.fact("message_warning", "too-long");
            return Ok(Some(words));
        }
        return Err(Fail::refuse(
            "too-long",
            format!("{why}: one that long is approved without being read"),
            c.cut.clone(),
        ));
    }
    Ok(Some(words))
}

pub fn ask(ctx: &Ctx, id: &str, of: &str, what: &str, message: Option<&str>) -> Out {
    run_change(ctx, id, "ask", |out| {
        if !log::ASK_OF.contains(&of) {
            return Err(Fail::usage(format!(
                "--of is one of {}",
                log::ASK_OF.join(", ")
            )));
        }
        if what.trim().is_empty() || what.contains('\n') {
            return Err(Fail::usage("what is one line"));
        }
        let l = load(ctx, id)?;
        if let Err(fail) = check_question(&l, id, of) {
            if l.state.limits.agile && matches!(of, "brief" | "before-checks" | "parts")
                && fail.reason == "out-of-order"
            {
                point_to_next(&l, fail, out);
                return Ok(());
            }
            return Err(fail);
        }
        super::judging::show_asked_draft(&l, id, of, what.trim())?;
        let gate_context = (of == "before-checks").then(|| ask_before_checks(ctx, &l, id)).transpose()?;
        // The first approval of the blueprint, which nothing approved before: its message is
        // counted, and what the blueprint is warned about waits for a later look.
        let never_approved = !log::events(&l.entries)
            .iter()
            .any(|(_, v)| log::kind(v) == "approval" && str_of(v, "of") == "blueprint");
        let first_approval = of == "blueprint" && log_kind(id) == LogKind::Blueprint && never_approved;
        let warn = log_kind(id) == LogKind::Change && log::agile(&l.entries);
        let words = counted_message(message, counted_for(&l, id, of, first_approval).as_ref(), warn, out)?;
        let elsewhere = waiting_elsewhere(ctx, id);
        let mut ev = new_event(
            id,
            "ask",
            &time::now_string(),
            obj(vec![("of", json!(of)), ("what", json!(what.trim()))]),
        );
        if let Some(gate) = gate_context {
            ev["version"] = json!(l.state.progress.version.unwrap_or(1));
            ev["brief_line"] = json!(l.state.progress.brief_line);
            ev["gate_context"] = json!(gate);
        }
        if of == "levels"
            && let Some(levels) = l.bp.front.get("levels")
        {
            ev["levels"] = levels.clone();
        }
        if of == "waiver" && l.state.next.blocked.as_deref() == Some("cap-spent") {
            ev["limits"] = json!(l.state.limits.stop);
        }
        // A person's review is of one commit, the one the question shows them: a yes that
        // arrives after the change moved on is still for that one.
        if of == "change" {
            ev["head"] = json!(judged_commit(&l).map(|(_, judged)| judged));
        }
        if let Some(words) = words {
            ev["words"] = json!(words);
        }
        if let Some(warning) = out.facts.get("message_warning") {
            ev["message_warning"] = warning.clone();
        }
        let line = write(&l, id, &ev)?;
        if let (Some(path), Some(words)) = (message, words) {
            out.act(format!(
                "send the person {path} as it is, {words} words, with nothing before it or after it: what you add goes into the file and is counted"
            ));
        }
        out.say(format!(
            "wrote the ask, line {line}: send the message now, and the wait counts from here"
        ));
        let then = if ev["limits"].is_array() {
            crate::next::limit_reply(id, l.state.limits.agile)
        } else if of == "before-checks" {
            before_checks_reply(id)
        } else {
            crate::next::follow_up(id, of, l.state.progress.version.unwrap_or(1), line)
        };
        out.say(format!("when they answer: {then}"));
        if let Some((said, fact)) = who_answers(&l.bp, &l.state.progress) {
            out.say(said);
            out.fact("answers", fact);
        }
        // What the blueprint is warned about goes to the person with the question of its approval.
        if of == "blueprint" && log_kind(id) == LogKind::Blueprint && !first_approval {
            for w in l.bp.warnings() {
                out.say(format!("a warning about the blueprint, which stops nothing: say it with the question: {w}"));
            }
        }
        let mut also = vec![];
        for (other, a) in &elsewhere {
            out.say(format!(
                "another question still waits for the person, in {other} ({}): {}. One question in a message: send this one alone and say in a line that the other still waits. If they answered it already, record it: gdd answer {other} \"<their words>\"",
                a.of, a.what
            ));
            also.push(format!("{other} ({}): {}", a.of, a.what));
        }
        out.fact("then", json!(then));
        out.fact("line", line);
        out.fact("also_waiting", json!(also));
        Ok(())
    })
}

pub fn answer(ctx: &Ctx, id: &str, words: &str, parts: &[String], yes: bool) -> Out {
    let mut out = run_change(ctx, id, "answer", |out| {
        let l = load(ctx, id)?;
        let Some(a) = l.state.progress.open_ask().cloned() else {
            return Err(Fail::refuse(
                "no-open-ask",
                format!("{id} has no question waiting for an answer"),
                "gdd waiting",
            ));
        };
        if a.of == "close" {
            return Err(Fail::refuse(
                "verdict",
                "an answer to whether a change helped is a verdict: yes, not yet or no, in their words. Anything else leaves the question open",
                crate::closing::verdict_command(id),
            ));
        }
        if a.spent_limit
            && matches!(
                words
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_lowercase()
                    .as_str(),
                "yes" | "sí" | "si"
            )
        {
            return Err(Fail::usage(format!(
                "For an extra attempt, use gdd waiver {id}. To defer, record the person's choice to wait."
            )));
        }
        let review_choice = if a.of == "review-limit" {
            let reply = crate::next::follow_up(id, &a.of, 1, a.line);
            let choice = state::Progress::review_choice(words.trim()).ok_or_else(||
                Fail::refuse("review-choice", "record the person's decision and their words", &reply))?;
            let p = &l.state.progress;
            if choice == "ship" && !p.last_review.as_ref().is_some_and(|r| r.verdict != "pass"
                && (!r.findings.is_empty() || p.needs_checks_fix())
                && r.head.is_some() && p.last_gates.as_ref().is_some_and(|g| g.passed && g.head == r.head)
                && r.head.as_deref().zip(l.state.git.head.as_deref()).is_some_and(|(reviewed, head)| l.state.git.stands_for(reviewed, head)))
            {
                return Err(Fail::refuse("review-choice", "shipping with an open finding needs the commit the review and passing gates judged", reply));
            }
            if choice == "split" && parts.is_empty() {
                return Err(Fail::refuse("review-choice", "the split needs the agreed new change id", reply));
            }
            Some(choice)
        } else {
            None
        };
        let split = a.of == "parts" || review_choice == Some("split");
        if !parts.is_empty() && !split {
            return Err(Fail::usage("--part belongs to the answer to a question of parts"));
        }
        if yes && a.of != "before-checks" {
            return Err(Fail::usage("--yes belongs to the answer to a question before checks"));
        }
        if a.of == "parts" && !a.after_brief && !parts.is_empty()
            && let Some(proposed) = super::judging::judgment(&l, "split").and_then(|v| v["parts"].as_array())
            && let Some(part) = parts.iter().find(|id| !proposed.iter().any(|p| p["id"] == id.as_str()))
        {
            return Err(Fail::refuse("part-not-proposed", format!("the split judgment did not propose {part}"),
                format!("record only the agreed proposed ids with gdd answer {id} \"<their words>\" --part <id>")));
        }
        let mut ev = new_event(
            id,
            "answer",
            &time::now_string(),
            obj(vec![
                ("of", json!(a.of)),
                ("what", json!(words.trim())),
                ("ask", json!(a.line)),
            ]),
        );
        if split {
            ev["parts"] = match parts {
                [child] if a.after_brief && child != id => json!([id, child]),
                _ => json!(parts),
            };
            if !log::agreed_parts(&ev["parts"]) {
                let way = if a.after_brief {
                    format!("gdd answer {id} \"<their words>\" --part <new-id> keeps {id} first. For more parts, name each agreed id once. Omit --part if they kept the whole change")
                } else {
                    format!("gdd answer {id} \"<their words>\" --part <first-id> --part <second-id>. Omit --part if they kept the whole change")
                };
                return Err(Fail::refuse("bad-parts", "a split names at least two distinct product changes", way));
            }
        }
        if yes {
            ev["yes"] = json!(true);
        }
        let line = write(&l, id, &ev)?;
        let waited = a.ts.map(|t| time::now() - t).unwrap_or(0);
        out.say(format!(
            "wrote their answer to line {}, line {line}, after {}",
            a.line,
            time::waited(waited)
        ));
        out.fact("line", line);
        out.fact("waited_seconds", waited);
        Ok(())
    });
    if out.next.as_ref().is_some_and(|n| n.blocked.is_none())
        && let Ok(l) = super::next::load_next(ctx, id)
    {
        let next = super::next::for_run(ctx, &l, id);
        if next.command.starts_with(&format!("gdd judge {id} clash --with ")) {
            out.fact("next", next.step.as_str());
            out.fact("next_command", next.command.as_str());
            out.next = Some(next);
        }
    }
    out
}

/// Whether the review passed on what the last gates judged, or the trial of a setup log passed:
/// what a person reviews is what the review passed.
fn review_passed(l: &Loaded) -> bool {
    let p = &l.state.progress;
    let Some(r) = p.last_review.as_ref().filter(|r| r.verdict == "pass" || p.kept_review()) else {
        return false;
    };
    let on_the_judged = |g: &state::GatesRun| match (&r.head, &g.head) {
        (Some(reviewed), Some(judged)) => l.state.git.stands_for(reviewed, judged),
        _ => r.line > g.line,
    };
    p.kind == Some(LogKind::Setup) || p.last_gates.as_ref().is_some_and(|g| g.passed && on_the_judged(g))
}

pub struct Approval<'a> {
    pub of: &'a str,
    pub version: i64,
    pub who: &'a str,
    pub place: &'a str,
    /// For an approval of the change: the line of the question it answers.
    pub ask: Option<usize>,
    pub files: &'a [String],
    pub proof: Option<&'a str>,
    pub why: Option<&'a str>,
}

/// The question an approval of the change answers, by the line `--ask` gives: the one that waits,
/// and no other. A yes names its question, so one that arrives late is written for the commit
/// that question showed, and one for a question answered or asked again since is refused.
fn question_answered<'a>(l: &'a Loaded, id: &str, ask: Option<usize>) -> R<&'a state::Ask> {
    let again = format!("gdd ask {id} --of change \"<what you show them, and what you ask>\", which prints the command that records their yes");
    let waits = l.state.progress.review_question();
    let why = match (ask, waits) {
        (Some(line), Some(question)) if question.line == line => return Ok(question),
        // A question waits, also one an older layer wrote with no commit in it: name it.
        (None, Some(question)) => {
            return Err(Fail::refuse(
                "out-of-order",
                format!("an approval of {id} names the question it answers: the one that waits is line {}", question.line),
                format!("gdd approve {id} --of change --ask {} --who <person> --where <conversation, commit or pull request>", question.line),
            ));
        }
        (None, None) => format!("an approval of {id} names the question it answers, with --ask <its line>, and none waits: without one their yes would be stamped with whatever was judged last"),
        (Some(line), Some(question)) => format!(
            "the question of line {line} is no longer the one that waits about {id}: it was asked again at line {}, and a yes to the earlier one says nothing of what the later one shows",
            question.line
        ),
        (Some(line), None) => format!("the question of line {line} no longer waits about {id}: it was answered, or it is no question about the change"),
    };
    Err(Fail::refuse("out-of-order", why, again))
}

fn zone_moves(l: &Loaded, who: &str, after: &[Value]) -> Vec<Value> {
    let previous = log::events(&l.entries).into_iter().rev()
        .find(|(_, v)| log::kind(v) == "approval" && v["of"] == "blueprint");
    let before = if let Some((_, event)) = previous {
        event["approved_zones"].as_array().cloned().or_else(|| {
            let hash = event["plan"].as_str().or_else(|| event["files"][crate::blueprint::MARKDOWN].as_str())?;
            Some(zone_snapshot(&l.project.blueprint_blob(hash)?.zones()))
        }).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut moves = Vec::new();
    for zone in after {
        if !before.contains(zone) {
            let mut change = zone.clone();
            change["move"] = json!(if zone["date"].is_string() { "earned-trust" } else { "protected" });
            change["who"] = json!(who);
            moves.push(change);
        }
    }
    for zone in &before {
        if !after.iter().any(|new| (zone["rule"].is_string() && new["rule"] == zone["rule"])
            || (zone["path"].is_string() && new["path"] == zone["path"]))
        {
            let mut change = zone.clone();
            change["move"] = json!("provisional");
            change["who"] = json!(who);
            moves.push(change);
        }
    }
    moves
}

fn zone_snapshot(zones: &[crate::blueprint::Zone]) -> Vec<Value> {
    zones.iter().filter_map(|zone| {
        if let Some(date) = &zone.trusted_on {
            Some(json!({"rule": zone.id, "reason": zone.trust_reason, "date": date, "paths": zone.paths}))
        } else if zone.color == "red" {
            zone.paths.first().map(|path| json!({"path": path, "owner": zone.who, "irreversible": zone.irreversible}))
        } else {
            None
        }
    }).collect()
}

pub fn approve(ctx: &Ctx, id: &str, a: &Approval) -> Out {
    run_change(ctx, id, "approve", approval_action(ctx, id, a, None))
}

pub(super) fn approval_action<'a>(
    ctx: &'a Ctx, id: &'a str, a: &'a Approval<'a>, launched: Option<(&'a Loaded, &'a str)>,
) -> impl FnOnce(&mut Out) -> R<()> + 'a {
    move |out| {
        if !log::APPROVAL_OF.contains(&a.of) {
            return Err(Fail::usage(format!(
                "--of is one of {}",
                log::APPROVAL_OF.join(", ")
            )));
        }
        if a.of == "brief" || (a.of == "change" && log_kind(id) == LogKind::Blueprint) {
            check_product_id(id)?;
        }
        let loaded;
        let l = if let Some((l, _)) = launched { l } else { loaded = load(ctx, id)?; &loaded };
        super::thresholds::check_own_decision(l, id, a.who)?;
        let gate_plan = (a.of == "brief").then(|| l.state.progress.gate_plan()).flatten();
        if let Some((file, _)) = gate_plan
            && !a.files.iter().any(|path| path == file)
        {
            return Err(Fail::refuse(
                "needs-approval",
                format!("approve the new gate in {file} with the brief"),
                way_on(l, id),
            ));
        }
        if a.of == "brief" {
            gate_context_answered(l, id)?;
        }
        if a.of == "blueprint" {
            research_recorded(l)?;
            plan_written(l)?;
            super::gating::check_plan_gate_reasons(l)?;
        }
        let plan = if a.of == "blueprint" { l.project.approve_plan(&l.bp, a.files)? } else { None };
        // A change is approved as it was judged: its files as its judged head holds them, which
        // the orchestrator's copy, on the main branch, may not have at all. Where a question
        // showed the person a commit, their yes is for that one, whatever was judged since.
        let question = if a.of == "change" { Some(question_answered(l, id, a.ask)?) } else { None };
        let shown = question.and_then(|q| q.head.clone());
        let judged = (a.of == "change")
            .then(|| {
                shown
                    .or(judged_commit(l).map(|(_, j)| j))
                    .or(l.state.git.head.clone())
            })
            .flatten();
        let mut files = Map::new();
        for f in a.files {
            if let Some((file, hash)) = gate_plan.filter(|(file, _)| f == file) {
                files.insert(file.into(), json!(hash));
                continue;
            }
            if launched.is_some() && a.of == "brief"
                && let Some(sealed) = l.state.progress.brief_files.get(f)
            {
                files.insert(f.clone(), json!(sealed));
                continue;
            }
            let on_head = judged.as_ref().and_then(|j| git::blob_at(&ctx.root, j, f));
            let plan_hash = plan.as_ref().and_then(|(_, files)| files.get(f.trim_start_matches("./")));
            let h = match (plan_hash, on_head) {
                (Some(hash), _) => hash.clone(),
                (None, Some(b)) => {
                    if git::hash_object(&ctx.root, f).is_ok_and(|w| w != b) {
                        out.say(format!(
                            "{f}: the change's version, at {}, not the working copy's",
                            git::short(judged.as_deref().unwrap_or(""))
                        ));
                    }
                    b
                }
                (None, None) => git::hash_object(&ctx.root, f).map_err(|_| {
                    Fail::missing(
                        f.to_string(),
                        format!(
                            "{f} is not in the working copy{}",
                            if a.of == "change" {
                                ", nor at the change's head"
                            } else {
                                ""
                            }
                        ),
                    )
                })?,
            };
            if a.of == "brief"
                && let Some(sealed) = l.state.progress.brief_files.get(f)
                && sealed != &h
            {
                return Err(Fail::refuse(
                    "hash-mismatch",
                    format!(
                        "{f} in the working copy ({}) is not the version sealed in the brief step ({})",
                        git::short(&h),
                        git::short(sealed)
                    ),
                    "show the person the sealed version, or seal a new version first",
                ));
            }
            files.insert(f.clone(), json!(h));
        }
        if a.of == "brief" && !l.state.progress.brief_files.is_empty() {
            let missing: Vec<&String> = l
                .state
                .progress
                .brief_files
                .keys()
                .filter(|p| p.starts_with("features/") && !a.files.contains(p))
                .collect();
            if !missing.is_empty() {
                out.say(format!(
                    "note: the approval leaves out {}, which the brief seals",
                    missing
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        if a.of == "brief" && l.state.progress.gaps_open() {
            out.say(format!(
                "note: the reading left {}: a new version of the brief still comes before its checks",
                crate::next::gaps_said(&l.state.progress.gaps)
            ));
        }
        let ev = new_event(
            id,
            "approval",
            &time::now_string(),
            obj(vec![
                ("who", json!(a.who)),
                ("of", json!(a.of)),
                ("version", json!(a.version)),
                ("files", Value::Object(files.clone())),
                ("where", json!(a.place)),
            ]),
        );
        // What a person approves is what they saw: the commit that was judged, and the question
        // that showed it to them.
        let mut ev = ev;
        if let Some((digest, snapshot_files)) = plan {
            if l.bp.split() {
                let plan = Blueprint::from_files(|file| match std::fs::read_to_string(l.project.path(file)) {
                    Ok(text) => Ok(Some(text)),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(error) => Err(format!("{file}: {error}")),
                }).map_err(Fail::usage)?;
                let zones = plan.map_or_else(Vec::new, |bp| bp.zones());
                let snapshot = zone_snapshot(&zones);
                let mut moves = zone_moves(l, a.who, &snapshot);
                let first = !l.entries.iter().any(|entry| entry.event().is_some_and(|event|
                    log::kind(event) == "approval" && event["of"] == "blueprint"
                        && event["files"].as_object().is_some_and(|files|
                            crate::project::approved_file(files, l.bp.config_path()).is_some())));
                let reason = super::closing::one_line("--why", a.why)?;
                for change in moves.iter_mut().filter(|change| change["move"] == "protected") {
                    if let Some(reason) = &reason {
                        change["reason"] = json!(reason);
                    } else if !first {
                        return Err(Fail::refuse("protection-reason",
                            format!("the plan raises {} to protected and needs a reason", str_of(change, "path")),
                            "record the reason with gdd approve blueprint --of blueprint --why <reason> and the usual approval arguments"));
                    }
                }
                for change in moves.iter_mut().filter(|change| change["rule"].is_string()) {
                    let why = reason.as_ref().ok_or_else(|| Fail::refuse("trust-reason",
                        format!("changing the trust rule {} needs the person's reason", str_of(change, "rule")),
                        "record their words with gdd approve blueprint --of blueprint --why <reason> and the usual approval arguments"))?;
                    change["why"] = json!(why);
                }
                let removes_protection = moves.iter().any(|change| {
                    change["move"] == "provisional" && change["path"].is_string()
                });
                if a.proof.is_some() || removes_protection {
                    let remedy = if removes_protection {
                        "record the measurement for removing protection with gdd approve blueprint --proof"
                    } else {
                        "give a measurement in --proof with its saved output, or omit --proof"
                    };
                    let proof = super::measuring::proof(&ctx.root, a.proof, remedy)?;
                    for change in &mut moves {
                        change["proof"] = proof.clone();
                    }
                    ev["proof"] = proof;
                }
                if !moves.is_empty() {
                    ev["zone_moves"] = json!(moves);
                }
                if l.project.approve_plan(&l.bp, a.files)?.as_ref().map(|(_, files)| files) != Some(&snapshot_files) {
                    return Err(Fail::refuse("file-moved", "the plan files changed during approval",
                        "show the person the current files and record their approval again"));
                }
                ev["approved_zones"] = json!(snapshot);
            }
            ev["plan"] = json!(digest);
        }
        if let Some(saw) = &judged {
            ev["head"] = json!(saw);
        }
        if let Some(question) = question {
            ev["ask"] = json!(question.line);
        }
        let seated = super::thresholds::use_seat(ctx, l, id, &mut ev, "yes")?;
        if seated && gate_plan.is_some() {
            return Err(Fail::refuse("needs-person", "the new gate needs the person's approval with the brief", way_on(l, id)));
        }
        if let Some((_, why)) = launched {
            if !seated {
                return Err(Fail::refuse("seat-scope", "the launch can only record an active seat's decision", way_on(l, id)));
            }
            ev["by"] = json!("layer");
            ev["why"] = json!(why);
            ev["ask"] = json!(a.ask);
        }
        let line = write(l, id, &ev)?;
        if ev["zone_moves"].is_array() {
            out.fact("zone_moves", ev["zone_moves"].clone());
        }
        if seated {
            out.say(format!("wrote the seat's yes to the {}, line {line}", a.of));
        } else {
            out.say(format!(
                "wrote the approval of {}, line {line}, with {} files as the person saw them",
                a.of, files.len()
            ));
        }
        for (f, h) in &files {
            out.say(format!("  {f} {}", h.as_str().unwrap_or("")));
        }
        // Whoever gave it, it is taken: the layer can't tell who typed. It says whom the zones name.
        let giving = str_of(&ev, "who");
        let giving_name = state::owner_name(giving);
        let zones = if a.of == "change" { l.state.progress.touched_zones() } else { &l.state.progress.zones };
        let named = l.bp.answering_zones(zones)
            .any(|zone| zone.owner_choices().iter().any(|who| state::owner_name(who) == giving_name));
        // It is written as it came, whoever gave it: the layer can't tell who typed. It counts
        // for the zones that name nobody, and the others wait for whom they name.
        let missing = approvals_missing(l, a.of, Some(giving)).filter(|_| matches!(a.of, "brief" | "change"));
        if let Some((said, fact)) = missing {
            if !seated && !named {
                out.say(format!("{} gave this approval, and no zone the change touches names them: it is written as it came, and covers none of those zones", a.who));
            }
            out.say(said);
            out.fact("approvals_missing", fact);
        }
        out.fact("line", line);
        out.fact("files", Value::Object(files));
        Ok(())
    }
}

pub struct Waiver<'a> {
    pub who: &'a str,
    pub check: &'a str,
    pub why: &'a str,
    pub backlog: Option<&'a str>,
    pub limit: Option<&'a str>,
    pub to: Option<i64>,
    /// Where the person gave it, when they say so (decision 213).
    pub place: Option<&'a str>,
    /// For `unjudged`, the commit of the main branch whose unjudged content it keeps (decision 212).
    pub at: Option<&'a str>,
}

/// What a decision that is a person's carries of them, who they are or their words: one line,
/// with no placeholder left in it. Without it the decision is refused.
fn theirs(flag: &str, value: &str, decision: &str, again: &str) -> R<String> {
    let line = super::closing::one_line(flag, Some(value)).map_err(|f| {
        Fail::refuse(
            "needs-person",
            format!(
                "{decision} is a person's decision, with who they are and their words: {}",
                f.lines.join(" ")
            ),
            format!("when the person asks for it, with their name and their words: {again}"),
        )
    })?;
    Ok(line.unwrap_or_default())
}

/// A waiver of a check of the blueprint uses the emergency provision for it: in a change that was
/// briefed and hasn't shipped, and only for a check the blueprint's `emergency` lets an urgent
/// change leave. What it may leave is set beforehand, never when the urgency comes. Returns the
/// blob of that blueprint, the one the person last approved, which the waiver keeps: what is
/// left is paid afterwards with the check as that blueprint has it.
fn check_emergency(ctx: &Ctx, l: &Loaded, id: &str, check: &str) -> R<(usize, String)> {
    let p = &l.state.progress;
    let out_of_order = if p.kind != Some(LogKind::Change) {
        Some("a log that sets up gates leaves none of them for afterwards")
    } else if p.brief_line.is_none() {
        Some("a gate is left for afterwards in a change that was briefed, and this one has no brief step")
    } else if p.shipped.is_some() {
        Some("the change already shipped: nothing more of it is left for afterwards")
    } else {
        None
    };
    if let Some(why) = out_of_order {
        return Err(Fail::refuse("out-of-order", why, way_on(l, id)));
    }
    let copy = l.project.blueprint().unwrap_or_else(|_| l.bp.clone());
    if !super::gating::leavable(ctx, &copy)?.iter().any(|c| c == check) {
        return Err(Fail::refuse(
            "not-leavable",
            format!(
                "the emergency provision cannot leave the gate {check} for afterwards: the blueprint's emergency.may_leave doesn't list it, in this copy and in the main branch. An urgent change leaves only the machine gates listed there, never the seal, the review or a person's approval"
            ),
            "what an urgent change may leave is set beforehand, in Prepare, with the person's yes (load gdd-prepare): until the blueprint lists it, on the main branch, the gate runs",
        ));
    }
    super::gating::approved_blueprint(ctx, &l.project, true)
}

pub fn waiver(ctx: &Ctx, id: &str, w: &Waiver) -> Out {
    run_change(ctx, id, "waiver", waiver_action(ctx, id, w, None))
}

pub(super) fn waiver_action<'a>(
    ctx: &'a Ctx, id: &'a str, w: &'a Waiver<'a>, launched: Option<&'a Loaded>,
) -> impl FnOnce(&mut Out) -> R<()> + 'a {
    move |out| {
        let bundle = w.limit.filter(|limit| limit.contains('='));
        if bundle.is_some() && (w.to.is_some() || w.check != "limits") {
            return Err(Fail::usage("use --gate limits --limit <cap>=<amount>,<cap>=<amount> without --to"));
        }
        if bundle.is_none() && w.limit.is_some() != w.to.is_some() {
            return Err(Fail::usage(
                "a waiver of a limit takes both --limit and --to",
            ));
        }
        if w.limit == Some("lines_per_change") || w.check == "lines_per_change" {
            return Err(Fail::usage(
                "lines_per_change only tells the reviewer the size. Continue without a waiver.",
            ));
        }
        if let Some(lim) = w.limit.filter(|_| bundle.is_none())
            && !crate::blueprint::CAP_KEYS.contains(&lim)
        {
            return Err(Fail::usage(format!(
                "--limit is a cap of the blueprint: {}",
                crate::blueprint::CAP_KEYS.join(", ")
            )));
        }
        if w.check == "review" && w.limit.is_none() {
            out.say("note: a reviewer's stop is never waived: it gets a fix and a new review");
        }
        // What nobody judged is kept for the commit the refusal named, and no other (decision 212).
        let keeps = w.limit.is_none() && w.check == crate::ship::UNJUDGED;
        if keeps != w.at.is_some() {
            return Err(Fail::usage(format!(
                "--at goes with --gate {0} alone, and a waiver of {0} names the commit its refusal named: --at <commit>",
                crate::ship::UNJUDGED
            )));
        }
        let at = match w.at {
            Some(at) => Some(git::commit_of(&ctx.root, at).ok_or(Fail::missing(at, format!("--at {at} names no commit here")))?),
            None => None,
        };
        let followup = format!("{id}-unjudged");
        let loaded;
        let l = if let Some(l) = launched { l } else { loaded = load(ctx, id)?; &loaded };
        let simple_cap = w.limit.is_some() && w.backlog.is_none() && log::agile(&l.entries);
        let backlog = w.backlog.or(keeps.then_some(followup.as_str()));
        if let Some(backlog) = backlog {
            check_id(backlog)?;
            if !state::product_id(backlog) {
                return Err(Fail::usage(format!("--backlog needs a product item id. {backlog} is reserved for the project")));
            }
        } else if !simple_cap {
            return Err(Fail::usage("a waiver needs --backlog <item>"));
        }
        // A waiver is the person's to give, never the agent's: who they are and their words.
        let limit = match (w.limit, w.to, &at) {
            (Some(cap), Some(to), _) => format!(" --limit {cap} --to {to}"),
            (Some(bundle), _, _) => format!(" --limit {bundle}"),
            (_, _, Some(at)) => format!(" --at {at}"),
            _ => String::new(),
        };
        let followup_flag = backlog.map(|item| format!(" --backlog {item}")).unwrap_or_default();
        let again = format!("gdd waiver {id} --who <person> --gate {} --why \"<their words>\"{followup_flag}{limit}", w.check);
        let theirs = |flag: &str, value: &str| theirs(flag, value, "a waiver", &again);
        let (who, why) = (theirs("--who", w.who)?, theirs("--why", w.why)?);
        let mut grants = Map::new();
        if let Some(bundle) = bundle {
            let bad = || Fail::usage("name each spent cap once as <cap>=<amount> and give it room for more work");
            for entry in bundle.split(',') {
                let (cap, amount) = entry.split_once('=').ok_or_else(bad)?;
                let amount: i64 = amount.parse().map_err(|_| bad())?;
                let spent = l.state.limits.lines.iter().filter(|line| line.key == cap && line.full && !line.tier);
                if spent.clone().count() == 0 || spent.into_iter().any(|line| (amount as f64) <= line.used)
                    || grants.insert(cap.into(), json!(amount)).is_some()
                {
                    return Err(bad());
                }
            }
            if l.state.limits.lines.iter().any(|line| line.full && !line.tier && !grants.contains_key(line.key)) {
                return Err(bad());
            }
        }
        if l.bp.counts_judged_rounds()
            && matches!(w.limit, Some("fix_rounds_per_gate" | "runs_before_review"))
        {
            return Err(Fail::refuse(
                "unknown-cap", "this plan counts judged rounds under rounds_per_change",
                format!("read the caps for {id}: gdd limits {id}"),
            ));
        }
        if w.limit.is_some() && super::thresholds::participated(l, &who) {
            return Err(Fail::refuse(
                "own-cap", format!("{who} took part in {id} and cannot raise the cap they spend"),
                format!("ask the person to decide, or seat an independent agent with gdd seat {id} --agent <agent> --who <person> --why <reason>"),
            ));
        }
        if w.limit.is_some() && crate::journal::disabled() {
            return Err(Fail::refuse("needs-journal", "a cap waiver needs the engine journal",
                format!("enable the journal and have the person or seated agent record it: {again}")));
        }
        let mut m = obj(vec![
            ("who", json!(who)),
            ("gate", json!(w.check)),
            ("why", json!(why)),
        ]);
        if let Some(backlog) = backlog {
            m.insert("backlog".into(), json!(backlog));
        }
        if let Some(place) = w.place {
            m.insert("where".into(), json!(place));
        }
        if let Some(at) = &at {
            m.insert("at".into(), json!(at));
        }
        if w.limit.is_some() {
            if let Some(a) = l.state.progress.open_ask().filter(|a| a.of == "waiver") {
                m.insert("ask".into(), json!(a.line));
            }
            if let (Some(lim), Some(to)) = (w.limit, w.to) {
                m.insert("limit".into(), json!(lim));
                m.insert("to".into(), json!(to));
            } else {
                m.insert("caps".into(), Value::Object(grants));
            }
        }
        let mut ev = new_event(id, "waiver", &time::now_string(), m);
        let seated = super::thresholds::use_seat(ctx, l, id, &mut ev, "waiver")?;
        if launched.is_some() {
            if !seated {
                return Err(Fail::refuse("seat-scope", "the launch can only record an active seat's decision", way_on(l, id)));
            }
            ev["by"] = json!("layer");
        }
        // A person keeps only what --done would let them keep at that commit (decision 212).
        if let Some(at) = &at {
            let (start, judged) = super::shipping::judged_commit(l).unwrap_or_default();
            let main = git::main_branch(&ctx.root);
            let review_open = l.state.progress.ship_without_review().is_some();
            if review_open && !super::shipping::landed_on_main(&ctx.root, &main, at) {
                return Err(Fail::refuse(
                    "out-of-order",
                    format!("{at} is not a landing commit on {main}'s own line"),
                    format!("the waiver names the commit gdd ship {id} --done named in its refusal"),
                ));
            }
            match crate::ship::went_in_at(&ctx.root, id, &main, &start, &judged, at, review_open) {
                Err(crate::ship::NotIn { code: "unjudged", at: Some(a), .. }) if &a == at => {}
                Err(crate::ship::NotIn { code: "unjudged", why, at: None }) => {
                    return Err(Fail::refuse(
                        "unjudged",
                        format!("{why}, and it wrote the layer's own logs or backlog, which nobody keeps"),
                        format!("Ask the person to undo it in {main}. {} Then ship again and record it with gdd ship {id} --done <where>.",
                            if git::parents(&ctx.root, at).len() > 1 { crate::ship::revert_merge(at) } else { format!("git revert {at}") }),
                    ));
                }
                Ok(_) => {
                    return Err(Fail::refuse(
                        "out-of-order",
                        format!("{id} went in at {} with nothing nobody judged: no waiver keeps anything there", git::short(at)),
                        format!("gdd ship {id} --done <where>"),
                    ));
                }
                Err(n) => {
                    return Err(Fail::refuse(
                        n.code,
                        n.why,
                        format!("the waiver names the commit gdd ship {id} --done named in its refusal"),
                    ));
                }
            }
        }
        // Setup has its own caps once the item or its work exists.
        let known_setup = log_kind(id) == LogKind::Setup
            && (!l.entries.is_empty() || super::brief::item_state(ctx, id).ok().flatten().is_some());
        if !known_setup {
            check_product_id(id)?;
        }
        let leaves = w.limit.is_none() && l.bp.check(w.check).is_some();
        // The decision that a change ships with no way to undo it written: red alone waits for it.
        let undoing = w.limit.is_none() && w.check == super::shipping::UNDOING;
        let color = l.state.progress.color_now().unwrap_or("not briefed yet");
        if undoing && color != "red" {
            return Err(Fail::refuse(
                "out-of-order",
                format!(
                    "{id} is {color}: only a red change waits for its way to undo it, or for a person's decision to ship with none"
                ),
                way_on(l, id),
            ));
        }
        let left_under = if leaves { Some(check_emergency(ctx, l, id, w.check)?) } else { None };
        if !leaves && w.limit.is_some() && l.state.progress.shipped.is_some() {
            return Err(Fail::refuse(
                "out-of-order",
                "the change already shipped: a limit is raised for work still to do, and it has none",
                way_on(l, id),
            ));
        }
        // A waiver pins the plan that defined what it leaves for afterwards.
        if let Some((approval, blob)) = left_under {
            ev["blueprint"] = json!(blob);
            ev["blueprint_approval"] = json!(approval);
        }
        // Given for the brief as it stands: a later version asks for it again.
        if undoing {
            let brief = format!("gdd/briefs/{id}.md");
            let held = l.state.progress.brief_files.get(&brief);
            ev["version"] = json!(l.state.progress.version);
            ev["files"] = held.map_or(Value::Null, |blob| json!({ brief: blob }));
        }
        // The log carries the decision even when the board lives elsewhere. Hold the row lock
        // through the append so another waiver cannot take credit for this follow-up.
        let root = &l.project.root;
        let mut board = if backlog.is_some() && l.project.path("gdd/backlog.md").is_file() {
            locked_backlog(root).ok()
        } else {
            None
        };
        let mut opened = false;
        if let (Some((file, text)), Some(backlog)) = (&mut board, backlog) {
            let item = backlog::Item {
                id: backlog.into(),
                what: super::items::waiver_what(id, &ev),
                color: l.state.progress.color.clone().unwrap_or_default(),
                state: "todo".into(),
                ..backlog::Item::default()
            };
            if let Ok(new) = backlog::add(text, &item) {
                match write_backlog(root, file, &new) {
                    Ok(()) => opened = true,
                    Err(_) => { let _ = write_backlog(root, file, text); }
                }
            }
        }
        ev["opened_backlog"] = json!(opened);
        let line = match write(l, id, &ev) {
            Ok(line) => line,
            Err(error) => {
                if opened && let Some((file, original)) = &mut board {
                    write_backlog(root, file, original)?;
                }
                return Err(error);
            }
        };
        drop(board);
        if w.limit.is_some() {
            out.journal.get_or_insert_with(|| json!({}))["cap_waiver"] = json!(id);
        }
        let decision = if seated { "seat's waiver" } else { "waiver" };
        out.say(format!("wrote the {decision}, line {line}"));
        if undoing {
            out.say(format!(
                "{who} decided {id} ships with no way to undo it written: on red that is a person's decision, never yours to propose"
            ));
        }
        if leaves {
            let opens = l.bp.emergency_who().unwrap_or_else(|| "the change's author".into());
            out.say(format!(
                "{who} left the gate {} for afterwards. Once {id} ships, it owes that gate until gdd gates {id} runs it on what shipped. The request to leave a gate comes from {opens}",
                w.check
            ));
        }
        if opened && let Some(backlog) = backlog {
            if undoing {
                out.say(format!("added {backlog} to the backlog, which keeps their decision in sight"));
            } else {
                out.say(format!("added {backlog} to the backlog, so the change goes through what it left afterwards"));
            }
        }
        out.fact("line", line);
        Ok(())
    }
}

/// A person lowers the color of one change. An agent only raises it, so who and why are theirs,
/// a line each, and it never goes under what the zones give: the floor its brief logged, and what
/// it touched so far. Its own color and what its last review found come down to it, and nothing
/// already done is undone.
pub fn lower(ctx: &Ctx, id: &str, to: &str, who: &str, why: &str) -> Out {
    run_change(ctx, id, "lower", |out| {
        if crate::color_rank(to).is_none() {
            return Err(Fail::usage(format!(
                "--to is a color: {}",
                crate::COLORS.join(", ")
            )));
        }
        let again = format!("gdd lower {id} --to {to} --who <person> --why \"<their words>\"");
        // Lowering is the person's to ask for, never the agent's to propose.
        let theirs = |flag: &str, value: &str| theirs(flag, value, "lowering a color", &again);
        let (who, why) = (theirs("--who", who)?, theirs("--why", why)?);
        let l = load(ctx, id)?;
        super::thresholds::check_own_decision(&l, id, &who)?;
        if l.state.progress.seat.as_ref().is_some_and(|(_, agent, _)| log::same_name(agent, &who)) {
            return Err(Fail::refuse("seat-scope", "only the person can lower a change's color", again));
        }
        let p = &l.state.progress;
        let in_prepare = "a zone's color changes in the blueprint, in Prepare, with the person's yes (load gdd-prepare)";
        p.allows_lower(to).map_err(|(code, said)| {
            let way = match code {
                "not-lower" => format!(
                    "gdd lower only lowers. A color rises with its brief: gdd brief {id} <files> --color <color> --why \"<what raised it>\" --paths <path>..."
                ),
                "under-floor" => format!(
                    "{in_prepare}; once it has, brief the change again, which logs what its zones give now (gdd brief {id} <files> --paths <path>...), then {again}"
                ),
                // The question that waits is answered first, with its own command.
                "needs-person" => format!(
                    "answer the question that waits first: {}; or, when they answered it with other words, gdd answer {id} \"<their words>\". Then {again}",
                    way_on(&l, id)
                ),
                _ => way_on(&l, id),
            };
            Fail::refuse(code, said, way)
        })?;
        // What the zones give what the change itself touched so far: from where its branch left
        // <start>, so what the main branch brought to the seal isn't its own, without the
        // orchestrator's bookkeeping and without what its branch holds as the main branch does,
        // which it took in from there. Before it has a head, the paths of its brief.
        let (paths, on) = match (&p.start, &l.state.git.head) {
            (Some(start), Some(head)) => {
                let main = git::branch_ref(&git::main_branch(&ctx.root));
                let as_main = |path: &str| {
                    git::blob_at(&ctx.root, head, path) == git::blob_at(&ctx.root, &main, path)
                };
                let mut touched = touched(ctx, start, head)?;
                touched.retain(|path| !crate::judged::is_bookkeeping(path) && !as_main(path));
                (touched, "what it touched")
            }
            _ => (p.paths.clone(), "the paths of its brief"),
        };
        let zones = color::color_of_at(&ctx.root, &l.bp, &paths, None, None, "", p.start.as_deref())
            .map_err(|e| Fail::missing("the zones of its paths", e))?;
        if crate::color_rank(to) < crate::color_rank(&zones.floor) {
            let mut there: Vec<String> = zones.zones.keys().map(|z| format!("zone {z}")).collect();
            if !zones.uncovered.is_empty() {
                there.push(format!("no zone covers {}", zones.uncovered.join(", ")));
            }
            return Err(Fail::refuse(
                "under-floor",
                format!(
                    "{to} is under what the zones give {id}: {} on {on} ({})",
                    zones.floor,
                    there.join(", ")
                ),
                format!("{in_prepare}; once it has: {again}"),
            ));
        }
        if super::brief::provisional_colors(ctx, &l.bp).iter().any(|c| c == to) {
            return Err(Fail::refuse(
                "provisional",
                super::brief::provisional_said(to),
                format!(
                    "{}; once they approve it and it is on the main branch: {again}",
                    super::brief::provisional_way(to)
                ),
            ));
        }
        let (own, from) = (
            p.color.clone().unwrap_or_default(),
            p.color_now().unwrap_or_default().to_string(),
        );
        let floor = crate::higher(&zones.floor, p.floor.as_deref().unwrap_or("green"));
        let ev = new_event(
            id,
            "lower",
            &time::now_string(),
            obj(vec![
                ("who", json!(who)),
                ("why", json!(why)),
                ("from", json!(from)),
                ("to", json!(to)),
                ("floor", json!(floor)),
            ]),
        );
        let line = write(&l, id, &ev)?;
        // Above its own color, only what the review found came down: it still goes back to Brief.
        out.say(if crate::color_rank(to) > crate::color_rank(&own) {
            format!(
                "wrote their lowering, line {line}: what its review found is {to} from here on, and was {from}. {id} is still {own}, so it goes back to Brief at {to}"
            )
        } else {
            format!(
                "wrote their lowering, line {line}: {id} is {to} from here on, and was {from}. Nothing already done is undone"
            )
        });
        out.fact("line", line);
        out.fact("to", to);
        out.fact("from", from);
        Ok(())
    })
}

#[allow(clippy::too_many_arguments)]
pub fn correct(
    ctx: &Ctx,
    id: &str,
    line: usize,
    what: Option<&str>,
    void: bool,
    who: Option<&str>,
    why: Option<&str>,
    undo: Option<&str>,
) -> Out {
    run_change(ctx, id, "correct", |out| {
        let l = load(ctx, id)?;
        if !l.entries.iter().any(|e| e.line == line) {
            return Err(Fail::usage(format!(
                "gdd/log/{id}.jsonl has no line {line}"
            )));
        }
        let mut m = obj(vec![("line", json!(line)), ("what", json!(what))]);
        if let Some(undo) = super::closing::one_line("--undo", undo)? {
            l.project.require_change_approval(id, &l.state.progress)?;
            if !super::shipping::needs_undo_amendment(&l) || l.state.progress.brief_line != Some(line) {
                return Err(Fail::refuse(
                    "undoing-form",
                    "an undo amendment belongs to the current brief event of an open red change without a brief file or undo instructions",
                    way_on(&l, id),
                ));
            }
            m.insert("what".into(), json!(format!("Undo: {undo}")));
            m.insert("undoing".into(), json!({"undo": undo}));
        }
        if void {
            // Nothing that judged a change stops counting once it shipped. A verdict written
            // wrong is the exception: voiding it leaves the change in use, waiting for the right one.
            let target = l
                .entries
                .iter()
                .find(|e| e.line == line)
                .and_then(|e| e.event());
            let is_close = target.is_some_and(|v| log::kind(v) == "close");
            if l.state.progress.shipped.is_some() && !is_close {
                return Err(Fail::refuse(
                    "out-of-order",
                    format!("{id} shipped: no line that judged it is voided now"),
                    format!(
                        "say what was wrong without --void, which changes nothing of what counted: gdd correct {id} --line {line} \"<what was wrong>\""
                    ),
                ));
            }
            // A line that sent the change back is never voided: that would waive it. Nor is one
            // that holds the color above its floor, or a person's lowering of it.
            if let Some(why) = target.and_then(|t| log::never_voided_in(&l.entries, line, t)) {
                return Err(Fail::refuse(
                    "never-voided",
                    format!("line {line} is never voided: {why}"),
                    way_on(&l, id),
                ));
            }
            let again = format!("gdd correct {id} --line {line} --void --who \"<name>\" --why \"<their words>\"");
            let who = theirs("--who", who.unwrap_or_default(), "voiding a line", &again)?;
            let why = theirs("--why", why.unwrap_or_default(), "voiding a line", &again)?;
            super::thresholds::check_own_decision(&l, id, &who)?;
            if what.is_none() {
                m.insert("what".into(), json!(why));
            }
            m.insert("void".into(), json!(true));
            m.insert("who".into(), json!(who));
            m.insert("why".into(), json!(why));
        }
        let ev = new_event(id, "correction", &time::now_string(), m);
        let n = write(&l, id, &ev).map_err(|fail| {
            if fail.reason == "bad-shape" {
                Fail::refuse(
                    "bad-shape",
                    fail.why.to_string(),
                    format!("gdd verify {id}: it shows the log as it is, line by line"),
                )
            } else {
                fail
            }
        })?;
        out.say(format!(
            "wrote a correction of line {line}, line {n}{}; no line was rewritten",
            if void {
                ", which takes it out of the change's state. What it used still counts against the caps"
            } else {
                ""
            }
        ));
        out.fact("line", n);
        Ok(())
    })
}
