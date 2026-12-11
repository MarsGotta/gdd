//! Follow the change's next command until the layer needs a decision or cannot make progress.

use super::*;
use std::io::Write;

pub const AUTOMATION: &str = "GDD_AUTOMATION";

pub fn automation_refusal(command: &str) -> Fail {
    Fail::refuse(
        "automation-guard",
        format!("the automated process cannot run gdd {command}"),
        "show the person what needs deciding and have them record it outside the automated run",
    )
}

pub fn automation_guard(ctx: &Ctx, id: Option<&str>, command: &str) -> R<()> {
    if id.is_some_and(|id| !crate::valid_id(id)) {
        return Ok(());
    }
    let active = crate::runs::automation_active(&ctx.root, id.filter(|id| *id != "blueprint"))
        .map_err(|e| Fail::refuse(
            "automation-guard",
            format!("cannot check the automated run lock: {e}"),
            "check access to the private runs folder and retry",
        ))?;
    if let Some(id) = active {
        return Err(Fail::refuse(
            "automation-guard",
            format!("gdd {command} needs the person's decision while an automated run holds the lock for {id}"),
            "wait for the automated run to finish, then have the person record their decision",
        ));
    }
    Ok(())
}

pub fn begin_automation(ctx: &Ctx, id: &str) -> R<crate::runs::AutomationLock> {
    check_id(id)?;
    crate::runs::lock_automation(&ctx.root, id).map_err(|e| Fail::refuse(
        "automation-guard",
        format!("cannot take the automated run lock for {id}: {e}"),
        "wait for any running command for this change to finish, or check access to the private runs folder, then retry",
    ))
}

pub(super) fn waiting_event(what: &str, answer: &str) -> Value {
    json!({"event": "waiting", "for": "person", "what": what, "answer": answer})
}

pub(super) fn ask_command(id: &str, of: &str, what: &str) -> String {
    format!("gdd ask {id} --of {of} {}", gates::quote(what))
}

pub(super) fn tool_waiting(id: &str, role: &str) -> Value {
    let what = format!("The tool for {role} reported it was unavailable on three consecutive launches. Decide when to retry.");
    let mut event = waiting_event(&what, &format!("gdd answer {id} \"<their words>\""));
    event["ask"] = json!(ask_command(id, "decision", &what));
    event
}

/// The same pending decision is read by the loop and the waiting overview.
pub(super) fn pending(l: &Loaded, id: &str) -> R<Option<Value>> {
    if let Some(draft) = judging::pending_draft(l, id)? {
        return Ok(Some(draft));
    }
    let n = &l.state.next;
    let p = &l.state.progress;
    let person = n.blocked.as_deref() == Some("needs-person")
        || n.blocked.as_deref() == Some("cap-spent") && !p.limit_deferred
        || n.command.starts_with(&format!("gdd ask {id} "))
        || n.step == "in-use"
            && matches!(l.state.standing, Some(crate::closing::Standing::Waiting(_)));
    if !person {
        if let Some(event) = judging::unasked_decision(l, id) {
            return Ok(Some(event));
        }
        if let Some(event) = judging::pending_question(l, id)? {
            return Ok(Some(event));
        }
        let role = n.step.as_str();
        return Ok((matches!(role, "checks" | "build" | "reading" | "review")
            && crate::journal::tool_outages(&l.project.journal_path(id), role) >= 3)
            .then(|| tool_waiting(id, role)));
    }
    let version = p.version.unwrap_or(1);
    if n.step == "in-use" {
        let goal = p.goal.as_ref().and_then(|g| g["id"].as_str()).unwrap_or(id);
        return Ok(Some(waiting_event(
            &n.say,
            &crate::closing::verdict_command(goal),
        )));
    }
    let ask = p.open_ask().filter(|_| n.step == "wait");
    let words = launch::split(&n.command).unwrap_or_default();
    let of = ask
        .map(|a| a.of.as_str())
        .or_else(|| words.get(4).map(String::as_str))
        .unwrap_or("decision");
    let what = ask.map_or(n.say.as_str(), |a| a.what.as_str());
    let yes = format!("gdd answer {id} \"<their words>\"");
    let irreversible = of == "decision"
        && (what.contains("can't be undone") || n.command.contains("can't be undone"))
        && shipping::no_way_back(l, id).is_some();
    let answer = match of {
        "change" if ask.is_none() => format!(
            "gdd approve {id} --of change --version {version} --ask <line from gdd ask> --who <person> --where \"<where they approved>\""
        ),
        "waiver"
            if n.blocked.as_deref() == Some("cap-spent") || ask.is_some_and(|a| a.spent_limit) =>
        {
            if l.state.limits.agile {
                crate::next::continue_at_limit(id, "<cap>=<agreed amount>[,<cap>=<agreed amount>]")
            } else {
                format!("gdd waiver {id} --who <person> --gate <cap> --why \"<their words>\" --backlog <item> --limit <cap> --to <agreed amount>")
            }
        }
        "waiver" => format!(
            "gdd waiver {id} --who <person> --gate <gate> --why \"<their words>\" --backlog <item>"
        ),
        "decision" if irreversible => format!(
            "gdd waiver {id} --who <person> --gate undoing-it --why \"<their words>\" --backlog <item>"
        ),
        "parts" => format!("{yes} --part <id>"),
        "decision" | "stop" | "levels" | "context" => yes.clone(),
        _ => crate::next::follow_up(id, of, version, ask.map_or(0, |a| a.line)),
    };
    let mut event = waiting_event(what, &answer);
    if ask.is_none() {
        event["ask"] = json!(n.command);
    }
    if irreversible || matches!(of, "waiver" | "parts") {
        event["decline"] = json!(yes);
    }
    attach_cap_minutes(l, &mut event);
    Ok(Some(event))
}

pub fn stopped_event(why: &str, instead: &str) -> Value {
    json!({"event": "stopped", "why": why, "instead": instead})
}

pub fn stopped_from(out: &Out, why: &str, instead: &str) -> Value {
    let fact = |key| out.facts.get(key).and_then(Value::as_str);
    stopped_event(
        fact("why").unwrap_or(why),
        fact("instead").unwrap_or(instead),
    )
}

/// What a step that takes minutes says as it starts, on both streams (decision 343): the skill's own line
/// about waiting long went unread, and an orchestrator looked at such a step every second.
const TAKES_MINUTES: &str = "this step takes minutes: wait for it once at your tool's longest wait, and again only if that wait ends first; each look costs a full turn";

/// A role, a judgment, the gates and the draft of a brief take minutes; a seal or a ship takes seconds.
fn takes_minutes(words: &[String]) -> bool {
    matches!(words.get(1).map(String::as_str), Some("launch" | "judge" | "gates" | "brief"))
}

/// Parse only commands that can be run from next. No shell is involved, and no placeholder
/// or second change id can become an argument of a step.
fn runnable<'a>(
    ctx: &'a Ctx,
    id: &'a str,
    l: &'a Loaded,
    words: &'a [String],
) -> Option<impl FnOnce() -> Out + 'a> {
    let [gdd, command, target, args @ ..] = words else {
        return None;
    };
    if gdd != "gdd" || target != id {
        return None;
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let action: Box<dyn FnOnce() -> Out> = match (command.as_str(), args.as_slice()) {
        ("brief", []) => Box::new(move || judging::draft_brief(ctx, l, id)),
        ("ship", ["--merge"]) => Box::new(move || ship_merge(ctx, id)),
        ("gates", []) => Box::new(move || gates_cmd(ctx, id, None, None, false, false)),
        ("seal", ["--merge-main"]) => Box::new(move || seal_cmd(ctx, id, &[], true)),
        ("seal", files)
            if !files.is_empty()
                && files
                    .iter()
                    .all(|f| !f.starts_with(['-', '<']) && !f.ends_with(';')) =>
        {
            Box::new(move || seal_cmd(ctx, id, &words[3..], false))
        }
        ("judge", [kind]) if judging::KINDS.contains(kind) => {
            let kind = *kind;
            Box::new(move || judge_cmd(ctx, id, kind, None, None))
        }
        ("judge", ["clash", "--with", other]) if crate::valid_id(other) => {
            let other = *other;
            Box::new(move || judge_cmd(ctx, id, "clash", Some(other), None))
        }
        ("launch", [role, flags @ ..]) => {
            let mut a = LaunchArgs {
                run: false,
                command: None,
                fresh: None,
                level: None,
                start_wait: Duration::from_secs(60),
                timeout: None,
                adapter: None,
                part: None,
                limit_wait: Duration::from_secs(5 * 3600),
            };
            let mut flags = flags;
            while let Some((flag, rest)) = flags.split_first() {
                flags = match (*flag, rest) {
                    ("--run", _) => {
                        a.run = true;
                        rest
                    }
                    ("--level", [level, more @ ..]) => {
                        a.level = Some((*level).into());
                        more
                    }
                    ("--env", [env, more @ ..]) if ctx.env.as_deref() == Some(*env) => more,
                    ("--fresh", ["--why", why, more @ ..]) => {
                        a.start_fresh(*why);
                        more
                    }
                    _ => return None,
                };
            }
            if !a.run {
                return None;
            }
            let role = *role;
            Box::new(move || launch_cmd(ctx, id, role, &a))
        }
        _ => return None,
    };
    Some(action)
}

fn emit(mut stream: impl Write, event: Value) -> std::io::Result<()> {
    writeln!(stream, "{event}")?;
    stream.flush()
}

fn attach_cap_minutes(l: &Loaded, event: &mut Value) {
    if let Some(minutes) = super::counting::cap_minutes(l) {
        event["step_minutes"] = json!(minutes);
    }
}

fn say_cap_minutes(event: &Value) {
    if let Some(minutes) = event.get("step_minutes") {
        eprintln!("{}", super::counting::minutes_line(minutes));
    }
}

fn emit_waiting(stream: impl Write, event: Value) -> std::io::Result<i32> {
    eprintln!(
        "waiting for the person: {}\nanswer: {}",
        str_of(&event, "what"),
        str_of(&event, "answer")
    );
    for (key, label) in [("ask", "record the question"), ("decline", "decline"), ("correct", "correct")] {
        if let Some(command) = event[key].as_str() {
            eprintln!("{label}: {command}");
        }
    }
    say_cap_minutes(&event);
    emit(stream, event)?;
    Ok(0)
}

pub fn run_cmd(
    ctx: &Ctx,
    id: &str,
    max_steps: usize,
    mut stream: impl Write,
    receipt: &mut Out,
) -> std::io::Result<i32> {
    let mut remaining = max_steps;
    let parts = load(ctx, id).ok().and_then(|l| judging::agreed_parts(&l).map(<[String]>::to_vec));
    let Some(parts) = parts else {
        return run_one(ctx, id, &mut remaining, max_steps, false, stream, receipt);
    };
    let child = Ctx { branch: None, head: None, ..ctx.clone() };
    for part in &parts {
        // Finish each earlier merge before starting work on the next part.
        eprint!("{}", finish_run_ship(ctx, receipt));
        let part_ctx = if part == id { ctx } else { &child };
        let _lock = if part == id {
            None
        } else {
            match begin_automation(ctx, part) {
                Ok(lock) => Some(lock),
                Err(fail) => {
                    let out = Out::new("run").with_fail(fail);
                    eprint!("{}", out.render_human());
                    emit(&mut stream, stopped_from(&out, "could not lock the agreed part", &format!("gdd run {id}")))?;
                    return Ok(out.code);
                }
            }
        };
        let code = run_one(part_ctx, part, &mut remaining, max_steps, true, &mut stream, receipt)?;
        if code != 0 || !load(part_ctx, part).is_ok_and(|l| l.state.progress.shipped.is_some()) {
            return Ok(code);
        }
    }
    let last = parts.last().expect("the agreed parts are nonempty");
    let last_ctx = if last == id { ctx } else { &child };
    run_one(last_ctx, last, &mut remaining, max_steps, false, stream, receipt)
}

pub fn finish_run_ship(ctx: &Ctx, receipt: &mut Out) -> String {
    let mut ship = Out::new("ship");
    ship.commit_log = receipt.commit_log.take();
    finish(ctx, &mut ship);
    ship.render_human()
}

fn run_one(
    ctx: &Ctx, id: &str, remaining: &mut usize, max_steps: usize, part: bool,
    mut stream: impl Write, receipt: &mut Out,
) -> std::io::Result<i32> {
    let mut last_warning = None;
    let mut showed_cap = false;
    loop {
        let read = || -> R<_> {
            crate::journal::check_path(&ctx.root, Some(id))?;
            let l = next::load_next(ctx, id)?;
            l.project.require_change_approval(id, &l.state.progress)?;
            if l.state.progress.shipped.is_none() {
                brief::goals_answered(&l.project.read_log("blueprint"))?;
            }
            let correction = (l.state.next.step == "ask").then(|| judging::brief_correction(&l, id)).flatten();
            let waiting = if correction.is_some() { None } else { pending(&l, id)? };
            let mut next = correction.unwrap_or_else(|| next::for_run(ctx, &l, id));
            if next.step == "ship" && next.blocked.is_none() && !l.state.git.has_remote && ctx.head.is_none() {
                if l.state.git.behind(id).is_none() {
                    next.command = format!("gdd ship {id} --merge");
                } else if !l.state.progress.checks_on_branch() && l.state.progress.start.is_some() {
                    next.step = "seal".into();
                    next.command = format!("gdd seal {id} --merge-main");
                }
            }
            Ok((l, waiting, next))
        };
        let (l, waiting, n) = match read() {
            Ok(read) => read,
            Err(f) => {
                let out = Out::new("next").with_fail(f);
                eprint!("{}", out.render_human());
                emit(
                    &mut stream,
                    stopped_from(&out, "could not read next", &format!("gdd next {id}")),
                )?;
                return Ok(out.code);
            }
        };
        if part && l.state.progress.shipped.is_some() {
            return Ok(0);
        }
        if l.state.progress.shipped.is_none()
            && let Some(warning) = &l.state.limits.repetition_notice
            && last_warning.as_ref() != Some(warning)
        {
            eprintln!("warning: {warning}");
            emit(&mut stream, json!({"event": "warning", "repeats": warning}))?;
            last_warning = Some(warning.clone());
        }
        if let Some(event) = waiting {
            if *remaining > 0 && let Some((of, text)) = approval_question(&l, id) {
                return ask_approval(ctx, &l, id, of, &text, &mut stream);
            }
            return emit_waiting(&mut stream, event);
        }
        let words = launch::split(&n.command).unwrap_or_default();
        let action = n
            .blocked
            .is_none()
            .then(|| runnable(ctx, id, &l, &words))
            .flatten();
        let Some(action) = action else {
            let instead = if n.command.is_empty() {
                format!("gdd next {id}")
            } else {
                n.command
            };
            eprintln!("{}\ninstead: {instead}", n.say);
            let mut event = stopped_event(&n.say, &instead);
            attach_cap_minutes(&l, &mut event);
            say_cap_minutes(&event);
            emit(&mut stream, event)?;
            return Ok(i32::from(n.blocked.is_some()));
        };
        if *remaining == 0 {
            let why = format!("reached the run limit of {max_steps} steps");
            eprintln!("{why}\ninstead: {}", n.command);
            let mut event = stopped_event(&why, &n.command);
            attach_cap_minutes(&l, &mut event);
            say_cap_minutes(&event);
            emit(&mut stream, event)?;
            return Ok(0);
        }
        if !showed_cap && l.state.limits.spent {
            let mut event = json!({"event": "warning", "id": id});
            attach_cap_minutes(&l, &mut event);
            say_cap_minutes(&event);
            emit(&mut stream, event)?;
            showed_cap = true;
        }
        let mut doing = json!({"event": "doing", "id": id, "step": n.step, "command": n.command});
        if takes_minutes(&words) {
            eprintln!("{TAKES_MINUTES}");
            doing["wait"] = json!(TAKES_MINUTES);
        }
        emit(&mut stream, doing)?;
        *remaining -= 1;
        let started = std::time::Instant::now();
        let mut out = action();
        let args = crate::journal::sanitize(&words[2..], &["--why"]);
        if let Err(fail) = crate::journal::record(
            &ctx.root,
            Some(id),
            &words[1],
            &args,
            started.elapsed().as_millis(),
            &out,
        ) && out.refused.as_deref() != Some("unsafe-path") {
            out = out.with_fail(fail);
        }
        if out.commit_log.is_some() {
            receipt.commit_log = out.commit_log.take();
        }
        eprint!("{}", out.render_human());
        // The layer waited for a tool's usage limit: the next launch resumes the session (decision 375).
        if let Some(paused) = out.facts.get("paused") {
            emit(&mut stream, json!({"event": "paused", "id": id, "step": n.step, "pause": paused}))?;
            continue;
        }
        let line = written_line(&out, l.entries.len(), || l.project.read_log(id).len());
        if let Some(line) = line {
            emit(
                &mut stream,
                json!({"event": "done", "id": id, "step": n.step, "line": line}),
            )?;
        }
        // An ordinary failing gate wrote its result and named the next round.
        if out.refused.is_some() || line.is_none() {
            if let Some(event) = out.facts.remove("waiting") {
                return emit_waiting(&mut stream, event);
            }
            emit(&mut stream, blocked_step(&out, &n.step, id, line.is_none()))?;
            return Ok(out.code.max(1));
        }
    }
}

fn approval_question(l: &Loaded, id: &str) -> Option<(&'static str, String)> {
    if l.state.next.step != "ask" {
        return None;
    }
    if l.state.next.command.starts_with(&format!("gdd ask {id} --of brief ")) {
        let files = l.state.progress.brief_files.keys().cloned().collect::<Vec<_>>().join(", ");
        let read = if files.is_empty() { String::new() } else { format!(" Read {files} on gdd-seal/{id}.") };
        Some(("brief", format!("Do you approve the brief for {id}?{read}")))
    } else if l.state.progress.drafted && l.state.next.command.starts_with(&format!("gdd ask {id} --of change ")) {
        Some(("change", format!("Do you approve the reviewed change {id}? {}", l.state.next.say)))
    } else {
        None
    }
}

fn ask_approval(
    ctx: &Ctx, l: &Loaded, id: &str, of: &str, what: &str, mut stream: impl Write,
) -> std::io::Result<i32> {
    let dir = tempfile::tempdir()?;
    let message = dir.path().join("approval.txt");
    let mut lines = brief::approval_lines(l, id).unwrap_or_default();
    lines.push(what.into());
    std::fs::write(&message, lines.join("\n"))?;
    let what = what.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut answer = events::ask(ctx, id, of, &what, Some(&message.to_string_lossy()));
    if let Err(fail) = crate::journal::record(&ctx.root, Some(id), "ask", &[id.into(), "--of".into(), of.into()], 0, &answer)
        && answer.refused.as_deref() != Some("unsafe-path")
    {
        answer = answer.with_fail(fail);
    }
    if answer.code != 0 {
        eprint!("{}", answer.render_human());
        emit(&mut stream, stopped_from(&answer, "could not record the approval question", &format!("gdd next {id}")))?;
        return Ok(answer.code);
    }
    let line = answer.facts["line"].as_u64().unwrap_or_default() as usize;
    let mut reply = crate::next::follow_up(id, of, l.state.progress.version.unwrap_or(1), line);
    if of == "brief" {
        let files: Vec<_> = l.state.progress.brief_files.keys().cloned()
            .chain(l.state.progress.gate_plan().map(|(file, _)| file.to_owned())).collect();
        reply = reply.replace("<files>", &gates::quote_words(&files));
    }
    let mut event = waiting_event(&lines.join("\n"), &reply);
    if of == "brief" {
        event["correct"] = json!(format!("gdd answer {id} \"<their correction>\""));
    }
    emit_waiting(stream, event)
}

fn written_line(out: &Out, before: usize, actual: impl FnOnce() -> usize) -> Option<usize> {
    let line = out.facts.get("line")?.as_u64()? as usize;
    (line > before && actual() >= line).then_some(line)
}

fn blocked_step(out: &Out, step: &str, id: &str, missing: bool) -> Value {
    let why = if missing {
        let detail = out
            .facts
            .get("why")
            .and_then(Value::as_str)
            .map_or(String::new(), |why| format!(": {why}"));
        format!("{step} wrote no new line to the change's log{detail}")
    } else {
        out.facts
            .get("why")
            .and_then(Value::as_str)
            .unwrap_or("the step refused")
            .into()
    };
    let resume = format!("gdd next {id}");
    let instead = out
        .facts
        .get("instead")
        .and_then(Value::as_str)
        .unwrap_or(&resume);
    eprintln!("{why}\ninstead: {instead}");
    stopped_event(&why, instead)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_success_without_its_own_new_log_line_stops_even_if_another_command_wrote() {
        let mut out = Out::new("seal");
        assert_eq!(written_line(&out, 2, || 3), None);
        out.fact("line", 2);
        assert_eq!(written_line(&out, 2, || 3), None);
        out.fact("line", 3);
        assert_eq!(written_line(&out, 2, || 2), None);
        let event = blocked_step(&out, "seal", "coupon", true);
        assert_eq!(event["why"], "seal wrote no new line to the change's log");
        assert_eq!(event["instead"], "gdd next coupon");
    }
}
