//! The review the layer does itself. Where the blueprint gives a color `reviewer: when-needed`
//! and nothing of a change is left for a reviewer to judge, launching one is a fixed cost that
//! buys nothing: the layer writes the `review` step, as it writes the build step of a merge of
//! corrected tests (decision 153). Anything a reviewer would have to read sends it to one.

use super::*;

/// Why no reviewer was needed, as the step and the command say it.
const LEGACY_NOTHING_LEFT: &str = "every gate that applied ran, with none failed, reported or left for afterwards; it touched the paths its brief planned and no other, in zones with no gates of their own and of the color of its brief; its builder declared no product decision; and it sealed nothing of its own";

/// What the layer computed of a change it reviews itself: where from, on which commit, and the
/// color of what the change touched.
pub(super) struct Reviewed {
    start: String,
    head: String,
    color: color::Colored,
}

/// Whether the layer reviews this change itself: what it computed, or which condition asks for a
/// reviewer. `None` where its color always gets one, as every color does unless the blueprint
/// its start holds says `when-needed`: what judges a change is never the copy's blueprint.
pub(super) fn judged(ctx: &Ctx, l: &Loaded) -> Option<Result<Reviewed, String>> {
    let p = &l.state.progress;
    if p.kind != Some(LogKind::Change) || l.state.next.step != "review" {
        return None;
    }
    let gates = p.last_gates.as_ref().filter(|g| g.passed)?;
    let (color, head) = (p.color.as_deref()?, gates.head.as_deref()?);
    let bp = l.project.blueprint_at(&gates.start)?;
    // Beside a check that is no machine gate the key changes nothing, as the blueprint's warning says.
    let legacy = bp.gate_key() == "checks";
    let needed = if legacy {
        !bp.reviewer_when_needed(color) || bp.judged_by_someone(color).is_some()
    } else {
        color != "green"
            || bp.front["colors"][color]["reviewer"] == "always"
            || bp.color_checks(color).iter().any(|id| {
                id != "brief-approval" && bp.check(id).is_none_or(|gate| gate.kind != "machine")
            })
    };
    if needed {
        return None;
    }
    let reviewed = |color| Reviewed {
        start: gates.start.clone(),
        head: head.to_string(),
        color,
    };
    Some(nothing_left(ctx, l, &bp, color, gates).map(reviewed))
}

/// The color of what the change touched, when nothing of it is left for a reviewer to judge, or
/// what is.
fn nothing_left(
    ctx: &Ctx,
    l: &Loaded,
    bp: &Blueprint,
    color: &str,
    gates: &state::GatesRun,
) -> Result<color::Colored, String> {
    let p = &l.state.progress;
    let legacy = bp.gate_key() == "checks";
    if !p.unwatched.is_empty() {
        return Err(format!("these paths crossed no gate: {}", p.unwatched.join(", ")));
    }
    let (root, start) = (&ctx.root, gates.start.as_str());
    let head = gates.head.as_deref().unwrap_or_default();
    let edits = super::sealing::builder_test_edits_at(ctx, l, bp, start, head)
        .map_err(|fail| fail.lines.join(" "))?;
    if !edits.is_empty() {
        return Err("the builder edited existing tests, and a reviewer must judge each one".into());
    }
    if !l.state.git.nature_expands.is_empty() {
        return Err(format!("a reviewer must check whether {} fits the {} nature",
            l.state.git.nature_expands.join(", "), p.nature()));
    }
    // Once a reviewer has reviewed it, every later review is a reviewer's: a finding stays open
    // until whoever found it looks again, whatever the fix undid of what brought them in.
    // The journal says so too where the layer refused the reviewer's report and wrote no step.
    let by_a_reviewer = |v: &Value| log::is_step(v, "review") && v["by"] != "layer";
    let launched = crate::journal::reviewer_launched(&l.project.journal_path(&l.state.id));
    if launched || l.entries.iter().filter_map(Entry::event).any(by_a_reviewer) {
        return Err("a reviewer was already launched for it, and every later review of it is a reviewer's".into());
    }
    // Its seal holds nothing of its own to read: no brief, no scenarios, no checks.
    if legacy && (p.sealed_any || !p.sealed.is_empty() || l.state.git.seal_tip.is_some()) {
        return Err("it has a seal of its own, with a brief, scenarios or checks to read".into());
    }
    let touched = touched(ctx, start, head).map_err(|fail| fail.lines.join(" "))?;
    let found = color::color_of_at(root, bp, &touched, None, None, "", Some(start))?;
    if !found.uncovered.is_empty() {
        return Err(format!("no zone covers {}", found.uncovered.join(", ")));
    }
    if found.color != color {
        return Err(format!("what it touched is {}, and its brief says {color}", found.color));
    }
    let own_gates = |z: &crate::blueprint::Zone| found.zones.contains_key(&z.id) && z.gates.is_some();
    if let Some(zone) = bp.zones().into_iter().find(own_gates) {
        return Err(format!("zone {} has gates of its own", zone.id));
    }
    if legacy {
        done_as_planned(root, &p.paths, &touched)?;
    }
    // A product choice the brief left open is checked against the rules by whoever reads them.
    match p.decisions.as_ref().map_or(0, Vec::len) {
        0 => {}
        1 => return Err("its builder declared a product decision, which is a reviewer's to check".into()),
        n => return Err(format!("its builder declared {n} product decisions, which are a reviewer's to check")),
    }
    // What the seal check leaves out, and a reviewer looks at by hand.
    let kept = |path: &&String| path.starts_with("gdd/log/") || *path == "gdd/backlog.md";
    if let Some(path) = touched.iter().find(kept) {
        return Err(format!("its branch touched {path}"));
    }
    let main = git::branch_ref(&git::main_branch(root));
    let base_held = p.base.as_deref().is_some_and(|base| git::is_ancestor(root, base, start));
    // What the branch carries before its start must be what main brought: the color reads start..head.
    if !base_held || !git::is_ancestor(root, start, &main) {
        return Err("between its base and its start there is more than what the main branch brought".into());
    }
    every_check_ran(l, bp, color, gates)?;
    Ok(found)
}

/// The change did what its brief planned and nothing else: every path it touched is a file the
/// brief named, and every file it named was touched. A change that edits another file of the same
/// zone passes every check and may be another change. A planned folder can't be matched: which of
/// its files the change should touch is a reviewer's to read.
fn done_as_planned(root: &Path, planned: &[String], touched: &[String]) -> Result<(), String> {
    // The log keeps the planned paths as they were given, `./` and closing `/` included.
    let named: Vec<String> = planned.iter().map(|given| color::clean_path(given).unwrap_or_else(|_| given.clone())).collect();
    let is_folder = |(given, path): &(&String, &String)| {
        let inside = format!("{path}/");
        given.trim().ends_with('/') || root.join(path).is_dir() || touched.iter().any(|file| file.starts_with(&inside))
    };
    if let Some((_, path)) = planned.iter().zip(&named).find(is_folder) {
        return Err(format!("its brief planned the folder {path}, and what the change should touch inside it is a reviewer's to read"));
    }
    if let Some(file) = touched.iter().find(|file| !named.contains(file)) {
        return Err(format!("it touched {file}, which its brief didn't plan"));
    }
    match named.iter().find(|path| !touched.contains(path)) {
        Some(path) => Err(format!("its brief planned {path}, which it didn't touch")),
        None => Ok(()),
    }
}

/// Its gates ran every check of the color that applied, the seal among them, and none of them
/// reported, was left for afterwards or stayed out for another reason. A check that only reports
/// sends the change to a reviewer whatever it said: its output is the reviewer's to read.
fn every_check_ran(l: &Loaded, bp: &Blueprint, color: &str, gates: &state::GatesRun) -> Result<(), String> {
    let step = l.entries.get(gates.line - 1).and_then(Entry::event);
    let list = |key: &str| step.and_then(|v| v[key].as_array()).into_iter().flatten();
    if let Some(g) = list("gates").find(|g| g["reports"] == true) {
        let check = str_of(g, "gate");
        return Err(format!("the gate {check} only reports, and what it reported is a reviewer's to read"));
    }
    if let Some(check) = list("left").next().and_then(Value::as_str) {
        return Err(format!("the gate {check} was left for afterwards"));
    }
    let ran = |check: &str| list("gates").any(|g| str_of(g, "gate") == check);
    let not_touched = |check: &str| {
        let out = list("skipped").find(|s| str_of(s, "gate") == check);
        out.is_some_and(|s| {
            let why = str_of(s, "why");
            why.starts_with(gates::NOT_TOUCHED) || why == gates::NO_TOUCHED_TESTS
        })
    };
    let mut asked = if bp.gate_key() == "gates" {
        bp.checks().into_iter().filter(|c| c.kind == "machine" && c.triggered_by("touch")).map(|c| c.id).collect()
    } else {
        bp.color_checks(color)
    };
    asked.push("seal".into());
    match asked.iter().find(|check| !ran(check) && !(*check != "seal" && not_touched(check))) {
        Some(check) => Err(format!("the gate {check} applied and didn't run")),
        None => Ok(()),
    }
}

/// `gdd launch <id> review` where nothing is left for a reviewer to judge: the layer writes the
/// `review` step itself, with `by: layer`, and says that nobody was launched and why. Where
/// something is, it says which, and the reviewer is launched as on any other color.
pub(super) fn review(ctx: &Ctx, l: &Loaded, id: &str, out: &mut Out) -> R<bool> {
    let began = std::time::Instant::now();
    let reviewed = match judged(ctx, l) {
        None => return Ok(false),
        Some(Err(asks)) => {
            out.say(format!("a reviewer is launched: {asks}"));
            return Ok(false);
        }
        Some(Ok(reviewed)) => reviewed,
    };
    let Reviewed { start, head, color: c } = reviewed;
    let report = super::brief::report_obj(
        "gdd",
        Some(env!("CARGO_PKG_VERSION")),
        None,
        None,
        1 + l.state.progress.reviews,
        "pass",
        "none",
        Some(began.elapsed().as_secs_f64()),
        None,
    );
    let color = json!({"on": "touched", "start": start, "head": head, "zones": c.zones.keys().collect::<Vec<_>>(), "uncovered": c.uncovered, "floor": c.floor, "color": c.color, "why": c.why});
    let why = if l.bp.gate_key() == "checks" {
        LEGACY_NOTHING_LEFT
    } else {
        "the change is green, every touched path was looked at by a machine gate, and no review evidence is outstanding"
    };
    let m = obj(vec![
        ("step", json!("review")),
        ("report", report),
        ("color", color),
        ("verdict", json!("pass")),
        ("ran", json!([])),
        ("findings", json!([])),
        ("closed", json!([])),
        ("by", json!("layer")),
        ("why", json!(why)),
    ]);
    let line = write(l, id, &new_event(id, "step", &time::now_string(), m))?;
    out.say(format!(
        "no reviewer was launched: {why}. Nothing is left for a reviewer to judge, so the layer wrote the review step itself, line {line}: pass, {}",
        c.color
    ));
    out.fact("by", "layer");
    out.fact("line", line);
    // The journal tells this launch from one that brought a reviewer in.
    out.journal = Some(json!({"by": "layer"}));
    Ok(true)
}
