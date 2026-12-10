//! The brief step: the color of a change, written before anyone builds.

use super::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub struct BriefArgs<'a> {
    pub orchestrator: Option<&'a str>,
    pub paths: &'a [String],
    pub goal: Option<&'a str>,
    pub nature: Option<&'a str>,
    pub retires: bool,
    pub retirement: Option<&'a str>,
    pub color: Option<&'a str>,
    pub why: &'a str,
    pub files: &'a [String],
    pub level: Option<&'a str>,
    pub skill_version: Option<&'a str>,
    /// The person's request, word for word.
    pub request: Option<&'a str>,
    /// A file that holds it, for words a shell would change.
    pub request_file: Option<&'a str>,
    /// Why the change is dropped: the brief step then ends it, with its `result` `stopped`.
    pub stop: Option<&'a str>,
    /// The shipped change it fixes (decision 143).
    pub fixes: Option<&'a str>,
    pub undoes: Option<&'a str>,
    /// The setup item of the backlog its gates wait for: the gate a risk it brings needs
    /// (decision 146).
    pub waits_for: Option<&'a str>,
    /// What a change with no brief file promises to whoever uses the product: `--expected`,
    /// `--signal` and `--where`, all three or none.
    pub promise: [Option<&'a str>; 3],
    /// Why the request is one thing, at the first brief of a change (decision 178).
    pub one_thing: Option<&'a str>,
    /// The change whose log holds the person's answer to the question of parts this one is part of.
    pub part_of: Option<&'a str>,
    /// With `--stop`, the whole message to the person, as a file the layer reads.
    pub message: Option<&'a str>,
}

/// The words the message that sets aside a change whose caps are spent has at most.
pub const STOP_WORDS: usize = 150;

/// A URL may carry a query. A question after the link (including its closing punctuation)
/// still asks the person something, as does an opening question mark anywhere in the message.
fn question_mark(text: &str) -> Option<char> {
    if text.contains('¿') {
        return Some('¿');
    }
    let tokens = text.split(|c: char| c.is_whitespace() || "«»“”‘’()[]<>`\"'".contains(c));
    for token in tokens {
        if let Some((path, _)) = token.split_once('?') {
            let url = path.starts_with('/') || path.starts_with("./") || path.starts_with("../")
                || path.starts_with("https://") || path.starts_with("http://");
            if !url || token.trim_end_matches(['.', ',', '!', ':', ';']).ends_with('?')
            {
                return Some('?');
            }
        }
    }
    None
}

/// The message that tells the person a change whose caps are spent was set aside, when they left
/// it to the orchestrator: read before it is sent, it asks nothing and has `STOP_WORDS` at most.
/// Where nothing is spent it may come too, and is read the same. Returns its words.
fn stop_message(id: &str, path: Option<&str>, needed: bool) -> R<Option<usize>> {
    let again = |path: &str| format!("gdd brief {id} --stop \"<what is left>\" --message {path}");
    let Some(path) = path else {
        return match needed {
            true => Err(Fail::refuse(
                "message-uncounted",
                format!("the caps of {id} are spent and the person left it to you: the message that tells them it is set aside is read before it is sent, and none was given"),
                format!("write the whole message to a file, such as .gdd/stop.txt, which is never committed: what works and what is left for later, in {STOP_WORDS} words at most and with no question, since they left it to you. Then: {}", again(".gdd/stop.txt")),
            )),
            false => Ok(None),
        };
    };
    let text = std::fs::read(path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| Fail::missing(path, format!("{path}: the message can't be read: {e}")))?;
    if let Some(mark) = question_mark(&text) {
        return Err(Fail::refuse(
            "asks-a-question",
            format!("{path} holds a question ({mark}): the person left it to you, so the message says what was set aside and asks them nothing"),
            format!("say it without asking, and give it again: {}", again(path)),
        ));
    }
    let words = text.split_whitespace().count();
    if words > STOP_WORDS {
        return Err(Fail::refuse(
            "too-long",
            format!("{path} has {words} words, and the message that sets aside a change whose caps are spent has {STOP_WORDS} at most"),
            format!("say what works and what is left for later, and give it again: {}", again(path)),
        ));
    }
    Ok(Some(words))
}

/// How the first brief of a change took its request, one thing or parts (decision 178): the
/// person's answer to a question of parts in its log, whatever it was, `--one-thing` with why, or
/// `--part-of` the change whose log holds that answer. Above green and when it fixes nothing, one
/// of them is needed; elsewhere what is given is kept. On red while the project has shipped no
/// new change, or past the plan's scenarios per change, only the person's answer says a new change
/// is one thing (decisions 368 and 373). A later version can carry the agreement that split it.
/// `retry` is the brief again, without either flag.
fn parts_of(l: &Loaded, id: &str, a: &BriefArgs, (color, new): (&str, bool), retry: &str, out: &mut Out) -> R<Option<Value>> {
    let p = &l.state.progress;
    if let Some(open) = p.open_ask().filter(|q| q.of == "parts") {
        return Err(parts_wait(id, open, retry));
    }
    if let Some(ask) = p.parts_revision() {
        if !ask.agreed_parts.iter().any(|part| part == id) {
            return Err(part_not_agreed(id, id, ask));
        }
        return Ok(Some(json!({"asked": ask.line})));
    }
    if log_kind(id) != LogKind::Change || p.brief_line.is_some() {
        if a.one_thing.or(a.part_of).is_some() {
            out.say(format!("--one-thing and --part-of are for the first brief of a change, and {id} is briefed: nothing of them was kept"));
        }
        return Ok(None);
    }
    let one_thing = a.one_thing.map(|why| why_one_thing(why, retry)).transpose()?;
    if let Some(other) = a.part_of {
        part_of(l, id, other, retry)?;
    }
    if let Some(ask) = p.parts_answer().filter(|ask| !ask.agreed_parts.is_empty())
        && !ask.agreed_parts.iter().any(|part| part == id)
    {
        return Err(part_not_agreed(id, id, ask));
    }
    // Only the person says a new change goes whole when it is red and the project's first, or when
    // it holds more scenarios than the plan's cap (decisions 368 and 373). With no brief yet there
    // is nothing to count: a new change is refused for its brief first.
    let count = scenario_count(l, id, a.files);
    let cap = l.bp.cap(color, "scenarios_per_change");
    let fixes_nothing = a.fixes.is_none_or(|f| f == "none");
    let first_red = l.bp.gate_key() == "checks" && color == "red" && !crate::ship::has_shipped_new(&l.project, Some(id));
    let over = count.zip(cap).filter(|(n, cap)| *n as i64 > *cap);
    let persons = new && fixes_nothing && !a.files.is_empty() && (first_red || over.is_some());
    let kept = match (super::events::parts_answer(l), one_thing, a.part_of) {
        (Some((line, _)), _, _) => json!({"asked": line}),
        (None, _, None) if persons => return Err(persons_word(id, color, count, over.map(|(_, cap)| cap), retry)),
        (None, Some(why), _) => json!({"one_thing": why}),
        (None, None, Some(other)) => json!({"part_of": other}),
        (None, None, None) if l.bp.gate_key() == "gates" || color == "green" || !fixes_nothing => return Ok(None),
        (None, None, None) => {
            return Err(Fail::refuse(
                "parts-undecided",
                format!("{id} is {color}: before its first brief, the layer reads whether the request is one thing or holds several things of value to whoever uses the product, as gdd-brief's \"One request, one change\" says, and nothing says it yet"),
                parts_ways(id, retry),
            ));
        }
    };
    Ok(Some(kept))
}

/// How many scenarios a first brief holds: its header's list, or what its features tag for it.
fn scenario_count(l: &Loaded, id: &str, files: &[String]) -> Option<usize> {
    let read = |f: &str| std::fs::read_to_string(l.project.root.join(f)).ok();
    scenarios(&l.state.progress, id, read).map(|s| s.len()).filter(|n| *n > 0).or_else(|| {
        let n: usize = files.iter().filter(|f| f.ends_with(".feature")).filter_map(|f| read(f))
            .map(|text| feature(&text, true).scenarios.iter().filter(|s| s.for_brief(id) == Some(true)).count())
            .sum();
        (n > 0).then_some(n)
    })
}

/// Whether a new change goes whole or in parts is the person's to say, asked with how many
/// scenarios it holds: a reason of the orchestrator's or a judgment's is not their answer. `over`
/// is the plan's cap the brief went past, if it did.
fn persons_word(id: &str, color: &str, count: Option<usize>, over: Option<i64>, retry: &str) -> Fail {
    let scenarios = count.map(|n| format!("{n} scenario{}", if n == 1 { "" } else { "s" }));
    let held = scenarios.as_ref().map_or_else(String::new, |s| format!(" with {s}"));
    let said = scenarios.map_or_else(|| color.to_owned(), |s| format!("{s}, {color}"));
    let why = match over {
        Some(cap) => format!("{id} is {color}{held}, past the plan's {cap} scenarios per change: a change of four to eight goes faster"),
        None => format!("{id} is red{held} and the project's first change"),
    };
    Fail::refuse(
        "parts-undecided",
        format!("{why}, and whether it goes whole or in parts is the person's to say: a reason of the orchestrator's or a judgment's is not their answer"),
        format!("ask them, saying how many scenarios it holds and proposing first the smallest piece someone can use, as gdd-brief's references/proposing-parts.md says: gdd ask {id} --of parts \"{said}: <the proposal, in a line>\", record their answer, whatever it is, with gdd answer {id} \"<their words>\", with --part <id> for each agreed part only on a clear yes, then: {retry}"),
    )
}

/// The three ways a first brief says how it took its request.
fn parts_ways(id: &str, retry: &str) -> String {
    format!(
        "one of the three, as gdd-brief's references/proposing-parts.md says: propose parts to the person, gdd ask {id} --of parts \"<the proposal, in a line>\", record their answer, whatever it is, with gdd answer {id} \"<their words>\", with --part <id> for each agreed part only on a clear yes, then brief; or, when it is one thing, say why: {retry} --one-thing \"<why it is one thing>\"; or, for one of the parts a question in another change's log proposed and the person answered: {retry} --part-of <the change whose log holds their answer>"
    )
}

/// What `gdd color` tells the orchestrator before it writes the brief of a change above green.
pub(super) fn parts_first(id: &str) -> String {
    format!(
        "before you write its brief, decide whether the request is one thing or holds several things of value to whoever uses the product, as gdd-brief's \"One request, one change\" says: propose parts to the person, gdd ask {id} --of parts \"<the proposal, in a line>\", and record their answer, whatever it is, with gdd answer {id} \"<their words>\" with --part <id> for each agreed part only on a clear yes; or, when it is one thing, its first brief says why, --one-thing \"<why it is one thing>\"; or, for one of the parts a question in another change's log proposed and the person answered, --part-of <the change whose log holds their answer>. Its first brief is refused without one of the three, unless it fixes a shipped change"
    )
}

/// A question of parts that waits is the person's: nothing is briefed past it.
fn parts_wait(id: &str, open: &state::Ask, then: &str) -> Fail {
    Fail::refuse(
        "needs-person",
        format!("the question of parts of line {} waits for the person, in the log of {id}: {}", open.line, open.what),
        format!("record their answer, whatever it is: gdd answer {id} \"<their words>\". On a clear yes add --part <id> for each agreed part. Then: {then}"),
    )
}

/// Why the request is one thing: one line of three words or more, with no placeholder left in it.
fn why_one_thing(why: &str, retry: &str) -> R<String> {
    let line = why.trim();
    let words = line.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
    if words >= 3 && !line.contains('\n') && gates::unfilled(line).is_none() {
        return Ok(line.to_string());
    }
    Err(Fail::refuse(
        "bad-reason",
        format!("--one-thing takes why the request is one thing, one line of three words or more with no placeholder left in it, and {why:?} isn't that"),
        format!("say why in a line, such as a detail it can't be used without, or that the person asked for it whole: {retry} --one-thing \"<why it is one thing>\""),
    ))
}

/// `--part-of` names a change whose log holds the person's answer to a question of parts.
fn part_of(l: &Loaded, id: &str, other: &str, retry: &str) -> R<()> {
    check_product_id(other)?;
    let q = state::Progress::of(other, &l.project.read_log(other));
    if log_kind(other) == LogKind::Change {
        if let Some(open) = q.open_ask().filter(|a| a.of == "parts") {
            return Err(parts_wait(other, open, &format!("{retry} --part-of {other}")));
        }
        if let Some(ask) = q.parts_answer() {
            return if ask.agreed_parts.iter().any(|part| part == id) {
                Ok(())
            } else {
                Err(part_not_agreed(id, other, ask))
            };
        }
    }
    Err(Fail::refuse(
        "parts-undecided",
        format!("--part-of names the change whose log holds the person's answer to a question of parts, and the log of {other} holds no answer to a question of parts"),
        parts_ways(id, retry),
    ))
}

fn part_not_agreed(id: &str, parent: &str, ask: &state::Ask) -> Fail {
    let way = if let Some(line) = ask.legacy_parts_line {
        format!("if the person asks to void the old answer, run gdd correct {parent} --line {line} --void --who \"<name>\" --why \"<their words>\", then gdd answer {parent} \"<their words>\" with --part <id> for each agreed part")
    } else if ask.agreed_parts.is_empty() {
        format!("keep the request whole under {parent}")
    } else {
        format!("brief the agreed parts: {}", ask.agreed_parts.join(", "))
    };
    Fail::refuse("part-not-agreed", format!("the answer to line {} in {parent} names no part {id}", ask.line), way)
}

/// The three flags of a promise, in the order `BriefArgs::promise` holds them.
const PROMISE: [&str; 3] = ["--expected", "--signal", "--where"];

/// What a change with no brief file promises, as a brief file's `## Closing it` would be kept:
/// the three lines, in the person's words. All three or none, and none beside a brief file, which
/// says it itself.
fn promised(a: &BriefArgs) -> R<Option<Value>> {
    let mut lines = vec![];
    for (flag, value) in PROMISE.iter().zip(a.promise) {
        lines.extend(super::closing::one_line(flag, value)?);
    }
    match lines.as_slice() {
        [] => Ok(None),
        [_, _, _] if !a.files.is_empty() => Err(Fail::usage(
            "with a brief file, its `## Closing it` says how the change closes: --expected, --signal and --where are for a change with no brief file",
        )),
        [expected, signal, place] => Ok(Some(json!({"expected": expected, "signal": signal, "where": place}))),
        _ => Err(Fail::usage(
            "--expected, --signal and --where go together: all three, or none for a change that promises nothing to whoever uses the product",
        )),
    }
}

pub(super) fn goals_answered(entries: &[Entry]) -> R<()> {
    let progress = state::Progress::of("blueprint", entries);
    if let Some(ask) = progress.open_ask().filter(|ask| ask.of == "goals") {
        return Err(Fail::refuse(
            "needs-person",
            format!("the first-version goals wait for the person. {}", ask.what),
            "gdd answer blueprint \"<their words>\"",
        ));
    }
    Ok(())
}

pub fn goal(ctx: &Ctx, id: &str, what: &str, know: &str, place: &str) -> Out {
    run_change(ctx, "blueprint", "goal", |out| {
        check_id(id)?;
        let line = |flag, value| super::closing::one_line(flag, Some(value)).map(Option::unwrap);
        let goal = json!({
            "id": id, "what": line("what the goal is for", what)?,
            "know": line("--know", know)?, "where": line("--where", place)?,
        });
        let l = load_attempt(ctx, "blueprint", "goal", out)?;
        goals_answered(&l.entries)?;
        if let Some(kept) = recorded_goal(&l.entries, id) {
            if kept != &goal {
                return Err(Fail::refuse(
                    "goal-exists",
                    format!("the blueprint log already holds goal {id}: {}", kept["what"]),
                    "use that goal in gdd brief <change> --goal <goal-id>, or give the new goal its own id",
                ));
            }
        } else {
            let event = new_event("blueprint", "goal", &time::now_string(), obj(vec![("goal", goal.clone())]));
            out.fact("line", write(&l, "blueprint", &event)?);
        }
        show_goal(out, &goal);
        Ok(())
    })
}

pub(super) fn recorded_goal<'a>(entries: &'a [Entry], id: &str) -> Option<&'a Value> {
    log::events(entries).into_iter().find_map(|(_, v)| {
        (log::kind(v) == "goal" && v["goal"]["id"] == id).then_some(&v["goal"])
    }).or_else(|| {
        let (_, release) = crate::closing::release_goal(entries)?;
        (release["goal"]["id"] == id).then_some(&release["goal"])
    })
}

pub(super) fn show_goal(out: &mut Out, goal: &Value) {
    out.say(format!(
        "goal {}. {}. Look for {} in {}.",
        str_of(goal, "id"), str_of(goal, "what"), str_of(goal, "know"), str_of(goal, "where")
    ));
    out.fact("goal", goal.clone());
}

fn goal_for(l: &Loaded, id: &str, a: &BriefArgs, nature: &str, closing: Option<&Value>, retry: &str) -> R<Option<Value>> {
    if let Some(goal) = a.goal {
        check_id(goal)?;
        if a.promise.iter().any(Option::is_some) {
            return Err(Fail::usage("--goal links an existing goal. --expected, --signal and --where record an implicit goal instead"));
        }
        return recorded_goal(&l.project.read_log("blueprint"), goal).cloned().map(Some).ok_or_else(|| {
            Fail::refuse(
                "unknown-goal",
                format!("the blueprint log holds no goal {goal}"),
                format!("gdd goal {goal} \"<what for>\" --know \"<how you will know it helped>\" --where \"<where you will look>\", then {retry}"),
            )
        });
    }
    let p = &l.state.progress;
    let implicit = closing.and_then(|c| {
        Some(json!({
            "id": id, "what": c["expected"].as_str()?, "know": c["signal"].as_str()?,
            "where": c["where"].as_str()?, "implicit": true,
        }))
    });
    let goal = if a.promise[0].is_some() {
        implicit
    } else {
        p.goal.as_ref().filter(|goal| goal["implicit"] != true).cloned().or(implicit).or_else(|| p.goal.clone())
    };
    if goal.is_none() && nature == "new" && (p.base.is_none() || p.nature() != "new") {
        return Err(Fail::refuse(
            "goal-required",
            format!("{id} is new and its brief needs to say what the change is for"),
            format!("gdd goal <goal-id> \"<what for>\" --know \"<how you will know it helped>\" --where \"<where you will look>\", then {retry} --goal <goal-id>"),
        ));
    }
    Ok(goal)
}

/// A dropped change: a `brief` step whose `result` is `stopped`, with why. It moves nothing: no
/// color, no seal, no `<start>`. A new brief takes the change up again.
fn brief_stopped(l: &Loaded, id: &str, why: &str, a: &BriefArgs, out: &mut Out) -> R<()> {
    if !a.paths.is_empty() || !a.files.is_empty() || a.color.is_some() {
        return Err(Fail::usage(
            "--stop drops the change: it takes no --paths, no --color and no files",
        ));
    }
    let why = why.trim();
    if why.is_empty() {
        return Err(Fail::usage("--stop says why the change is dropped"));
    }
    // Its caps are spent, and nobody asked the person: they left it to the orchestrator.
    let delegated = l.state.next.blocked.as_deref() == Some("cap-spent") && !l.state.progress.limit_deferred;
    let words = stop_message(id, a.message, delegated)?;
    let version = l.state.progress.version.unwrap_or(1);
    let level = a.level.unwrap_or("standard");
    let ev = new_event(
        id,
        "step",
        &time::now_string(),
        obj(vec![
            ("step", json!("brief")),
            ("version", json!(version)),
            (
                "report",
                report_obj(
                    "gdd-brief",
                    a.skill_version.or(Some(env!("CARGO_PKG_VERSION"))),
                    Some(level),
                    None,
                    round_of(&l.state),
                    "stopped",
                    "none",
                    None,
                    None,
                ),
            ),
            ("files", json!({})),
            ("seal", Value::Null),
            (
                "stop",
                json!({"reason": why, "needs": "a new brief, to take it up again"}),
            ),
        ]),
    );
    let mut ev = ev;
    if let Some(words) = words {
        ev["words"] = json!(words);
    }
    let line = write(l, id, &ev)?;
    out.say(format!(
        "{id} is dropped: wrote the brief step, stopped, line {line}"
    ));
    if let (Some(path), Some(words)) = (a.message, words) {
        out.act(format!(
            "send the person {path} as it is, {words} words, with nothing before it or after it: what you add goes into the file and is counted"
        ));
    }
    out.fact("line", line);
    Ok(())
}

/// Why a change of a color the blueprint still has as `provisional` waits (decision 141).
pub(super) fn provisional_said(color: &str) -> String {
    format!(
        "what a {color} change goes through is still the template's proposal: the blueprint's provisional names {color}, and the person decides it when the first one comes"
    )
}

/// What the orchestrator does about it: one question to the person, with its proposal.
pub(super) fn provisional_way(color: &str) -> String {
    format!(
        "ask them once, with what you propose, as gdd-prepare's references/provisional.md says: gdd ask blueprint --of blueprint \"<what a {color} change would go through, and what you propose>\". Their answer goes into the blueprint, with {color} out of provisional"
    )
}

/// Whether the project-wide setup isn't done, so that one change of the product goes alongside it.
/// A backlog with no `standing-checks` row counts as not done, as it always did for a new brief.
pub(super) fn standing_pending(ctx: &Ctx) -> R<bool> {
    let (_, text) = read_backlog(ctx)?;
    Ok(backlog::standing_checks(&backlog::items(&text)) != Some("done"))
}

/// The colors still provisional, in the copy's blueprint or in the main branch's: a color leaves
/// the list once the person's decision is on the main branch, not with an edit of the copy.
pub(super) fn provisional_colors(ctx: &Ctx, bp: &Blueprint) -> Vec<String> {
    let mut colors = bp.provisional();
    let on_main = main_blueprint(ctx).map(|b| b.provisional()).unwrap_or_default();
    for c in on_main {
        if !colors.contains(&c) {
            colors.push(c);
        }
    }
    colors
}

/// The state of an item of the backlog, when the backlog has it.
pub(super) fn item_state(ctx: &Ctx, item: &str) -> R<Option<String>> {
    let (_, text) = read_backlog(ctx)?;
    Ok(backlog::items(&text).into_iter().find(|i| i.id == item).map(|i| i.state))
}

/// A change whose brief waits for a gate the person dropped goes back to a new version of its
/// brief: dropping the gate settled nothing of the risk the change brings, and releases nothing.
pub(super) fn dropped_wait(ctx: &Ctx, l: &Loaded, id: &str) -> Option<state::Next> {
    let p = &l.state.progress;
    if l.bp.gate_key() != "checks" || log_kind(id) != LogKind::Change || p.shipped.is_some() || p.brief_stopped.is_some() {
        return None;
    }
    let item = p.waits_for.as_deref()?;
    let why = super::items::dropped(ctx, item)?;
    Some(state::Next {
        step: "brief".into(),
        blocked: Some("waits-for".into()),
        say: format!(
            "{item}, the gate {id} waited for, was dropped {why}. That settles nothing of the risk {id} brings: it goes back to a new version of its brief"
        ),
        command: without_its_gate(id, p.color_now() == Some("red")),
    })
}

/// The way on for a change whose wait for a gate would end without the gate, as gdd-brief's
/// references/new-risk.md says: another gate, or stopping the change, and where it isn't red,
/// going on without it, its color raised and the gap written in its brief. What is red never goes
/// without its gate.
fn without_its_gate(id: &str, red: bool) -> String {
    let way = format!(
        "the person decides, asked once with what you propose, and a new version of the brief says it: another gate for that risk, as an item of its own (gdd backlog add gates-<zone>-<n> --setup --what \"<the gate>\" --color <color>), then gdd brief {id} <files> --waits-for <that item>; or stopping the change: gdd brief {id} --stop \"<their words>\""
    );
    if red {
        return format!("{way}. What is red never goes without its gate");
    }
    format!(
        "{way}; or, if they'd rather not wait, going on without it: write under \"What it won't do yet\" that no gate covers that risk, and gdd brief {id} <files> --color <the color that risk asks> --waits-for none"
    )
}

/// What a change briefed alongside the project's gates waits for before its gates: the checks, and
/// once they hold, taking them in before its first gates run, so that nothing gets through without
/// them (decision 140). A change briefed once they held waits for nothing here.
pub(super) fn standing_hold(ctx: &Ctx, l: &Loaded, id: &str) -> R<Option<state::Next>> {
    let p = &l.state.progress;
    if l.bp.gate_key() != "checks" || log_kind(id) != LogKind::Change {
        return Ok(None);
    }
    // The gate a risk it brings needs, which its brief said it waits for (decision 146).
    if let Some(item) = &p.waits_for {
        if let Some(back) = dropped_wait(ctx, l, id) {
            return Ok(Some(back));
        }
        if item_state(ctx, item)?.as_deref() != Some("done") {
            return Ok(Some(state::Next {
                step: "wait".into(),
                blocked: Some("waits-for".into()),
                say: format!(
                    "{id} waits for {item} before its gates: the gate the risk it brings needs holds first, and then its gates judge it with that gate"
                ),
                command: format!("gdd next {item}"),
            }));
        }
        if p.gates_since_wait == 0
            && let Some((why, way)) = l.state.git.behind(id)
        {
            return Ok(Some(state::Next {
                step: "gates".into(),
                blocked: Some("waits-for".into()),
                say: format!("{item} holds: {id} takes it in before its first gates, since {why}"),
                command: way,
            }));
        }
    }
    if !p.alongside_standing {
        return Ok(None);
    }
    if standing_pending(ctx)? {
        return Ok(Some(state::Next {
            step: "wait".into(),
            blocked: Some("project-gates".into()),
            say: format!(
                "{id} waits for the project's gates before its gates: once they hold, it takes them in and its gates judge it with them"
            ),
            command: "gdd next standing-checks".into(),
        }));
    }
    if p.gates_ever == 0
        && let Some((why, way)) = l.state.git.behind(id)
    {
        return Ok(Some(state::Next {
            step: "gates".into(),
            blocked: Some("project-gates".into()),
            say: format!("the project's gates hold: {id} takes them in before its first gates, since {why}"),
            command: way,
        }));
    }
    Ok(None)
}

/// The setup items of the backlog a change would go ahead of, once changes can start: the own
/// gate of a zone it touches, or a check its color asks for and its files would run. They are
/// named and nothing is refused: whether the zone already has behavior to test, or the check
/// something to judge, is the orchestrator's to say.
pub(super) fn setup_ahead(
    ctx: &Ctx,
    bp: &Blueprint,
    change: &color::Colored,
    files: &[String],
    out: &mut Out,
) {
    if bp.gate_key() != "checks" {
        return;
    }
    let text = read_backlog(ctx).map(|(_, text)| text).unwrap_or_default();
    let items = backlog::items(&text);
    let mut ahead = vec![];
    // Also while the project's gates are set up: a change goes alongside them (decision 140).
    let waiting = items.iter().filter(|i| !matches!(i.state.as_str(), "done" | "dropped"));
    for item in waiting {
        let (id, state) = (&item.id, &item.state);
        let what = if let Some(check) = id.strip_prefix("standing-checks-") {
            let runs = |k: &crate::blueprint::Check| {
                k.when.is_empty()
                    || git::match_paths(&ctx.root, files, &k.when).map_or(true, |m| !m.is_empty())
            };
            (bp.color_asks(&change.color, check) && bp.checks().iter().any(|k| k.id == check && runs(k)))
                .then(|| {
                    format!(
                        "the gate {check}, which {} asks for, isn't set up yet ({id}, {state}): it comes before a change that needs it, unless it still waits for something to judge",
                        change.color
                    )
                })
        } else {
            super::launching::gate_zone(id)
                .filter(|zone| change.zones.contains_key(*zone))
                .map(|zone| {
                    format!(
                        "zone {zone}'s own gate isn't set up yet ({id}, {state}): once the zone has behavior to test, it comes before any further change there"
                    )
                })
        };
        if let Some(what) = what {
            out.say(format!("{what}: gdd next {id}"));
            ahead.push(id.clone());
        }
    }
    out.fact("setup_ahead", json!(ahead));
}

struct Scenario<'a> {
    line: usize,
    title: &'a str,
    block: Vec<&'a str>,
    rule: Option<usize>,
    has_id: bool,
    whens: usize,
}

impl<'a> Scenario<'a> {
    fn tags(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.block
            .iter()
            .take_while(|line| line.starts_with('@'))
            .flat_map(|line| line.split_whitespace())
    }

    /// Older cases can carry just their id. A case naming another brief belongs to that brief.
    fn for_brief(&self, id: &str) -> Option<bool> {
        let mut briefs = self.tags().filter_map(|tag| tag.strip_prefix("@brief:")).peekable();
        briefs.peek()?;
        Some(briefs.any(|brief| brief == id))
    }
}

/// A rule of a feature: whose it is, its heading, and the criterion of a ticket it came from, when
/// a `@from:<ticket>#<criterion>` tag says so.
struct Rule<'a> {
    label: &'static str,
    heading: &'a str,
    from: Option<&'a str>,
    proof_tags: BTreeSet<&'a str>,
}

#[derive(Default)]
struct Feature<'a> {
    rules: BTreeMap<usize, Rule<'a>>,
    scenarios: Vec<Scenario<'a>>,
}

/// The rules and the scenarios of a feature file, read line by line. A scenario's block is its
/// tags, its heading and every line under it, without indentation, blank lines or comments.
fn feature(text: &str, include_tagged_headings: bool) -> Feature<'_> {
    let mut result = Feature::default();
    let mut current: Option<&mut Scenario> = None;
    let mut tags: Vec<&str> = Vec::new();
    let mut rule = None;
    let mut fence = None;
    for (i, line) in text.lines().map(str::trim).enumerate() {
        // A doc string is the text of its step: no line in it is a heading, a tag or a step.
        let mark = ["\"\"\"", "```"].into_iter().find(|m| line.starts_with(m));
        if fence.is_some() || mark.is_some() {
            if fence.is_none() {
                fence = mark;
            } else if fence == mark {
                fence = None;
            }
            if let Some(s) = current.as_mut() {
                s.block.push(line);
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('@') {
            tags.push(line);
            continue;
        }
        let heading = line.split_once(':').map(|(key, _)| key);
        // A scenario id can also mark a heading written in another language.
        let words = || tags.iter().flat_map(|line| line.split_whitespace());
        let has_id = words().filter_map(|tag| tag.strip_prefix("@id:")).any(crate::valid_id);
        if matches!(heading, Some("Scenario" | "Scenario Outline" | "Example"))
            || include_tagged_headings && has_id && heading.is_some() && !matches!(heading, Some("Feature" | "Rule"))
        {
            tags.push(line);
            result.scenarios.push(Scenario {
                line: i + 1,
                title: line,
                block: std::mem::take(&mut tags),
                rule,
                has_id,
                whens: 0,
            });
            current = result.scenarios.last_mut();
        } else if matches!(heading, Some("Feature" | "Rule")) {
            rule = None;
            // A rule with no text is no rule: there is nothing in it to approve.
            if heading == Some("Rule") && line != "Rule:" {
                let words = || tags.iter().flat_map(|t| t.split_whitespace());
                let from = words()
                    .filter_map(|t| t.strip_prefix("@from:"))
                    .find(|t| !t.is_empty());
                let label = words()
                    .find_map(|t| match t {
                        "@assumed" => Some("yours"),
                        "@question" => Some("later"),
                        // What the change takes as true of something outside the product.
                        "@unverified" => Some("unchecked"),
                        _ => None,
                    })
                    .unwrap_or("rule");
                result.rules.insert(
                    i + 1,
                    Rule {
                        label,
                        heading: line,
                        from,
                        proof_tags: BTreeSet::new(),
                    },
                );
                rule = Some(i + 1);
            }
            current = None;
        } else if let Some(s) = current.as_mut() {
            // Steps, tables and examples, with the tags of the examples.
            s.block.append(&mut tags);
            s.block.push(line);
            s.whens += usize::from(line.split_whitespace().next() == Some("When"));
        }
        tags.clear();
    }
    result
}

/// A correction replaces one literal on one step of the named scenario.
pub(super) fn correct_value(text: &str, id: &str, case: &str, from: &str, to: &str) -> Result<Option<String>, String> {
    let parsed = feature(text, true);
    let mut named = parsed.scenarios.iter().filter(|scenario| scenario.for_brief(id) != Some(false)
        && scenario.tags().any(|tag| tag.strip_prefix("@id:") == Some(case)));
    let Some(scenario) = named.next() else { return Ok(None) };
    let step = |line: &str| ["Given ", "When ", "Then ", "And ", "But "].iter()
        .find_map(|keyword| line.strip_prefix(keyword)).is_some_and(|body| body.contains(from));
    let steps: Vec<_> = scenario.block.iter().copied().filter(|line| step(line)).collect();
    let [line] = steps.as_slice() else {
        return Err(format!("{case} needs one step containing the old value"));
    };
    if named.next().is_some() || line.match_indices(from).count() != 1 {
        return Err(format!("the old value or scenario {case} is ambiguous"));
    }
    let end = parsed.scenarios.iter().find(|next| next.line > scenario.line)
        .map_or(usize::MAX, |next| next.line.saturating_sub(1));
    let mut replaced = false;
    let corrected = text.split_inclusive('\n').enumerate().map(|(i, raw)| {
        if !replaced && i >= scenario.line && i < end && raw.trim() == *line {
            replaced = true;
            raw.replacen(from, to, 1)
        } else {
            raw.to_owned()
        }
    }).collect();
    Ok(replaced.then_some(corrected))
}

/// Check a model draft before it can move a seal.
pub(super) fn validate_draft(id: &str, text: &str) -> R<()> {
    let draft = feature(text, false);
    let mut ids = BTreeSet::new();
    if text.lines().filter(|line| line.trim_start().starts_with("Feature:")).count() != 1
        || draft.scenarios.is_empty()
        || draft.scenarios.iter().any(|case| {
            let mut names = case.tags().filter_map(|tag| tag.strip_prefix("@id:"));
            let unique = names.next().is_some_and(|tag| crate::valid_id(tag) && ids.insert(tag))
                && names.next().is_none();
            let briefs = case.tags().filter_map(|tag| tag.strip_prefix("@brief:"));
            case.rule.is_none() || case.whens != 1 || !case.block.iter().any(|line| line.starts_with("Then "))
                || !briefs.eq([id]) || !unique
        })
    {
        return Err(Fail::refuse("scenario-form",
            "the draft needs one Feature, with scenarios under named Rules, one When, a Then, and a unique @id tag linked to the brief",
            format!("gdd judge {id} scenarios, then gdd run {id}")));
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct ScenarioSpec {
    pub tags: Vec<String>,
    pub text: String,
}

/// An explicit empty list counts as zero. With neither a list nor tagged cases there is no count.
pub(super) fn scenarios(
    p: &state::Progress,
    id: &str,
    read: impl Fn(&str) -> Option<String>,
) -> Option<BTreeMap<String, ScenarioSpec>> {
    let mut result = BTreeMap::new();
    let mut listed = false;
    if let Some(text) = read(&format!("gdd/briefs/{id}.md"))
        && let Some((front, _)) = crate::blueprint::split_front_matter(&text)
        && let Ok(brief) = crate::blueprint::read_yaml(front)
        && let Some(ids) = brief["scenarios"].as_array()
    {
        listed = true;
        for id in ids.iter().filter_map(Value::as_str) {
            result.insert(id.to_owned(), ScenarioSpec::default());
        }
    }
    for file in p.brief_files.keys().filter(|f| f.starts_with("features/")) {
        let Some(text) = read(file) else { continue };
        for scenario in feature(&text, true).scenarios {
            let Some(case) = scenario.tags().find_map(|tag| tag.strip_prefix("@id:")) else { continue };
            if listed && !result.contains_key(case) {
                continue;
            }
            if scenario.for_brief(id).unwrap_or_else(|| result.get(case).is_some_and(|s| s.text.is_empty())) {
                let tags = scenario.tags().map(str::to_owned).collect();
                result.insert(case.to_owned(), ScenarioSpec { tags, text: scenario.block.join("\n") });
            }
        }
    }
    (listed || !result.is_empty()).then_some(result)
}

fn confirmation(scenario: &Scenario<'_>) -> String {
    scenario.tags().filter(|tag| *tag != "@observed")
        .chain(scenario.block.iter().copied().skip_while(|line| line.starts_with('@')))
        .collect::<Vec<_>>().join("\n")
}

pub(super) fn observed_order(id: &str, scenario: &str, started: bool) -> String {
    let confirm = format!("have the person run gdd confirm {id} {scenario} --who <person>, then seal the confirmed scenario");
    if started {
        confirm
    } else {
        format!("start with gdd brief {id} --nature debt without feature files, then {confirm}")
    }
}

pub(super) fn check_observed(id: &str, file: &str, text: &str, original: &str, confirmations: Option<&[Entry]>) -> R<()> {
    let changed = changed_feature(text, original);
    for s in &changed.scenarios {
        if s.tags().any(|tag| tag == "@observed") {
            let scenario = s.tags().find_map(|tag| tag.strip_prefix("@id:")).filter(|s| crate::valid_id(s));
            let started = confirmations.is_some_and(|entries| log::events(entries).into_iter()
                .rfind(|(_, event)| log::is_step(event, "brief")).is_some_and(|(_, event)| event["nature"] == "debt"));
            let confirm = observed_order(id, scenario.unwrap_or("<scenario>"), started);
            let instead = if scenario.is_none() {
                format!("give the observed scenario a unique @id. Then {confirm}")
            } else if confirmations.is_none() {
                format!("use ordinary tags for intended behavior. To record existing behavior, {confirm}")
            } else {
                confirm
            };
            return Err(Fail::refuse("observed", format!("{file}:{} still has an observed scenario", s.line), instead));
        }
    }
    if let Some(entries) = confirmations {
        let events = log::events(entries);
        for s in changed.scenarios {
            let case = s.tags().find_map(|tag| tag.strip_prefix("@id:")).filter(|s| crate::valid_id(s));
            let confirmed = case.is_some_and(|case| {
                let snapshot = confirmation(&s);
                events.iter().any(|(_, v)| log::kind(v) == "confirm" && v["scenario"] == case
                    && v["file"] == file.trim_start_matches("./") && v["text"] == snapshot)
            });
            if !confirmed {
                return Err(Fail::refuse("observed", format!("{file}:{} needs the person's confirmation of the scenario as written", s.line),
                    format!("tag the scenario @observed with its @id, then {}", observed_order(id, case.unwrap_or("<scenario>"), true))));
            }
        }
    }
    Ok(())
}

pub(super) fn confirmed_texts(text: &str, id: &str, case: &str) -> Vec<(String, String)> {
    let tag = format!("@id:{case}");
    feature(text, true).scenarios.iter().filter(|s| {
        s.for_brief(id) != Some(false) && s.tags().any(|t| t == tag) && s.tags().any(|t| t == "@observed")
    }).map(|s| {
        let lines: Vec<_> = text.split_inclusive('\n').collect();
        let tags = lines[..s.line - 1].iter().rposition(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with(['@', '#'])
        }).map_or(0, |i| i + 1);
        let mut edited = String::new();
        for (i, line) in lines.into_iter().enumerate() {
            let body = line.trim_start();
            if (tags..s.line - 1).contains(&i) && body.starts_with('@') && body.split_whitespace().any(|word| word == "@observed") {
                let remaining: Vec<_> = body.split_whitespace().filter(|word| *word != "@observed").collect();
                if !remaining.is_empty() {
                    let end = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
                    edited.push_str(&line[..line.len() - body.len()]);
                    edited.push_str(&remaining.join(" "));
                    edited.push_str(end);
                }
            } else {
                edited.push_str(line);
            }
        }
        (edited, confirmation(s))
    }).collect()
}

/// The brief as a draft of its scenarios leaves it: its front matter's `version` the one the brief
/// step records, and its `scenarios` list, when it has one, the ids it listed that some feature of
/// the change still holds, then those the drafted features tag for it. A sealed header that went
/// on saying version 1 and 13 scenarios of 31 left 18 owed to nobody.
pub(super) fn redrafted_brief(text: &str, id: &str, version: i64, kept: &[String], drafted: &[String]) -> String {
    let Some((front, body)) = crate::blueprint::split_front_matter(text) else { return text.to_owned() };
    let listed = crate::blueprint::read_yaml(front).ok()
        .and_then(|yaml| yaml["scenarios"].as_array().cloned())
        .map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>());
    let held = |text: &String| feature(text, true).scenarios.into_iter()
        .filter_map(|s| s.tags().find_map(|t| t.strip_prefix("@id:")).map(str::to_owned)).collect::<Vec<_>>();
    let present: BTreeSet<String> = kept.iter().chain(drafted).flat_map(held).collect();
    let mut ids: Vec<String> = listed.iter().flatten().filter(|case| present.contains(*case)).cloned().collect();
    for text in drafted {
        for s in feature(text, true).scenarios.iter().filter(|s| s.for_brief(id) == Some(true)) {
            if let Some(case) = s.tags().find_map(|t| t.strip_prefix("@id:")) && !ids.iter().any(|i| i == case) {
                ids.push(case.to_owned());
            }
        }
    }
    let mut lines = vec![];
    let mut list_items = false;
    for line in front.lines() {
        // A list written as a block goes with its key.
        if list_items && (line.starts_with(' ') || line.starts_with('-')) {
            continue;
        }
        list_items = false;
        if line.starts_with("version:") {
            lines.push(format!("version: {version}"));
        } else if line.starts_with("scenarios:") && listed.is_some() {
            lines.push(format!("scenarios: [{}]", ids.join(", ")));
            list_items = true;
        } else {
            lines.push(line.to_owned());
        }
    }
    format!("---\n{}\n---\n{body}", lines.join("\n"))
}

/// The ids of the scenarios tagged `@brief:<id>` in the copy's feature files, in the order of their
/// files: what a draft of its brief lists, for the orchestrator to check (decision 217).
pub(super) fn tagged_ids(root: &Path, id: &str) -> Vec<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("features"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|f| f.extension().is_some_and(|e| e == "feature"))
        .collect();
    files.sort();
    let mut ids: Vec<String> = vec![];
    for text in files.iter().filter_map(|f| std::fs::read_to_string(f).ok()) {
        for s in feature(&text, true).scenarios.iter().filter(|s| s.for_brief(id) == Some(true)) {
            if let Some(case) = s.tags().find_map(|t| t.strip_prefix("@id:")).filter(|c| crate::valid_id(c))
                && !ids.iter().any(|i| i == case)
            {
                ids.push(case.to_string());
            }
        }
    }
    ids
}

fn changed_feature<'a>(text: &'a str, original: &str) -> Feature<'a> {
    let old = feature(original, false);
    let mut copies = HashMap::new();
    for s in old.scenarios {
        *copies.entry(s.block).or_insert(0usize) += 1;
    }
    let mut changed = feature(text, false);
    changed.scenarios.retain(|s| {
        if let Some(count) = copies.get_mut(&s.block).filter(|n| **n > 0) {
            *count -= 1;
            return false;
        }
        true
    });
    let touched: HashSet<_> = changed.scenarios.iter().filter_map(|s| s.rule).collect();
    let old_rules: HashSet<_> = old.rules.values().map(|r| r.heading).collect();
    changed
        .rules
        .retain(|line, r| touched.contains(line) || !old_rules.contains(r.heading));
    changed
}

fn check_form(ctx: &Ctx, base: &str, file: &str, out: &mut Out, faults: &mut Vec<String>) -> R<()> {
    // An old file can be in another encoding, and git gives the base the same way.
    let bytes =
        std::fs::read(ctx.root.join(file)).map_err(|e| crate::out::io(Path::new(file), e))?;
    let text = String::from_utf8_lossy(&bytes);
    let language = text
        .lines()
        .map(str::trim)
        .take_while(|line| line.is_empty() || line.starts_with('#'))
        .find_map(|line| line.strip_prefix("# language:"));
    if let Some(lang) = language.map(str::trim).filter(|lang| *lang != "en") {
        out.say(format!(
            "The layer cannot check the form of {file} because its language is {lang}."
        ));
        return Ok(());
    }
    let original = git::show(&ctx.root, base, file).unwrap_or_default();
    let changed = changed_feature(&text, &original);
    if changed.scenarios.is_empty() {
        out.say(format!("{file} has no new or changed scenarios."));
    }
    for s in changed.scenarios {
        let mut missing = Vec::new();
        if s.rule.is_none() {
            missing.push("Add a Rule: above this scenario.".into());
        }
        if !s.has_id {
            missing.push("Add a valid @id:<id> tag.".into());
        }
        if s.whens != 1 {
            missing.push(format!("Use exactly one When step (found {}).", s.whens));
        }
        if !missing.is_empty() {
            let reasons = missing.join(" ");
            faults.push(format!("{file}:{}: {}  {reasons}", s.line, s.title));
        }
    }
    Ok(())
}

/// Whether the person's yes to the brief is what the change waits for: the next step asks for it,
/// or its question is already open.
fn approval_is_due(l: &Loaded, id: &str) -> bool {
    let s = &l.state;
    s.next
        .command
        .starts_with(&format!("gdd ask {id} --of brief "))
        || s.next.step == "wait" && s.progress.open_ask().is_some_and(|a| a.of == "brief")
}

/// What a yes to the brief covers, from the sealed version the log names: a line for each rule the
/// change adds or changes and each decision its brief says the agent took, on red what it won't do
/// yet, and where to read them. No word count goes with them: with one, agents merged rules to fit
/// it.
pub(super) fn show_approval(l: &Loaded, id: &str, out: &mut Out) {
    if !approval_is_due(l, id) {
        return;
    }
    if let Some((guidance, lines)) = approval(l, id) {
        out.lines.extend(guidance);
        out.lines.extend(lines);
    }
}

/// The lines the message that asks for the brief's yes carries, while that question waits: asked
/// again, it carries them again.
pub(super) fn approval_again(l: &Loaded, id: &str) -> Option<Vec<String>> {
    let waits = l.state.next.step == "wait" && l.state.progress.open_ask().is_some_and(|a| a.of == "brief");
    approval(l, id).filter(|_| waits).map(|(_, lines)| lines)
}

/// The lines a yes to the brief covers, whether or not it is due.
/// Proposed behavior in the files as sealed for this brief. An earlier yes still covers a
/// proposal whose rule stays the same, even when its scenarios are edited.
pub(super) fn assumed_rules(l: &Loaded, brief: &Value, answered: Option<&Value>) -> Vec<String> {
    let root = &l.project.root;
    let mut rules = Vec::new();
    for (file, blob) in brief["files"].as_object().into_iter().flatten()
        .filter(|(file, _)| file.ends_with(".feature"))
    {
        let prior = answered.and_then(|brief| brief["files"][file].as_str());
        if prior.is_some() && prior == blob.as_str() {
            continue;
        }
        let Some(text) = blob.as_str().and_then(|blob| git::blob_text(root, blob)) else { continue };
        let original = l.state.progress.base.as_deref().and_then(|base| git::show(root, base, file))
            .unwrap_or_default();
        let agreed = prior.and_then(|blob| git::blob_text(root, blob)).unwrap_or_default();
        let old: BTreeSet<_> = [&original, &agreed].into_iter()
            .flat_map(|text| feature(text, false).rules.into_values())
            .filter(|rule| rule.label == "yours")
            .map(|rule| rule.heading)
            .collect();
        rules.extend(feature(&text, false).rules.into_values()
            .filter(|rule| rule.label == "yours" && !old.contains(rule.heading))
            .map(|rule| rule.heading.trim_start_matches("Rule:").trim().to_owned()));
    }
    rules
}

pub(super) fn approval_lines(l: &Loaded, id: &str) -> Option<Vec<String>> {
    approval(l, id).map(|(_, lines)| lines)
}

/// What the person is told to read their yes from, and the lines it covers.
fn approval(l: &Loaded, id: &str) -> Option<(Vec<String>, Vec<String>)> {
    let p = &l.state.progress;
    let brief = p.brief_line.and_then(|n| l.entries[n - 1].event())?;
    let files = brief["files"].as_object()?;
    let seal = brief["seal"].as_str().unwrap_or_default();
    let red_maintenance = p.color_now() == Some("red") && p.nature() != "new";
    if seal.is_empty() && !red_maintenance {
        return None;
    }
    let root = &l.project.root;
    let base = p.base.as_deref();
    let mut lines = Vec::new();
    if red_maintenance {
        let request = p.request.clone().or_else(|| {
            git::show(root, seal, &format!("gdd/briefs/{id}.md"))
                .and_then(|text| crate::project::section(&text, "Request").map(|request| request.trim().to_owned()))
        });
        lines.push(request.map_or_else(
            || "request: include the person's request in the approval message".into(),
            |request| format!("request: {request}"),
        ));
        lines.push(format!("nature: {}", p.nature()));
        let mut paths = p.paths.clone();
        if let (Some(start), Some(head)) = (p.start.as_deref(), l.state.git.head.as_deref())
            && let Some(base) = git::merge_base(root, start, head)
            && let Ok(touched) = git::diff_names(root, &base, head)
        {
            paths.extend(touched);
            paths.sort();
            paths.dedup();
        }
        lines.push(if paths.is_empty() { "paths: none recorded yet".into() } else { format!("paths: {}", paths.join(", ")) });
    }
    let mut found = red_maintenance;
    let mut from_ticket = false;
    for file in files.keys().filter(|f| f.ends_with(".feature")) {
        let Some(text) = git::show(root, seal, file) else {
            continue;
        };
        let original = base
            .and_then(|b| git::show(root, b, file))
            .unwrap_or_default();
        let changed = changed_feature(&text, &original);
        let mut headings = changed.rules;
        for s in changed.scenarios {
            let rule = headings.entry(s.rule.unwrap_or(s.line)).or_insert_with(|| Rule {
                label: "no rule",
                heading: s.title,
                from: None,
                proof_tags: BTreeSet::new(),
            });
            if s.for_brief(id) != Some(false) {
                rule.proof_tags.extend(s.tags().filter(|tag| matches!(*tag, "@property" | "@preserve")));
            }
        }
        for r in headings.into_values() {
            let title = r.heading.split_once(':').unwrap().1.trim();
            let proof_tags = r.proof_tags.into_iter().collect::<Vec<_>>().join(" ");
            let tags = if proof_tags.is_empty() { String::new() } else { format!(" ({proof_tags})") };
            found = true;
            lines.push(match r.from {
                Some(from) => format!("{}: {title}{tags} (from {from})", r.label),
                None => format!("{}: {title}{tags}", r.label),
            });
            from_ticket |= r.from.is_some();
        }
        lines.push(format!("read: {file}"));
    }
    // What the agent chose that no rule says, and what the person won't get yet, on every color:
    // that goes first (decision 376).
    let brief_file = format!("gdd/briefs/{id}.md");
    let mut wont: Vec<String> = vec![];
    if let Some(file) = files.keys().find(|f| f.trim_start_matches("./") == brief_file)
        && let Some(text) = git::show(root, seal, file)
    {
        let listed = |title: &str| crate::project::section(&text, title).map(|s| crate::project::items(&s)).unwrap_or_default();
        let said: Vec<String> = listed("Decisions").into_iter().map(|d| format!("yours: {d}")).collect();
        wont = listed("What it won't do yet").into_iter().map(|w| format!("won't do yet: {w}")).collect();
        if !said.is_empty() || !wont.is_empty() {
            found = true;
            lines.extend(said);
            lines.push(format!("read: {file}"));
        }
    }
    // What no zone covers was judged, not read from the plan: the person hears that, and where
    // its place was proposed.
    let uncovered: Vec<&str> = brief["color"]["uncovered"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !uncovered.is_empty() {
        found = true;
        let color = brief["color"]["color"].as_str().unwrap_or("its color");
        lines.push(format!(
            "judged: the plan covers no zone for {}, so you judged it {color} and proposed its place in the plan: say both, as your judgment",
            uncovered.join(", ")
        ));
    }
    if let Some(line) = brief.get("closing").and_then(crate::closing::approval_line) {
        found = true;
        lines.push(line);
    }
    if let Some((file, hash)) = p.gate_plan().filter(|_| !p.gate_plan_approved()) {
        found = true;
        lines.push(format!(
            "gate: {}. Show what it looks at and how it judges the change.",
            p.setup_gates.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
        // The seal's plan is the one the change reads: say how its install differs from main's.
        let main = git::branch_ref(&git::main_branch(&l.project.root));
        let on_main = l.project.checked_blueprint_at(&main).ok().flatten().and_then(|bp| bp.install());
        match l.bp.install() {
            install if install == on_main => {}
            Some(install) => lines.push(format!("install: {install}. It runs in every fresh copy before the gates.")),
            None => lines.push("install: taken away. Fresh copies get nothing set up before the gates.".into()),
        }
        lines.push(format!("read: {file} from the seal (git cat-file blob {hash})"));
    }
    if !found {
        return None;
    }
    // Which checks judge it by what it touches, where the blueprint has checks that look only at
    // some paths: kept by its brief step, said first.
    let paths_unknown = brief["color"]["paths"].as_array().is_some_and(Vec::is_empty)
        && !(l.state.git.head.is_some() && (p.built_since_brief() || p.nature() == "undo"));
    let by_what = checks_by_what(l, brief, paths_unknown);
    if let Some(line) = &by_what {
        lines.insert(0, line.clone());
    }
    let when = if p.round_protected && p.built_since_brief() {
        "Say that this build waits for their confirmation of the sealed scenarios before judging."
    } else {
        "Say that nothing is built until their yes."
    };
    let mut guidance = vec![format!("Their yes covers these lines. Tell them all in their words and language, in whole sentences: what they will notice, then what you chose, marking each 'yours' as yours and grouping the technical ones by what they protect while naming each, and what closes it. {when} Give each scenario a line of its own, name each file, and end with one question they can answer with a yes.")];
    if lines.iter().any(|line| line.starts_with("unchecked: ")) {
        guidance.push("Mark each 'unchecked' as something you took as true of the outside without seeing it.".into());
    }
    if !wont.is_empty() {
        guidance.push(WONT.into());
    }
    if from_ticket {
        guidance.push("Name the ticket and criterion each 'from' came from, and whose words they were.".into());
    }
    if by_what.is_some() {
        guidance.push(if paths_unknown {
            "Say which gates the layer will choose from what the change touches.".into()
        } else {
            "Say which gates judge this change by what it touches, and which don't apply to it, as the 'gates' line says, in their words.".into()
        });
    }
    // What a reader who saw only the brief took the change to do goes first, and only of the
    // version they are asked to approve: an earlier reading says nothing of what came after it.
    let understood = log::events(&l.entries)
        .into_iter()
        .rev()
        .filter(|(line, v)| p.brief_line.is_some_and(|b| *line > b) && step(v) == "reading"
            && matches!(log::result(v), "pass" | "fix"))
        .find_map(|(_, v)| v["understood"].as_str());
    if let Some(understood) = understood {
        guidance.push("Give 'understood' right after what it won't do yet: it is what a reader who saw only the brief took the change to do.".into());
        lines.insert(0, format!("understood: {understood}"));
    }
    lines.splice(0..0, wont);
    Some((guidance, lines))
}

/// The findings of the readings of this version of the brief that cite a rule of the constitution
/// and went to the brief, each as `<id> cites the constitution (<rule>)`.
fn constitution_to_answer(l: &Loaded) -> Vec<String> {
    let Some(brief) = l.state.progress.brief_line else {
        return vec![];
    };
    let readings = log::events(&l.entries).into_iter().filter(|(line, v)| *line > brief && step(v) == "reading"
        && matches!(log::result(v), "pass" | "fix"));
    let findings = readings.flat_map(|(_, v)| v["findings"].as_array().cloned().unwrap_or_default());
    findings
        .filter(|f| f["went"] == "brief")
        .filter_map(|f| {
            let rule = super::reports::constitution_cited(str_of(&f, "what"))?.to_string();
            Some(format!("{} cites the constitution ({rule})", str_of(&f, "id")))
        })
        .collect()
}

/// Touch gates whose path or test filter selects what they look at.
fn path_gates(bp: &Blueprint, color: &str) -> Vec<String> {
    let modern = bp.gate_key() == "gates";
    bp.checks().into_iter().filter(|gate| {
        gate.kind == "machine"
            && (!gate.when.is_empty() || bp.mutates_tests(&gate.id))
            && if modern { gate.triggered_by("touch") } else { bp.color_asks(color, &gate.id) }
    }).map(|gate| gate.id).collect()
}

fn checks_by_what(l: &Loaded, brief: &Value, paths_unknown: bool) -> Option<String> {
    let bp = &l.bp;
    let asked = path_gates(bp, str_of(&brief["color"], "color"));
    if paths_unknown {
        return (!asked.is_empty()).then(|| format!(
            "gates: the layer will choose from {} based on what the change touches", asked.join(", ")
        ));
    }
    let (looks, not): (Vec<_>, Vec<_>) = if bp.gate_key() == "gates" {
        // The current seal can add gates and tests after the brief recorded its estimate.
        let ctx = Ctx { root: l.project.root.clone(), ..Ctx::default() };
        let paths = gate_paths(&ctx, bp, &l.state).ok()?;
        let paths = super::gating::gate_touch_paths(l, &paths).ok()?;
        let tests = if asked.iter().any(|id| bp.mutates_tests(id)) {
            super::sealing::test_files(l, bp, paths.clone()).ok()?
        } else {
            Vec::new()
        };
        let mut looks = Vec::new();
        let mut not = Vec::new();
        for id in &asked {
            let gate = bp.check(id)?;
            let paths = if bp.mutates_tests(id) { &tests } else { &paths };
            let hits = gates::paths_for(&ctx.root, paths, &gate.when).ok()?;
            if hits.is_empty() {
                not.push(id.as_str());
            } else {
                looks.push(id.as_str());
            }
        }
        (looks, not)
    } else {
        let applying: Vec<&str> = brief["gates"].as_array()?.iter().filter_map(Value::as_str).collect();
        let looks = applying.iter().copied().filter(|id| {
            bp.check(id).is_some_and(|gate| gate.kind == "machine" && !gate.when.is_empty())
        }).collect();
        let not = asked.iter().map(String::as_str).filter(|id| !applying.contains(id)).collect();
        (looks, not)
    };
    let said = |ids: &[&str], one: &str, many: &str| format!("{} {}", ids.join(", "), if ids.len() == 1 { one } else { many });
    let mut parts = vec![];
    if !looks.is_empty() {
        parts.push(said(&looks, "looks at what it touches", "look at what it touches"));
    }
    if !not.is_empty() {
        parts.push(said(&not, "doesn't apply", "don't apply"));
    }
    (!parts.is_empty()).then(|| format!("gates: {}", parts.join("; ")))
}

/// How a brief's "What it won't do yet" reaches the person, first (decision 376).
const WONT: &str = "Start with each 'won't do yet', before anything else, as the consequence the brief gives, in their words, and ask whether it can wait: in one run a payment shipped with no order and no stock taken, and the person had approved it without hearing that.";

/// The `brief` step: the planned color from the paths, the base, the files with their hashes and
/// the seal's tip, which must hold those same files.
pub fn brief(ctx: &Ctx, id: &str, a: &BriefArgs) -> Out {
    record_brief(ctx, id, a, false)
}

pub(super) fn record_brief(ctx: &Ctx, id: &str, a: &BriefArgs, drafted: bool) -> Out {
    run_change(ctx, id, "brief", |out| {
        let mut l = load_attempt(ctx, id, "brief", out)?;
        if log_kind(id) == LogKind::Setup {
            return Err(Fail::refuse(
                "out-of-order",
                format!(
                    "{id} sets up gates and has no brief: its seal is made by the checks role, on gdd-seal/{id}"
                ),
                format!("gdd next {id}"),
            ));
        }
        check_product_id(id)?;
        if let Some(agent) = a.orchestrator {
            if agent.trim().is_empty() || agent.contains(['\n', '\r']) {
                return Err(Fail::usage("--orchestrator needs the agent's name on one line"));
            }
            super::thresholds::leave_seated_out_of_work(&l, id, agent)?;
        }
        if let Some(why) = a.stop {
            return brief_stopped(&l, id, why, a, out);
        }
        if l.state.next.blocked.as_deref() == Some("review-limit")
            || l.state.progress.open_ask().is_some_and(|ask| ask.of == "review-limit")
        {
            return Err(Fail::refuse("review-limit", &l.state.next.say, &l.state.next.command));
        }
        goals_answered(&l.project.read_log("blueprint"))?;
        let from_file = a.request_file
            .map(|file| std::fs::read_to_string(file).map_err(|e| crate::out::io(Path::new(file), e)))
            .transpose()?;
        let request = a.request.or(from_file.as_deref()).map(str::trim);
        if let Some(request) = request {
            let p = &l.state.progress;
            let logged = p.request.as_deref().or_else(|| {
                l.entries.iter().rev().filter_map(Entry::event).filter(|v| log::is_step(v, "brief"))
                    .find_map(|v| v["request"].as_str().filter(|s| !s.trim().is_empty()))
            });
            let changed = logged.map_or_else(|| {
                let Some(blob) = p.brief_files.get(&format!("gdd/briefs/{id}.md")) else { return false };
                let Some(text) = git::blob_text(&ctx.root, blob) else { return false };
                crate::project::section(&text, "Request").is_some_and(|words| {
                    // Brief templates quote the person's request.
                    let words = words.trim();
                    let words = words.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(words);
                    words != request
                })
            }, |words| words != request);
            if changed {
                return Err(Fail::refuse(
                    "request-recorded",
                    format!("{id} already holds the person's request word for word"),
                    "record a new goal with gdd goal and ask the person to decide, or start a new change",
                ));
            }
        }
        let nature = a.nature.unwrap_or_else(|| l.state.progress.nature());
        let undoes = if nature == "undo" {
            let target = a.undoes.or(l.state.progress.undoes.as_deref());
            super::sealing::undo_target(&l, id, target)?;
            target
        } else {
            if a.undoes.is_some() {
                return Err(Fail::refuse("undo-target", "--undoes belongs to an undo",
                    format!("run gdd brief {id} --nature undo --undoes <shipped-change>")));
            }
            None
        };

        let retirement = super::closing::one_line("--retirement", a.retirement)?
            .or_else(|| l.entries.iter().rev().filter_map(Entry::event)
                .find_map(|v| v["retirement"].as_str().map(str::to_owned)));
        let retires = a.retires || retirement.is_some() || l.state.progress.retires;
        if retires && !matches!(nature, "new" | "undo") {
            return Err(Fail::refuse(
                "retirement-nature", format!("changes with nature {nature} keep what must be true"),
                format!("brief the changed behavior with gdd brief {id} --nature new --retires --retirement \"<what stops being true>\""),
            ));
        }
        if retires && (retirement.is_none() || a.retires && a.retirement.is_none()) {
            return Err(Fail::refuse(
                "retirement-required", "the checks role needs to know what stops being true",
                format!("add --retirement \"<what stops being true>\" to gdd brief {id}"),
            ));
        }
        let promised = promised(a)?;
        if let Some(differs) = copy_differs(&l) {
            out.act(differs);
        }
        if let Some(item) = a.waits_for.filter(|w| *w != "none") {
            if l.bp.gate_key() == "gates" {
                return Err(Fail::refuse(
                    "waits-for",
                    "a gdd/2 change sets up its missing gate in its own checks step",
                    format!("gdd brief {id} <files>, then gdd next {id}"),
                ));
            }
            let (_, text) = read_backlog(ctx)?;
            let found = backlog::items(&text).into_iter().find(|i| i.id == item);
            let over = |i: &backlog::Item| matches!(i.state.as_str(), "done" | "dropped");
            if log_kind(item) != LogKind::Setup || found.as_ref().is_none_or(over) {
                return Err(Fail::usage(format!(
                    "--waits-for names a setup item of the backlog not done yet, a gates-<zone> or a standing-checks-<gate>, and {item} is none: add it first with gdd backlog add --setup"
                )));
            }
        }
        let mut trust_lost = vec![];
        if let Some(f) = undoes.or(a.fixes.filter(|f| *f != "none")) {
            check_product_id(f)?;
            let fixed = state::Progress::of(f, &l.project.read_log(f));
            if f == id || fixed.shipped.is_none() {
                return Err(Fail::usage(format!(
                    "--fixes names a change that shipped, and {f} is none: gdd next {f}"
                )));
            }
            if l.bp.zones().iter().any(|zone| zone.trusted_on.is_some()) {
                let gates = fixed.last_gates.as_ref();
                let paths = gates
                    .and_then(|g| touched(ctx, &g.start, g.head.as_deref()?).ok())
                    .or_else(|| {
                        let shipped = fixed.shipped_in.as_deref()?;
                        // The seal may have been pruned too. The brief's base still gives a
                        // range that includes every commit of a squash or rebase.
                        gates.map(|g| g.start.as_str()).into_iter()
                            .chain(fixed.base.as_deref())
                            .find_map(|start| touched(ctx, start, shipped).ok())
                    });
                if paths.is_none() {
                    out.act(format!("Git could not read the judged or shipped diff for {f}. This change revokes every trusted rule in the plan"));
                }
                trust_lost = color::trust_lost(&ctx.root, &l.bp, paths.as_deref()).map_err(Fail::usage)?;
                color::remove_lost_trust(&mut l.bp, trust_lost.iter());
            }
        }
        let starts = l.state.progress.briefs == 0 || l.state.progress.brief_stopped.is_some();
        // What a person dropped isn't taken up again by its id: that would be the routine going
        // on, not them changing their mind.
        if starts && let Some(why) = super::items::dropped(ctx, id) {
            let (said, way) = super::items::dropped_said(id, &why);
            return Err(Fail::refuse("out-of-order", said, way));
        }
        // Nor through another change whose brief names it as its item of the backlog.
        let item = l.project.brief(id).filter(|_| !a.files.is_empty());
        let item = item.and_then(|(front, _)| front["backlog"].as_str().map(str::to_string));
        if let Some(item) = item.as_deref() {
            check_product_id(item)?;
        }
        if let Some(item) = item
            && let Some(why) = super::items::dropped(ctx, &item)
        {
            let (said, way) = super::items::dropped_said(&item, &why);
            return Err(Fail::refuse("out-of-order", format!("the brief of {id} names {item} as its item of the backlog, and {said}"), way));
        }
        // While the project's gates are set up, one change of the product goes alongside them, and
        // its first gates wait for them (decision 140). That comes before `parallel`, whose room
        // a person would raise for nothing.
        let _admission = if starts && l.bp.parallel().is_some() {
            Some(locked_backlog(&ctx.root)?.0)
        } else {
            None
        };
        let alongside = l.bp.gate_key() == "checks" && log_kind(id) == LogKind::Change && standing_pending(ctx)?;
        if alongside
            && starts
            && let Some(other) = super::alongside::open_changes(ctx, Some(id)).first()
        {
            return Err(Fail::refuse(
                "project-gates",
                format!(
                    "while the project's gates are set up, one change of the product goes alongside them, and {} is that one",
                    other.id
                ),
                "gdd next standing-checks".to_string(),
            ));
        }
        if starts {
            super::alongside::room_for(ctx, &l.bp, id)?;
        }
        git_writes(ctx)?;
        let main = git::main_branch(&ctx.root);
        let seal_tip = l.state.git.seal_tip.clone();
        let base = match (&l.state.progress.base, &seal_tip) {
            (Some(b), _) => b.clone(),
            (None, Some(t)) => {
                git::merge_base(&ctx.root, t, &git::branch_ref(&main)).ok_or(Fail::missing(
                    format!("a commit both gdd-seal/{id} and {main} hold"),
                    format!("the seal and {main} share no commit"),
                ))?
            }
            (None, None) => {
                git::commit_of(&ctx.root, &git::branch_ref(&main)).ok_or(Fail::missing(
                    format!("refs/heads/{main}"),
                    format!("there is no {main} branch"),
                ))?
            }
        };
        let undo_edits = if let Some(head) = l.state.git.head.as_deref().filter(|_| undoes.is_some()) {
            let from = seal_tip.as_deref().or(l.state.git.main_tip.as_deref()).unwrap_or(&base);
            let start = git::merge_base(&ctx.root, from, head).unwrap_or_else(|| from.to_owned());
            let edits = super::sealing::builder_test_edits_at(ctx, &l, &l.bp, &start, head)?;
            Some((head.to_owned(), edits))
        } else {
            None
        };
        let (sealed, paths): (Vec<_>, Vec<_>) = a.paths.iter().partition(|f| {
            l.state
                .progress
                .sealed
                .contains_key(f.trim_start_matches("./"))
        });
        let retry_base = || {
            let files = gates::quote_words(a.files.iter().chain(sealed.iter().copied()));
            let mut command = format!("gdd brief {id}");
            if !files.is_empty() {
                command.push(' ');
                command.push_str(&files);
            }
            if !paths.is_empty() {
                let paths = gates::quote_words(paths.iter().copied());
                command.push_str(&format!(" --paths {paths}"));
            }
            for (flag, value) in [
                ("--color", a.color),
                ("--orchestrator", a.orchestrator),
                ("--why", Some(a.why)),
                ("--level", a.level),
                ("--skill-version", a.skill_version),
                ("--request", a.request),
                ("--request-file", a.request_file),
                ("--fixes", a.fixes),
                ("--waits-for", a.waits_for),
                ("--undoes", undoes),
                (PROMISE[0], a.promise[0]),
                (PROMISE[1], a.promise[1]),
                (PROMISE[2], a.promise[2]),
                ("--goal", a.goal),
                ("--nature", a.nature),
            ] {
                if let Some(value) = value.filter(|v| !v.is_empty()) {
                    command.push_str(&format!(" {flag} {}", gates::quote(value)));
                }
            }
            if retires {
                command.push_str(" --retires");
                if let Some(what) = &retirement {
                    command.push_str(&format!(" --retirement {}", gates::quote(what)));
                }
            }
            (files, command)
        };
        let retry_commands = || {
            let (files, mut command) = retry_base();
            for (flag, value) in [("--one-thing", a.one_thing), ("--part-of", a.part_of)] {
                if let Some(value) = value {
                    command.push_str(&format!(" {flag} {}", gates::quote(value)));
                }
            }
            (files, command)
        };
        if let Some(&f) = sealed.first() {
            return Err(Fail::refuse(
                "sealed-path",
                format!(
                    "{f} is sealed for {id}: it judges the change and is not one of its paths. What follows --paths counts as a path"
                ),
                retry_commands().1,
            ));
        }
        // What its last review found holds through a new brief, as its own color does.
        let logged = l.state.progress.color_now();
        let mut c = color::color_of_at(&ctx.root, &l.bp, a.paths, a.color, logged, a.why,
            seal_tip.as_deref().or(Some(&base)))
            .map_err(Fail::usage)?;
        let starting = if a.paths.is_empty() && logged.is_none() { "yellow" } else { &c.floor };
        if l.bp.gate_key() == "gates" && a.why.trim().is_empty()
            && a.color.is_some_and(|color| crate::color_rank(color) > crate::color_rank(starting)
                && crate::color_rank(color) > logged.and_then(crate::color_rank))
        {
            return Err(Fail::refuse(
                "raise-reason",
                "raising the color above the one the paths and the log give needs a reason",
                format!("{} --why \"<what raises the risk>\"", retry_commands().1),
            ));
        }
        if retires && !l.state.progress.retires {
            c.color = retirement_color(&c.color).into();
            c.why = if c.why.is_empty() {
                "it retires something that was true".into()
            } else {
                format!("{}; it retires something that was true", c.why)
            };
        }
        if undo_edits.as_ref().is_some_and(|(_, edits)| !edits.is_empty()) {
            c.color = crate::higher(&c.color, "yellow").to_owned();
            c.floor = crate::higher(&c.floor, "yellow").to_owned();
        }
        let mut undoing = if l.bp.gate_key() == "gates" || c.color == "red" {
            undoing_of(ctx, &l, id, a.files)
        } else {
            Ok(None)
        };
        if l.bp.gate_key() == "gates" {
            let irreversible = color::irreversible_path(&ctx.root, &l.bp, a.paths).map_err(Fail::usage)?;
            let declares_no_way_back = undoing.as_ref().map_or_else(
                |why| why.contains("it gives both `Undo:` and `No way back:`"),
                |read| read.as_ref().is_some_and(|v| v["no_way_back"].is_string()),
            );
            if let Some(path) = irreversible.as_ref().filter(|_| !declares_no_way_back) {
                undoing = Err(format!("the plan marks {path} irreversible, so the brief needs `No way back:`"));
            }
            if declares_no_way_back || irreversible.is_some() {
                c.color = "red".into();
                c.floor = "red".into();
                c.why = "there is no way back".into();
            }
        }
        if let Some(asked) = a.color
            && crate::color_rank(asked) < crate::color_rank(&c.color)
        {
            out.say(format!(
                "the color is {}, not {asked}: judgment can raise the floor, never lower it",
                c.color
            ));
        }
        // What a color asks is the person's, and the first yes left it for the first change of
        // that color (decision 141).
        if provisional_colors(ctx, &l.bp).contains(&c.color) {
            return Err(Fail::refuse(
                "provisional",
                provisional_said(&c.color),
                format!(
                    "{}; once they approve it and it is on the main branch: {}",
                    provisional_way(&c.color),
                    retry_commands().1
                ),
            ));
        }
        // On red, a change that waits for its gate goes on only with it: never `--waits-for none`.
        if l.bp.gate_key() == "checks"
            && let Some(item) = l.state.progress.waits_for.as_deref()
            && a.waits_for == Some("none")
            && c.color == "red"
            && item_state(ctx, item)?.as_deref() != Some("done")
        {
            return Err(Fail::refuse(
                "out-of-order",
                format!("{id} is red, and what is red never goes without its gate: --waits-for none would let it go without {item}"),
                without_its_gate(id, true),
            ));
        }
        let retry_after_edit = |files: &str, command: &str| {
            if seal_tip.is_some() || c.color == "red" {
                format!("gdd seal {id} {files}\n{command}")
            } else {
                command.to_owned()
            }
        };
        let parts_color = if matches!(nature, "new" | "debt") && !retires { &c.color } else { "green" };
        let parts = parts_of(&l, id, a, (parts_color, nature == "new"), &retry_base().1, out)?;
        // A file the log already holds with this content stays valid: only what is new is checked.
        let logged = |f: &String| {
            let held = &l.state.progress.brief_files;
            let had = held.get(f).or_else(|| held.get(f.trim_start_matches("./")));
            git::hash_object(&ctx.root, f).ok().as_ref() == had
        };
        let mut faults = Vec::new();
        for file in a
            .files
            .iter()
            .filter(|f| f.ends_with(".feature") && !logged(f))
        {
            if let Ok(text) = std::fs::read_to_string(ctx.root.join(file)) {
                let original = git::show(&ctx.root, &base, file.trim_start_matches("./")).unwrap_or_default();
                if text != original {
                    check_observed(id, file, &text, &original, (nature == "debt").then_some(&l.entries))?;
                }
            }
            check_form(ctx, &base, file, out, &mut faults)?;
        }
        if !faults.is_empty() {
            let (files, retry) = retry_commands();
            return Err(Fail::refuse(
                "scenario-form",
                format!("Some scenarios need a correction.\n{}", faults.join("\n")),
                format!(
                    "Fix the listed scenarios, then run:\n{}", retry_after_edit(&files, &retry)
                ),
            ));
        }
        let paths = a.files.iter().map(|file| color::clean_path(file).map_err(Fail::usage)).collect::<R<Vec<_>>>()?;
        if seal_tip.is_none() && !paths.is_empty() {
            super::sealing::check_brief_paths(&l, &paths, &base)?;
        }
        let mut files = Map::new();
        for f in paths {
            let h = if seal_tip.is_some() {
                git::hash_object(&ctx.root, &f)
            } else {
                git::out(&ctx.root, &["hash-object", "-w", "--", &f])
            }.map_err(|_| {
                Fail::missing(f.to_string(), format!("{f} is not in the working copy"))
            })?;
            if let Some(tip) = &seal_tip {
                match git::blob_at(&ctx.root, tip, &f) {
                    Some(b) if b == h => {}
                    // A copy older than the seal most likely missed what was sealed after it, and
                    // takes the seal's; going back to it is sealing it on purpose (decision 207).
                    Some(b) => {
                        let (older, instead) = match super::sealing::restore_from_seal(&ctx.root, id, tip, &f) {
                            Some(restore) => (
                                ", a version the seal held before and has replaced since",
                                format!("{restore}, or to go back to that version on purpose: gdd seal {id} {f}"),
                            ),
                            None => ("", format!("gdd seal {id} {f}")),
                        };
                        return Err(Fail::refuse(
                            "seal-mismatch",
                            format!(
                                "{f} is {} in the working copy and {} on the seal{older}",
                                git::short(&h),
                                git::short(&b)
                            ),
                            instead,
                        ));
                    }
                    None => {
                        return Err(Fail::refuse(
                            "seal-mismatch",
                            format!("{f} is not on gdd-seal/{id}"),
                            format!("gdd seal {id} {}", a.files.join(" ")),
                        ));
                    }
                }
            }
            files.insert(f.clone(), json!(h));
        }
        // A reading found a rule of the constitution the brief left out, and sent it to the brief:
        // the version after it gives that rule its scenario.
        let cited = constitution_to_answer(&l);
        if !cited.is_empty() {
            let gives = files.iter().filter(|(file, _)| file.ends_with(".feature")).any(|(file, blob)| {
                let text = blob.as_str().and_then(|hash| git::blob_text(&ctx.root, hash)).unwrap_or_default();
                let original = l.state.progress.brief_files.get(file).and_then(|hash| git::blob_text(&ctx.root, hash))
                    .or_else(|| git::show(&ctx.root, &base, file)).unwrap_or_default();
                !changed_feature(&text, &original).scenarios.is_empty()
            });
            if !gives {
                let (files, retry) = retry_commands();
                return Err(Fail::refuse(
                    "out-of-order",
                    format!(
                        "{}, and the reading sent it to the brief: this version adds or changes no scenario, so nothing checks that rule yet",
                        cited.join("; ")
                    ),
                    format!(
                        "give the rule it cites its scenario, under a Rule: in the change's feature file, then run:\n{}", retry_after_edit(&files, &retry)
                    ),
                ));
            }
        }
        // A new change needs a brief to lead to the scenarios and their checks.
        if nature == "new" && files.is_empty() && !l.state.progress.has_brief()
            && (l.bp.gate_key() == "gates" || c.color != "green" && !retires)
        {
            let named = "<the brief and its scenarios>";
            let retry = retry_commands().1.replacen(
                &format!("gdd brief {id}"),
                &format!("gdd brief {id} {named}"),
                1,
            );
            return Err(Fail::refuse(
                "no-brief",
                format!(
                    "{id} is {} and needs its brief and its scenarios before this step",
                    c.color
                ),
                format!(
                    "Write gdd/briefs/{id}.md and its scenarios as gdd-brief says, then run:\n{}", retry_after_edit(named, &retry)
                ),
            ));
        }
        let closing = match closing_of(ctx, &l, id, a.files, logged) {
            Ok(c) => promised.or(c),
            Err(why) => {
                let brief = format!("gdd/briefs/{id}.md");
                let (mut files, mut retry) = retry_commands();
                if !a.files.iter().any(|f| f.trim_start_matches("./") == brief) {
                    files = format!("{brief} {files}");
                    retry = retry.replacen(
                        &format!("gdd brief {id} "),
                        &format!("gdd brief {id} {brief} "),
                        1,
                    );
                }
                return Err(Fail::refuse(
                    "closing-form",
                    why,
                    format!(
                        "Add to {brief}, in the person's words:\n{}\nThen run:\n{}",
                        crate::closing::FORM, retry_after_edit(&files, &retry)
                    ),
                ));
            }
        };
        let goal = goal_for(&l, id, a, nature, closing.as_ref(), &retry_commands().1)?;
        // On red the layer reads how the change is undone, or that it can't be, as it reads how
        // it closes: free text said either, and "it can't be undone" read as a way back.
        let undoing = if c.color == "red" {
            match undoing {
                Ok(read) => read,
                Err(why) => {
                    let (files, retry) = retry_commands();
                    return Err(Fail::refuse(
                        "undoing-form",
                        why,
                        format!(
                            "Add to gdd/briefs/{id}.md one of the two lines, in the person's words:\n{}\nThen run these commands.\ngdd seal {id} {files}\n{retry}",
                            crate::project::UNDOING_FORM
                        ),
                    ));
                }
            }
        } else if l.bp.gate_key() == "gates" {
            undoing.ok().flatten()
        } else {
            None
        };
        // With no brief file and no promise, nothing waits for a verdict: the orchestrator is told
        // when that is wrong, since it holds the request and the layer doesn't judge its words.
        let asked = a.request.is_some() || a.request_file.is_some();
        let promises_nothing = goal.is_none() && closing.is_none() && a.files.is_empty() && asked;
        // Where no approval is due, the person hears what will close it all the same.
        let closes = closing
            .as_ref()
            .filter(|_| !l.bp.color_asks(&c.color, "brief-approval"))
            .and_then(crate::closing::approval_line);
        let version = if l.state.progress.brief_line.is_some() {
            let prev = l.state.progress.version.unwrap_or(1);
            if files.is_empty() { prev } else { prev + 1 }
        } else {
            1
        };
        let version = l
            .project
            .brief(id)
            .and_then(|(f, _)| f["version"].as_i64())
            .filter(|_| !files.is_empty() && (!drafted || l.state.progress.brief_line.is_none()))
            .unwrap_or(version);
        let level = a.level.map(str::to_string).unwrap_or_else(|| {
            if c.color == "red" {
                "deep".into()
            } else {
                "standard".into()
            }
        });
        // The machine gates it will go through, by its color and by what its paths touch: said
        // here, as gdd color says them, and kept beside its color.
        let mut planned: Vec<String> = color::planned_paths(&ctx.root, a.paths)
            .map(|stands| stands.into_iter().flat_map(|(_, files)| files).collect())
            .unwrap_or_default();
        planned.sort();
        planned.dedup();
        let (plan, _) = super::zones::plan_for(out, &ctx.root, &l.bp, &c, &planned)?;
        let applying: Vec<&str> = plan.iter().filter(|p| p.skipped.is_none()).map(|p| p.check.as_str()).collect();
        let colorobj = json!({
            "on": "planned",
            "base": base,
            "paths": a.paths,
            "zones": c.zones.keys().collect::<Vec<_>>(),
            "uncovered": c.uncovered,
            "floor": c.floor,
            "color": c.color,
            "why": c.why,
        });
        let on_branch = seal_tip.is_none() && !l.state.progress.sealed_any && c.color != "red"
            && log_kind(id) == LogKind::Change;
        let mut branch_start = None;
        let mut seal_tip = seal_tip;
        if !files.is_empty() && seal_tip.is_none() && !l.state.progress.sealed_any {
            let wants_checks = retires || matches!(nature, "new" | "fix" | "checks" | "debt");
            let files: Vec<_> = files.keys().cloned().collect();
            if !on_branch {
                let added = super::sealing::seal_brief(ctx, id, &base, &files, out)?;
                seal_tip = Some(added);
            } else if !wants_checks {
                let commit = super::sealing::branch_brief(ctx, &l, id, &base, &files)?;
                if l.state.git.head.is_none() && l.state.progress.last_build.is_none() {
                    branch_start = Some(commit);
                }
            }
        }
        let seal_field = if files.is_empty() {
            Value::Null
        } else {
            json!(seal_tip)
        };
        // A step that names no file keeps the brief the change has: writing none would drop its
        // scenarios, and with them the checks step.
        let kept_files = if files.is_empty() {
            let held = &l.state.progress.brief_files;
            held.iter().map(|(f, h)| (f.clone(), json!(h))).collect()
        } else {
            files.clone()
        };
        let scenarios_confirmed = l.bp.gate_key() == "gates"
            && kept_files.keys().any(|file| file.ends_with(".feature"))
            && kept_files.iter().filter(|(file, _)| file.ends_with(".feature")).all(|(file, hash)| {
                let original = git::show(&ctx.root, &base, file).unwrap_or_default();
                hash.as_str().and_then(|blob| git::blob_text(&ctx.root, blob)).is_some_and(|text| {
                    check_observed(id, file, &text, &original, Some(&l.entries)).is_ok()
                })
            });
        let mut ev = new_event(
            id,
            "step",
            &time::now_string(),
            obj(vec![
                ("step", json!("brief")),
                ("version", json!(version)),
                (
                    "report",
                    report_obj(
                        "gdd-brief",
                        // The skills and the layer are released together: its version stands for
                        // theirs when the orchestrator names none.
                        a.skill_version.or(Some(env!("CARGO_PKG_VERSION"))),
                        Some(&level),
                        None,
                        round_of(&l.state),
                        &c.color,
                        "none",
                        None,
                        None,
                    ),
                ),
                ("color", colorobj),
                ("gates", json!(applying)),
                ("files", Value::Object(kept_files)),
                ("seal", seal_field),
            ]),
        );
        if on_branch {
            ev["branch_checks"] = json!(true);
            if let Some(start) = branch_start {
                ev["branch_start"] = json!(start);
            }
        }
        if l.state.progress.checks_read_brief
            || l.state.progress.brief_line.is_none() && l.bp.gate_key() == "gates"
        {
            ev["checks_read_brief"] = json!(true);
        }
        if drafted {
            ev["drafted"] = json!(true);
        }
        if alongside {
            ev["alongside"] = json!("standing-checks");
        }
        if let Some(parts) = parts {
            ev["parts"] = parts;
        }
        if let Some(agent) = a.orchestrator {
            ev["orchestrator"] = json!(agent.trim());
        }
        // `none` takes back what an earlier version said (decision 146).
        match a.fixes {
            Some("none") => ev["fixes"] = Value::Null,
            Some(f) => ev["fixes"] = json!(f),
            None => {}
        }
        if !trust_lost.is_empty() {
            ev["trust_lost"] = json!(trust_lost);
        }
        match a.waits_for.or(l.state.progress.waits_for.as_deref()) {
            Some("none") => ev["waits_for"] = Value::Null,
            Some(item) => {
                ev["waits_for"] = json!(item);
                out.say(format!("{id} waits for {item} before its gates: it can be built meanwhile"));
            }
            None => {}
        }
        if let Some(r) = request.filter(|r| !r.is_empty()) {
            ev["request"] = json!(r);
        }
        let markdown = format!("gdd/briefs/{id}.md");
        let request_at = |blob: &str| {
            git::blob_text(&ctx.root, blob)
                .and_then(|text| crate::project::section(&text, "Request"))
                .map(|words| words.trim().trim_matches('"').to_owned())
        };
        let previous = l.state.progress.brief_files.get(&markdown).map(String::as_str);
        let revised = ev["files"][&markdown].as_str();
        if previous.zip(revised).is_some_and(|(old, new)| old != new
            && request_at(old).zip(request_at(new)).is_some_and(|(old, new)| old != new))
        {
            ev["request_changed"] = json!(true);
        }
        ev["nature"] = json!(nature);
        if scenarios_confirmed {
            ev["scenarios_confirmed"] = json!(true);
        }
        if undoes.is_some() || l.state.progress.undoes.is_some() {
            ev["undoes"] = json!(undoes);
        }
        if let Some((head, edits)) = undo_edits {
            ev["head"] = json!(head);
            ev["test_edits"] = json!(edits);
        }
        if let Some(raised) = a.color {
            ev["raised_color"] = json!(if a.retires && !l.state.progress.retires {
                retirement_color(raised)
            } else {
                raised
            });
        }
        if retires {
            ev["retires"] = json!(true);
            if let Some(retirement) = retirement {
                ev["retirement"] = json!(retirement);
            }
        }
        if let Some(goal) = &goal {
            ev["goal"] = goal.clone();
        }
        if let Some(c) = closing {
            ev["closing"] = c;
        }
        if let Some(read) = undoing {
            ev["undoing"] = read;
        }
        // What it takes as true of the outside without anyone having checked it stays in the
        // step: the commit of the seal may be gone by the time the change is closed.
        let unchecked: Vec<String> = if files.is_empty() {
            l.state.progress.unchecked.clone()
        } else {
            a.files
                .iter()
                .filter(|f| f.ends_with(".feature"))
                .flat_map(|file| {
                    let text = std::fs::read_to_string(ctx.root.join(file)).unwrap_or_default();
                    let original = git::show(&ctx.root, &base, file).unwrap_or_default();
                    changed_feature(&text, &original)
                        .rules
                        .into_values()
                        .filter(|r| r.label == "unchecked")
                        .filter_map(|r| r.heading.split_once(':'))
                        .map(|(_, title)| title.trim().to_string())
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        if !unchecked.is_empty() {
            ev["unchecked"] = json!(unchecked);
        }
        if let Some(target) = undoes {
            ev["undo_question"] = json!({"about": target, "what": "Which check was missing?"});
        }
        let line = write(&l, id, &ev)?;
        // The brief is written: the admission is no longer needed, and the follow-up locks the backlog too.
        drop(_admission);
        if let Some(target) = undoes {
            super::closing::undo_follow_up(&l.project, target, out);
        }
        if !trust_lost.is_empty() {
            out.say(format!("provisional again after {id}: {}", trust_lost.iter()
                .map(|loss| str_of(loss, "rule")).collect::<Vec<_>>().join(", ")));
            out.fact("trust_lost", json!(trust_lost));
        }
        out.say(format!(
            "{id} is {} (floor {}), brief version {version}, base {}",
            c.color,
            c.floor,
            git::short(&base)
        ));
        if alongside {
            out.say(format!("the project's gates aren't set up yet: {id} goes alongside them, and its first gates wait for them"));
        }
        for (z, ps) in &c.zones {
            out.say(format!("  zone {z}: {}", ps.join(", ")));
        }
        let mut plan = plan;
        let by_touch = if a.paths.is_empty() { path_gates(&l.bp, &c.color) } else { Vec::new() };
        plan.retain(|gate| !by_touch.contains(&gate.check));
        super::zones::show_plan(out, &plan, &by_touch);
        let debt_paths = touched_color(ctx, &l)?.map_or_else(|| planned.clone(), |(paths, _)| paths);
        backlog::show_debt(&l.project, &debt_paths, out);
        if !c.uncovered.is_empty() && !l.bp.split() {
            out.act(format!(
                "no zone covers {}: never green; propose its zone in the backlog",
                c.uncovered.join(", ")
            ));
        }
        out.say(format!("wrote the brief step, line {line}"));
        if let Some(goal) = &goal {
            show_goal(out, goal);
        }
        show_clashes(ctx, &l.project, id, &ev, out);
        if let Some((front, _)) = l.project.brief(id) {
            for said in front_differs(id, &front, &c) {
                out.act(said);
            }
        }
        let cited = cited_tests(ctx, &base, a.files);
        if !cited.is_empty() {
            out.act(format!(
                "existing tests cite scenarios this version changes or takes out: {}. Ask the checks role to look at them before building",
                cited.join(", ")
            ));
        }
        // Said once, when the change starts: a later version of its brief starts nothing.
        if log_kind(id) == LogKind::Change && l.state.progress.brief_line.is_none() {
            setup_ahead(ctx, &l.bp, &c, &planned, out);
            super::closing::say_open_goals(&l.project, &l.bp, time::now(), out);
        }
        if let Some(closes) = closes {
            out.act(format!(
                "Tell the person what will close it, in a line: {closes}"
            ));
        }
        if promises_nothing {
            let fixed = a.fixes.or(l.state.progress.fixes.as_deref()).filter(|fixed| *fixed != "none");
            let what = if let Some(fixed) = fixed {
                format!("This fix closes once an adjustment record names {fixed}.")
            } else if nature == "new" {
                format!("This older brief closes after {} days in use if nothing is recorded against it.", l.bp.closing_days())
            } else {
                "This change has no goal of its own. Its work is done at ship.".into()
            };
            out.act(what);
        }
        out.fact("nature", nature);
        out.fact("retires", retires);
        out.fact("color", json!(c.color));
        out.fact("line", line);
        Ok(())
    })
}

pub(super) fn nature_review(s: &State) -> Option<String> {
    (!s.git.nature_expands.is_empty()).then(|| format!(
        "Review whether these paths fit the {} nature: {}.",
        s.progress.nature(), s.git.nature_expands.join(", ")
    ))
}

fn retirement_color(color: &str) -> &'static str {
    if color == "green" { "yellow" } else { "red" }
}

/// Once there is a head, the gates use the actual paths and any explicit raise.
pub(super) fn touched_color(ctx: &Ctx, l: &Loaded) -> R<Option<(Vec<String>, String)>> {
    let p = &l.state.progress;
    let g = &l.state.git;
    if l.bp.gate_key() == "gates" {
        return Ok(actual_color(ctx, l)?.map(|c| (c.paths, c.color)));
    }
    let from = if p.checks_only() || !p.sealed_any && !p.checks_on_branch() {
        &g.main_tip
    } else {
        &p.start
    };
    let (Some(from), Some(head)) = (from, &g.head) else { return Ok(None) };
    if p.nature.is_none() {
        return Ok(None);
    }
    let paths = if p.checks_on_branch() { round_paths(ctx, p, from, head)? } else { touched(ctx, from, head)? };
    let c = color::color_of_at(&ctx.root, &l.bp, &paths, None, None, "", p.start.as_deref().or(Some(from)))
        .map_err(Fail::usage)?;
    let floor = if p.retires { retirement_color(&c.floor) } else { &c.floor };
    let floor = if g.nature_mismatch.is_empty() && g.nature_expands.is_empty() { floor } else { crate::higher(floor, "yellow") };
    let raised = p.lowered.as_ref().map(|l| l.to.as_str()).or(p.raised_color.as_deref());
    Ok(Some((paths, crate::higher(floor, raised.unwrap_or(floor)).to_string())))
}

pub(super) fn actual_color(ctx: &Ctx, l: &Loaded) -> R<Option<color::Colored>> {
    let p = &l.state.progress;
    let g = &l.state.git;
    let start = if p.checks_only() {
        p.base.as_ref()
    } else if p.sealed_any || p.checks_on_branch() {
        p.start.as_ref()
    } else {
        g.main_tip.as_ref().or(p.start.as_ref())
    };
    let (Some(start), Some(head)) = (start, &g.head) else { return Ok(None) };
    if p.kind != Some(LogKind::Change) || p.brief_line.is_none() {
        return Ok(None);
    }
    let paths = round_paths(ctx, p, start, head)?;
    let held = p.lowered.as_ref().map(|lowered| lowered.to.as_str()).or(p.raised_color.as_deref());
    let mut c = color::color_of_at(&ctx.root, &l.bp, &paths, held, p.found(), "", p.start.as_deref().or(Some(start)))
        .map_err(Fail::usage)?;
    if p.undoing.as_ref().is_some_and(|undoing| undoing["no_way_back"].is_string())
        || color::irreversible_file(&ctx.root, &l.bp, &paths).map_err(Fail::usage)?.is_some()
    {
        c.color = "red".into();
        c.floor = "red".into();
        c.why = "there is no way back".into();
    }
    if p.retires {
        c.color = crate::higher(&c.color, retirement_color(&c.floor)).into();
    }
    if !g.nature_mismatch.is_empty() || !g.nature_expands.is_empty() || !p.builder_test_edits.is_empty() {
        c.color = crate::higher(&c.color, "yellow").into();
    }
    Ok(Some(c))
}

pub(super) fn round_paths(ctx: &Ctx, p: &state::Progress, start: &str, head: &str) -> R<Vec<String>> {
    let mut paths = touched(ctx, start, head)?;
    paths.retain(|file| !p.brief_files.contains_key(file) && !crate::judged::is_bookkeeping(file));
    if p.checks_on_branch() && !p.checks_only() {
        let main = git::branch_ref(&git::main_branch(&ctx.root));
        crate::judged::omit_main_paths(&ctx.root, &main, head, &mut paths);
    }
    Ok(paths)
}

pub(super) fn round_color(c: &color::Colored, prior: Option<&str>) -> Value {
    json!({
        "paths": c.paths, "zones": c.zones.keys().collect::<Vec<_>>(), "floor": c.floor,
        "color": c.color, "rose": crate::color_rank(&c.color) > prior.and_then(crate::color_rank),
    })
}

/// Planned paths guide the first checks round. Once the builder reports, Git supplies the paths.
pub(super) fn gate_paths(ctx: &Ctx, bp: &Blueprint, state: &State) -> R<Vec<String>> {
    let p = &state.progress;
    if bp.gate_key() != "gates" || p.kind != Some(LogKind::Change)
        || p.brief_line.is_none() || p.shipped.is_some() || p.brief_stopped.is_some()
    {
        return Ok(vec![]);
    }
    match (&p.start, &state.git.head) {
        (Some(start), Some(head)) if p.last_build.is_some() || p.nature() == "undo" => {
            round_paths(ctx, p, start, head)
        }
        _ => Ok(color::planned_paths(&ctx.root, &p.paths).map_err(Fail::usage)?
            .into_iter().flat_map(|(_, files)| files).collect()),
    }
}

pub(super) fn unwatched_paths<'a>(
    root: &Path,
    mut paths: Vec<String>,
    mut filters: impl Iterator<Item = &'a [String]>,
) -> R<Vec<String>> {
    paths.sort();
    paths.dedup();
    for specs in &mut filters {
        if specs.is_empty() {
            return Ok(vec![]);
        }
        let covered = git::match_paths(root, &paths, specs).map_err(Fail::usage)?;
        paths.retain(|path| !covered.contains(path));
        if paths.is_empty() {
            break;
        }
    }
    Ok(paths)
}

pub(super) fn scenario_ids(root: &Path, files: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (path, blob) in files {
        if path.ends_with(".feature") && log::is_hash(blob)
            && let Ok(text) = git::out(root, &["cat-file", "blob", blob])
        {
            for scenario in feature(&text, true).scenarios {
                ids.extend(scenario.tags().filter_map(|tag| tag.strip_prefix("@id:")).map(str::to_string));
            }
        }
    }
    ids
}

pub(super) fn clash_scope(root: &Path, id: &str, files: &BTreeMap<String, String>) -> BTreeSet<(&'static str, String)> {
    let read = |file: &str| git::blob_text(root, files.get(file)?);
    let listed = read(&format!("gdd/briefs/{id}.md"))
        .and_then(|text| crate::blueprint::split_front_matter(&text)
            .and_then(|(front, _)| crate::blueprint::read_yaml(front).ok()))
        .map(|front| front["scenarios"].as_array().into_iter().flatten()
            .filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut scope: BTreeSet<_> = listed.iter().cloned().map(|name| ("scenarios", name)).collect();
    for path in files.keys().filter(|path| path.ends_with(".feature")) {
        scope.insert(("features", path.trim_start_matches("./").to_owned()));
        let Some(text) = read(path) else { continue };
        let parsed = feature(&text, true);
        for scenario in parsed.scenarios {
            let case = scenario.tags().find_map(|tag| tag.strip_prefix("@id:"));
            if !scenario.for_brief(id).unwrap_or_else(|| case.is_some_and(|case| listed.iter().any(|id| id == case))) {
                continue;
            }
            if let Some(case) = case {
                scope.insert(("scenarios", case.to_owned()));
            }
            if let Some(rule) = scenario.rule.and_then(|line| parsed.rules.get(&line)) {
                scope.insert(("rules", rule.heading.trim_start_matches("Rule:").trim().to_owned()));
                if let Some(source) = rule.from {
                    scope.insert(("rules", format!("@from:{source}")));
                }
            }
        }
    }
    scope
}

fn show_clashes(ctx: &Ctx, project: &Project, id: &str, brief: &Value, out: &mut Out) {
    let files = state::hashes(&brief["files"]);
    let mine = clash_scope(&ctx.root, id, &files);
    let mut clashes = vec![];
    let mut open_goals = vec![];
    for other in super::alongside::open_changes(ctx, Some(id)) {
        let p = state::Progress::of(&other.id, &project.read_log(&other.id));
        let theirs = clash_scope(&ctx.root, &other.id, &p.brief_files);
        let shared: Vec<_> = mine.intersection(&theirs).collect();
        let goal = p.goal.as_ref();
        if shared.is_empty() {
            if let Some(goal) = goal.filter(|goal| goal["id"] != brief["goal"]["id"]) {
                out.say(format!("also open: {} serves goal {}. {}", other.id, goal["id"], str_of(goal, "what")));
                open_goals.push(json!({"id": other.id, "goal": goal}));
            }
            continue;
        }
        let goal_line = goal.map(|g| format!("goal {}. {}", str_of(g, "id"), str_of(g, "what")))
            .unwrap_or_else(|| "no recorded goal".into());
        let overlap = shared.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>();
        out.say(format!("open change {} overlaps with {id} on {} ({goal_line})", other.id, overlap.join(", ")));
        let of = |kind| shared.iter().filter(|(k, _)| *k == kind).map(|(_, name)| name).collect::<Vec<_>>();
        clashes.push(json!({"id": other.id, "goal": goal, "features": of("features"), "scenarios": of("scenarios"), "rules": of("rules")}));
    }
    if !clashes.is_empty() {
        out.act("compare the open changes' scenarios and goals. If they contradict, raise them with whoever decides before building");
    }
    out.fact("clashes", json!(clashes));
    if !open_goals.is_empty() {
        out.fact("other_open_goals", json!(open_goals));
    }
}

/// The scenario ids a feature file had at the base that this version changes or takes out: those
/// whose heading and steps, tags aside, it no longer holds.
fn ids_it_changes(original: &str, text: &str) -> Vec<String> {
    let steps = |s: &Scenario| -> Vec<String> {
        s.block.iter().filter(|l| !l.starts_with('@')).map(|l| l.to_string()).collect()
    };
    let now: HashSet<Vec<String>> = feature(text, true).scenarios.iter().map(steps).collect();
    feature(original, true)
        .scenarios
        .iter()
        .filter(|s| !now.contains(&steps(s)))
        .filter_map(|s| s.tags().find_map(|t| t.strip_prefix("@id:")))
        .filter(|id| crate::valid_id(id))
        .map(str::to_string)
        .collect()
}

pub(super) fn retired_scenario_ids(root: &Path, p: &state::Progress) -> BTreeSet<String> {
    let Some(base) = &p.base else { return BTreeSet::new() };
    p.brief_files.iter().filter(|(file, _)| file.ends_with(".feature")).flat_map(|(file, blob)| {
        let original = git::show(root, base, file).unwrap_or_default();
        let current = git::blob_text(root, blob).unwrap_or_default();
        ids_it_changes(&original, &current)
    }).collect()
}

/// Tests that cite a scenario the base had and this version changes or takes out (decision 218).
/// Read at the base, so nothing a role wrote counts.
fn cited_tests(ctx: &Ctx, base: &str, files: &[String]) -> Vec<String> {
    if !crate::log::is_hash(base) {
        return vec![];
    }
    let mut ids = vec![];
    for file in files.iter().filter(|f| f.ends_with(".feature")) {
        let Some(original) = git::show(&ctx.root, base, file) else { continue };
        let text = std::fs::read_to_string(ctx.root.join(file)).unwrap_or_default();
        ids.extend(ids_it_changes(&original, &text));
    }
    let mut cited = vec![];
    for id in ids {
        for f in git::citing(&ctx.root, base, &id).into_iter().filter(|f| crate::judged::test_path(f)) {
            let f: String = f.chars().filter(|c| !c.is_control()).collect();
            cited.push(format!("{f} (gdd:{id})"));
        }
    }
    cited
}

/// Where the brief file's front matter says otherwise than the step: its `touches` against
/// `--paths`, its `color` and `zones` against what the layer computed. A line each and no refusal:
/// the step judges, and the file is what the person and the roles read (decision 217).
fn front_differs(id: &str, front: &Value, c: &color::Colored) -> Vec<String> {
    let listed = |key: &str| -> Option<BTreeSet<String>> {
        let items = front[key].as_array()?.iter().filter_map(Value::as_str);
        Some(items.map(|p| color::clean_path(p).unwrap_or_else(|_| p.to_string())).collect())
    };
    let mut said = vec![];
    if let Some(touches) = listed("touches").filter(|_| !c.paths.is_empty()) {
        let paths = c.paths.iter().cloned().collect();
        if let Some(more) = only_in(&touches, &paths) {
            said.push(format!("the brief file says touches: {more}, which --paths doesn't name: add it to --paths, or take it out of the file in its next version"));
        }
        if let Some(more) = only_in(&paths, &touches) {
            said.push(format!("--paths names {more}, which the brief file's touches don't: add it to the file in its next version, or take it out of --paths"));
        }
    }
    // A color judgment raised and the step left out is never to be lowered in the file.
    if let Some(color) = front["color"].as_str().filter(|f| *f != c.color) {
        said.push(if crate::color_rank(color) > crate::color_rank(&c.color) {
            format!("the brief file says color: {color}, higher than the step's {}: if judgment raised it, run gdd brief {id} again with --color {color} --why \"<its reason>\"; if not, correct the file in its next version", c.color)
        } else {
            format!("the brief file says color: {color}, lower than the step's {}, and a color never goes down: correct the file in its next version", c.color)
        });
    }
    if let Some(zones) = listed("zones").filter(|_| !c.paths.is_empty()) {
        let reached = c.zones.keys().cloned().collect();
        if let Some(more) = only_in(&zones, &reached) {
            said.push(format!("the brief file says zones: {more}, which its paths don't reach: add the path that falls there to --paths, or take the zone out of the file in its next version"));
        }
        if let Some(more) = only_in(&reached, &zones) {
            said.push(format!("its paths fall in zones: {more}, which the brief file doesn't name: name them in the file in its next version"));
        }
    }
    said
}

/// What the first set holds and the second doesn't, as a list, when there is any.
fn only_in(a: &BTreeSet<String>, b: &BTreeSet<String>) -> Option<String> {
    let more: Vec<&str> = a.difference(b).map(String::as_str).collect();
    (!more.is_empty()).then(|| more.join(", "))
}

/// How a red change is undone, or that it can't be, from its brief file as sealed: read whenever
/// the step names the file, also one the log already holds. A step that names no brief file keeps
/// what the last one read.
fn undoing_of(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    files: &[String],
) -> Result<Option<Value>, String> {
    let brief = format!("gdd/briefs/{id}.md");
    let kept = l.state.progress.undoing.clone();
    let Some(f) = files.iter().find(|f| f.trim_start_matches("./") == brief) else {
        return Ok(kept);
    };
    let text = std::fs::read_to_string(ctx.root.join(f)).unwrap_or_default();
    // A red brief the log already holds is read too: nothing red ships before the layer has.
    crate::project::read_undoing(&text)
        .map(Some)
        .map_err(|e| format!("{f} doesn't say how the change is undone: {e}"))
}

/// How the change closes, from its brief file as sealed. A brief the log already holds with this
/// content was written before the layer asked for it, and keeps what it had, and so does a brief
/// step that names no brief file. A first brief with files and without the brief is refused:
/// nothing would say how a change that promised something closes.
fn closing_of(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    files: &[String],
    logged: impl Fn(&String) -> bool,
) -> Result<Option<Value>, String> {
    let brief = format!("gdd/briefs/{id}.md");
    let kept = l.state.progress.closing.clone();
    let Some(f) = files.iter().find(|f| f.trim_start_matches("./") == brief) else {
        // A brief logged with files and no closing was written before the layer asked for one.
        if files.is_empty() || kept.is_some() || l.state.progress.has_brief() {
            return Ok(kept);
        }
        return Err(format!(
            "the brief step names no {brief}, which says how the change closes"
        ));
    };
    let text = std::fs::read_to_string(ctx.root.join(f)).unwrap_or_default();
    match crate::closing::read(&text) {
        Ok(c) => Ok(Some(c)),
        Err(_) if logged(f) => Ok(kept),
        Err(e) => Err(format!("{f} doesn't say how the change closes: {e}")),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn report_obj(
    skill: &str,
    version: Option<&str>,
    level: Option<&str>,
    model: Option<&str>,
    round: i64,
    result: &str,
    caught: &str,
    seconds: Option<f64>,
    tokens: Option<i64>,
) -> Value {
    json!({
        "skill": skill,
        "version": version,
        "level": level,
        "model": model,
        "round": round,
        "result": result,
        "caught": caught,
        "seconds": seconds,
        "tokens": tokens,
    })
}

/// Which brief this is for the change: one more than the brief steps so far.
fn round_of(s: &State) -> i64 {
    1 + s.progress.briefs
}
