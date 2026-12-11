//! What comes next: for one change, and for the project.

use super::*;

/// Existing stops and approvals keep their own remedies. Only replace an otherwise live step.
fn stop_repeating(state: &mut State, entries: &[Entry], repeated: Option<(Value, String)>) {
    if state.next.blocked.is_some() || state.next.step == "done" {
        return;
    }
    if let Some((attempt, reason)) = repeated
        && attempt == crate::journal::attempt(&state.next.step, &state.git, entries)
    {
        let question = "<what is blocked in the product>. Shall I <proposed fix for the cause in the last refusal> before trying again?";
        let remedy = if reason == "vague-stop" {
            "The checks role must name the blocked scenario by @id or the file it needs."
        } else {
            "Use the last refusal to explain what must change and propose one fix."
        };
        state.next = state::Next {
            step: "ask".into(),
            say: format!(
                "The {} step was refused twice ({reason}). {remedy} Wait for the person's answer.",
                state.next.step
            ),
            command: format!("gdd ask {} --of decision \"{question}\"", state.id),
            blocked: Some("needs-person".into()),
        };
    }
}

pub(super) fn load_next(ctx: &Ctx, id: &str) -> R<Loaded> {
    let mut l = load(ctx, id)?;
    // An item a person dropped names no brief, whoever asks for it by its id.
    let p = &l.state.progress;
    if (p.briefs == 0 || p.brief_stopped.is_some())
        && let Some(why) = super::items::dropped(ctx, id)
    {
        let (say, command) = super::items::dropped_said(id, &why);
        l.state.next = state::Next { step: "dropped".into(), say, command, blocked: None };
        return Ok(l);
    }
    // The gate it waited for was dropped: whatever step it was at, its brief comes first again.
    if let Some(back) = brief::dropped_wait(ctx, &l, id) {
        l.state.next = back;
        return Ok(l);
    }
    // While the project's gates are set up, one change of the product goes alongside them.
    if l.state.next.step == "brief"
        && l.bp.gate_key() == "checks"
        && log_kind(id) == LogKind::Change
        && brief::standing_pending(ctx)?
        && !super::alongside::is_open(&l.state.progress)
        && let Some(other) = super::alongside::open_changes(ctx, Some(id)).first()
    {
        l.state.next = state::Next {
            step: "wait".into(),
            blocked: Some("project-gates".into()),
            say: format!(
                "while the project's gates are set up, one change of the product goes alongside them, and {} is that one: {id} starts once they hold",
                other.id
            ),
            command: "gdd next standing-checks".into(),
        };
        return Ok(l);
    }
    if l.state.next.step == "gates"
        && let Some(hold) = brief::standing_hold(ctx, &l, id)?
    {
        l.state.next = hold;
        return Ok(l);
    }
    if l.state.next.step == "brief"
        && let Some(wait) = super::alongside::no_room(ctx, &l.bp, id, &l.state.progress)
    {
        l.state.next = wait;
        return Ok(l);
    }
    // A step that seals, builds, judges or ships needs a git that can write.
    if ["brief", "checks", "build", "gates", "ship"].contains(&l.state.next.step.as_str())
        && git_writes(ctx).is_err()
    {
        l.state.next = state::Next {
            step: "stopped".into(),
            say: format!(
                "{CANNOT_WRITE}: work where git can write (its .git folder, and its refs), then ask again"
            ),
            command: format!("gdd next {id}"),
            blocked: Some("cannot".into()),
        };
    } else if ["brief", "checks", "build", "ship"].contains(&l.state.next.step.as_str())
        && git_commits(ctx).is_err()
    {
        // The same for a step that ends in a commit: of the layer's, or of the role it launches.
        l.state.next = state::Next {
            step: "stopped".into(),
            say: format!("{NO_AUTHOR}: {SET_AUTHOR}"),
            command: format!("gdd next {id}"),
            blocked: Some("cannot".into()),
        };
    }
    if l.state.next.step == "checks" && l.state.next.blocked.is_none()
        && let Err(fail) = super::events::require_before_checks(&l, id, super::reports::needs_gate_at_launch(ctx, &l)?)
    {
        l.state.next = state::Next {
            step: if fail.reason == "before-checks-new-version" { "brief" } else { "ask" }.into(),
            say: fail.why.into(),
            command: fail.instead.map(String::from).unwrap_or_default(),
            blocked: Some(fail.reason),
        };
    }
    stop_repeating(
        &mut l.state,
        &l.entries,
        crate::journal::repeated_refusal(&l.project.journal_path(id)),
    );
    // Where nothing is left for a reviewer to judge, the same command launches nobody.
    if let Some(Ok(_)) = super::layer_review::judged(ctx, &l) {
        l.state.next.say = "nothing of it is left for a reviewer to judge: this writes the review step itself, and launches nobody".into();
    }
    // On red, the ship waits for the way to undo it: the brief needs it, and the agent writes it.
    // Whether it ships with none is never a question the agent asks.
    if l.state.next.step == "ship"
        && let Some(why) = shipping::no_way_back(&l, id)
    {
        let way = shipping::way_back_or_decision(&l, id);
        // Its brief says there is no way back: the ship waits for the person, who is asked.
        l.state.next = if let Some(command) = shipping::undo_amendment_command(&l, id) {
            state::Next {
                step: "undo".into(),
                say: format!("{why}: {way}"),
                command,
                blocked: None,
            }
        } else if l.state.progress.undoing.is_some() {
            state::Next {
                step: "ask".into(),
                say: format!("{why}: {way}"),
                command: format!("gdd ask {id} --of decision \"<what its brief says can't be undone. Does it ship knowing that?>\""),
                blocked: Some("needs-person".into()),
            }
        } else {
            state::Next {
                step: "brief".into(),
                say: format!("{why}: {way}"),
                command: format!("gdd brief {id} <files>"),
                blocked: None,
            }
        };
    }
    if l.state.next.step == "review" && review_sent_back(&ctx.root, id).is_some() {
        l.state.next.say = format!(
            "the layer sent the reviewer's report back. The launch will resume that reviewer by default. To start clean, use gdd launch {id} review --fresh --why \"<reason>\""
        );
    }
    prefer_run(ctx, &l.bp, &mut l.state);
    // Asked again, the brief's approval carries the same lines: they are given right here.
    if let Some(lines) = brief::approval_again(&l, id) {
        let with = crate::next::ask_again_with(&lines);
        l.state.next.say = l.state.next.say.replace(crate::next::ASK_AGAIN, &with);
    }
    if l.state.next.command == format!("gdd gates {id}")
        && let Some(price) = crate::next::gates_price(id, &l.entries)
    {
        l.state.next.say.push_str(". ");
        l.state.next.say.push_str(&price);
    }
    Ok(l)
}

/// The next command for the loop, with judgments taking their own turn before a new role.
pub(super) fn for_run(ctx: &Ctx, l: &Loaded, id: &str) -> state::Next {
    let n = &l.state.next;
    if n.blocked.is_none()
        && matches!(n.step.as_str(), "brief" | "reading" | "checks" | "build" | "gates" | "review" | "ship")
        && let Some(judgment) = super::judging::next_judgment(ctx, l, id)
    {
        return judgment;
    }
    let mut n = n.clone();
    if n.step == "review" && !n.command.ends_with(" --run")
        && matches!(super::layer_review::judged(ctx, l), Some(Ok(_)))
    {
        n.command.push_str(" --run");
    }
    if n.blocked.is_none()
        && n.command.starts_with(&format!("gdd launch {id} {}", n.step))
        && !(n.step == "checks" && l.state.progress.checks_retry_level.is_some())
        && n.command.ends_with(" --run")
        && let Some((_, last)) = log::events(&l.entries).into_iter().rfind(|(_, v)| {
            matches!(step(v), "brief" | "checks" | "build" | "gates" | "review" | "reading")
        })
        && step(last) == n.step
        && (matches!(log::result(last), "stopped" | "stop") || last["verdict"] == "stop" || last["stop"].is_object())
        && let Some(warning) = report::repeats(id, &l.entries, None, &l.bp)
        && warning.contains(&format!("gdd launch {id} {} --fresh", n.step))
    {
        n.command.push_str(&format!(" --fresh --why {}", gates::quote(&warning)));
    }
    n
}

pub fn next(ctx: &Ctx, id: Option<&str>) -> Out {
    run("next", |out| {
        let Some(id) = id else {
            let project = Project::open(&ctx.root);
            let mut questions = vec![];
            let project_ctx = Ctx { branch: None, head: None, ..ctx.clone() };
            let mut landings = Vec::new();
            for id in project.log_ids() {
                let recorded = shipping::record_seen_landing(&project_ctx, &id, out)?;
                let entries = project.read_log(&id);
                if recorded {
                    landings.push(id.clone());
                } else {
                    for warning in state::Progress::of(&id, &entries).landing_warnings {
                        out.say(format!("{id}: {warning}."));
                    }
                }
                super::waiting::show_role_questions(&entries, &id, out, &mut questions);
            }
            if !questions.is_empty() {
                out.fact("questions", json!(questions));
            }
            if !landings.is_empty() {
                out.fact("landed", json!(landings));
            }
            return next_project(ctx, out);
        };
        let recorded = shipping::record_seen_landing(ctx, id, out)?;
        let mut l = load_next(ctx, id)?;
        if !recorded {
            for warning in &l.state.progress.landing_warnings {
                out.say(format!("{id}: {warning}."));
            }
        }
        if id != "blueprint" && l.state.progress.shipped.is_none() {
            l.project.require_change_approval(id, &l.state.progress)?;
        }
        let automated = for_run(ctx, &l, id);
        if automated.command.starts_with(&format!("gdd judge {id} clash --with ")) {
            l.state.next = automated.clone();
        }
        super::zones::warn_default_protection(&l.bp, out);
        let s = &l.state;
        let mut questions = vec![];
        super::waiting::show_role_questions(&l.entries, id, out, &mut questions);
        if !questions.is_empty() {
            out.fact("questions", json!(questions));
        }
        super::zones::warn_gate_plan(&ctx.root, &l.bp, l.state.progress.start.as_deref(), out);
        if let Some(line) = brief::nature_review(s) {
            out.say(line);
            out.fact("nature_review", json!(s.git.nature_expands));
        }
        if !s.progress.builder_test_edits.is_empty() {
            out.say(format!("Tests edited by the builder: {}", s.progress.builder_test_edits.join(", ")));
            out.fact("test_edits", json!(s.progress.builder_test_edits));
            if let Some(corrections) = super::sealing::test_correction_record(&l) {
                out.say(format!("Scenarios for the test corrections: {}.", corrections["test_scenarios"]));
                out.fact("test_scenarios", corrections["test_scenarios"].clone());
            }
        }
        if s.progress.briefs == 0 && log_kind(id) == LogKind::Change {
            super::closing::say_open_goals(&l.project, &l.bp, time::now(), out);
        }
        if l.entries.is_empty() {
            out.say(format!("{id} has no log yet"));
        }
        if let Some(c) = &s.progress.color {
            out.say(format!(
                "{id}: {c}{}, {} events",
                s.progress
                    .version
                    .map(|v| format!(", brief version {v}"))
                    .unwrap_or_default(),
                s.progress.events
            ));
        }
        if let Some(goal) = &s.progress.goal {
            brief::show_goal(out, goal);
        }
        if s.progress.shipped.is_none()
            && let Some((paths, color)) = brief::touched_color(ctx, &l)?
        {
            backlog::show_debt(&l.project, &paths, out);
            super::items::show_touch_checks(&ctx.root, id, &paths, out);
            super::alongside::warn_touched(ctx, id, &paths, out);
            out.fact("touched", json!(paths));
            out.fact("touched_color", color);
        } else if s.progress.shipped.is_none() {
            backlog::show_debt(&l.project, &s.progress.paths, out);
        }
        if let Some(st) = &s.progress.start {
            out.say(format!(
                "base {}, start {}{}",
                s.progress.base.as_deref().map(git::short).unwrap_or("?"),
                git::short(st),
                s.git
                    .head
                    .as_deref()
                    .map(|h| format!(", head {}", git::short(h)))
                    .unwrap_or_default()
            ));
        }
        if !s.passed_on_head.is_empty() {
            out.say(format!(
                "passed on this head: {}",
                s.passed_on_head.join(", ")
            ));
        }
        // A fact for the orchestrator, never a stop: time spent once the gates passed.
        if s.progress.shipped.is_none()
            && let Some(m) =
                crate::limits::minutes_after_gates_passed(&log::events(&l.entries), time::now())
        {
            out.say(format!(
                "its gates first all passed {m} minutes ago, without the waits for a person"
            ));
            out.fact("minutes_after_gates_passed", m);
        }
        if !s.limits.stop.is_empty() {
            out.say(format!("no room left: {}", s.limits.stop.join(", ")));
        }
        if let Some(minutes) = super::counting::cap_minutes(&l) {
            let minutes = json!(minutes);
            out.say(super::counting::minutes_line(&minutes));
            out.fact("step_minutes", minutes);
            let without = super::counting::minutes_without_step(&l, id);
            if !without.is_empty() {
                let parts: Vec<_> = without.iter().map(|(role, m)| format!("{role} {m:.2}")).collect();
                out.say(format!("Minutes of launches that left no step, refused or cut: {}.", parts.join(", ")));
                out.fact("minutes_without_step", json!(without));
            }
        }
        if s.progress.shipped.is_none()
            && let Some(warning) = &s.limits.repetition_notice
        {
            out.say(format!("warning: {warning}"));
            out.fact("repeats", warning.as_str());
        }
        brief::show_approval(&l, id, out);
        // Said from its first step on: written late, it is a new version of the brief.
        if let Some(why) = shipping::no_way_back(&l, id).filter(|why| !s.next.say.starts_with(why)) {
            out.say(format!("{why}. Before it gets there: {}", shipping::way_back_or_decision(&l, id)));
        }
        // Where releases name places, where it is in use and where it isn't.
        if let Some(said) = s.released.places_said() {
            out.say(said);
            out.fact("in_use_at", json!(s.released.at));
            out.fact("not_in_use_at", json!(s.released.not_at));
        }
        // Where it waits for a person, who answers for the zones it touches.
        if s.next.blocked.as_deref() == Some("needs-person")
            && let Some((said, fact)) = who_answers(&l.bp, &s.progress)
        {
            out.say(said);
            out.fact("answers", fact);
        }
        // A seal whose ref isn't where the log recorded it: nothing is read from there.
        if let Some((said, way)) = super::gating::seal_moved(&l, id) {
            out.act(format!("{said}: this change obeys what its log recorded, and its gates and its ship refuse until it is put right. {way}"));
            out.fact("seal_moved", true);
        }
        // Where two zones name two people and one of them approved, whose yes the log lacks.
        for of in ["brief", "change"] {
            if let Some((said, fact)) = approvals_missing(&l, of, None) {
                out.say(said);
                out.fact("approvals_missing", fact);
            }
        }
        if let Some(mut pending) = super::run::pending(&l, id)? {
            pending["id"] = json!(id);
            out.fact("pending", pending);
        } else if automated.command != s.next.command {
            out.fact("orchestration", json!({"step": automated.step, "command": automated.command, "what": automated.say}));
        }
        out.next = Some(s.next.clone());
        out.fact("state", s.facts());
        if s.next
            .blocked
            .as_deref()
            .is_some_and(|b| b != "needs-person" && !(b == "cap-spent" && s.limits.agile))
        {
            out.code = 1;
            out.refused = s.next.blocked.clone();
            if matches!(s.next.blocked.as_deref(), Some("nature-mismatch" | "regression-unjudged")) {
                out.fact("why", s.next.say.as_str());
                out.fact("instead", s.next.command.as_str());
            }
        }
        Ok(())
    })
}

fn next_project(ctx: &Ctx, out: &mut Out) -> R<()> {
    let project = Project::open(&ctx.root);
    if !project.has_blueprint() {
        out.say("there is no plan in gdd/gates.yaml or gdd/blueprint.md. Start with gdd-prepare.");
        out.fact("blueprint", "missing");
        if events::research_owed(&project.read_log("blueprint")) {
            say_research(out);
        }
        return Ok(());
    }
    // A copy that doesn't parse stops no overview where the main branch holds one that does.
    let bp = match project.blueprint() {
        Ok(bp) => bp,
        Err(fail) if matches!(fail.reason.as_str(), "plan-conflict" | "bad-split-plan" | "bad-blueprint") => return Err(fail),
        Err(fail) => {
            let main = git::branch_ref(&git::main_branch(&ctx.root));
            let Some(held) = project.checked_blueprint_at(&main)? else {
                return Err(fail);
            };
            out.say(format!(
                "the copy's gdd/blueprint.md has a problem, and this reads the one the main branch holds: {}",
                fail.lines.join(" ")
            ));
            out.fact("blueprint", "copy-unreadable");
            held
        }
    };
    super::zones::warn_default_protection(&bp, out);
    super::zones::warn_gate_plan(&ctx.root, &bp, None, out);
    for p in bp.problems() {
        out.say(format!("the blueprint: {p}"));
    }
    show_blueprint_approval(&project, &bp, out);
    if project.has_plan_approval() {
        if let Err(fail) = project.require_current_approval() {
            if !out.facts.contains_key("landed") {
                return Err(fail);
            }
            out.say(fail.why.to_string());
            if let Some(instead) = fail.instead {
                out.act(instead.to_string());
            }
        }
    } else {
        out.act(format!("Before briefing a change, have the person approve the plan. {}", project.approval_command()));
    }
    let path = project.path("gdd/backlog.md");
    let read = backlog::read_in(&std::fs::read_to_string(&path).unwrap_or_default(), Some(&ctx.root));
    if !read.problems.is_empty() && path.is_file() {
        let mut problems = Vec::new();
        for p in read.problems {
            out.say(format!(
                "can't read {}: fix it, then gdd backlog list",
                p.say()
            ));
            problems.push(json!({"line": p.line, "what": p.what}));
        }
        out.fact("backlog_problems", json!(problems));
    }
    let items = read.items;
    let legacy = bp.gate_key() == "checks";
    let standing = backlog::standing_checks(&items);
    if legacy {
        out.say(match standing {
            Some("done") => "the project's gates are set up".to_string(),
            Some(s) => format!(
                "the project's gates are {s}: they hold before any change gets through its gates, and one change of the product can be briefed and built alongside them"
            ),
            None => "the backlog has no standing-checks item".into(),
        });
        out.fact("project_gates", json!(standing));
    }
    let provisional = brief::provisional_colors(ctx, &bp);
    if !provisional.is_empty() {
        out.say(format!(
            "what a change goes through is still the template's proposal for {}: the person decides each when its first change comes",
            provisional.join(" and ")
        ));
    }
    out.fact("provisional", json!(provisional));
    let pending_release = show_work_under_way(ctx, &project, &bp, out);
    super::items::show_project_checks(&project, out, false, pending_release);
    super::own_steps::say_sitting_due(ctx, &bp, &items, out);
    super::alongside::say(ctx, &bp, None, &[], out);
    // While they are set up, one change of the product goes alongside them (decision 140).
    let alongside = legacy && standing.is_some_and(|s| s != "done")
        && super::alongside::open_changes(ctx, None).is_empty();
    let item = |i: &backlog::Item| format!("{} ({}, {}): {}", i.id, i.color, i.state, i.what);
    let next = if legacy { backlog::next(&items) } else { backlog::next_of_product(&items) };
    match next {
        Some(i) if !legacy || standing == Some("done") || i.id == "standing-checks" => {
            out.say(format!("next in the backlog: {}", item(i)));
            out.fact("backlog_next", json!(i.id));
            if let Some(p) = backlog::next_of_product(&items).filter(|_| alongside) {
                out.say(format!("alongside them, a change of the product can start: {}", item(p)));
                out.fact("backlog_alongside", json!(p.id));
            }
        }
        Some(i) if alongside => {
            out.say(format!("next in the backlog, alongside the project's gates: {}", item(i)));
            out.fact("backlog_next", json!(i.id));
        }
        Some(i) => {
            out.say(format!(
                "next in the backlog, once the project's gates hold: {}",
                i.id
            ));
            out.fact("backlog_next", json!(i.id));
        }
        None => out.say("the backlog has nothing to do"),
    }
    Ok(())
}

fn show_blueprint_approval(project: &Project, bp: &Blueprint, out: &mut Out) {
    let entries = project.read_log("blueprint");
    if let Some(words) = events::levels_answer(&entries, bp) {
        out.say(format!(
            "the person's answer about working at the available level: {words}"
        ));
        out.fact("levels_answer", words);
    }
    if let Some(words) = events::plan_context_answer(project) {
        out.say(format!("the person's answer about what the gates should read: {words}"));
        out.fact("context_answer", words);
    }
    let now_hash = project.config_blob_in_copy(bp).ok();
    let approved = match project.last_blueprint_approval().map(|(_, blob)| blob) {
        None => "no approval of the blueprint in gdd/log/blueprint.jsonl".to_string(),
        Some(None) if bp.split() => "the split plan needs the person's approval of all its files".into(),
        Some(None) => "the blueprint is approved; the approval names no hash of it".into(),
        Some(Some(h)) if Some(&h) == now_hash.as_ref() => "the blueprint is approved as it is now".into(),
        Some(Some(_)) => "the blueprint changed after its last approval: it needs the person's approval again".into(),
    };
    out.say(approved.clone());
    out.fact("blueprint", approved);
    if events::research_owed(&entries) {
        say_research(out);
    } else if events::proposal_owed(&entries) {
        out.say(format!(
            "nothing records yet the proposal of the blueprint. Before the question of its approval, record it: {}",
            events::PROPOSAL
        ));
        out.fact("proposal", "unrecorded");
    }
}

/// Before the question of the blueprint's first approval, what Prepare looked up, or why nothing.
fn say_research(out: &mut Out) {
    out.say(format!(
        "nothing says yet what was looked up before the blueprint was proposed. Before the question of its approval, and before any prepare step, record it: {}",
        events::RESEARCH
    ));
    out.fact("research", "unrecorded");
}

fn show_work_under_way(ctx: &Ctx, project: &Project, bp: &Blueprint, out: &mut Out) -> bool {
    let now = time::now();
    let mut open = vec![];
    let mut under_way = vec![];
    // Only changes not shipped are under way, and no adjustment record speaks of them.
    let named = std::collections::BTreeMap::new();
    let blueprint_log = project.read_log("blueprint");

    // A setup or first brief can be refused twice before it writes its first event.
    let ids: std::collections::BTreeSet<_> = project
        .log_ids()
        .into_iter()
        .chain(project.journal_ids())
        .collect();
    for lid in ids {
        let e = project.read_log(&lid);
        let mut p = state::Progress::of(&lid, &e);
        crate::closing::resolve_goal_ask(&mut p, &lid, &blueprint_log);
        if let Some(a) = p.open_ask() {
            let what = match who_answers(bp, &p) {
                Some((answers, _)) => format!("{} ({answers})", a.what),
                None => a.what.clone(),
            };
            open.push((a.ts.unwrap_or(now), lid.clone(), a.of.clone(), what));
        }
        if log_kind(&lid) != LogKind::Blueprint && p.shipped.is_none() {
            let repeated = crate::journal::repeated_refusal(&project.journal_path(&lid));
            if p.events == 0 && repeated.is_none() {
                continue;
            }
            let mut s = state::derive(
                &lid,
                bp,
                &e,
                &crate::journal::read(&project.journal_path(&lid)),
                GitView::for_log(&ctx.root, &lid, None, None, &e),
                &named,
                None,
                crate::closing::Held::default(),
                now,
            );
            if s.next.step == "checks" && let Ok(l) = load_next(ctx, &lid) {
                s.next = l.state.next;
            } else {
                stop_repeating(&mut s, &e, repeated);
                prefer_run(ctx, bp, &mut s);
            }
            if p.events == 0 && s.next.blocked.as_deref() != Some("needs-person") {
                continue;
            }
            under_way.push(json!({"id": lid, "next": s.next.step, "command": s.next.command, "blocked": s.next.blocked, "goal": s.progress.goal}));
            out.say(match &s.next.blocked {
                Some(b) => format!("under way: {lid}, stopped ({b}): {}", s.next.command),
                None => format!("under way: {lid}, next {}: {}", s.next.step, s.next.command),
            });
        }
    }
    open.sort();
    for (t, lid, of, what) in &open {
        out.say(format!(
            "waiting {} for the person: {lid}, {of}: {what}",
            time::waited(now - t)
        ));
    }
    out.fact(
        "waiting",
        json!(open.iter().map(|(t, lid, of, what)| json!({"id": lid, "of": of, "what": what, "seconds": now - t})).collect::<Vec<_>>()),
    );
    out.fact("under_way", json!(under_way));
    let pending_release = say_in_use(project, bp, now, out);
    super::closing::say_open_goals(project, bp, now, out);
    pending_release
}

/// What is in use and waits for a person's verdict, oldest first, and what shipped and no
/// release holds yet. It stops nothing.
pub(super) fn say_in_use(project: &Project, bp: &Blueprint, now: i64, out: &mut Out) -> bool {
    // What is in use is read with the blueprint the main branch holds, never a draft in the copy.
    let held = project.blueprint_at(&git::branch_ref(&git::main_branch(&project.root)));
    let bp = held.as_ref().unwrap_or(bp);
    let blueprint_log = project.read_log("blueprint");
    let named = crate::closing::named(&blueprint_log);
    let mut in_use = vec![];
    let mut unreleased = vec![];
    let mut pending_release = false;
    let mut reverted = vec![];
    let mut rolled_back = vec![];
    // Git is asked once, and only when something shipped.
    let mut reverts = None;
    for lid in project.log_ids() {
        let entries = project.read_log(&lid);
        let p = state::Progress::of(&lid, &entries);
        let undone = p.shipped.as_ref().and_then(|_| {
            reverts
                .get_or_insert_with(|| crate::git::Reverts::read(&project.root))
                .as_ref()
                .and_then(|r| crate::closing::undone(r, &entries))
        });
        let fix = p.fix_adjusted(&named);
        let mine = named.get(&lid).map(Vec::as_slice).unwrap_or(&[]);
        let withdrawn = reverts.as_ref().and_then(|r| r.as_ref()).and_then(|r| crate::closing::withdrawn(r, &entries));
        let released = crate::closing::released(&blueprint_log, &entries, withdrawn.as_ref(),
            |commit, head| git::is_ancestor(&project.root, commit, head));
        pending_release |= p.kind == Some(LogKind::Change) && p.shipped.is_some()
            && released.since.is_none() && !released.rolled_back && undone.is_none();
        let since = crate::closing::since(&p, bp, released.since, now);
        let standing = crate::closing::standing(&p, bp, mine, fix, undone.as_ref(), (since, released.rolled_back), now);
        let goal = p.goal.as_ref().and_then(|g| g["id"].as_str());
        if p.owes().is_empty() && goal.is_some_and(|goal| crate::closing::goal_verdict(&blueprint_log, goal, &lid).is_some()) {
            continue;
        }
        let why = match standing {
            Some(crate::closing::Standing::Unreleased) => {
                unreleased.push(lid);
                continue;
            }
            Some(crate::closing::Standing::Reverted) => {
                reverted.push(lid);
                continue;
            }
            Some(crate::closing::Standing::RolledBack) => {
                rolled_back.push(lid);
                continue;
            }
            Some(crate::closing::Standing::Waiting(_)) if bp.gate_key() == "gates" && goal.is_some()
                && p.goal.as_ref().is_some_and(|g| g["implicit"] != true) && !crate::closing::maintenance(&p) => continue,
            Some(crate::closing::Standing::Waiting(why)) => why,
            Some(crate::closing::Standing::Unadjusted(fixed)) => format!(
                "it fixed what {fixed} shipped, and waits for an adjustment record that names {fixed} (gdd-adjust)"
            ),
            Some(crate::closing::Standing::Owing(what)) => {
                format!("it owes {what}: run gdd gates {lid} now, and until then it takes no yes")
            }
            _ => continue,
        };
        // A check it owed that failed is said with its standing.
        let why = match crate::closing::owed_said(&lid, &p).filter(|_| crate::closing::owed_failed(&p)) {
            Some(said) => format!("{why}; {said}"),
            None => why,
        };
        // What owes is said whether a release holds it or not, and only then as in use.
        let state = if since.is_some() { "in use" } else { "shipped and not in use yet" };
        in_use.push((since.or(p.shipped_at).unwrap_or(now), lid, why, p, state));
    }
    if !unreleased.is_empty() {
        out.say(format!(
            "shipped, and no release holds it yet: {}. Nobody uses them, and it stops nothing: once what the main branch holds is in use, and never on a guess, {}",
            unreleased.join(", "),
            crate::closing::RELEASE
        ));
    }
    if !reverted.is_empty() {
        out.say(format!(
            "shipped, and reverted before any release held it: {}. Nobody used them, and it stops nothing: each takes the person's no",
            reverted.join(", ")
        ));
        out.fact("reverted_unreleased", json!(reverted));
    }
    if !rolled_back.is_empty() {
        out.say(format!(
            "shipped, and rolled back by the last release, which doesn't hold it: {}. Nobody uses them, and it stops nothing: each is in use again from the release that holds it again",
            rolled_back.join(", ")
        ));
        out.fact("rolled_back", json!(rolled_back));
    }
    out.fact("unreleased", json!(unreleased));
    in_use.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    for (since, lid, why, p, state) in &in_use {
        let looked = crate::closing::last_look(p, now).map_or(String::new(), |l| format!(", {l}"));
        let waits = if p.owes().is_empty() { "waiting for a verdict" } else { "owing what an emergency left" };
        out.say(format!(
            "{state}, {waits}: {lid}, {}{looked}; {why}",
            time::waited(now - since)
        ));
    }
    // What owes has its command above; what waits for a verdict is only said.
    if in_use.iter().any(|(.., p, _)| p.owes().is_empty()) {
        out.say(crate::closing::waits_note("<id>"));
    }
    out.fact(
        "in_use",
        json!(
            in_use
                .iter()
                .map(|(since, lid, why, ..)| json!({"id": lid, "seconds": now - since, "why": why}))
                .collect::<Vec<_>>()
        ),
    );
    pending_release
}
