//! What the limits still allow a change.

use super::*;

pub(super) fn cap_minutes(l: &Loaded) -> Option<&std::collections::BTreeMap<String, f64>> {
    let limits = &l.state.limits;
    (l.state.progress.shipped.is_none()
        && (limits.spent || !limits.stop.is_empty()
            || l.state.progress.open_ask().is_some_and(|ask| ask.spent_limit)))
        .then_some(&limits.step_minutes)
}

/// The minutes of the role launches the layer ran that left no step, by role: refused reports,
/// rounds a time or usage limit cut. The log never holds them, and on one project they were an
/// hour the minutes by step didn't show (decision 371).
pub(super) fn minutes_without_step(l: &Loaded, id: &str) -> std::collections::BTreeMap<String, f64> {
    let mut by_role = std::collections::BTreeMap::new();
    let journal = crate::journal::read(&l.project.journal_path(id));
    // As the cap counts them: the seat's launches are the person's, not the change's work.
    for (_, role, seconds) in limits::launches_without_step(&journal).filter(|(_, role, _)| *role != "seat") {
        *by_role.entry(role.to_owned()).or_insert(0.0) += seconds / 60.0;
    }
    by_role.into_iter().map(|(role, m)| (role, (m * 100.0).round() / 100.0)).collect()
}

pub(super) fn minutes_line(minutes: &Value) -> String {
    let parts: Vec<_> = minutes.as_object().into_iter().flatten()
        .map(|(step, minutes)| format!("{step} {:.2}", minutes.as_f64().unwrap_or_default()))
        .collect();
    let time = if parts.is_empty() { "none recorded".into() } else { parts.join(", ") };
    format!("Minutes by step (excluding waits for the person). {time}.")
}

/// The builder's diff is advice for the review and summary, independent of the round budget.
fn change_size(
    root: &Path,
    bp: &Blueprint,
    p: &state::Progress,
    git: &GitView,
) -> Option<(i64, Option<i64>)> {
    let used = git::changed_lines(root, p.start.as_deref()?, git.head.as_deref()?)?;
    let expected = bp.cap(p.color.as_deref().unwrap_or(""), "lines_per_change");
    Some((used, expected))
}

pub(super) fn size_warning(l: &Loaded) -> Option<String> {
    let (used, expected) = change_size(&l.project.root, &l.bp, &l.state.progress, &l.state.git)?;
    let expected = expected.filter(|n| used > *n)?;
    Some(format!(
        "This change covers {used} lines, above the expected {expected}."
    ))
}

pub fn limits_cmd(ctx: &Ctx, id: &str) -> Out {
    run("limits", |out| {
        check_id(id)?;
        check_refs(ctx)?;
        check_head(ctx)?;
        let project = Project::open(&ctx.root);
        let copy = project.blueprint();
        if copy.as_ref().is_err_and(|e| e.reason == "plan-conflict") {
            return Err(copy.unwrap_err());
        }
        if !project.has_log(id) {
            return Err(Fail::missing(
                format!("gdd/log/{id}.jsonl"),
                format!("gdd/log/{id}.jsonl is missing"),
            ));
        }
        let entries = project.read_log(id);
        if project.has_plan_approval() {
            project.require_change_approval(id, &state::Progress::of(id, &entries))?;
        }
        // The caps of a change in flight are those of the blueprint its gates read.
        let gv = GitView::for_log(&ctx.root, id, ctx.branch.as_deref(), ctx.head.as_deref(), &entries);
        let bp = match judging_blueprint(ctx, &project, id, &entries, &gv)? {
            Some(obeyed) => obeyed,
            None => copy?,
        };
        let journal = crate::journal::read(&project.journal_path(id));
        let lim = limits::count_entries(&bp, id, &entries, &journal, time::now());
        for t in lim.text() {
            out.say(t);
        }
        if let Some(unknown) = lim.tokens_unknown() {
            out.say(unknown);
            out.fact("tokens_unreported", json!({"reports": lim.no_tokens, "of": lim.reports}));
        }
        let skipped = entries
            .iter()
            .filter(|e| e.error.is_some() && !e.blank)
            .count();
        if skipped > 0 {
            out.say(format!(
                "{skipped} lines aren't events and weren't counted: gdd verify {id}"
            ));
        }
        if !log::voided(&entries).is_empty() {
            out.say("lines voided by a correction decide nothing, but what they used still counts: a voided round is a round");
        }
        if let Value::Object(m) = lim.facts() {
            for (k, v) in m {
                out.fact(&k, v);
            }
        }
        // The builder's lines, which the counter leaves to git: from <start> to the change's head,
        // without the bookkeeping. One more line, beside the counter's, and never in `stop`.
        let p = state::Progress::of(id, &entries);
        let gv = GitView::of(&ctx.root, id, ctx.branch.as_deref(), ctx.head.as_deref());
        if let Some((used, cap)) = change_size(&ctx.root, &bp, &p, &gv) {
            let past = cap.is_some_and(|n| used > n);
            out.say(match cap {
                Some(n) if past => format!("lines {used} of {n}, larger than expected: tell the reviewer and mention it in the summary"),
                Some(n) => format!("lines {used} of {n}"),
                None => format!("lines {used} (no cap)"),
            });
            out.fact(
                "lines",
                json!({"used": used, "cap": cap, "past": past, "start": p.start, "head": gv.head}),
            );
        }
        if !lim.stop.is_empty() {
            let next = crate::next::cap_spent(id, &lim);
            if lim.agile {
                out.next = Some(next);
            } else {
                out.code = 1;
                out.refused = Some("cap-spent".into());
            }
        }
        Ok(())
    })
}
