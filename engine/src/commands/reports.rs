//! A role's report, turned into its step of the log.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub struct ReportArgs {
    pub model: Option<String>,
    pub level: Option<String>,
    pub seconds: Option<f64>,
    pub tokens: Option<i64>,
    pub tokens_read: Option<u64>,
    pub codex_thread: Option<Value>,
    /// The session the launched role ran in, which a returned role goes back to (decision 208).
    pub session: Option<String>,
    pub proofs: Option<String>,
    pub claims: Option<String>,
    pub closed: Option<String>,
    pub launch_reviewed: Option<String>,
    /// The part of a split reading the layer launched, when it ran the reader itself.
    pub launch_part: Option<String>,
    /// The layer ran the role itself, with `gdd launch --run`: nobody gave `--went`.
    pub launched: bool,
    /// The clone a role launched by hand worked in, as `--from` names it.
    pub from: Option<String>,
    pub went: Vec<(String, String)>,
    /// Read it as it would be written and write nothing.
    pub check: bool,
    /// The file the report was read from, which a launch after its refusal names.
    pub report_file: Option<String>,
}

pub(super) fn json_file(path: &str) -> R<Vec<Value>> {
    let text = std::fs::read_to_string(path)
        .map_err(|_| Fail::missing(path.to_string(), format!("{path} is missing")))?;
    let value =
        serde_json::from_str(&text).map_err(|e| Fail::usage(format!("{path} isn't JSON: {e}")))?;
    match value {
        Value::Array(items) => Ok(items),
        _ => Err(Fail::usage(format!("{path} isn't a JSON list"))),
    }
}

pub fn report(ctx: &Ctx, id: &str, st: &str, text: &str, a: &ReportArgs) -> Out {
    run_change(ctx, id, "report", |out| {
        // A check reads only what the project holds: what a clone has comes back with the
        // report, journaled, never with a look that writes nothing.
        let clone = a.from.clone().or_else(|| report::parse(text).ok()?.clone_path);
        match clone {
            Some(clone) if a.check && matches!(st, "checks" | "build") => return Err(Fail::refuse(
                "check-clone",
                format!("the report names a clone, {clone}, and a check reads only what this project holds: the clone's branch comes back with the report itself"),
                format!("check a report whose branch is in this project, or hand it in: gdd report {id} {st} <its last message>"),
            )),
            _ if a.check => {}
            _ => bring_back(ctx, id, st, text, a.from.as_deref(), &format!("gdd report {id} {st} <its last message>"), out)?,
        }
        let l = load_attempt(ctx, id, st, out)?;
        // A checks report is how a seal moves; any other one says when it moved without one.
        if st != "checks"
            && let Some((said, way)) = super::gating::seal_moved(&l, id)
        {
            out.act(format!("{said}: this report is read with the blueprint the log recorded. {way}"));
        }
        if let (Some(line), _) = write_report(ctx, &l, id, st, text, a, out)? {
            out.fact("line", line);
        }
        Ok(())
    })
}

/// Bring a role's branch back from the clone it worked in, which `--from` or its report's `clone:`
/// line names: Codex's sandbox keeps a role from writing the project's .git, and in one night the
/// orchestrator copied its files by hand instead, which left a stale seal (decision 220). Only the
/// role's own branch comes, the seal for the checks role and the change's branch for the builder,
/// fast-forward only, so a seal still only moves forward; git refuses a branch a worktree holds,
/// and a copy of the change's roles that holds the branch and no longer works lets it go.
/// A clone with nothing new on it, such as a role that stopped before committing, brings nothing,
/// and nothing comes into a change that shipped. `again` is the report command the refusal names.
pub(super) fn bring_back(ctx: &Ctx, id: &str, st: &str, text: &str, from: Option<&str>, again: &str, out: &mut Out) -> R<()> {
    let Some(clone) = from.map(str::to_owned).or_else(|| report::parse(text).ok()?.clone_path) else {
        return Ok(());
    };
    let progress = state::Progress::of(id, &Project::open(&ctx.root).read_log(id));
    let branch = match st {
        "checks" if !progress.checks_on_branch() => format!("gdd-seal/{id}"),
        "checks" | "build" => ctx.branch.clone().or_else(|| git::change_branch(&ctx.root, id)).unwrap_or(format!("work/{id}")),
        _ => return Ok(()),
    };
    if progress.shipped.is_some() {
        return Ok(());
    }
    let path = Path::new(&clone);
    if clone.starts_with('-') || !path.is_absolute() || !path.is_dir() {
        return Err(Fail::refuse(
            "bad-clone",
            format!("the role's clone, {clone}, isn't an absolute path to a folder"),
            format!("name the folder of its clone by its absolute path: {again} --from <the clone>"),
        ));
    }
    let refused = |e: String| {
        Fail::refuse(
            "clone-fetch",
            format!("the layer couldn't bring {branch} back from {clone}: {e}"),
            format!("in the clone, merge the project's {branch} into its own, and free the project's where a worktree has it checked out; then: {again} --from {}", gates::quote(&clone)),
        )
    };
    let no_hooks = if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" };
    let git_off = |args: &[&str]| -> Result<String, String> {
        let mut all = vec!["-c", no_hooks, "-c", "core.fsmonitor=false"];
        all.extend(args);
        git::out(&ctx.root, &all)
    };
    let reference = format!("refs/heads/{branch}");
    let listed = git_off(&["ls-remote", "--end-of-options", &clone, &reference]).map_err(refused)?;
    let Some(tip) = listed.lines().find_map(|l| l.split_once('\t').filter(|(_, r)| *r == reference).map(|(tip, _)| tip.to_owned())) else {
        return Ok(());
    };
    let before = git::commit_of(&ctx.root, &reference);
    if before.as_deref().is_some_and(|b| b == tip || git::is_ancestor(&ctx.root, &tip, b)) {
        return Ok(());
    }
    super::sealing::free_branch(ctx, id, &branch, (Some(st), None), again, out)?;
    let refspec = format!("{reference}:{reference}");
    git_off(&["fetch", "--quiet", "--no-tags", "--no-recurse-submodules", "--end-of-options", &clone, &refspec]).map_err(refused)?;
    if let Some(after) = git::commit_of(&ctx.root, &reference).filter(|a| Some(a) != before.as_ref()) {
        out.say(format!("brought {branch} back from {clone}, at {}", git::short(&after)));
    }
    Ok(())
}

pub(super) fn level_of(
    bp: &Blueprint,
    p: &state::Progress,
    work: &str,
    protected: bool,
    fresh_after_repeat: bool,
    floor: bool,
    asked: Option<&str>,
) -> String {
    if let Some(a) = asked {
        return a.to_string();
    }
    if work == "checks" && let Some(level) = &p.checks_retry_level {
        return level.clone();
    }
    let legacy = bp.color_level(p.color.as_deref().unwrap_or("yellow"));
    if bp.gate_key() == "checks" || legacy.is_some() {
        if work == "checks" && p.checks_stopped == 1 && !p.checks_done {
            return "deep".into();
        }
        return legacy.unwrap_or_else(|| "standard".into());
    }
    let level = match work {
        "review" | "reading" | "judgment" => 2,
        "build" | "checks" => 1,
        _ => 0,
    };
    // Setting up the floor is the checks role's hardest launch: one level more, once per project.
    let floor = work == "checks" && floor;
    ["light", "standard", "deep"][(level + usize::from(protected) + usize::from(fresh_after_repeat) + usize::from(floor)).min(2)].into()
}

/// A new change whose checks role has to set the floor up: the project has shipped no new change
/// yet, and the plan the change reads, main's or its seal's, has no complete floor.
pub(super) fn floor_due(l: &Loaded, id: &str) -> bool {
    l.bp.gate_key() == "gates" && l.state.progress.nature() == "new"
        && !crate::ship::floor_complete(&crate::ship::floor_gates(&l.bp))
        && !crate::ship::has_shipped_new(&l.project, Some(id))
}

pub(super) fn protected_work(ctx: &Ctx, bp: &Blueprint, state: &State) -> R<bool> {
    let p = &state.progress;
    if bp.gate_key() == "checks" || bp.color_level(p.color.as_deref().unwrap_or("yellow")).is_some() {
        return Ok(false);
    }
    let mut paths = p.paths.clone();
    let from = p.start.as_ref().or(state.git.main_tip.as_ref());
    if let (Some(from), Some(head)) = (from, &state.git.head) {
        paths.extend(touched(ctx, from, head)?.into_iter().filter(|path| !crate::judged::is_bookkeeping(path)));
    }
    let (zones, _) = color::sort_paths_at(&ctx.root, bp, &paths, from.map(String::as_str)).map_err(Fail::usage)?;
    Ok(zones.contains_key(color::GATE_JUDGES)
        || bp.zones().iter().any(|zone| zone.color == "red" && zones.contains_key(&zone.id)))
}

pub(super) fn write_report(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    st: &str,
    text: &str,
    a: &ReportArgs,
    out: &mut Out,
) -> R<(Option<usize>, RoleReport)> {
    let skill = match st {
        "checks" => "gdd-checks",
        "build" => "gdd-build",
        "review" | "reading" => "gdd-review",
        _ => return Err(Fail::usage("the step is checks, build, review or reading")),
    };
    let agile_role = l.state.limits.agile && matches!(st, "checks" | "build");
    let mut form_warning = None;
    let r = report::parse_with_blueprint(text, Some(&l.bp)).or_else(|why| {
        if agile_role && !text.trim().is_empty() {
            form_warning = Some(why);
            return report::parse_role(text, Some(&l.bp), Some(skill));
        }
        Err(why)
    }).map_err(|e| {
        Fail::refuse(
            "no-report",
            format!("the role's last message: {e}"),
            format!("launch it again, naming its skill: gdd launch {id} {st}"),
        )
    })?;
    if r.skill != skill {
        return Err(Fail::refuse(
            "wrong-skill",
            format!("its report names {}, not {skill}", r.skill),
            format!("gdd launch {id} {st}"),
        ));
    }
    if let Some(agent) = &r.agent {
        super::thresholds::leave_seated_out_of_work(l, id, agent)?;
    }
    // What the state allows comes before anything git says about the step.
    if let Err(fail) = allowed(l, id, st, None) {
        if agile_role && matches!(fail.reason.as_str(), "out-of-order" | "reading-due") {
            pending_report(l, a, fail, out);
            return Ok((None, r));
        }
        return Err(fail);
    }
    let question_only = r.result == "question";
    let question = (r.question.is_some() || question_only)
        .then(|| waiting::question_fields(l, id, st, &r, a, question_only)).transpose();
    let question = match question {
        Err(fail) if agile_role && fail.reason == "empty-question" && question_only => {
            pending_report(l, a, fail, out);
            return Ok((None, r));
        }
        Err(fail) if agile_role && fail.reason == "empty-question" => {
            form_warning = Some(fail.why.to_string());
            None
        }
        result => result?,
    };
    if let Some(warning) = question.as_ref().and_then(|q| q["proof_warning"].as_str()) {
        out.say(format!("warning: {warning}"));
    }
    if question_only && let Some(question) = question {
        if a.check {
            return Ok((checked(st, out), r));
        }
        let event = new_event(id, "question", &time::now_string(), question);
        let line = write(l, id, &event)?;
        waiting::show_recorded_question(line, &event, out);
        out.fact("result", "question");
        return Ok((Some(line), r));
    }
    let p = &l.state.progress;
    let proposal = st == "build" && (r.proposes.is_some() || r.result == "proposed");
    let seal_only = st == "build"
        && p.merging_checks_fix()
        && !proposal
        && !stopped(&r)
        && l.state
            .git
            .head
            .as_deref()
            .and_then(|h| changed_tests(l, h))
            .is_some();
    // A round `gdd launch` would not have started isn't written either: a role run without it, with
    // a cap already spent. The elapsed clock of an older plan is read at the last log line, so a
    // round that ran past its time can still be written and judged.
    if (st == "checks" || st == "build") && (!a.launched || !l.state.limits.agile)
        && let Some(then) = l.state.progress.last_ts
    {
        let legacy;
        let lim = if l.state.limits.measured_minutes {
            &l.state.limits
        } else {
            legacy = limits::count_entries(&l.bp, id, &l.entries, &[], then);
            &legacy
        };
        let full = lim.no_room_for(st == "checks" && p.correcting_tests() || seal_only);
        if !full.is_empty() {
            let fail = Fail::refuse(
                "cap-spent",
                format!(
                    "no new round: {} had no room left when this one began",
                    full.join(", ")
                ),
                cap_way_on(l),
            );
            if agile_role {
                pending_report(l, a, fail, out);
                return Ok((None, r));
            }
            return Err(fail);
        }
    }
    let protected = a.level.is_none() && protected_work(ctx, &l.bp, &l.state)?;
    let floor = st == "checks" && floor_due(l, id);
    let level = level_of(&l.bp, &l.state.progress, st, protected, false, floor, a.level.as_deref());
    let configured = model_for(&l.bp, &ctx.env, st, &level).ok();
    let model = a.model.clone().or_else(|| configured.as_ref().map(|(_, model, _)| model.clone()));
    let environment = configured.as_ref().map(|(env, _, _)| env);
    for participant in environment.into_iter().chain(model.as_ref()) {
        super::thresholds::leave_seated_out_of_work(l, id, participant)?;
    }
    // A role on another model than its level's isn't the role the blueprint asks for: in one run,
    // two rounds asked at the deep level ran on the orchestrator's own model.
    if let Some(said) = &a.model
        && let Ok((env, wanted, _)) = model_for(&l.bp, &ctx.env, st, &level)
        && !said
            .to_ascii_lowercase()
            .starts_with(&wanted.to_ascii_lowercase())
    {
        return Err(Fail::refuse(
            "wrong-model",
            format!(
                "the {st} role ran on {said}, and the {level} level of {env} is {wanted}: it isn't the role the blueprint asks for"
            ),
            format!(
                "launch it again on {wanted}: gdd launch {id} {st}; if your environment can't, stop and ask the person, never use another"
            ),
        ));
    }
    let round = 1 + match st {
        "checks" => p.checks_runs,
        "build" => p.builds,
        "review" => p.reviews,
        _ => p.readings_n,
    };
    let stopped = !proposal && stopped(&r);
    let mut result = if proposal {
        "proposed".to_string()
    } else if stopped {
        "stopped".to_string()
    } else if st == "review" || st == "reading" {
        r.verdict.clone().unwrap_or(r.result.clone())
    } else {
        r.result.clone()
    };
    let mut m = obj(vec![
        ("step", json!(st)),
        (
            "report",
            report_obj(
                skill,
                r.version.as_deref(),
                Some(&level),
                model.as_deref(),
                round,
                &result,
                &r.caught,
                a.seconds,
                a.tokens,
            ),
        ),
    ]);
    if let Some(warning) = form_warning {
        report_warning(out, &mut m, warning);
    }
    if seal_only {
        m.insert("seal_only".into(), json!(true));
    }
    m["report"]["tokens_read"] = json!(a.tokens_read);
    if let Some(environment) = environment {
        m["report"]["environment"] = json!(environment);
    }
    if let Some(agent) = &r.agent {
        m["report"]["agent"] = json!(agent.trim());
    }
    if matches!(st, "build" | "checks")
        && let Some(thread) = &a.codex_thread
    {
        m["report"]["codex_thread"] = thread.clone();
    }
    if let Some(session) = a.session.as_ref().filter(|s| launch::valid_session(s)) {
        m["report"]["session"] = json!(session);
    }
    if st == "checks" && stopped && p.reads_in_checks()
        && r.cannot.as_ref().is_some_and(|(reason, _)| reason == "brief") && !r.missing.is_empty()
    {
        m.insert("stop".into(), json!({"reason": "brief", "needs": r.missing.join("; "), "brief": true}));
        m.insert("missing".into(), json!(r.missing));
    } else if st == "checks" && stopped {
        m.insert("stop".into(), super::launching::checks_stop(l, &r, question.is_some()));
    } else if stopped && let Some((reason, needs)) = &r.cannot {
        m.insert("stop".into(), json!({"reason": reason, "needs": needs}));
    }
    match st {
        "checks" if !stopped => {
            if let Err(fail) = report_checks(ctx, l, id, a, &r, out, &mut m) {
                if agile_role && fail.reason == "gate-addition-form" {
                    pending_report(l, a, fail, out);
                    return Ok((None, r));
                }
                keep_refusal(out, &fail, a, &r);
                return Err(fail);
            }
        }
        "build" => {
            if let Err(fail) = report_build(ctx, l, id, a, &r, proposal, (out, &mut m)) {
                if agile_role && fail.reason == "nothing-built" {
                    pending_report(l, a, fail, out);
                    return Ok((None, r));
                }
                keep_refusal(out, &fail, a, &r);
                return Err(fail);
            }
            if l.state.git.around_judges {
                m.insert("around_judges".into(), json!(true));
            }
            if !l.state.git.nature_expands.is_empty() {
                m.insert("nature_review".into(), json!(l.state.git.nature_expands));
            }
            if let Some((paths, mut color)) = super::brief::touched_color(ctx, l)? {
                if m["test_edits"].as_array().is_some_and(|files| !files.is_empty()) {
                    color = crate::higher(&color, "yellow").into();
                }
                m.insert("touched".into(), json!(paths));
                m.insert("touched_color".into(), json!(color));
            }
        }
        "review" => {
            report_review(ctx, l, id, a, &r, out, &mut m)?;
            if !stopped && let Some(verdict) = m.get("verdict").and_then(Value::as_str) {
                result = verdict.to_owned();
                m["report"]["result"] = json!(result);
            }
        }
        "reading" => report_reading(ctx, l, a, &r, out, &mut m)?,
        _ => {}
    }
    if st == "reading" && !r.later.is_empty() {
        m.insert("later".into(), json!(r.later));
    }
    // What the checks role left under MISSING reaches the builder's launch.
    if st == "checks" && !stopped && !r.missing.is_empty() {
        m.insert("missing".into(), json!(r.missing));
    }
    // Evidence is for the person who approves a change that passed.
    let evidence = st == "review" && result == "pass" && !r.evidence.is_empty();
    if evidence {
        m.insert("evidence".into(), json!(r.evidence));
    }
    if let Some(question) = question {
        m.insert("role_question".into(), Value::Object(question));
    }
    if a.check {
        return Ok((checked(st, out), r));
    }
    let ev = new_event(id, "step", &time::now_string(), m);
    let line = write(l, id, &ev)?;
    if let Some(question) = ev.get("role_question") {
        waiting::show_recorded_question(line, question, out);
    }
    out.say(format!(
        "wrote the {st} step, line {line}: {result}, round {round}, {level}{}",
        model
            .as_deref()
            .map(|m| format!(" on {m}"))
            .unwrap_or_default()
    ));
    if stopped && let Some((reason, _)) = &r.cannot {
        out.say(format!("it stopped: CANNOT: {reason}"));
    }
    if (stopped || result == "stop")
        && let Some(warning) = report::repeats(id, &l.entries, Some(&ev), &l.bp)
    {
        out.say(format!("warning: {warning}"));
        out.fact("repeats", warning);
    }
    for f in &r.findings {
        out.say(format!("  {} {} {}", f.id, f.place, f.what));
    }
    if !r.later.is_empty() {
        let destination = if st == "reading" { "log" } else { "backlog" };
        out.say(format!(
            "LATER, for the {destination}: {}",
            r.later.join("; ")
        ));
    }
    if !r.missing.is_empty() {
        let whose = if st == "checks" { "the brief, and the builder's launch quotes it" } else { "the brief" };
        out.say(format!("MISSING, for {whose}: {}", r.missing.join("; ")));
    }
    if st == "reading" && !r.understood.is_empty() {
        out.say(format!(
            "UNDERSTOOD, to hold against the request: {}",
            r.understood
        ));
    }
    if evidence {
        out.say(format!(
            "EVIDENCE, for the person who approves: {}",
            r.evidence.join("; ")
        ));
    }
    out.fact("result", json!(result));
    out.fact("round", round);
    Ok((Some(line), r))
}

/// What a report checked with `--check` says when it holds: nothing was written.
fn checked(st: &str, out: &mut Out) -> Option<usize> {
    out.say(format!("the {st} report holds: without --check, gdd report writes it as it is. Nothing was written"));
    out.fact("checked", true);
    None
}

/// The refusals of what a checks or build report says, which the role that wrote it fixes in its
/// report. The others ask for work, such as a build that built nothing or a seal that didn't move,
/// and the next launch does it as their own advice says.
const REPORT_REFUSALS: [&str; 6] =
    ["bad-proofs", "missing-proofs", "hidden-examples-missing", "unbacked-contest", "contest-upheld", "test-edit-scenario"];

/// A checks or build report refused for what it holds writes no step: the journal keeps why, for
/// the next launch of the same round, with where the report is and the list of proofs it named, so
/// that a clean session starts from them and proves nothing twice.
fn keep_refusal(out: &mut Out, f: &Fail, a: &ReportArgs, r: &RoleReport) {
    if !REPORT_REFUSALS.contains(&f.reason.as_str()) {
        return;
    }
    let absolute = |path: &String| std::path::absolute(path).map_or(path.clone(), |p| p.display().to_string());
    let journal = out.journal.get_or_insert_with(|| json!({}));
    journal["refusal"] = json!(f.why);
    journal["refused_report"] = json!(a.report_file.as_ref().map(absolute));
    journal["proofs_list"] = json!(a.proofs.as_ref().or(r.proofs_file.as_ref()).map(absolute));
}

/// Whether a role stopped: it said `CANNOT:`, or its report's result says so.
fn stopped(r: &RoleReport) -> bool {
    r.cannot.is_some() || r.result == "stopped"
}

fn report_warning(out: &mut Out, m: &mut Map<String, Value>, warning: String) {
    out.say(format!("warning: {warning}"));
    let warnings = m.entry("warnings").or_insert_with(|| json!([]));
    warnings.as_array_mut().expect("report warnings are a list").push(json!(warning));
}

fn pending_report(l: &Loaded, a: &ReportArgs, fail: Fail, out: &mut Out) {
    if !a.check {
        out.journal.get_or_insert_with(|| json!({}))["report_pending"] =
            json!({"file": a.report_file, "reason": fail.reason, "why": fail.why.as_ref()});
    }
    point_to_next(l, fail, out);
}

/// What a checks step adds: the seal as it stands, the checks it sealed with their hashes, its
/// proofs and, in a setup log, the color of what it set up.
fn report_checks(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    a: &ReportArgs,
    r: &RoleReport,
    out: &mut Out,
    m: &mut Map<String, Value>,
) -> R<()> {
    let p = &l.state.progress;
    let hidden = r.hidden.as_deref().filter(|value| log::is_hash(value));
    if hidden.is_none() && (r.hidden.is_some() || super::sealing::hidden_examples(l).map_err(Fail::usage)?) {
        return Err(Fail::refuse(
            "hidden-examples-missing",
            "the checks report needs the commit of the hidden examples in a place the builder cannot read",
            format!("ask the checks role to record `hidden: <commit>` in its report: gdd launch {id} checks"),
        ));
    }
    let branch = super::sealing::checks_branch(l, id);
    let on_branch = !branch.starts_with("gdd-seal/");
    let tip = if on_branch { git::commit_of(&ctx.root, &git::branch_ref(&branch)) }
        else { l.state.git.seal_tip.clone() };
    if on_branch && let Some(tip) = tip.as_deref() {
        super::sealing::check_brief_hashes(l, tip)?;
    }
    let unchanged = if on_branch {
        tip.as_ref() == p.start.as_ref() || tip.is_none() && p.brief_files.is_empty()
    } else {
        tip.as_ref() == p.start.as_ref().filter(|_| p.sealed_any)
    };
    if p.retires
        && !p.checks_done
        && (p.nature() != "new" || !p.has_brief())
        && !p.checks_only()
        && p.nature() != "fix"
        && unchanged
    {
        m.insert("seal".into(), json!({
            "ref": branch, "commit": null, "checks": {}, "proofs": [], "hidden": hidden,
        }));
        out.say("the checks role reported its retirement sweep with no changes to seal");
        return Ok(());
    }
    let built = p.last_build.and_then(|(line, _)| l.entries.get(line - 1)?.event()?["head"].as_str());
    let before_hidden = if on_branch {
        p.last_gates.as_ref().and_then(|run| run.head.as_deref()).or(built).or(p.start.as_deref())
    } else {
        p.start.as_deref()
    };
    if p.hidden_due && hidden.is_some() && tip.as_deref() == before_hidden {
        m.insert("seal".into(), json!({
            "ref": branch, "commit": null, "checks": {}, "proofs": [],
            "hidden": hidden, "proof_only": true, "hidden_only": true,
        }));
        out.say("recorded the hidden examples on their own commit");
        return Ok(());
    }
    let tip = tip.ok_or_else(|| Fail::refuse(
        "not-sealed", format!("{branch} doesn't exist: the checks role commits its checks there"),
        format!("gdd launch {id} checks"),
    ))?;
    // A setup log has no brief step: its seal was cut from the main branch, and that
    // commit is where it starts.
    let main = git::main_branch(&ctx.root);
    let cut = || git::merge_base(&ctx.root, &tip, &git::branch_ref(&main));
    let start = match p.start.clone() {
        Some(s) => s,
        None => cut().ok_or(Fail::missing(
            format!("a commit both gdd-seal/{id} and {main} hold"),
            format!("gdd-seal/{id} shares no commit with {main}: it is cut from the main branch"),
        ))?,
    };
    // After a trial that sent a setup's checks back, what counts is what the seal holds
    // that the trial didn't judge. A merge of the main branch moves <start>: the fix can
    // be below it, sealed before the merge, or have come through main itself.
    let judged = p
        .last_review
        .as_ref()
        .and_then(|r| r.head.clone())
        .filter(|h| log_kind(id) == LogKind::Setup && git::is_ancestor(&ctx.root, h, &tip));
    let last_build = p.last_build.and_then(|(line, _)| l.entries.get(line - 1)?.event()?["head"].as_str());
    let from = judged.unwrap_or_else(|| {
        if on_branch {
            p.last_review.as_ref().and_then(|r| r.head.as_deref())
                .or_else(|| p.last_gates.as_ref().and_then(|g| g.head.as_deref()))
                .or(last_build)
                .filter(|head| git::is_ancestor(&ctx.root, head, &tip))
                .unwrap_or(&start).to_owned()
        } else {
            start.clone()
        }
    });
    // And what the seal held, unrecorded, when a `seal` event moved <start> past it: a
    // checks step voided by a correction and then a merge of the main branch, say.
    let pending: Vec<&(String, String)> = p
        .unrecorded
        .iter()
        .filter(|(a, b)| git::is_ancestor(&ctx.root, a, b) && git::is_ancestor(&ctx.root, b, &tip))
        .collect();
    // A new version of the brief sends its checks back to the role, which may find that what it
    // sealed before still covers it: in one run the brief only gained a port, and the layer refused
    // the role's word that nothing had to change, round after round.
    let standing = if tip == from && pending.is_empty() {
        let s = (!p.checks_done).then(|| {
            if !p.scenario_checks.is_empty() {
                return Some((p.checks_sealed.iter().map(|(file, hash)| (file.clone(), json!(hash))).collect(), vec![]));
            }
            standing_checks(ctx, l, id, &tip)
        });
        let Some(s) = s.flatten() else {
            return Err(Fail::refuse(
                "not-sealed",
                format!("gdd-seal/{id} didn't move: the checks role sealed nothing"),
                format!("gdd launch {id} checks"),
            ));
        };
        Some(s)
    } else {
        None
    };
    if !start.is_empty() && !git::is_ancestor(&ctx.root, &start, &tip) {
        return Err(Fail::refuse(
            "not-sealed",
            format!(
                "gdd-seal/{id} no longer contains {}: a seal only moves forward",
                git::short(&start)
            ),
            format!(
                "what was sealed was taken off the seal: tell the person, gdd ask {id} --of stop \"<what the seal lost>\""
            ),
        ));
    }
    let mut changed = changes(ctx, &from, &tip)?;
    for (a, b) in pending {
        for f in changes(ctx, a, b)? {
            if !changed.contains(&f) {
                changed.push(f);
            }
        }
    }
    if on_branch {
        if let Some(main) = cut() {
            changed.retain(|path| git::blob_at(&ctx.root, &tip, path) != git::blob_at(&ctx.root, &main, path));
        }
    } else if p.kind == Some(LogKind::Change) {
        let incoming = super::sealing::incoming_seal_paths(l, &tip)?;
        changed.retain(|path| !incoming.contains(path));
    }
    // Restoring an approved plan on the seal before rebriefing is not a new checks proposal.
    if let Some((file, hash)) = p.gate_plan()
        && changed.iter().any(|path| path == file)
        && p.gate_plan_approved()
        && git::blob_at(&ctx.root, &tip, file) == git::blob_at(&ctx.root, &start, file)
        && super::gating::approved_gate_plan_at(l, &start, file, hash)
    {
        changed.retain(|path| path != file);
    }
    if changed.iter().any(|file| file.eq_ignore_ascii_case("gdd/debt.md")) {
        super::sealing::check_debt_seal(&ctx.root, &git::branch_ref(&main), &tip)?;
    }
    let new_gates = if on_branch { BTreeSet::new() } else { gate_additions(l, id, &tip, &changed)? };
    if p.checks_only() {
        let written = changes(ctx, &cut().unwrap_or_else(|| start.clone()), &tip)?;
        let own_plan = |f: &str| f == l.bp.config_path() && (!new_gates.is_empty()
            || p.gate_plan().is_some_and(|(file, hash)| file == f
                && git::blob_at(&ctx.root, &tip, file).as_deref() == Some(hash)));
        let tests = super::sealing::test_files(l, &l.bp, written.clone())?;
        let brief = format!("gdd/briefs/{id}.md");
        if let Some(file) = written.iter().find(|f| !tests.contains(f) && !f.ends_with(".feature")
            && **f != brief && f.as_str() != "gdd/debt.md" && !own_plan(f))
        {
            return Err(Fail::refuse(
                "nature-mismatch",
                format!("a {} change keeps the product as it is, and the seal changes {file}", p.nature()),
                format!("restore {file} on the seal and report the checks again, or re-brief the product change with gdd brief {id} --nature <nature>"),
            ));
        }
        if p.nature() == "debt"
            && (!written.iter().any(|f| f.ends_with(".feature"))
                || tests.is_empty())
        {
            return Err(Fail::refuse(
                "debt-incomplete",
                "a debt change seals scenarios and checks for existing behavior",
                format!("gdd launch {id} checks"),
            ));
        }
    }
    // What judges every change reaches a seal from the main branch, never from the role: one of
    // those files that the seal holds otherwise than the main branch does is a change to it.
    let on_main = |f: &str| git::blob_at(&ctx.root, &git::branch_ref(&main), f);
    let carried = |f: &&String| {
        super::sealing::judges_every_change(f) && git::blob_at(&ctx.root, &tip, f) != on_main(f)
            && (new_gates.is_empty() || f.as_str() != l.bp.config_path())
    };
    if let Some(f) = changed.iter().find(carried) {
        return Err(super::sealing::judge_in_a_seal(
            id,
            f,
            &format!("gdd-seal/{id} changes {f}"),
            &format!("the checks role takes it off the seal and seals its checks without it, with what they need outside gdd/gates/, .agents/, .claude/ and the plan's files, where the area's recipe puts them: gdd launch {id} checks"),
        ));
    }
    for file in changed.iter().filter(|file| file.ends_with(".feature")) {
        if let Some(text) = git::show(&ctx.root, &tip, file) {
            let original = git::show(&ctx.root, &from, file).unwrap_or_default();
            let confirmations = (p.nature() == "debt").then_some(l.entries.as_slice());
            super::brief::check_observed(id, file, &text, &original, confirmations)?;
        }
    }
    let mut checks = Map::new();
    let mut removed = Vec::new();
    for f in changed.iter().filter(|f| !p.brief_files.contains_key(*f)) {
        if let Some(h) = git::blob_at(&ctx.root, &tip, f) {
            checks.insert(f.clone(), json!(h));
        } else if on_branch {
            removed.push(f);
        }
    }
    if !removed.is_empty() {
        m.insert("checks_removed".into(), json!(removed));
    }
    let reused = standing.is_some();
    let strict_proofs = !l.state.limits.agile || p.color_now() == Some("red")
        || p.kind == Some(LogKind::Setup) || !new_gates.is_empty() || p.nature() == "fix";
    let mut proofs = match reported_proofs(id, a, r) {
        Ok(proofs) => proofs,
        Err(fail) if !strict_proofs => {
            report_warning(out, m, fail.why.to_string());
            r.list.as_ref().and_then(Value::as_array).cloned().unwrap_or_default()
        }
        Err(fail) => return Err(fail),
    };
    if let Some((previous_checks, mut previous_proofs)) = standing {
        checks = previous_checks;
        for proof in proofs {
            if !previous_proofs.contains(&proof) {
                previous_proofs.push(proof);
            }
        }
        proofs = previous_proofs;
    }
    if l.state.limits.agile
        && let Some(conflict) = proofs.iter().find(|proof| {
            let exit = proof["exit"].as_i64();
            matches!((str_of(proof, "check"), exit), ("passes", Some(n)) if n != 0)
                || matches!((str_of(proof, "check"), exit), ("rejects", Some(0)))
        })
    {
        return Err(Fail::refuse(
            "false-proof",
            format!("{} claims a result that disagrees with its exit code", entry(conflict)),
            format!("record the command's actual result and run gdd report {id} checks <file>"),
        ));
    }
    let paths = super::brief::gate_paths(ctx, &l.bp, &l.state)?;
    let protected = !new_gates.is_empty() && (p.color_now() == Some("red")
        || super::sealing::protected(l, &paths).map_err(Fail::usage)?);
    let protected_gates = if protected { new_gates.clone() } else { BTreeSet::new() };
    let modern = l.bp.gate_key() == "gates" && p.kind == Some(LogKind::Change);
    let known_plan = if modern && !new_gates.is_empty() {
        l.project.checked_blueprint_at(&tip)?
    } else {
        None
    };
    let plan = known_plan.as_ref().unwrap_or(&l.bp);
    let mut scenario_gates = None;
    let mut problems = Problems::default();
    if modern {
        for proof in &proofs {
            let name = str_of(proof, "gate").trim();
            if !plan.check(name).is_some_and(|gate| gate.kind == "machine") {
                problems.bad.push(format!(
                    "{} names {name:?}, which is not a machine gate in {}: name the gate that ran it, or add the gate on gdd-seal/{id}",
                    entry(proof), plan.config_path()
                ));
            }
        }
        if matches!(p.nature(), "new" | "fix") {
            let files = checks.keys().chain(p.checks_sealed.keys())
                .filter(|path| !path.ends_with(".feature") && !super::sealing::judges_every_change(path))
                .cloned();
            let candidates: Vec<_> = paths.into_iter().chain(files).collect();
            let watching = check_watching(&l.project.root, plan, &candidates)?;
            if watching.is_empty() {
                // A proof under a gate the plan lacks may be the gate the role meant to add.
                problems.finish(id, strict_proofs, out, m)?;
                return Err(Fail::refuse(
                    "gate-coverage",
                    "no touch gate looks at the sealed checks or the paths they test",
                    format!("add a touch gate to {} on gdd-seal/{id}, then gdd report {id} checks <file>", plan.config_path()),
                ));
            }
            scenario_gates = Some(watching);
        }
    }
    check_proofs(l, id, &proofs, (&tip, &checks), &protected_gates, scenario_gates.as_ref(), &mut problems)?;
    if !new_gates.is_empty() {
        m.insert("setup_gates".into(), json!(new_gates));
    }
    if p.nature() == "fix" {
        let mut regressions = proofs.iter().filter(|proof| {
            proof["check"] == "rejects"
                && p.base.as_deref().is_some_and(|base| proof["on"] == base)
                && proof["test"].as_str().is_some_and(|name| !name.trim().is_empty())
                && failed_assertion(proof)
                && proof["gate"].as_str().is_some_and(|id| scenario_gates.as_ref().map_or_else(
                    || new_gates.contains(id) || l.bp.check(id).is_some_and(|gate| gate.kind == "machine"),
                    |watching| watching.contains(id),
                ))
        });
        let regression = regressions.clone().find(|proof| {
            let test = str_of(proof, "test");
            checks.contains_key(test) || p.checks_sealed.get(test).is_some_and(|blob| {
                git::blob_at(&ctx.root, &tip, test).as_ref() == Some(blob)
            })
        });
        match (regression, regressions.next()) {
            (Some(regression), _) => {
                m.insert("regression_gate".into(), regression["gate"].clone());
            }
            (None, Some(proof)) => problems.missing.push(format!(
                "the regression proof names {}, which is not among the checks sealed for {id}: seal the regression test and give its repository-relative path in `test`",
                str_of(proof, "test")
            )),
            (None, None) => problems.missing.push(
                "a fix needs a rejects run with the base commit in `on`, the sealed test path in `test`, and the assertion in `failed` and `tail`".into(),
            ),
        }
    }
    problems.finish(id, strict_proofs, out, m)?;
    if reused {
        out.say(
            "nothing new on the seal: the checks sealed before stand for this version of the brief",
        );
    }
    if !p.scenario_checks.is_empty()
        && let Some(previous) = p.checked.as_ref().and_then(|(line, _)| l.entries.get(line - 1)).and_then(Entry::event)
    {
        for proof in previous["seal"]["proofs"].as_array().into_iter().flatten() {
            if proof["scenario"].as_str().is_some_and(|id| !p.scenario_checks.contains(id))
                && !proofs.contains(proof)
            {
                proofs.push(proof.clone());
            }
        }
    }
    let n = proofs.len();
    m.insert(
        "seal".into(),
        json!({"ref": branch, "commit": tip, "checks": checks, "hidden": hidden, "proofs": proofs}),
    );
    // A setup log's color is the one the paths it sealed give, from where it was cut.
    if log_kind(id) == LogKind::Setup {
        let base = p.base.clone().or_else(cut).unwrap_or_else(|| start.clone());
        let paths = changes(ctx, &base, &tip)?;
        let c = color::color_of(&ctx.root, &l.bp, &paths, None, p.color.as_deref(), "")
            .map_err(Fail::usage)?;
        out.say(format!("what it set up is {} (floor {})", c.color, c.floor));
        m.insert(
            "color".into(),
            json!({"on": "sealed", "base": base, "head": tip, "paths": paths, "zones": c.zones.keys().collect::<Vec<_>>(), "uncovered": c.uncovered, "floor": c.floor, "color": c.color, "why": c.why}),
        );
    }
    out.say(format!(
        "sealed at {}: {}; {n} proofs",
        git::short(&tip),
        checks.keys().cloned().collect::<Vec<_>>().join(", ")
    ));
    Ok(())
}

/// A checks round can add coverage to this change's seal, and set the `install` its gates need
/// in a fresh copy, which the person sees when they approve the gates. The rest of the plan stays
/// as read.
fn gate_additions(l: &Loaded, id: &str, tip: &str, changed: &[String]) -> R<BTreeSet<String>> {
    let file = l.bp.config_path();
    if l.bp.gate_key() != "gates" || log_kind(id) != LogKind::Change
        || !changed.iter().any(|path| path == file)
    {
        return Ok(BTreeSet::new());
    }
    let remedy = format!("add the machine gates to the gates list in {file} on gdd-seal/{id}, leaving the gates already there as they are and in their order, or restore {file} and report the checks: gdd report {id} checks <file>");
    let refuse = |why: String| Fail::refuse("invalid-gate-addition", why, &remedy);
    let candidate = l.project.checked_blueprint_at(tip)?
        .filter(|bp| bp.config_path() == file)
        .ok_or_else(|| refuse(format!("the seal must contain {file}")))?;
    let rows_at = |commit: &str| -> Vec<Value> {
        l.project.checked_blueprint_at(commit).ok().flatten()
            .and_then(|bp| bp.front["gates"].as_array().cloned()).unwrap_or_default()
    };
    // What the seal held unrecorded when a merge of the main branch moved <start> past it is still
    // the role's proposal, though the plan at <start> now holds it: its gates count as added here,
    // and taking them back out is no change (decision 377).
    let mut old: Vec<Value> = l.bp.front["gates"].as_array().cloned().unwrap_or_default();
    let mut pending: BTreeSet<String> = BTreeSet::new();
    for (a, b) in l.state.progress.unrecorded.iter()
        .filter(|(a, b)| git::is_ancestor(&l.project.root, a, b) && git::is_ancestor(&l.project.root, b, tip))
    {
        let (was, held) = (rows_at(a), rows_at(b));
        // A row the role changed is the approved one again, so a change to it is still refused.
        old = old.into_iter().filter_map(|row| {
            if was.contains(&row) || !held.contains(&row) {
                return Some(row);
            }
            let approved = was.iter().find(|w| w["id"] == row["id"]).cloned();
            if approved.is_none() {
                pending.extend(row["id"].as_str().map(str::to_owned));
            }
            approved
        }).collect();
    }
    let took_back = !pending.is_empty();
    let old = old.as_slice();
    let rows = candidate.front["gates"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut same_config = candidate.front.clone();
    let mut existing = l.bp.front.clone();
    for config in [&mut same_config, &mut existing] {
        let config = config.as_object_mut().unwrap();
        config.shift_remove("gates");
        config.shift_remove("install");
    }
    // The approved gates stay as they were and in their order; a new one may go among them,
    // before the reviewer's as well as after.
    let mut approved = old.iter().peekable();
    let new_rows: Vec<&Value> = rows.iter().filter(|row| approved.next_if_eq(row).is_none()).collect();
    if same_config != existing || approved.peek().is_some()
        || candidate.split_zones != l.bp.split_zones || candidate.body != l.bp.body
    {
        return Err(refuse(format!("this checks step can only add machine gates to {file} and set its `install`")));
    }
    let mut ids: BTreeSet<String> = l.bp.checks().into_iter().map(|gate| gate.id).filter(|id| !pending.contains(id)).collect();
    ids.insert("seal".into());
    let mut added = BTreeSet::new();
    for row in new_rows {
        let name = str_of(row, "id");
        if !crate::valid_id(name) || !ids.insert(name.into()) || row["type"] != "machine"
            || !candidate.check(name).is_some_and(|gate| gate.triggered_by("touch"))
            || row["command"].as_str().is_none_or(|command| command.trim().is_empty())
            || row["state"] == "reports" || row["mutates"] == "touched-tests" || row["debt"] == "compare"
        {
            return Err(refuse(format!("each new gate in {file} needs a unique id and a blocking machine command that runs on touch")));
        }
        added.insert(name.into());
    }
    if added.is_empty() {
        if took_back && rows == old {
            return Ok(added);
        }
        return Err(refuse(format!("no machine gate was added in {file}")));
    }
    super::gating::check_gate_reasons(l, &candidate, Some(&l.bp), Some(tip), &remedy)
        .map_err(|mut fail| {
            if l.state.limits.agile && fail.reason == "invalid-gate-addition" {
                fail.reason = "gate-addition-form".into();
            }
            fail
        })?;
    Ok(added)
}

fn reported_proofs(id: &str, a: &ReportArgs, r: &RoleReport) -> R<Vec<Value>> {
    // Its proofs: --proofs overrides the json block of its last message and the list its
    // `proofs:` line names, which gdd prove wrote; those two go together.
    if a.proofs.is_some() {
        return listed_proofs(id, "checks", a, r);
    }
    if let Some(err) = &r.proofs_error {
        return Err(Fail::refuse(
            "bad-proofs",
            format!("the role's proofs can't be read: {err}"),
            format!("pass them as a file: gdd report {id} checks <file> --proofs <json file>"),
        ));
    }
    let mut proofs = r.proofs.as_ref().and_then(Value::as_array).cloned().unwrap_or_default();
    for proof in listed_proofs(id, "checks", a, r)? {
        if !proofs.contains(&proof) {
            proofs.push(proof);
        }
    }
    Ok(proofs)
}

/// The list of proofs a report's `proofs:` line names, which gdd prove wrote, or the file
/// `--proofs` gives instead; none when it names neither.
fn listed_proofs(id: &str, st: &str, a: &ReportArgs, r: &RoleReport) -> R<Vec<Value>> {
    let mut proofs = match (&a.proofs, &r.proofs_file) {
        (Some(path), _) => json_file(path)?,
        (None, Some(file)) => {
            let unread = |why: String| Fail::refuse(
                "bad-proofs",
                format!("the list of proofs its `proofs:` line names can't be read: {why}"),
                format!("end the gdd-report block with the absolute path gdd prove printed, proofs: <path>, then gdd report {id} {st} <file>"),
            );
            if !Path::new(file).is_absolute() {
                return Err(unread(format!("{file} isn't an absolute path")));
            }
            json_file(file).map_err(|f| unread(f.why.to_string()))?
        }
        (None, None) => vec![],
    };
    proofs.iter_mut().for_each(log::normalize_proof);
    Ok(proofs)
}

pub(super) fn needs_gate_at_launch(ctx: &Ctx, l: &Loaded) -> R<bool> {
    let p = &l.state.progress;
    if l.bp.gate_key() != "gates" || p.kind != Some(LogKind::Change) {
        return Ok(false);
    }
    if !p.uncovered_red.is_empty() {
        return Ok(true);
    }
    if !matches!(p.nature(), "new" | "fix") {
        return Ok(false);
    }
    let mut paths = super::brief::gate_paths(ctx, &l.bp, &l.state)?;
    paths.extend(p.checks_sealed.keys()
        .filter(|path| !path.ends_with(".feature") && !super::sealing::judges_every_change(path))
        .cloned());
    if paths.is_empty() {
        // Until the role names any files, an existing touch gate can still cover its tests.
        return Ok(!l.bp.checks().iter().any(|gate| gates::product_touch_gate(&l.bp, gate)));
    }
    Ok(check_watching(&l.project.root, &l.bp, &paths)?.is_empty())
}

pub(super) fn gate_launch_note(l: &Loaded, adding_gate: bool, prompt: &mut String) {
    let p = &l.state.progress;
    let file = l.bp.config_path();
    if p.checks_on_branch() {
        if matches!(p.nature(), "new" | "fix") {
            prompt.push_str("\nShow a rejecting run for each scenario or regression.");
        }
        if adding_gate || floor_due(l, &l.state.id) {
            prompt.push_str(&format!("\nTell the orchestrator which gates are missing. The person approves any addition to {file} on main."));
        }
        return;
    }
    if !p.uncovered_red.is_empty() {
        prompt.push_str(&format!("\nRed product paths need a touch gate ({}). Add it in {file} on the seal, then report each of its tests failing on the expectation it names; the reviewer breaks the real build for it after the gates. The person approves it with the brief.",
            p.uncovered_red.join(", ")));
    } else if matches!(p.nature(), "new" | "fix") {
        let action = if adding_gate {
            "The plan has no touch gate for these checks. Please add a touch gate"
        } else {
            "If no touch gate looks at the checks you seal or the paths they test, add a touch gate"
        };
        prompt.push_str(&format!("\nGive a rejecting proof for each scenario. {action} in {file} on the seal. The person approves it with the brief."));
    }
    if floor_due(l, &l.state.id) {
        prompt.push_str(&format!("\nThe plan has no complete floor yet: a form gate and a separate whole gate that starts the product and shows real data, both `why: floor`. Look first at what the project already has, such as the commands in gdd/constitution.md, its tools and its CI, and reuse what works. Where nothing can judge yet, install the judges' tools apart from the product and have each gate call its tool with its configuration. If a fresh copy needs setting up, set `install` in {file} on the seal with the gates."));
    }
    if let Some(answer) = super::events::gate_context(l) {
        prompt.push_str(&format!("\nThe person said the gates should read this context:\n{answer}\n"));
    }
}

/// A touch gate that can run ordinary checks in a judged round.
fn check_watching(root: &Path, bp: &Blueprint, paths: &[String]) -> R<BTreeSet<String>> {
    let mut watching = BTreeSet::new();
    for gate in bp.checks().into_iter().filter(|gate| gates::product_touch_gate(bp, gate)) {
        if gate.when.is_empty() || !git::match_paths(root, paths, &gate.when).map_err(Fail::usage)?.is_empty() {
            watching.insert(gate.id);
        }
    }
    Ok(watching)
}

/// A check takes proof when it is set up, or when the blueprint asks for cases on this change.
pub(super) fn required_proofs(l: &Loaded, id: &str) -> R<BTreeSet<String>> {
    let p = &l.state.progress;
    let color = p.color.as_deref().unwrap_or("");
    let checks = l.bp.checks();
    let machine = checks.iter().filter(|c| c.kind == "machine");
    let mut required = BTreeSet::new();
    if id == "standing-checks" {
        let root = &l.project.root;
        let code = super::launching::has_code(root);
        for c in machine.filter(|c| code || matches!(c.id.as_str(), "seal" | "secrets")) {
            if c.when.is_empty()
                || !git::ls_files(root, &c.when)
                    .map_err(Fail::usage)?
                    .is_empty()
            {
                required.insert(c.id.clone());
            }
        }
        return Ok(required);
    }
    if let Some(check) = id.strip_prefix("standing-checks-") {
        return Ok(BTreeSet::from([check.to_owned()]));
    }
    if !p.has_brief() || p.nature() == "fix" {
        return Ok(required);
    }
    let paths: Vec<String> = color::planned_paths(&l.project.root, &p.paths)
        .map_err(Fail::usage)?
        .into_iter()
        .flat_map(|(_, files)| files)
        .collect();
    let legacy = l.bp.gate_key() == "checks";
    for c in machine.filter(|c| c.checks_each_change && c.triggered_by("touch") && (!legacy || l.bp.color_asks(color, &c.id))) {
        if !c.when.is_empty()
            && git::match_paths(&l.project.root, &paths, &c.when)
                .map_err(Fail::usage)?
                .is_empty()
        {
            continue;
        }
        required.insert(c.id.clone());
    }
    Ok(required)
}

/// A rejecting entry where red, or a new gate, asks for one: what `proof_runs` counts as `seen`.
const NAMED: &str = "the test's failing run on <base>, without the product, with in \"failed\" the expectation that failed as the output prints it, and in \"tail\" the output from that line to the end, not only its summary: a test that never started rejects nothing";

/// Every rule of the proofs that `check_proofs` and the fix's regression hold a checks report to,
/// for the color the change is held to, said in the checks launch before the role starts: kept
/// here, beside them, so the two change together. In one project the prompt asked for a run on a
/// version made wrong only for @preserve, the red role proved its tests on the base without the
/// product, and the layer refused its report after 41 minutes.
pub(super) fn proof_rules(l: &Loaded, id: &str) -> Vec<String> {
    let p = &l.state.progress;
    // How the entries are made and handed in: by the layer from its runs, never copied by hand.
    let mut rules = vec![
        format!("Once your checks are on the seal, record each run you prove with gdd prove {id} <gate> rejects|passes --to <your list of proofs> [--scenario <id> --example <file:line> --variation <file:line> --test <name> --wrong <what> --on <commit> --failed <a piece of the line that failed> --deviation <a patch that makes the product wrong>] -- <command>, from the project folder: the layer runs it in its own copy of the seal and writes the entry from what it printed. With --deviation a rejecting entry says \"on\":\"wrong\", and --failed keeps in `tail` the output from that line to the end. Run nothing twice: another entry from the same run takes --again <the output gdd prove printed> in place of the command."),
        format!("End your gdd-report block with proofs: <your list of proofs>, by its absolute path, and before you finish run gdd report {id} checks <your last message, in a file> --check, which lists every problem of the report at once and writes nothing."),
    ];
    if let Ok(required) = required_proofs(l, id)
        && !required.is_empty()
    {
        let list = required.into_iter().collect::<Vec<_>>().join(", ");
        rules.push("In the proofs JSON, use `gate` for the gate id and `check` for `rejects` or `passes`.".into());
        rules.push(if log_kind(id) == LogKind::Setup {
            format!("Give both a rejecting and a passing proof for each gate: {list}.")
        } else {
            format!("Give each scenario test its rejecting entry under the gate it runs in. Each of these gates needs at least one, and only entries under them count: {list}.")
        });
    }
    if log_kind(id) == LogKind::Setup {
        return rules;
    }
    // Below red only a change a person lowered touches protected paths: red says it for every test.
    let protected = p.lowered.is_some().then(|| {
        format!("A gate you add on protected paths takes as each test's rejecting entry {NAMED}. The reviewer breaks the real build for it after the gates.")
    });
    if p.nature() == "fix" {
        rules.push("Prove the regression check, on any color, with a rejecting run on the pre-fix product: its machine gate in `gate`, the full <base> commit in `on`, the sealed test's repository-relative path in `test`, and in `failed` the expectation that failed, which `tail` holds.".into());
        rules.extend(protected);
        return rules;
    }
    if p.nature() == "new" && p.has_brief() {
        rules.push("In each rejecting entry, name the test in `test` and the wrong solution it rejects in `wrong`. For each scenario, give its id in `scenario` and the sealed test line exercising its literal example in `example` (file:line). For @property cite the check over other inputs in `variation`. For @preserve run the same named check on <base> (passes, full commit in `on`) and on a disposable copy with one deviation (rejects, `on: wrong`, its assertion in `failed`).".into());
    }
    match p.color_now() {
        Some("red") => rules.push(format!("On red the layer takes as a rejecting entry {NAMED}. It asks for no passing entry and no throwaway product: after the gates, the reviewer breaks the real build for each test as its `wrong` says.")),
        Some(color) => {
            rules.push(format!("On {color} the layer takes as a rejecting entry the test's failing run, wherever it ran: on <base>, without the product, too. It asks for no `on`, `failed` or passing entry, except for @preserve."));
            rules.extend(protected);
        }
        None => {}
    }
    rules
}

/// What is wrong with the proofs of a checks report, all of it at once: in Vivarium the layer
/// named one problem a round, four rounds in a row, and nine more waited behind them.
#[derive(Default)]
struct Problems {
    /// Entries that can't count as they are: `bad-proofs`.
    bad: Vec<String>,
    /// Runs the report lacks: `missing-proofs`.
    missing: Vec<String>,
}

impl Problems {
    fn finish(self, id: &str, strict: bool, out: &mut Out, m: &mut Map<String, Value>) -> R<()> {
        let reason = if self.bad.is_empty() { "missing-proofs" } else { "bad-proofs" };
        let all: Vec<String> = self.bad.into_iter().chain(self.missing).collect();
        let why = match all.as_slice() {
            [] => return Ok(()),
            [one] => one.clone(),
            many => format!("{} problems with the proofs:\n- {}", many.len(), many.join("\n- ")),
        };
        if !strict {
            report_warning(out, m, why);
            return Ok(());
        }
        Err(Fail::refuse(
            reason,
            why,
            format!("have the checks role correct or supply each run named, then gdd report {id} checks <file> (or add --proofs <json file>)"),
        ))
    }
}

/// How a problem names one entry of the proofs: its kind, gate and test.
fn entry(proof: &Value) -> String {
    let field = |key: &str| proof[key].as_str().map(str::trim).unwrap_or("");
    let test = field("test");
    let test = if test.is_empty() { String::new() } else { format!(" {test}") };
    format!("the {} proof for {}{test}", field("check"), field("gate"))
}

#[derive(Default)]
struct CheckRuns<'a> {
    rejects: BTreeSet<&'a str>,
    passes: BTreeSet<&'a str>,
    /// The tests seen rejecting on the expectation they name in `failed`, which the tail of that
    /// run holds: a test that never started exits with a failure too, and rejected nothing.
    seen: BTreeSet<&'a str>,
}

/// The runs of each check among the proofs, and which of its tests were seen failing on the
/// expectation they name; and what is wrong with each entry that can't count.
fn proof_runs<'a>(
    id: &str,
    required: &'a BTreeSet<String>,
    named: &BTreeSet<String>,
    proofs: &'a [Value],
) -> (BTreeMap<&'a str, CheckRuns<'a>>, Vec<String>) {
    let mut bad = vec![];
    let mut runs: BTreeMap<&str, CheckRuns> = required
        .iter()
        .map(|id| (id.as_str(), CheckRuns::default()))
        .collect();
    for proof in proofs {
        let field = |key: &str| proof[key].as_str().map(str::trim).unwrap_or("");
        let check = field("gate");
        let test = field("test");
        let Some(exit) = proof["exit"].as_i64() else {
            bad.push(format!("{} needs the command's exit code", entry(proof)));
            continue;
        };
        if check.is_empty() || field("command").is_empty() || !proof["tail"].is_string() {
            bad.push(format!("{} needs its gate, command, exit and tail", entry(proof)));
            continue;
        }
        match (field("check"), exit) {
            ("rejects", n) if n != 0 => {
                if named.contains(check)
                    && log_kind(id) != LogKind::Setup
                    && (test.is_empty() || field("wrong").is_empty())
                {
                    bad.push(format!("{} needs the test name and the wrong solution it rejects", entry(proof)));
                    continue;
                }
                let runs = runs.entry(check).or_default();
                if failed_assertion(proof) {
                    runs.seen.insert(test);
                }
                runs.rejects.insert(test);
            }
            ("passes", 0) => {
                let runs = runs.entry(check).or_default();
                runs.passes.insert(test);
            }
            _ => bad.push(format!(
                "{} must say rejects with a failing exit or passes with exit 0, and its run exited {exit}",
                entry(proof)
            )),
        }
    }
    (runs, bad)
}

fn failed_assertion(proof: &Value) -> bool {
    let failed = proof["failed"].as_str().unwrap_or("").trim();
    !failed.is_empty()
        && proof["tail"]
            .as_str()
            .is_some_and(|tail| tail.contains(failed))
}

/// For a preserved outcome the role ran the same case twice before the change was built.
fn characterized(proofs: &[Value], reject: &Value, base: Option<&str>) -> bool {
    reject["on"] == "wrong"
        && failed_assertion(reject)
        && base.is_some_and(|base| {
            proofs.iter().any(|pass| {
                pass["check"] == "passes"
                    && pass["on"] == base
                    && ["scenario", "test", "gate", "command"]
                        .iter()
                        .all(|key| pass[key] == reject[key])
            })
        })
}

fn check_proofs(
    l: &Loaded,
    id: &str,
    proofs: &[Value],
    (tip, checks): (&str, &Map<String, Value>),
    new_gates: &BTreeSet<String>,
    scenario_gates: Option<&BTreeSet<String>>,
    problems: &mut Problems,
) -> R<()> {
    let p = &l.state.progress;
    let setup = log_kind(id) == LogKind::Setup;
    let required = required_proofs(l, id)?;
    let all: BTreeSet<_> = required.union(new_gates).cloned().collect();
    let red = !setup && p.color_now() == Some("red");
    let case_gates = scenario_gates.unwrap_or(&required);
    let named = all.union(case_gates).cloned().collect();
    let (runs, bad) = proof_runs(id, &all, &named, proofs);
    problems.bad.extend(bad);
    let missing = &mut problems.missing;
    let zone_trial = id.starts_with("gates-");
    if zone_trial && runs.is_empty() {
        missing.push("setting up a gate needs both a rejects proof and a passes proof".into());
    }
    let mut scenario_tests = 0;
    for (check, runs) in runs {
        if required.contains(check) {
            scenario_tests += runs.rejects.len();
        }
        let new_gate = new_gates.contains(check);
        let required_gate = zone_trial || required.contains(check) || new_gate;
        if !required_gate && !(red && case_gates.contains(check) && p.nature() != "fix") {
            continue;
        }
        if runs.rejects.is_empty() {
            let preserve = if !setup && p.color.as_deref() == Some("yellow") {
                ". For an outcome that must stay the same, mark its scenario @preserve. Run the same named test and command on the unchanged base (passes, with its full commit in `on`) and on a disposable deviation (rejects, `on: wrong`), with its failed assertion in `failed`"
            } else {
                ""
            };
            missing.push(format!("missing the rejects proof for {check}{preserve}"));
            continue;
        }
        // The red rule, and a new gate's: each test's rejecting run names the expectation that
        // failed, which its tail holds, since a test that never started exits with a failure too.
        // It runs on the base, without the product, as below red: the reviewer breaks the real
        // build for each test after the gates, so nobody builds a throwaway product.
        if red || new_gate {
            for test in runs.rejects.difference(&runs.seen) {
                missing.push(format!(
                    "on red, the rejects proof of each scenario test says in `failed` the expectation that failed and keeps in `tail` the output from that line to the end, not only its summary: the one for {check} {test} has none, or one its tail doesn't hold. A test that never started rejected nothing"
                ));
            }
        }
        // Only a setup, judged on the product that already exists, proves its gates passing too.
        if setup && runs.passes.is_empty() {
            missing.push(format!("missing the passes proof for {check}"));
        }
    }
    if !setup && (scenario_gates.is_some() || !required.is_empty()) {
        let scenarios = sealed_scenarios(l, id);
        if scenario_gates.is_none() && scenario_tests < scenarios.len() {
            missing.push(format!(
                "the sealed brief lists {} scenarios but only {scenario_tests} distinct scenario tests have a rejects proof",
                scenarios.len()
            ));
        }
        let on_seal = |at: &Value| {
            let at = at.as_str()?;
            let (file, _) = at.rsplit_once(':')?;
            (checks.contains_key(file) || p.checks_sealed.contains_key(file)).then_some(())?;
            line_in(&l.project.root, Some(tip), at)
        };
        for (scenario, spec) in scenarios {
            let property = spec.tags.iter().any(|tag| tag == "@property");
            let preserve = spec.tags.iter().any(|tag| tag == "@preserve");
            let covered = proofs.iter().any(|proof| {
                proof["scenario"] == scenario
                    && proof["check"] == "rejects"
                    && case_gates.contains(proof["gate"].as_str().unwrap_or("").trim())
                    && (!preserve || characterized(proofs, proof, p.base.as_deref()))
                    && on_seal(&proof["example"]).is_some_and(|example| {
                        !property
                            || on_seal(&proof["variation"])
                                .is_some_and(|variation| variation != example)
                    })
            });
            if !covered {
                let more = if property {
                    " and a different line in `variation` exercising other inputs"
                } else {
                    ""
                };
                let baseline = if preserve {
                    "; @preserve also needs this test passing with `on` set to the base commit and the same command rejecting a disposable deviation with `on: wrong` and its failed assertion in `failed`"
                } else {
                    ""
                };
                missing.push(format!(
                    "give `scenario` {scenario} a rejects run citing the sealed test's file:line exercising its literal example in `example`{more}{baseline}"
                ));
            }
        }
    }
    Ok(())
}

/// The scenarios required by the brief, read from the change's recorded seal.
pub(super) fn sealed_scenarios(l: &Loaded, id: &str) -> BTreeMap<String, super::brief::ScenarioSpec> {
    let p = &l.state.progress;
    let start = p.start.as_deref().unwrap_or("");
    let read = |file: &str| git::show(&l.project.root, start, file);
    let mut cases = super::brief::scenarios(p, id, read).unwrap_or_default();
    if !p.scenario_checks.is_empty() {
        cases.retain(|id, _| p.scenario_checks.contains(id));
    }
    cases
}

/// The checks sealed before, when they still stand for a new version of the brief: since the last
/// checks step, the seal changed nothing but the brief's prose, and the change's color didn't rise.
/// What a merge of the main branch brought counts as no change: a file the seal holds as main had
/// it when the seal last took main in, unless it is one of this change's checks or brief files.
/// A scenario file another change shares still needs the role: telling its scenarios apart would
/// mean reading them one by one.
/// A new scenario, a check that changed or a higher color need the role to seal again.
fn standing_checks(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    tip: &str,
) -> Option<(Map<String, Value>, Vec<Value>)> {
    let p = &l.state.progress;
    let (line, then) = p.checked.as_ref()?;
    let seal = &l.entries.get(line - 1)?.event()?["seal"];
    let at = seal["commit"].as_str()?;
    let rank = |c: &Option<String>| c.as_deref().and_then(crate::color_rank);
    let prose = format!("gdd/briefs/{id}.md");
    // The main branch as the seal last took it in: the second parent of its newest merge since
    // then, not the main ref, which may have moved or come to hold the seal. A merge made by hand
    // brings nothing from main when main never held its parent, or when the seal already held it.
    let main_ref = git::branch_ref(&git::main_branch(&ctx.root));
    let main = git::first_parents(&ctx.root, at, tip)
        .ok()?
        .iter()
        .rev()
        .find_map(|c| match git::parents(&ctx.root, c).as_slice() {
            [before, taken, ..] => Some((before.clone(), taken.clone())),
            _ => None,
        })
        .filter(|(before, taken)| {
            !git::is_ancestor(&ctx.root, taken, before)
                && git::is_ancestor(&ctx.root, taken, &main_ref)
        })
        .map(|(_, taken)| taken);
    // A file the seal no longer holds is always a change.
    let from_main = |f: &str| {
        !p.checks_sealed.contains_key(f)
            && !p.brief_files.contains_key(f)
            && main.as_deref().is_some_and(|m| {
                let held = git::blob_at(&ctx.root, tip, f);
                held.is_some() && held == git::blob_at(&ctx.root, m, f)
            })
    };
    if rank(&p.color) > rank(then)
        || !git::is_ancestor(&ctx.root, at, tip)
        || changes(ctx, at, tip)
            .ok()?
            .iter()
            .any(|f| *f != prose && !from_main(f))
    {
        return None;
    }
    let s: Map<String, Value> = p
        .checks_sealed
        .keys()
        .filter_map(|f| git::blob_at(&ctx.root, tip, f).map(|h| (f.clone(), json!(h))))
        .collect();
    (!s.is_empty()).then(|| (s, seal["proofs"].as_array().cloned().unwrap_or_default()))
}

/// What a build step adds: what the builder says each check gave. A build that left nothing to
/// judge is refused.
fn report_build(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    a: &ReportArgs,
    r: &RoleReport,
    proposal: bool,
    (out, m): (&mut Out, &mut Map<String, Value>),
) -> R<()> {
    let p = &l.state.progress;
    let stopped = stopped(r) && !proposal;
    if !stopped && !proposal && l.state.git.available && l.state.git.head.is_none() {
        if l.state.limits.agile {
            return Err(Fail::refuse(
                "nothing-built",
                format!("no build branch for {id}"),
                format!("commit the existing work on work/{id} and run gdd report {id} build <file>"),
            ));
        }
        return Err(Fail::missing(
            format!("the branch of {id}"),
            format!(
                "no branch for {id} (work/{id}, gdd-build/{id} or build/{id}, or the one --branch names): the build left nothing the gates can judge"
            ),
        ));
    }
    if !stopped && !proposal
        && let (Some(h), Some(s)) = (&l.state.git.head, &p.start)
        && h == s
    {
        return Err(Fail::refuse(
            "nothing-built",
            "the build ended without CANNOT: and its branch has nothing past <start>: nothing was built",
            format!("give it the request again, word for word, once: gdd launch {id} build"),
        ));
    }
    // A build that stopped on a branch without <start> judged checks that are no longer the
    // change's: in one run its CANNOT blamed a test already fixed on the seal, and the checks role,
    // sent back for it, had nothing to seal.
    if (stopped || p.merging_checks_fix() || p.build_merge.is_some())
        && let (Some(h), Some(s)) = (&l.state.git.head, &p.start)
        && !git::is_ancestor(&l.project.root, s, h)
    {
        return Err(Fail::refuse(
            "start-missing",
            format!(
                "the build on {} doesn't hold <start> ({}): what it ran judged checks that are no longer the change's",
                git::short(h),
                git::short(s)
            ),
            format!(
                "launch it again, which merges <start> into its branch first: gdd launch {id} build"
            ),
        ));
    }
    // What it says each check gave: --claims, or the json block of its last message.
    let mut claims = if let Some(path) = &a.claims {
        match json_file(path) {
            Ok(claims) => claims,
            Err(fail) if log::agile(&l.entries) => {
                report_warning(out, m, fail.why.to_string());
                commands_ran(r)
            }
            Err(fail) => return Err(fail),
        }
    } else {
        if log::agile(&l.entries) && r.list.is_none()
            && let Some(error) = &r.proofs_error
        {
            report_warning(out, m, error.clone());
        }
        commands_ran(r)
    };
    for claim in &mut claims {
        log::rename_key(claim, "check", "gate");
        if let Some(count) = claim.get_mut("failures")
            && !count.is_u64()
        {
            *count = Value::Null;
        }
    }
    m.insert("claims".into(), Value::Array(claims));
    if let Some(decisions) = &r.decisions {
        m.insert("decisions".into(), json!(decisions));
    }
    if !r.contested.is_empty() {
        m.insert("contested".into(), Value::Array(contests(l, r)?));
    }
    let head = l.state.git.head.as_deref();
    let edits = super::sealing::builder_test_edits(ctx, l, head)?;
    if let Some(head) = head {
        m.insert("head".into(), json!(head));
    }
    if proposal || l.bp.gate_key() == "gates" {
        let start = p.start.as_deref().or(l.state.git.main_tip.as_deref());
        let sealed = start.map(|start| l.project.checked_blueprint_at(start)).transpose()?.flatten();
        let bp = sealed.as_ref().unwrap_or(&l.bp);
        let tools = gates::judge_paths(&ctx.root, bp, start).map_err(Fail::usage)?;
        let tools = super::sealing::test_files(l, bp, tools.into_iter().collect())?;
        let (paths, _) = super::brief::touched_color(ctx, l)?.unwrap_or_default();
        let gate_edits: Vec<_> = paths.iter().filter(|path| tools.iter().any(|tool| tool.eq_ignore_ascii_case(path)))
            .cloned().collect();
        let protected = (proposal || !edits.is_empty()) && (
            super::sealing::protected(l, &paths).map_err(Fail::usage)?
                || super::sealing::protected(l, &p.paths).map_err(Fail::usage)?
        );
        if !gate_edits.is_empty() || protected && !edits.is_empty() {
            let why = if gate_edits.is_empty() {
                format!("the protected change edits existing tests: {}", edits.join(", "))
            } else {
                format!("the build edits tests that judge a gate: {}", gate_edits.join(", "))
            };
            return Err(Fail::refuse(
                "test-proposal", why,
                format!("save the patch, restore the tests on the build branch, and send the fenced diff under `proposes:` with `result: proposed` and `proof:` to the checks role that seals it: gdd report {id} build <file>"),
            ));
        }
        if proposal {
            let diff = r.proposes.as_deref().filter(|diff| diff.starts_with("diff --git ") || diff.starts_with("--- "));
            let mut tests = tools;
            tests.extend(super::sealing::test_files(l, bp, p.checks_sealed.keys().cloned().collect())?);
            if diff.is_none_or(|diff| !protected && !proposes_test(&ctx.root, diff, &tests))
                || !super::sealing::test_files(l, bp, paths)?.is_empty()
            {
                return Err(Fail::refuse(
                    "test-proposal",
                    "a proposal needs a fenced diff for a protected change, a sealed test or a test that judges a gate, with its test edits kept off the build branch",
                    format!("restore any test edits on the branch and report the proposed diff, or report a normal build: gdd report {id} build <file>"),
                ));
            }
            m.insert("proposes".into(), json!(diff));
            if r.question.is_none() && (r.proof.is_some() || log::agile(&l.entries)) {
                correction_measurement(l, id, r, protected || p.color_now() == Some("red"), out, m)?;
            }
        }
    }
    if l.bp.gate_key() == "gates" && !edits.is_empty() && !stopped {
        let (scenarios, warnings) = super::sealing::test_corrections(ctx, l, &edits, r)?;
        m.insert("test_scenarios".into(), json!(scenarios));
        for warning in warnings {
            report_warning(out, m, warning);
        }
        correction_measurement(l, id, r, p.color_now() == Some("red"), out, m)?;
    }
    m.insert("test_edits".into(), json!(edits));
    Ok(())
}

fn correction_measurement(l: &Loaded, id: &str, r: &RoleReport, red: bool, out: &mut Out, m: &mut Map<String, Value>) -> R<()> {
    let instead = format!("record the correction's measurement in `proof:` with gdd report {id} build <file>");
    let (proof, warning) = super::measuring::measurement(l, r.proof.as_deref(), red, &instead)?;
    if let Some(warning) = warning {
        report_warning(out, m, warning);
    }
    m.insert("proof".into(), proof);
    Ok(())
}

fn proposes_test(root: &Path, diff: &str, tests: &[String]) -> bool {
    if tests.is_empty() {
        return false;
    }
    use std::io::Write;
    let Ok(mut patch) = tempfile::NamedTempFile::new() else { return false };
    if writeln!(patch, "{diff}").is_err() {
        return false;
    }
    let Some(path) = patch.path().to_str() else { return false };
    let Ok(list) = git::run(root, &["apply", "--numstat", "-z", "--", path]) else { return false };
    list.status.success() && String::from_utf8_lossy(&list.stdout).split_terminator('\0').any(|entry| {
        let path = entry.splitn(3, '\t').last().unwrap_or_default();
        tests.iter().any(|test| test == path)
    })
}

/// What a role ran, from the json block of its last message: its commands, as it gave them.
fn commands_ran(r: &RoleReport) -> Vec<Value> {
    r.list
        .as_ref()
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter(|x| x.get("command").is_some_and(|c| c.is_string()))
                .cloned()
                .map(|mut run| {
                    log::rename_key(&mut run, "check", "gate");
                    run
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) const RETURNED_REVIEWS: [&str; 3] =
    ["unbacked-fix", "unbacked-pass", "test-edits-unreviewed"];

/// What the reviewer needs to correct when the layer sends its report back.
pub(super) fn backed(reason: &str) -> &'static str {
    match reason {
        "unbacked-pass" => BACKED_PASS,
        "test-edits-unreviewed" => "Follow the test-edit instructions for this review.",
        _ => BACKED_FIX,
    }
}

const BACKED_FIX: &str = "Each numbered finding of a fix ends with its citation: | @id:<scenario>, | gate <id>, | zone <name>: <rule>, | constitution: <rule> or | request: <the person's words>. On red, after it, | ran: <the command of your json block that shows it fail>.";

const BACKED_PASS: &str = "On red, a pass gives, right above the gdd-report block, the json block of each command it ran, with its exit code and last lines. On red, and after new gates, it also names in a proofs: line the list of its planted faults, one for each scenario test and new gate, made with gdd prove --build --deviation.";

fn review_refusal(id: &str, verdict: &str, reason: &str, lacks: &[String], out: &mut Out) -> Fail {
    let mut journal = out.journal.take().unwrap_or_else(|| json!({}));
    journal["unbacked"] = json!(lacks);
    out.journal = Some(journal);
    Fail::refuse(
        reason,
        format!(
            "this {verdict} goes back to the reviewer who wrote it:\n- {}\n{}",
            lacks.join("\n- "),
            backed(reason)
        ),
        format!(
            "send these lines to that reviewer, in its own session, for its whole report again: gdd launch {id} review --run, which resumes the session the layer ran it in, or by hand, then gdd report {id} review <file>. To start clean: gdd launch {id} review --fresh --why \"<reason>\""
        ),
    )
}

/// Tests that existed at the base and were edited on this change's seal.
pub(super) fn checks_test_edits(l: &Loaded) -> R<Vec<String>> {
    let p = &l.state.progress;
    let (Some(gates), Some(main)) = (&p.last_gates, &l.state.git.main_tip) else {
        return Ok(vec![]);
    };
    if p.checked.is_none() || l.bp.gate_key() != "gates" {
        return Ok(vec![]);
    }
    let root = &l.project.root;
    let Some(base) = super::sealing::seal_main(l, &gates.start)
        .or_else(|| git::merge_base(root, main, &gates.start)) else {
        return Ok(vec![]);
    };
    let paths = git::diff_names(root, &base, &gates.start)
        .map_err(|why| Fail::missing(format!("the changes from {base} to {}", gates.start), why))?;
    let mut edits = super::sealing::test_files(l, &l.bp, paths)?;
    edits.retain(|path| git::blob_at(root, &base, path).is_some());
    Ok(edits)
}

pub(super) fn test_edit_sources(builder: &[String], checks: &[String]) -> Vec<String> {
    let mut lines = vec![];
    if !builder.is_empty() {
        lines.push(format!("The builder edited these tests: {}.", builder.join(", ")));
    }
    if !checks.is_empty() {
        lines.push(format!("The checks role edited these existing tests: {}.", checks.join(", ")));
    }
    lines
}

pub(super) const TEST_EDIT_ANSWERS: &str = "For each listed file, does it still demand what the scenario says? Add a `test-edit: <file> | yes` or `test-edit: <file> | no` line to your gdd-report block.";
pub(super) const NO_TEST_EDIT_ANSWERS: &str = "This review lists no test edits. Put no `test-edit:` lines in your gdd-report block.";

/// Whether the reviewer runs the change: on a red change, not on the setup of checks.
fn runs_the_change(l: &Loaded, id: &str) -> bool {
    log_kind(id) == LogKind::Change && l.state.progress.color.as_deref() == Some("red")
}

/// A fault the reviewer plants in the build the gates judged: for a scenario test the checks
/// proved on red, as its `wrong` says, or under a gate the change added, with any of its tests.
pub(super) struct Fault {
    gate: String,
    test: Option<String>,
    wrong: String,
}

/// The faults a pass plants, once, in the real build: on red one for each scenario test, and on
/// any color one under each gate the change added. In Vivarium and in the shop, the checks role
/// built a whole throwaway product to break, and the builder then built it again.
pub(super) fn faults_due(l: &Loaded, id: &str) -> Vec<Fault> {
    let p = &l.state.progress;
    let mut due: Vec<Fault> = vec![];
    if log_kind(id) != LogKind::Change {
        return due;
    }
    if runs_the_change(l, id) {
        let checks = p.checked.as_ref().and_then(|(line, _)| l.entries.get(line - 1)).and_then(Entry::event);
        let proofs = checks.and_then(|step| step["seal"]["proofs"].as_array()).map(Vec::as_slice).unwrap_or_default();
        for proof in proofs.iter().filter(|proof| proof["check"] == "rejects" && !str_of(proof, "scenario").trim().is_empty()) {
            let (gate, test) = (str_of(proof, "gate").trim(), str_of(proof, "test").trim());
            if !test.is_empty() && !due.iter().any(|f| f.gate == gate && f.test.as_deref() == Some(test)) {
                due.push(Fault { gate: gate.into(), test: Some(test.into()), wrong: str_of(proof, "wrong").trim().into() });
            }
        }
    }
    for gate in &p.setup_gates {
        if !due.iter().any(|f| &f.gate == gate) {
            due.push(Fault { gate: gate.clone(), test: None, wrong: String::new() });
        }
    }
    due
}

/// What the review launch says of the faults its pass plants, beside the check of its report.
pub(super) fn fault_rules(l: &Loaded, id: &str) -> Vec<String> {
    let due = faults_due(l, id);
    if due.is_empty() {
        return vec![];
    }
    let each: Vec<String> = due.iter().map(|f| match &f.test {
        Some(test) => format!("{test} under {}, made wrong as: {}", f.gate, f.wrong),
        None => format!("the new gate {}, with any of its tests", f.gate),
    }).collect();
    vec![
        format!("Before a pass, break the build the gates judged on purpose for each of these, never touching a sealed check, and see each one rejected for the reason its scenario names: {}.", each.join("; ")),
        format!("Record each with gdd prove {id} <gate> rejects --build --deviation <a patch of the build's product> --test <name> --wrong <what> --failed <a piece of the line that failed> --to <your list of proofs> -- <command>, from the project folder: the layer applies the patch to its own copy of that build. Another from the same run takes --again <the output gdd prove printed> in place of the command. End your gdd-report block with proofs: <your list of proofs>, by its absolute path: a pass without one of them comes back to you."),
    ]
}

/// The faults due that a review's list of proofs doesn't plant, each with what it lacks.
fn unplanted(l: &Loaded, id: &str, planted: &[Value]) -> Vec<String> {
    let rejected = |fault: &Fault, proof: &Value| {
        proof["check"] == "rejects" && proof["on"] == "wrong" && str_of(proof, "gate").trim() == fault.gate
            && proof["exit"].as_i64().is_some_and(|exit| exit != 0) && failed_assertion(proof)
            && fault.test.as_deref().is_none_or(|test| str_of(proof, "test").trim() == test)
    };
    faults_due(l, id).iter().filter(|fault| !planted.iter().any(|proof| rejected(fault, proof))).map(|fault| match &fault.test {
        Some(test) => format!("no planted fault for {test} under {}: the judged build made wrong as `{}` says, rejected, with `failed` in its tail", fault.gate, fault.wrong),
        None => format!("no planted fault under the new gate {}: the judged build made wrong, rejected, with `failed` in its tail", fault.gate),
    }).collect()
}

/// What each finding of a fix lacks to back it, a line each. A fix holds the change for what its
/// findings say: each one cites its source and, on red, where the reviewer runs the change, names
/// the command of its json block that shows it fail. The reviewer who wrote it resumes by default
/// (decisions 107 and 228).
fn unbacked(l: &Loaded, id: &str, r: &RoleReport) -> Vec<String> {
    let red = runs_the_change(l, id);
    let ran: Vec<String> = commands_ran(r)
        .iter()
        .map(|x| report::plain_command(str_of(x, "command")))
        .collect();
    let mut lacks = vec![];
    if r.findings.is_empty() {
        lacks.push("no numbered finding: f1 <file>:<line> <what> | <its citation>".to_string());
    }
    for f in &r.findings {
        let mut what = vec![];
        if r.uncited.contains(&f.id) && !(l.state.progress.checks_read_brief && review_harm(&f.what)) {
            what.push("no citation".to_string());
        }
        match report::ran_of(&f.what).map(|(_, c)| report::plain_command(c)) {
            _ if !red => {}
            None => what.push("no last | ran: <command>".into()),
            Some(c) if !ran.contains(&c) => what.push(format!(
                "its | ran: {c} isn't a command of its json block{}",
                closest(&ran, &c)
            )),
            Some(_) => {}
        }
        if !what.is_empty() {
            lacks.push(format!("{}: {}", f.id, what.join(", and ")));
        }
    }
    lacks
}

fn review_harm(what: &str) -> bool {
    let finding = report::ran_of(what).map_or(what, |(finding, _)| finding);
    finding.split('|').skip(1).map(str::trim).any(|source| matches!(source, "data-loss" | "data-change" | "credentials"))
}

fn scenario_finding(what: &str) -> bool {
    let finding = report::ran_of(what).map_or(what, |(finding, _)| finding);
    finding.split_whitespace().map(|word| word.trim_matches(['`', '(', ')', '[', ']', ',', '.']))
        .any(|source| source.strip_prefix("@id:").is_some_and(crate::valid_id))
}

/// The command of the json block that shares the most words with the one a finding named.
fn closest(ran: &[String], named: &str) -> String {
    let shared = |c: &&String| {
        c.split(' ')
            .filter(|w| named.split(' ').any(|n| n == *w))
            .count()
    };
    match ran.iter().rev().max_by_key(shared) {
        Some(c) => format!(" (the closest there: {c})"),
        None => ", which lists none".into(),
    }
}

/// What a review step adds: its verdict, the color of what the change touched, what it ran and
/// what it found.
fn report_review(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    a: &ReportArgs,
    r: &RoleReport,
    out: &mut Out,
    m: &mut Map<String, Value>,
) -> R<()> {
    let p = &l.state.progress;
    let stopped = stopped(r);
    let Some(mut verdict) = r.verdict.clone().or(stopped.then(|| "stop".to_string())) else {
        return Err(Fail::refuse(
            "no-verdict",
            "its first word isn't pass, fix or stop: that isn't a pass",
            format!("launch it again, once: gdd launch {id} review"),
        ));
    };
    let mut later = r.later.clone();
    let mut r = r.clone();
    if p.checks_read_brief && p.color_now() != Some("red") && !r.color.as_ref().is_some_and(|(color, _)| color == "red") {
        r.findings.retain(|finding| {
            if scenario_finding(&finding.what) || review_harm(&finding.what) {
                true
            } else {
                later.push(format!("{} {}", finding.place, finding.what));
                false
            }
        });
        if !stopped && r.findings.is_empty() {
            verdict = "pass".into();
        } else if verdict == "pass" && !r.findings.is_empty() {
            verdict = "fix".into();
        }
    }
    let r = &r;
    let previous = log::events(&l.entries).into_iter().rev()
        .find(|(_, v)| step(v) == "review").map(|(_, v)| v);
    let old_findings = previous.and_then(|v| v["findings"].as_array()).map(Vec::as_slice).unwrap_or_default();
    let closed = a.closed.as_deref().or(r.closed.as_deref()).unwrap_or("");
    let outcomes = closed_findings(closed, old_findings).unwrap_or_else(|| {
        out.say(format!("no previous findings were closed because the layer could not read closed: {closed}"));
        m.insert("unparsed_closed".into(), json!(closed));
        Vec::new()
    });
    let carried = old_findings.iter().filter(|old| p.checks_read_brief
        && previous.is_some_and(|v| v["verdict"] != "pass")
        && !outcomes.iter().any(|outcome| outcome["id"] == old["id"])
        && !r.findings.iter().any(|finding| old["id"] == finding.id));
    let findings: Vec<_> = r.findings.iter().map(|f| json!({"id": f.id, "where": f.place, "what": f.what}))
        .chain(carried.cloned()).collect();
    let launch_review = || {
        if l.state.next.step == "gates" {
            format!("gdd gates {id}, then gdd launch {id} review")
        } else {
            format!("gdd launch {id} review")
        }
    };
    let read = if verdict == "pass" {
        r.reviewed.as_ref().or(a.launch_reviewed.as_ref())
    } else {
        r.reviewed.as_ref()
    };
    if let Some(read) = read {
        let (current, bare_commit) = review_stamp(l).unwrap_or_else(|| ("none".into(), None));
        if !read.eq_ignore_ascii_case(&current)
            && !bare_commit.is_some_and(|head| read.eq_ignore_ascii_case(head))
        {
            return Err(Fail::refuse(
                "stale-review",
                format!("reviewed: {read}\ncurrent: {current}"),
                launch_review(),
            ));
        }
    } else if verdict == "pass" && review_head(l).is_some() {
        // Only its reviewer can say what it read, so the refusal doesn't print the value to copy.
        // While the gates are pending, the line of its prompt is stale already.
        let way = if l.state.next.step == "gates" {
            launch_review()
        } else {
            format!(
                "Have the reviewer resend its whole report with the reviewed: line from its prompt. Get the prompt with {}. To start clean: gdd launch {id} review --fresh --why \"<reason>\"",
                launch_review(),
            )
        };
        return Err(Fail::refuse(
            "missing-reviewed",
            "This pass doesn't say what its reviewer read: its reviewed: line is missing or has no commit.",
            way,
        ));
    }
    let head = review_head(l).map(str::to_owned);
    let builder = if let Some((gates, head)) = p.last_gates.as_ref().zip(head.as_deref()) {
        let bp = l.project.checked_blueprint_at(&gates.start)?.unwrap_or_else(|| l.bp.clone());
        let edits = super::sealing::builder_test_edits_at(ctx, l, &bp, &gates.start, head)?;
        super::sealing::check_build_test_edits(ctx, l, &edits, head)?;
        edits
    } else {
        Vec::new()
    };
    let checks = checks_test_edits(l)?;
    let required: BTreeSet<_> = builder.iter().chain(&checks).map(String::as_str).collect();
    let mut refuse = |why: String| {
        let mut lacks = vec![why];
        lacks.extend(test_edit_sources(&builder, &checks));
        lacks.push(if required.is_empty() { NO_TEST_EDIT_ANSWERS } else { TEST_EDIT_ANSWERS }.into());
        review_refusal(id, &verdict, "test-edits-unreviewed", &lacks, out)
    };
    let mut edits = BTreeMap::new();
    for edit in &r.test_edits {
        let parsed = edit.rsplit_once('|').map(|(path, answer)| (path.trim(), answer.trim()));
        let parsed = parsed.and_then(|(path, answer)| match answer {
            "yes" | "kept" => Some((path, "kept")),
            "no" | "loosened" => Some((path, "loosened")),
            _ => None,
        });
        let Some((path, answer)) = parsed.filter(|(path, _)| !path.is_empty()) else {
            return Err(refuse(format!("invalid test-edit entry {edit:?}")));
        };
        if answer == "loosened" && !required.contains(path) {
            return Err(refuse(format!("{path} is unlisted. A no or loosened answer needs a listed file")));
        }
        if edits.insert(path, answer).is_some() {
            return Err(refuse(format!("more than one test-edit answer for {path}")));
        }
    }
    let missing: Vec<_> = required.iter().copied().filter(|file| !edits.contains_key(file)).collect();
    if !missing.is_empty() {
        return Err(refuse(format!("no answer for {}", missing.join(", "))));
    }
    let loosened = edits.values().any(|answer| *answer == "loosened");
    let passed_in_report = verdict == "pass";
    if passed_in_report && (loosened || p.checks_read_brief && !findings.is_empty()) {
        verdict = "fix".into();
    }
    if !edits.is_empty() {
        m.insert("test_edits".into(), json!(edits));
    }
    // What a setup log's trial judges is all it sealed, from where its seal was cut.
    let start = if log_kind(id) == LogKind::Setup {
        p.base.clone().or(p.start.clone()).unwrap_or_default()
    } else {
        p.start.clone().unwrap_or_default()
    };
    let raise = r.color.as_ref().map(|c| c.0.as_str());
    let raise = if builder.is_empty() && l.state.git.nature_expands.is_empty() {
        raise
    } else {
        Some(crate::higher(raise.unwrap_or("yellow"), "yellow"))
    };
    let colorobj = match (&head, start.is_empty()) {
        (Some(h), false) => {
            let touched = if p.checks_on_branch() {
                super::brief::round_paths(ctx, p, &start, h)?
            } else {
                touched(ctx, &start, h)?
            };
            let c = color::color_of_at(
                &ctx.root,
                &l.bp,
                &touched,
                raise,
                None,
                r.color.as_ref().map(|c| c.1.as_str()).unwrap_or(""),
                Some(&start),
            )
            .map_err(Fail::usage)?;
            json!({"on": "touched", "start": start, "head": h, "zones": c.zones.keys().collect::<Vec<_>>(), "uncovered": c.uncovered, "floor": c.floor, "color": c.color, "why": c.why})
        }
        _ => {
            json!({"on": "touched", "start": start, "head": head, "zones": [], "uncovered": [], "floor": null, "color": raise, "why": "no git: the reviewer's word"})
        }
    };
    // A reviewer can record a color it raised in the same report as its findings.
    let rank = |c: Option<&str>| c.and_then(crate::color_rank);
    let rose = rank(colorobj["color"].as_str()) > rank(p.color.as_deref());
    let ran = commands_ran(r);
    let planted = listed_proofs(id, "review", a, r)?;
    // On red the reviewer runs the change: a pass that ran nothing didn't look (decision 112).
    let ran_one = ran
        .iter()
        .any(|x| !str_of(x, "command").trim().is_empty() && x["exit"].is_i64());
    let validating_findings = !r.findings.is_empty() || !loosened && findings.is_empty();
    let back = if verdict == "fix" && !rose && validating_findings {
        Some(("unbacked-fix", unbacked(l, id, r)))
    } else if passed_in_report {
        let mut lacks = vec![];
        if !ran_one && runs_the_change(l, id) {
            lacks.push("a pass on red with no json block of the commands it ran and their exit codes".into());
        }
        if verdict == "pass" {
            lacks.extend(unplanted(l, id, &planted));
        }
        Some(("unbacked-pass", lacks))
    } else {
        None
    };
    if let Some((reason, lacks)) = back.filter(|(_, lacks)| !lacks.is_empty()) {
        return Err(review_refusal(id, &verdict, reason, &lacks, out));
    }
    m.insert("color".into(), colorobj);
    m.insert("verdict".into(), json!(verdict));
    if r.list.is_none() {
        out.say("its last message has no json block of what it ran: the log can't show it");
    }
    m.insert("ran".into(), json!(ran));
    if !planted.is_empty() {
        m.insert("planted".into(), json!(planted));
    }
    m.insert("findings".into(), json!(findings));
    if log_kind(id) == LogKind::Change && (verdict == "fix" || loosened) {
        let role = p.fix_role(&m["findings"]);
        let role = if loosened && findings.is_empty() { "checks" }
            else if loosened && role == "build" { "checks-then-build" }
            else { role };
        m.insert("fix_role".into(), json!(role));
    }
    if p.checks_read_brief {
        later.extend(outcomes.iter().filter(|v| v["outcome"] == "minor").filter_map(|outcome| {
            let finding = old_findings.iter().find(|f| f["id"] == outcome["id"])?;
            Some(format!("{} {}", str_of(finding, "where"), str_of(finding, "what")))
        }));
        for line in &mut later {
            *line = format!("{} (review of {id})", line.trim());
        }
    }
    if !later.is_empty() {
        m.insert("later".into(), json!(later));
    }
    m.insert("closed".into(), json!(outcomes));
    if !r.notes.is_empty() {
        m.insert("notes".into(), json!(r.notes));
    }
    Ok(())
}

fn closed_findings(text: &str, previous: &[Value]) -> Option<Vec<Value>> {
    let mut closed = Vec::new();
    if text.trim().is_empty() || text.trim().eq_ignore_ascii_case("none") {
        return Some(closed);
    }
    let mut seen = BTreeSet::new();
    for group in text.split(',') {
        let spaced = group.replace('=', " = ");
        let mut words = spaced.split_whitespace().peekable();
        words.peek()?;
        while let Some(id) = words.next() {
            let id = id.to_ascii_lowercase();
            if words.next()? != "="
                || !seen.insert(id.clone())
                || !previous.iter().any(|f| f["id"] == id)
            {
                return None;
            }
            let outcome = words.next()?;
            if !matches!(outcome, "fixed" | "false" | "intended" | "minor") {
                return None;
            }
            closed.push(json!({"id":id, "outcome":outcome}));
        }
    }
    Some(closed)
}

/// What a reading of a brief adds: its findings, and where each one went. The orchestrator who
/// wrote the brief drops a finding only with the line that answers it, one the reader could read:
/// the reader backs each finding, and the author each drop (decision 111).
fn report_reading(
    ctx: &Ctx,
    l: &Loaded,
    a: &ReportArgs,
    r: &RoleReport,
    out: &mut Out,
    m: &mut Map<String, Value>,
) -> R<()> {
    let p = &l.state.progress;
    if let Some(why) = p.reading_refusal(&l.bp) {
        return Err(Fail::refuse("reading-complete", why, way_on(l, &l.state.id)));
    }
    if p.limits_readings(&l.bp) && r.part.is_some() {
        return Err(Fail::refuse("no-part", "this reading covers the whole brief or the first reading's gaps",
            "remove the part: line and submit the report again"));
    }
    // While a part is still unread, each report says which one it is, and none is read twice.
    let waits = p.next_part().is_some()
        && !p.read_since_red
        && p.color.as_deref().is_some_and(|c| l.bp.splits_reading(c));
    match a.launch_part.as_deref().or(r.part.as_deref()) {
        Some(part) if !READING_PARTS.contains(&part) => {
            return Err(Fail::refuse(
                "no-part",
                format!("{part} is no part of a reading"),
                "its gdd-report block takes the line its prompt gave: part: understood, breaks or spare",
            ));
        }
        Some(part) if waits && p.parts_read.iter().any(|read| read == part) => {
            return Err(Fail::refuse(
                "out-of-order",
                format!("the part {part} of this brief was already read"),
                way_on(l, &l.state.id),
            ));
        }
        None if waits => {
            return Err(Fail::refuse(
                "no-part",
                "this brief is read in three parts, and the report doesn't say which one it is",
                format!(
                    "its gdd-report block takes the line its prompt gave, part: understood, breaks or spare. Launch it again: gdd launch {} reading",
                    l.state.id
                ),
            ));
        }
        Some(part) => {
            m.insert("part".into(), json!(part));
        }
        None => {}
    }
    if !r.understood.is_empty() {
        m.insert("understood".into(), json!(r.understood));
    }
    if r.findings.len() > 3 {
        return Err(Fail::refuse(
            "too-many-additions",
            "the reading proposes more than three additions",
            "number up to three blocking additions and put the remaining observations under LATER: for the log, then report the reading again",
        ));
    }
    if !r.missing.is_empty() {
        m.insert("missing".into(), json!(r.missing));
    }
    let mut went: BTreeMap<&str, (&str, Option<String>)> = BTreeMap::new();
    for (k, w) in &a.went {
        if !r.findings.iter().any(|f| f.id == *k) || went.contains_key(k.as_str()) {
            return Err(Fail::usage(format!(
                "--went {k}={w}: give each numbered finding of the reading once"
            )));
        }
        // A rule that holds everywhere is not one to dispute at the approval, nor to drop or
        // keep in the log: it goes into the brief.
        let cites_the_constitution = r.findings.iter().any(|f| f.id == *k && constitution_cited(&f.what).is_some());
        if cites_the_constitution && w != "brief" {
            return Err(constitution_refused(k));
        }
        let to = if matches!(w.as_str(), "brief" | "person" | "log") {
            (w.as_str(), None)
        } else if w == "dropped" || w.starts_with("dropped:") {
            let line = w
                .strip_prefix("dropped:")
                .and_then(|at| readable_line(ctx, l, at));
            let Some(line) = line else {
                return Err(Fail::refuse(
                    "unbacked-drop",
                    format!(
                        "{k} is dropped without a line the reader could read that answers it: {w}"
                    ),
                    format!(
                        "--went {k}=dropped:<file>:<line>, a line of the sealed brief or of the project; if only the person knows the answer, --went {k}=person"
                    ),
                ));
            };
            ("dropped", Some(line))
        } else {
            return Err(Fail::usage(format!(
                "--went {k}={w}: a finding goes to brief, person, log or dropped:<file>:<line>"
            )));
        };
        went.insert(k, to);
    }
    let mut findings = vec![];
    for (i, f) in r.findings.iter().enumerate() {
        // One left out of --went goes to the log, unless it cites the constitution: then it goes
        // to the brief, which the layer writes itself when it ran the reader, and refuses
        // otherwise.
        let cited = !went.contains_key(f.id.as_str()) && constitution_cited(&f.what).is_some();
        if cited && !a.launched {
            return Err(constitution_refused(&f.id));
        }
        if cited {
            out.say(format!("{} cites a rule of the constitution: it went to the brief, which gives that rule its scenario in a new version", f.id));
            went.insert(f.id.as_str(), ("brief", None));
        }
        let (to, by) = went.get(f.id.as_str()).cloned().unwrap_or(("log", None));
        let mut finding = json!({"id": f.id, "question": i + 1, "what": f.what, "went": to});
        if let Some(by) = by {
            finding["refuted_by"] = json!(by);
        }
        findings.push(finding);
    }
    m.insert("findings".into(), json!(findings));
    Ok(())
}

/// The rule of the constitution a finding cites, after its `| constitution:`.
pub(super) fn constitution_cited(what: &str) -> Option<&str> {
    what.split('|').skip(1).map(str::trim).find_map(|cited| {
        let head = cited.get(..13).filter(|h| h.eq_ignore_ascii_case("constitution:"))?;
        Some(cited[head.len()..].trim())
    })
}

fn constitution_refused(k: &str) -> Fail {
    Fail::refuse(
        "constitution-cited",
        format!("{k} cites a rule of the constitution, which holds for every change: it goes into the brief, and is neither the person's to dispute at the approval, nor dropped, nor kept in the log"),
        format!("--went {k}=brief, and a new version of the brief gives that rule its scenario"),
    )
}

/// `<file>:<line>` as `file:n`, when that line holds something in what the reader read: the
/// commit its brief was sealed at or, for a brief with no seal, its base. Only with neither, the
/// working copy.
fn readable_line(ctx: &Ctx, l: &Loaded, at: &str) -> Option<String> {
    let p = &l.state.progress;
    let read = p
        .brief_line
        .and_then(|i| l.entries[i - 1].event())
        .and_then(|b| b["seal"].as_str().map(str::to_owned))
        .or_else(|| p.base.clone());
    line_in(&ctx.root, read.as_deref(), at)
}

/// `<file>:<n>`, when that file has a line there that isn't blank: at a commit, or in the
/// working copy where there is none.
fn line_in(root: &Path, commit: Option<&str>, at: &str) -> Option<String> {
    cited_line(root, commit, at).map(|(at, _)| at)
}

pub(super) fn cited_line(root: &Path, commit: Option<&str>, at: &str) -> Option<(String, String)> {
    let (file, n) = at.rsplit_once(':')?;
    let (file, n) = (color::clean_path(file).ok()?, n.parse::<usize>().ok()?);
    let bytes = match commit {
        Some(commit) => git::blob_bytes(root, commit, &file)?,
        None => std::fs::read(root.join(&file)).ok()?,
    };
    let text = String::from_utf8_lossy(&bytes);
    let line = text.lines().nth(n.checked_sub(1)?)?;
    (!line.trim().is_empty()).then(|| (format!("{file}:{n}"), line.to_owned()))
}

/// How a builder writes a contest, for its fix round's prompt and for the refusal of one.
pub(super) const HOW_TO_CONTEST: &str = "contested: <id> | <file>:<line> | <why>, with a line of the change or of its brief that answers the finding, one the reviewer can read. That it was intended is no line";

/// What a build contests of the review that sent the change back. The reviewer backs each
/// finding, and the builder backs each disagreement with a line the reviewer can read. It closes
/// nothing: whether the finding stands is the next reviewer's to say, or a person's (decision 115).
fn contests(l: &Loaded, r: &RoleReport) -> R<Vec<Value>> {
    let events = log::events(&l.entries);
    let found = |v: &Value, key: &str, id: &str| {
        v[key]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["id"] == id))
    };
    let mut reviews = events.iter().rev().filter(|(_, v)| step(v) == "review");
    let review = reviews.next();
    let earlier = reviews.next().map_or(0, |(line, _)| *line);
    let how = format!("{HOW_TO_CONTEST}. Or fix it");
    let mut contested = vec![];
    for raw in &r.contested {
        let mut parts = raw.splitn(3, '|').map(str::trim);
        let id = parts.next().unwrap_or_default().to_ascii_lowercase();
        let (at, why) = (
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
        );
        if !review.is_some_and(|(_, v)| found(v, "findings", &id)) {
            return Err(Fail::refuse(
                "unbacked-contest",
                format!("{id} is no finding of the last review: {raw}"),
                how,
            ));
        }
        // A finding the last reviewer kept after reading the builder's line isn't argued twice:
        // it was contested between the last two reviews, and the last one didn't close it. A
        // contest no reviewer has read yet, because the gates failed after it, is said again.
        let read_and_kept = review.is_some_and(|(read, last)| {
            !found(last, "closed", &id)
                && events.iter().any(|(n, v)| {
                    (earlier..*read).contains(n) && step(v) == "build" && found(v, "contested", &id)
                })
        });
        if read_and_kept {
            return Err(Fail::refuse(
                "contest-upheld",
                format!("the reviewer read the line given for {id} and kept the finding"),
                "fix it, or stop with CANNOT: and say what the person should decide",
            ));
        }
        let line = l
            .state
            .git
            .head
            .as_deref()
            .and_then(|head| line_in(&l.project.root, Some(head), at));
        let Some(line) = line else {
            return Err(Fail::refuse(
                "unbacked-contest",
                format!("{id} is contested without a line the reviewer can read: {raw}"),
                format!("{how}. If only the person can answer it, stop with CANNOT:"),
            ));
        };
        contested.push(json!({"id": id, "where": line, "why": why}));
    }
    Ok(contested)
}
