//! What the limits still allow a change.

use super::*;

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

/// A whole-change reading already includes every report through this line. Add only what the
/// counter hadn't seen. Voiding a role round never refunds the tokens it used.
fn record_usage(ctx: &Ctx, id: &str, total: i64, source: &str) -> R<Option<usize>> {
    let source = source.trim();
    if source.is_empty() || source.contains('\n') || total < 0 {
        return Err(Fail::usage("give a nonnegative cumulative token reading and its source in one line"));
    }
    let l = load(ctx, id)?;
    let mut events = l.entries.iter().filter_map(Entry::event);
    if let Some(last) = events.clone().rfind(|v| log::kind(v) == "usage")
        && last["environment_tokens"] == total && last["source"] == source
    {
        return Ok(None);
    }
    let used = events.try_fold(0i64, |sum, v| sum.checked_add(log::tokens_in(v)))
        .ok_or_else(|| Fail::usage("the token count is out of range"))?;
    if total < used {
        return Err(Fail::usage(format!("the reading is {total} tokens but the change already accounts for {used}: use the whole change's cumulative reading")));
    }
    let ev = new_event(id, "usage", &time::now_string(), obj(vec![
        ("environment_tokens", json!(total)), ("source", json!(source)), ("tokens", json!(total - used)),
    ]));
    write(&l, id, &ev).map(Some)
}

pub fn limits_cmd(ctx: &Ctx, id: &str, reading: Option<(i64, &str)>) -> Out {
    run("limits", |out| {
        check_id(id)?;
        check_refs(ctx)?;
        check_head(ctx)?;
        let project = Project::open(&ctx.root);
        if !project.has_log(id) {
            return Err(Fail::missing(
                format!("gdd/log/{id}.jsonl"),
                format!("gdd/log/{id}.jsonl is missing"),
            ));
        }
        if let Some((total, source)) = reading
            && let Some(line) = record_usage(ctx, id, total, source)?
        {
            out.say(format!("recorded {total} environment tokens through line {line}, from {source}"));
            out.fact("line", line);
        }
        let entries = project.read_log(id);
        // The caps of a change in flight are those of the blueprint its gates read.
        let gv = GitView::for_log(&ctx.root, id, ctx.branch.as_deref(), ctx.head.as_deref(), &entries);
        let bp = match judging_blueprint(ctx, &project, id, &entries, &gv) {
            Some(obeyed) => obeyed,
            None => project.blueprint()?,
        };
        let lim = limits::count_entries(&bp, id, &entries, time::now());
        for t in lim.text() {
            out.say(t);
        }
        if let Some(unknown) = lim.tokens_unknown() {
            if entries.iter().any(|e| e.event().is_some_and(|v| log::kind(v) == "usage")) {
                out.say(format!("{} of {} role reports gave no tokens; the cap includes measured environment usage through the last reading", lim.no_tokens, lim.reports));
            } else {
                out.say(unknown);
            }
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
        out.code = if lim.stop.is_empty() { 0 } else { 1 };
        if out.code == 1 {
            out.refused = Some("cap-spent".into());
        }
        Ok(())
    })
}
