//! The single next step of a change, with the command that runs it, or why it is stopped and what
//! moves it. Read from where the log stands, what its limits allow and what git says.

use crate::blueprint::Blueprint;
use crate::gates;
use crate::judged::GitView;
use crate::limits::Limits;
use crate::log::Entry;
use crate::state::{GatesRun, LogKind, Next, Progress, log_kind};

fn n(step: &str, say: impl Into<String>, command: impl Into<String>) -> Next {
    Next {
        step: step.into(),
        say: say.into(),
        command: command.into(),
        blocked: None,
    }
}

pub(crate) fn gates_price(id: &str, entries: &[Entry]) -> Option<String> {
    let mut runs = gates::full_runs(entries);
    let last = runs.next_back()?;
    let mut times = gates::checks_in(last).filter_map(gates::recorded_seconds)
        .chain(gates::recorded_seconds(&last["install"]));
    let total = times.next()? + times.sum::<f64>();
    let total = (total * 100.0).round() / 100.0;
    let Some(failed) = gates::first_failure(last) else {
        return Some(format!("The last full gates pass took {total} s and passed."));
    };
    let check = failed["gate"].as_str()?;
    if check == "hidden" {
        return Some(format!("The last full gates pass took {total} s. Hidden examples failed and run again at judgment."));
    }
    let seconds = gates::recorded_seconds(failed).or_else(|| {
        runs.rev().flat_map(gates::checks_in).filter(|c| c["gate"] == check)
            .find_map(gates::recorded_seconds)
    });
    let timing = seconds.map_or_else(String::new, |s| format!("{s} s last time, "));
    Some(format!(
        "The last full gates pass took {total} s. {check} failed. Probe with gdd gates {id} --only {} ({timing}spends no pass).",
        gates::quote(check),
    ))
}

fn blocked(step: &str, code: &str, say: impl Into<String>, command: impl Into<String>) -> Next {
    Next {
        step: step.into(),
        say: say.into(),
        command: command.into(),
        blocked: Some(code.into()),
    }
}

fn checks_retry(id: &str, level: &str) -> Next {
    n(
        "checks",
        "the checks stopped without naming a blocker. Resume the same session once at its current level",
        format!("gdd launch {id} checks --level {level}"),
    )
}

/// The checks role's turn in a setup log. A spent cap comes first. One that stopped is launched
/// once more. One that stopped twice goes to the person, and so does every stop after their
/// answer: the same launch is never named again and again.
fn setup_checks(id: &str, p: &Progress, lim: &Limits, say: &str) -> Next {
    if !lim.stop.is_empty() {
        return cap_spent(id, lim);
    }
    if p.checks_stopped >= 2 {
        let answered = p
            .checks_line
            .is_some_and(|c| p.asks.iter().any(|a| a.line > c && a.answered));
        if !answered {
            let order = if id == "standing-checks" {
                "The project's gates hold before any change gets through its gates."
            } else {
                "If they leave it for later, it stays in the backlog and the next request doesn't wait for it."
            };
            return blocked(
                "stopped",
                "cannot",
                format!(
                    "gdd-checks stopped twice: what it can't set up goes to the person, with what you'd do. {order}"
                ),
                format!("gdd ask {id} --of decision \"<what it can't set up, and what you'd do>\""),
            );
        }
        return n(
            "checks",
            "the person answered: launch gdd-checks once more, with their answer, unless they left it for later",
            format!("gdd launch {id} checks"),
        );
    }
    if let Some(level) = &p.checks_retry_level {
        return checks_retry(id, level);
    }
    n("checks", say, format!("gdd launch {id} checks"))
}

/// A review that found a color above the brief's sends the change back to Brief, whatever its
/// verdict and whatever came after it: no fix round starts at the lower color. What the person
/// has to hear comes first, a stop or a seal that broke, each told where its own step says. What
/// a person lowered that review's color to still sends it back, when it is above the change's own.
fn color_rose(id: &str, p: &Progress, color: &str) -> Option<Next> {
    let r = p.last_review.as_ref()?;
    let found = p.found()?;
    let stop = r.verdict == "stop";
    let untold = (stop && !p.stop_told)
        || (p.last_gates.as_ref().is_some_and(GatesRun::seal_failed) && !p.seal_told);
    if untold || crate::color_rank(found) <= crate::color_rank(color) {
        return None;
    }
    let checks = if p.needs_first_checks() { ", and gdd-checks adds its checks" } else { "" };
    let dropped = if stop {
        format!("; if the person dropped it: gdd brief {id} --stop \"<their words>\"")
    } else {
        String::new()
    };
    let lowered = p.lowered.as_ref().is_some_and(|l| l.line > r.line);
    let held = if lowered {
        format!("a person lowered what the reviewer found to {found}, still")
    } else {
        format!("the reviewer found {found},")
    };
    Some(n(
        "brief",
        format!(
            "{held} higher than {color}: back to Brief{checks}{dropped}"
        ),
        format!(
            "gdd brief {id} <files> --color {found} --why \"<what raised it>\""
        ),
    ))
}

/// What comes after the reviewer sent a change back: a stop goes to the person first, and then,
/// as after a `fix`, a fix round.
fn review_sent_back(id: &str, p: &Progress, lim: &Limits, verdict: &str) -> Next {
    if verdict == "stop" && !p.stop_told {
        return blocked(
            "stopped",
            "review-stop",
            "the reviewer said stop: the change doesn't go in. Tell the person why; a stop is never waived, it gets a fix and a new review",
            format!("gdd ask {id} --of stop \"<why it stopped>\""),
        );
    }
    if p.checks_only() {
        return checks_step(id, p, lim);
    }
    if p.skips_build() {
        return n("brief", "review the failed undo before judging another attempt", format!("gdd brief {id} --nature undo --undoes {}", p.undoes.as_deref().unwrap_or("<shipped-change>")));
    }
    let say = if verdict == "stop" {
        "a fix round after the reviewer's stop, for the agent that built it"
    } else {
        "a fix round with the reviewer's notes, for the agent that built it"
    };
    round_needs_room(id, lim, n("build", say, format!("gdd launch {id} build")))
}

fn review_limit(id: &str, p: &Progress) -> Next {
    let findings = p.last_review.as_ref().filter(|r| r.verdict != "pass" && !r.findings.is_empty())
        .map_or_else(String::new, |r| format!(" Open findings: {}.", r.findings.join("; ")));
    blocked("stopped", "review-limit",
        format!("Review rounds recorded: {}.{findings} Ask the person whether to ship the reviewed commit with the finding in the backlog, split it into a new change, or give a written reason for one more round.", p.reviews),
        format!("gdd ask {id} --of review-limit \"<the finding and the three choices>\""))
}

/// What comes after the gates found what judges the change touched: the person is told, and then
/// a fix round puts it back as it was sealed.
fn seal_broken(id: &str, p: &Progress, lim: &Limits) -> Next {
    if !p.seal_told {
        return blocked(
            "stopped",
            "seal-broken",
            "what judges the change was touched: nothing else counts, the change stops, and the person is told",
            format!("gdd ask {id} --of stop \"<what was touched>\""),
        );
    }
    // Told: what judges it goes back as it was sealed, in a fix round, and the gates again.
    if p.skips_build() {
        return n(
            "brief",
            "restore what judges the change to its sealed contents before judging another attempt",
            format!("gdd brief {id} --nature {}", p.nature()),
        );
    }
    round_needs_room(
        id,
        lim,
        n(
            "build",
            format!(
                "a fix round that puts back what judges the change exactly as it was sealed (the seal gate's output names the files), then the gates; if the person dropped it: gdd brief {id} --stop \"<their words>\""
            ),
            format!("gdd launch {id} build"),
        ),
    )
}

fn round_needs_room(id: &str, lim: &Limits, then: Next) -> Next {
    if lim.stop.is_empty() {
        return then;
    }
    cap_spent(id, lim)
}

/// A single question covers the spent caps and exactly what another attempt would buy.
pub fn cap_spent(id: &str, lim: &Limits) -> Next {
    let mut spent = Vec::new();
    let mut grants = std::collections::BTreeMap::new();
    for line in lim
        .lines
        .iter()
        .filter(|l| lim.stop.iter().any(|s| s == l.name))
    {
        let used = line.used as i64;
        let Some(cap) = line.cap else { continue };
        spent.push(format!("{}: {used} of {cap} used", line.name));
        let n = grants.entry(line.key).or_insert(used);
        *n = (*n).max(used);
    }
    let mut waivers = Vec::new();
    let mut amounts = Vec::new();
    for (key, used) in grants {
        let to = match key {
            "rounds_per_change" | "runs_before_review" => (used + 1).to_string(),
            "fix_rounds_per_gate" => used.to_string(),
            _ => "<agreed amount>".into(),
        };
        waivers.push(format!("gdd waiver {id} --who <person> --gate {key} --why \"<their words>\" --backlog <item> --limit {key} --to {to}"));
        let amount = if key == "fix_rounds_per_gate" { (used + 1).to_string() } else { to };
        amounts.push(format!("{key}={amount}"));
    }
    let rounds = lim.line("rounds_per_change", "rounds").map_or(0, |line| line.used as i64);
    let version = if lim.brief_versions == 1 { "version" } else { "versions" };
    let mut work = format!("{} brief {version}, {rounds} rounds", lim.brief_versions);
    if !lim.repetitions.is_empty() {
        work.push_str(&format!(". Repeated obstacles include {}", lim.repetitions.join(", ")));
    }
    if lim.agile {
        let ask = format!("gdd ask {id} --of waiver \"<what is blocked and what would help>\"");
        let split = if log_kind(id) == LogKind::Change {
            format!("\nSplit: gdd ask {id} --of parts \"<proposed parts and what each delivers>\"")
        } else {
            String::new()
        };
        let grants = amounts.join(",");
        let keep = continue_at_limit(id, &grants);
        return blocked("stopped", "cap-spent",
            format!("No new round. {}. {work}.{split}\nAsk: {ask}\nContinue: {keep}", spent.join(", ")),
            ask,
        );
    }
    let options = format!(
        "Ask whoever decides with gdd ask {id} --of waiver \"<what is blocked and what would help>\". To continue, the person or their seated agent records the reason with {}",
        waivers.join(", then ")
    );
    if lim.judged_rounds {
        return blocked(
            "stopped",
            "cap-spent",
            format!("No new round. {}. {work}. {options}", spent.join(", ")),
            format!("gdd ask {id} --of waiver {}", crate::gates::quote(&format!("{}. {work}. Which way should we take?", spent.join(", ")))),
        );
    }
    let (advice, proposal) = if id == "standing-checks" {
        (
            "Every change waits for the project's gates before its gates. Ask for the extra attempt now.",
            "<what will wait>. Shall I make one more attempt?",
        )
    } else {
        (
            "If the next item needs this work, say what will wait and propose one more attempt now. Otherwise propose leaving it for later.",
            "<propose another try if the next item depends on this, otherwise defer>. Yes?",
        )
    };
    let delegated = if log_kind(id) == LogKind::Change {
        format!(
            "If they delegated and other work can go on, defer it, in one sentence of this shape and nothing after it: \"<what works>; <what is left> is left for later, and I went on with <the next item>.\" Other work can go on when gdd next, run without an id, names a backlog item that doesn't need this one. To defer, write that sentence alone to a file, such as .gdd/stop.txt, then keep or add the item in the backlog and use gdd brief {id} --stop \"<what is left>\" --message .gdd/stop.txt, which sends it as it is. Otherwise use the waiver question below. "
        )
    } else {
        String::new()
    };
    blocked(
        "stopped",
        "cap-spent",
        format!(
            "No new round. {delegated}{advice} If they choose to wait, record their answer. {work}. {options}"
        ),
        format!(
            "gdd ask {id} --of waiver \"<what works and what is missing>. {}. One more attempt <how much more, and what it would buy>. {proposal}\"",
            spent.join(", ")
        ),
    )
}

fn waiting_or_ask(id: &str, p: &Progress, of: &str, what: &str, then: &str, now: i64) -> Next {
    if let Some(a) = p.open_ask().filter(|a| a.of == of) {
        let waited =
            a.ts.map(|t| crate::time::waited(now - t))
                .unwrap_or_default();
        return blocked(
            "wait",
            "needs-person",
            format!(
                "waiting for the person since line {} ({waited}): {}",
                a.line, a.what
            ),
            // A yes to a question about the change names the question it answers.
            if of == "change" { format!("{then} --ask {}", a.line) } else { then.to_string() },
        );
    }
    blocked(
        "ask",
        "needs-person",
        format!("ask the person: {what}"),
        // A brief's question goes with its whole message, as a file the layer counts.
        match of {
            "brief" => format!("gdd ask {id} --of brief \"<one question a yes answers>\" --message .gdd/approval.txt"),
            _ => format!("gdd ask {id} --of {of} \"<one question a yes answers>\""),
        },
    )
}

/// What the passing reviewer reported for the person to look at before they approve the change,
/// quoted as its words: it helps them and stops nothing (decision 110).
fn evidence_for_the_person(p: &Progress) -> String {
    let Some(r) = p.last_review.as_ref().filter(|r| !r.evidence.is_empty()) else {
        return String::new();
    };
    let items: Vec<String> = r
        .evidence
        .iter()
        .map(|e| serde_json::json!(e).to_string())
        .collect();
    format!(
        ". The reviewer reported this evidence for the person to look at, its words quoted: {}",
        items.join("; ")
    )
}

/// What the brief's approval message carries when it is sent again, where the layer can't read
/// the sealed brief; where it can, `gdd next` gives the lines themselves in its place.
pub const ASK_AGAIN: &str = "with every line the layer prints for it";

/// The same, with the lines.
pub fn ask_again_with(lines: &[String]) -> String {
    format!(
        "telling the person each of these lines in their words and language, in whole sentences, each 'yours' as your choice and each 'won't do yet' as the consequence the brief gives, and ending with one question they can answer with a yes: {}",
        lines.join(" | ")
    )
}

/// The person's reply records either the extra attempt offered or the choice to wait.
pub(crate) fn continue_at_limit(id: &str, amounts: &str) -> String {
    format!("gdd waiver {id} --who \"<person or seated agent>\" --gate limits --limit \"{amounts}\" --why \"<their words>\"")
}

pub(crate) fn limit_reply(id: &str, agile: bool) -> String {
    let grant = if agile {
        continue_at_limit(id, "<cap>=<agreed amount>[,<cap>=<agreed amount>]")
    } else {
        format!("gdd waiver {id} --who <person> --gate <cap> --why \"<their words>\" --backlog <item> --limit <cap> --to <agreed amount>")
    };
    let defer = format!("gdd answer {id} \"<their words>\", then keep the item in the backlog");
    if id == "standing-checks" {
        format!("If they agree to the extra attempt: {grant}. If they choose to wait: {defer}")
    } else {
        format!(
            "If they agree to leave it pending: {defer}. If they agree to the extra attempt: {grant}"
        )
    }
}

/// What records the person's answer to an ask of a kind: an approval for what a person approves,
/// a waiver for a waiver, and their words for the rest.
pub fn follow_up(id: &str, of: &str, version: i64, asked: usize) -> String {
    match of {
        // A yes to a question about the change names it, by its line: one that arrives late is
        // still for what this question showed, and never for what another one did.
        "change" => format!(
            "gdd approve {id} --of change --version {version} --ask {asked} --who <person> --where <conversation, commit or pull request> <files>"
        ),
        "brief" | "blueprint" | "gates" | "debt" => format!(
            "gdd approve {id} --of {of} --version {version} --who <person> --where <conversation, commit or pull request> <files>"
        ),
        "close" => crate::closing::verdict_command(id),
        "parts" => format!("gdd answer {id} \"<their words>\"; only for a clear yes, add --part <id> for each agreed part"),
        "review-limit" => format!("Record the person's choice with gdd answer {id} ship, gdd answer {id} split --part <new-id>, or gdd answer {id} \"review: <their written reason>\""),
        "waiver" => format!(
            "gdd waiver {id} --who <person> --gate <gate or limit> --why \"<reason>\" --backlog <item> [--limit <cap> --to <n>], only if they chose what the question would loosen. To keep the limit or gate: gdd answer {id} \"<their words>\""
        ),
        _ => format!("gdd answer {id} \"<their words>\""),
    }
}

/// How a change that passed everything ships: by a local merge, or by pull request. A local merge
/// waits while the main branch holds changes the change lacks.
fn ship_step(id: &str, git: &GitView) -> Next {
    let (behind, merge) = match git.behind(id) {
        Some((why, way)) if git.checks_on_branch => (format!(". A local merge waits: {why}. {way}"), way),
        Some((why, _)) => (
            format!(". A local merge waits: {why}. Take main into the seal and follow the next step it gives"),
            format!("gdd seal {id} --merge-main"),
        ),
        None => (String::new(), format!("gdd ship {id} --merge")),
    };
    let request = format!(
        "gdd ship {id} --bookkeeping, then once the pull request is merged: gdd ship {id} --done <where>"
    );
    let (first, second) = if git.has_remote {
        (request, merge)
    } else {
        (merge, request)
    };
    n(
        "ship",
        format!(
            "describe it (gdd ship {id} --describe) and ship it as the constitution says: by a local merge, or by pull request{behind}"
        ),
        format!("{first}; or {second}"),
    )
}

pub(crate) fn next_step(
    id: &str,
    bp: &Blueprint,
    p: &Progress,
    lim: &Limits,
    git: &GitView,
    now: i64,
) -> Next {
    let kind = p.kind.unwrap_or(LogKind::Change);
    // An open question waits first, whatever it is about.
    if let Some(a) = p.open_ask() {
        let waited =
            a.ts.map(|t| crate::time::waited(now - t))
                .unwrap_or_default();
        let reminder = match a.of.as_str() {
            "brief" => format!(". To ask again, write the approval message to a file, {ASK_AGAIN}; record the question with the first command, its whole message in that file (--message), which the layer counts, and send the file as it is; their yes is recorded with the second"),
            "change" => evidence_for_the_person(p),
            _ => String::new(),
        };
        let then = if a.spent_limit {
            limit_reply(id, lim.agile)
        } else if a.of == "brief" {
            // Asking again is a question too: the command that records it comes first.
            format!(
                "gdd ask {id} --of brief \"<the question, in a line>\" --message .gdd/approval.txt; then, when they answer: {}",
                follow_up(id, &a.of, p.version.unwrap_or(1), a.line)
            )
        } else {
            follow_up(id, &a.of, p.version.unwrap_or(1), a.line)
        };
        return blocked(
            "wait",
            "needs-person",
            format!(
                "waiting for the person since line {} ({waited}), {}: {}{reminder}",
                a.line, a.of, a.what
            ),
            then,
        );
    }
    if kind == LogKind::Blueprint {
        return n(
            "done",
            "the blueprint's log has no next step of its own",
            "",
        );
    }
    if let Some(ask) = p.parts_revision() {
        let agreed = ask.agreed_parts.join(", ");
        if !ask.agreed_parts.iter().any(|part| part == id) {
            return blocked(
                "stopped", "part-not-agreed",
                format!("the person agreed to {agreed}. Stop {id} and brief the agreed parts with --part-of {id}"),
                format!("gdd brief {id} --stop \"<their words>\""),
            );
        }
        return blocked(
            "brief", "parts-revision",
            format!("the person agreed to {agreed}. Revise {id} and keep only its scenarios, as gdd-brief's references/proposing-parts.md says"),
            format!("gdd seal {id} <revised files>, then gdd brief {id} <revised files>"),
        );
    }
    let color = p.color.clone().unwrap_or_default();
    let asks = |c: &str| !color.is_empty() && bp.color_asks(&color, c);
    if p.review_exhausted(bp) && p.last_review.as_ref().is_some_and(|r| r.verdict != "pass") && !p.kept_review() {
        return review_limit(id, p);
    }
    let mut next = if lim.judged_rounds && !lim.stop.is_empty() && !p.limit_deferred {
        cap_spent(id, lim)
    } else if kind == LogKind::Setup {
        next_in_setup(id, p, lim, git, asks("person-review"), now)
    } else {
        let legacy = bp.gate_key() == "checks";
        let color = if legacy { color.as_str() } else { p.color_now().unwrap_or(&color) };
        let split = bp.splits_reading(color);
        legacy.then(|| color_rose(id, p, color)).flatten()
            .or_else(|| nature_mismatch(id, p, git))
            .or_else(|| before_the_build(id, p, lim, bp, color, split, now))
            .unwrap_or_else(|| {
                from_the_build_on(id, p, lim, git, color, bp, now)
            })
    };
    if next.blocked.as_deref() != Some("cap-spent") {
        return next;
    }
    if p.limit_deferred {
        let say = format!(
            "The person left this for later. Keep it in the backlog. When they want to resume, ask about the extra attempt: {}",
            next.command
        );
        let command = if kind == LogKind::Change {
            format!("gdd brief {id} --stop \"<their words>\"")
        } else {
            next.command
        };
        return blocked("stopped", "cap-spent", say, command);
    }
    if !lim.agile && kind == LogKind::Change && p.parts_answer().is_none() {
        next.say.push_str(&format!(". Propose parts for the person with gdd ask {id} --of parts \"<proposed parts and what each delivers>\""));
    }
    next
}

/// Setting up the project's gates: the checks, their trial, the person's review where the color
/// asks for one, and shipping them.
fn next_in_setup(
    id: &str,
    p: &Progress,
    lim: &Limits,
    git: &GitView,
    person_reviews: bool,
    now: i64,
) -> Next {
    if !p.checks_done {
        return setup_checks(
            id,
            p,
            lim,
            "launch gdd-checks to set the gates up and seal them",
        );
    }
    match &p.last_review {
        None => n(
            "review",
            "launch gdd-review to try each gate",
            format!("gdd launch {id} review"),
        ),
        // Its seal took the main branch in after its trial: what would ship is no longer what
        // was tried, so the trial is the next step again.
        Some(r) if r.verdict == "pass" && p.seal_line.is_some_and(|moved| moved > r.line) => n(
            "review",
            "its seal took the main branch in after its trial: launch gdd-review to try each gate again on what the seal holds now",
            format!("gdd launch {id} review"),
        ),
        Some(r) if r.verdict == "pass" => {
            if person_reviews && !p.person_reviewed() {
                return waiting_or_ask(
                    id,
                    p,
                    "change",
                    "the person reviews the gates before they ship",
                    "",
                    now,
                );
            }
            ship_step(id, git)
        }
        // A stop is never waived: once the person was told, a fix round, then a new trial,
        // and only a trial that passes lifts it.
        Some(r) if r.verdict == "stop" && !p.stop_told => blocked(
            "stopped",
            "review-stop",
            "the trial said stop: the gates don't ship. Tell the person why; a stop is never waived, it gets a fix round and a new trial",
            format!("gdd ask {id} --of stop \"<why it stopped>\""),
        ),
        Some(r) if r.verdict == "stop" => setup_checks(
            id,
            p,
            lim,
            "a fix round after the trial's stop: launch gdd-checks, which gets the trial's findings and the person's answer, then a new trial",
        ),
        Some(_) => setup_checks(
            id,
            p,
            lim,
            "the trial sent the gates back: launch gdd-checks again",
        ),
    }
}

fn nature_mismatch(id: &str, p: &Progress, git: &GitView) -> Option<Next> {
    if git.tests_only && p.brief_stopped.is_none() {
        return Some(blocked("brief", "checks-only",
            format!("{id} only edits tests, which belong to the checks role"),
            format!("gdd brief {id} --nature checks")));
    }
    if git.nature_mismatch.is_empty() || p.brief_stopped.is_some() {
        return None;
    }
    Some(blocked(
        "brief",
        "nature-mismatch",
        format!("the files touched by {id} do not match its `{}` nature: {}", p.nature(), git.nature_mismatch.join(", ")),
        format!("gdd brief {id} --nature <the nature that matches what was touched>"),
    ))
}

/// What comes before anyone builds a change: its brief, its reading on red, the person's approval
/// and its checks. None when all of it is done.
fn before_the_build(
    id: &str,
    p: &Progress,
    lim: &Limits,
    bp: &Blueprint,
    color: &str,
    split: bool,
    now: i64,
) -> Option<Next> {
    if p.brief_line.is_none() {
        return Some(n(
            "brief",
            "load gdd-brief: its color goes to the log before anyone builds",
            format!(
                "gdd brief {id} [<brief and scenario files>] [--goal <goal-id>] [--nature <nature>] [--color <color> --why \"<reason>\"] [--request \"<their words>\" or --request-file <a file with them>, when there is no brief file]"
            ),
        ));
    }
    if let Some(reason) = &p.brief_stopped {
        return Some(blocked(
            "stopped",
            "cannot",
            format!(
                "the brief stopped: {reason}. It stays dropped until a new brief takes it up again"
            ),
            format!("gdd brief {id} ..."),
        ));
    }
    let legacy = bp.gate_key() == "checks";
    if !legacy && p.nature() == "new" && p.has_brief() && !p.has_scenarios() && !p.checks_done {
        return Some(n(
            "brief",
            "seal and log the scenarios for this new change before writing its checks",
            format!("gdd seal {id} gdd/briefs/{id}.md <scenario files>, then gdd brief {id} gdd/briefs/{id}.md <scenario files>"),
        ));
    }
    let asks_approval = p.asks_brief_approval(bp);
    let reads = if p.checks_read_brief {
        false
    } else if legacy {
        color == "red" && p.brief_approval_applies() && p.has_brief()
    } else {
        p.has_scenarios() && !p.protected_scenarios()
    };
    if legacy && p.drafted_reading_due(bp) {
        return Some(n("reading", "have another agent read the drafted scenarios against the recorded goal", format!("gdd launch {id} reading")));
    }
    let limited = p.limits_readings(bp);
    if limited && p.expanded_reading_due() && !p.built_since_brief() && p.open_ask().is_none() {
        return Some(n("reading",
            "launch a full cold reading of the brief at its new risk or scope",
            format!("gdd launch {id} reading")));
    }
    if limited && p.followup_reading_due() && !p.built_since_brief() && p.open_ask().is_none() {
        return Some(n("reading",
            format!("launch a second reader to check only {}", gaps_said(&p.followup_gaps)),
            format!("gdd launch {id} reading")));
    }
    let read = if limited { p.request_readings > 0 } else { p.brief_read(split) || !legacy && p.whole_reading };
    if reads && !(legacy && p.drafted)
        && !read
        && (!legacy || !p.approved())
        && !p.built_since_brief()
        && p.open_ask().is_none()
    {
        let say = match p.next_part().filter(|_| split) {
            Some(part) if !legacy => format!("launch gdd-review to read the scenarios against the goal with a clean context. The next part is `{part}`"),
            None if !legacy => "launch gdd-review to read the scenarios against the goal with a clean context".into(),
            Some(part) => format!(
                "a red brief is read before the person approves it, here in three parts with a reader each, and `{part}` is next: launch gdd-review to read it, and once the three are in take into a new version what you agree with, up to three additions in all"
            ),
            None => "a red brief is read before the person approves it: launch gdd-review to read it, then take into a new version what you agree with".into(),
        };
        return Some(n("reading", say, format!("gdd launch {id} reading")));
    }
    if p.gaps_open() {
        if p.checks_read_brief {
            return Some(n("brief",
                format!("the checks role could not write a check because of {}. Settle it against the goal and record the answer in a revised brief", gaps_said(&p.gaps)),
                format!("gdd brief {id} <files of the new version>")));
        }
        if limited && p.request_readings == 2 {
            return Some(n(
                "brief",
                format!("the second reading still lists {}. Settle them in a new sealed brief. Mark a value you choose for the person @assumed and include it in that version's question before checks.",
                    gaps_said(&p.gaps)),
                format!("gdd brief {id} <files of the new version>"),
            ));
        }
        return Some(n(
            "brief",
            format!(
                "the reading left {}: answer each in a new version of the brief, sealed (gdd seal) and logged (gdd brief), before {}",
                gaps_said(&p.gaps),
                if asks_approval && !p.approved() {
                    "asking the person to approve it"
                } else {
                    "its checks"
                }
            ),
            format!("gdd brief {id} <files of the new version>"),
        ));
    }
    if let Some((file, _)) = p.gate_plan().filter(|_| !p.gate_plan_approved()) {
        return Some(waiting_or_ask(
            id, p, "brief",
            &format!("approve the brief and the new gate in {file} together. Read it with git show gdd-seal/{id}:{file}"),
            &format!("gdd approve {id} --of brief --version {} --who <person> --where conversation <brief files> {file}", p.version.unwrap_or(1)),
            now,
        ));
    }
    if asks_approval && !p.approved() {
        return Some(approval_step(id, p, color, now));
    }
    if p.hidden_due {
        let mut next = checks_step(id, p, lim);
        if next.step == "checks" {
            next.say = "launch gdd-checks to seal the missing hidden examples".into();
        }
        return Some(next);
    }
    if p.needs_checks_fix() || p.needs_first_checks() && !p.checks_done {
        return Some(checks_step(id, p, lim));
    }
    None
}

/// The lines a reading left under `MISSING:`, counted and quoted.
pub(crate) fn gaps_said(gaps: &[String]) -> String {
    format!(
        "{} under MISSING: ({})",
        match gaps.len() {
            1 => "a line".to_string(),
            n => format!("{n} lines"),
        },
        gaps.join("; ")
    )
}

/// The person approves what has to pass, before anyone builds.
fn approval_step(id: &str, p: &Progress, color: &str, now: i64) -> Next {
    let read = if color == "yellow" && !p.checks_read_brief {
        format!(
            " (if it changes data another zone owns, have it read first: gdd launch {id} reading)"
        )
    } else {
        String::new()
    };
    let what = if p.round_protected && p.built_since_brief() {
        "confirm the sealed scenarios before judging this build".into()
    } else {
        format!("approve what has to pass, which {color} asks for, before anyone builds{read}")
    };
    waiting_or_ask(
        id,
        p,
        "brief",
        &what,
        &format!(
            "gdd approve {id} --of brief --version {} --who <person> --where conversation <files>",
            p.version.unwrap_or(1)
        ),
        now,
    )
}

/// The checks of a change: launched, launched deeper after a stop, or with the person after two.
fn checks_step(id: &str, p: &Progress, lim: &Limits) -> Next {
    // The person answered after the second stop: what they decided moves it.
    let decided = p.checks_stopped >= 2
        && p.checks_line
            .is_some_and(|c| p.asks.iter().any(|a| a.line > c && a.answered));
    if decided {
        return blocked(
            "stopped",
            "cannot",
            format!(
                "gdd-checks stopped twice and the person answered: a new version of the brief, sealed (gdd seal) and logged (gdd brief), takes the checks up again; if they said to try once more as it is, gdd launch {id} checks --level deep; if they dropped it, gdd brief {id} --stop \"<their words>\""
            ),
            format!("gdd brief {id} ..."),
        );
    }
    if p.checks_stopped >= 2 {
        return blocked(
            "stopped",
            "cannot",
            "gdd-checks stopped twice: a check it can't write goes to the person",
            format!(
                "gdd ask {id} --of decision \"<the check it can't write, and the new version of the brief you propose>\""
            ),
        );
    }
    if let Some(level) = &p.checks_retry_level {
        return round_needs_room(id, lim, checks_retry(id, level));
    }
    let deep = if p.checks_stopped == 1 {
        " --level deep"
    } else {
        ""
    };
    round_needs_room(
        id,
        lim,
        n(
            "checks",
            if p.needs_checks_fix() {
                "launch gdd-checks to judge and correct the sealed tests"
            } else if p.retires && !p.checks_done {
                "launch gdd-checks to look for old checks the retirement leaves wrong and correct them before building"
            } else {
                match p.nature() {
                    "fix" => "launch gdd-checks to seal one regression check that fails before the fix and passes after it",
                    "checks" => "launch gdd-checks to make and seal the checks change",
                    "debt" => "launch gdd-checks to write and seal scenarios and checks for the existing behavior",
                    _ => "launch gdd-checks: a test for each scenario, seen failing and sealed",
                }
            },
            format!("gdd launch {id} checks{deep}"),
        ),
    )
}

/// From the first build on: its gates, its review, what sent it back, and shipping it.
fn from_the_build_on(
    id: &str,
    p: &Progress,
    lim: &Limits,
    git: &GitView,
    color: &str,
    bp: &Blueprint,
    now: i64,
) -> Next {
    let head_short = git
        .head
        .as_deref()
        .map(crate::git::short)
        .unwrap_or("its head");

    let built = p.last_build.filter(|_| p.built_since_seal);
    if built.is_none() && !p.ready_without_build() {
        return round_needs_room(
            id,
            lim,
            n(
                "build",
                if p.build_merge.is_some() {
                    "resume the builder to resolve the conflict with the new seal"
                } else if p.checks_fix.as_ref().is_some_and(|f| f.kept_seal) {
                    "resume the builder with the person's answer and the existing seal"
                } else if p.checks_fix.as_ref().is_some_and(|f| !f.tests_only) {
                    "resume the builder to merge the corrected seal and address the remaining findings"
                } else if p.checks_fix.is_some() {
                    "gdd launch merges the corrected seal into the change branch itself when the product is the one reviewed, and otherwise prints the prompt that resumes the builder to merge it"
                } else {
                    "launch gdd-build on its own branch, from <start>"
                },
                format!("gdd launch {id} build"),
            ),
        );
    }
    if built.is_some_and(|(_, stopped)| stopped) {
        return blocked(
            "stopped",
            "cannot",
            format!(
                "the builder stopped with CANNOT: {}. A check that looks wrong goes to gdd-checks or the person; anything else to a new version of the brief",
                p.build_stop.clone().unwrap_or_default()
            ),
            format!("gdd brief {id} ..."),
        );
    }
    // What sent the change back stands whatever the branch holds now. A build step answers it;
    // commits nobody logged don't, and before this the gates were named for them and the stop was
    // forgotten.
    if let Some(r) = p.last_review.as_ref().filter(|r| r.verdict != "pass" && !p.kept_review()) {
        return review_sent_back(id, p, lim, &r.verdict);
    }
    if p.last_gates.as_ref().is_some_and(GatesRun::seal_failed) {
        return seal_broken(id, p, lim);
    }
    let gates_on_head = p
        .last_gates
        .as_ref()
        .filter(|_| !git.gate_plan_changed && !git.main_after_failed_gates)
        .filter(|g| match (&g.head, &git.head) {
            (Some(a), Some(b)) => git.stands_for(a, b),
            _ => true,
        });
    let Some(g) = gates_on_head else {
        // The branch moved past gates that failed and no step says so: that round is reported
        // before its gates run, or it would never count as one.
        let moved = |g: &&GatesRun| match (&g.head, &git.head) {
            (Some(was), Some(now)) => !git.stands_for(was, now),
            _ => false,
        };
        if !p.skips_build()
            && let Some(failed) = p.failed_gates().filter(moved)
            && !git.main_after_failed_gates && (!p.seal_since_gates || git.seal_brought_more)
        {
            // That round is a new one, and its report is refused where a cap has no room, also
            // one held for a build that waits to be judged: the person hears of the cap first.
            let full: Vec<String> = lim.no_room().iter().map(|cap| cap.to_string()).collect();
            if !full.is_empty() {
                return cap_spent(id, &Limits { stop: full, ..lim.clone() });
            }
            return n(
                "build",
                format!(
                    "the branch moved past the gates that failed ({}) and no build step says so: report that round, then its gates run",
                    failed.failed.join(", ")
                ),
                format!("gdd report {id} build <the builder's last message, a file or ->"),
            );
        }
        if !lim.stop.is_empty() && lim.judge != "gates" {
            return cap_spent(id, lim);
        }
        return n(
            "gates",
            if p.nature() == "undo" && git.head.is_none() {
                format!("put the revert on work/{id}, then run its gates")
            } else if matches!(bp.front["guarantee"].as_str(), Some("platform" | "engine")) {
                format!("run the gates on {head_short}, out of the builder's reach")
            } else {
                format!("run the gates on {head_short} in a fresh copy within the builder's reach")
            },
            format!("gdd gates {id}"),
        );
    };
    if !g.passed {
        if p.checks_only() {
            return checks_step(id, p, lim);
        }
        if p.skips_build() {
            return n("brief", "the undo failed its gates. Review the revert before another attempt", format!("gdd brief {id} --nature undo --undoes {}", p.undoes.as_deref().unwrap_or("<shipped-change>")));
        }
        return round_needs_room(
            id,
            lim,
            n(
                "build",
                format!(
                    "a fix round for the agent that built it: {} failed",
                    g.failed.join(", ")
                ),
                format!("gdd launch {id} build"),
            ),
        );
    }
    if let Some(gate) = p.regression_gate.as_ref().filter(|_| !p.regression_passed) {
        return blocked(
            "brief", "regression-unjudged",
            format!("the fix's regression check needs a passing run of {gate}"),
            format!("choose a regression gate that runs on this fix and re-brief: gdd brief {id} --nature fix"),
        );
    }
    let review_on_head = p.last_review.as_ref().filter(|r| match (&r.head, &g.head) {
        (Some(a), Some(b)) => git.stands_for(a, b),
        _ => r.line > g.line,
    });
    let Some(r) = review_on_head else {
        if p.review_exhausted(bp) {
            return review_limit(id, p);
        }
        return n(
            "review",
            "launch gdd-review with a clean context",
            format!("gdd launch {id} review"),
        );
    };
    match if p.kept_review() { "pass" } else { r.verdict.as_str() } {
        v @ ("stop" | "fix") => review_sent_back(id, p, lim, v),
        _ => {
            if p.needs_person_review(bp) && !p.person_reviewed() {
                // What they approved is what they saw: once it moved on, they look again.
                let again = p.review_outdated().map_or(String::new(), |saw| {
                    format!(
                        " again: what they approved was {}, and it moved on since",
                        crate::git::short(saw)
                    )
                });
                return waiting_or_ask(
                    id,
                    p,
                    "change",
                    &format!(
                        "the person reviews the change{again}, which {} asks for{}",
                        if p.around_judges { "touching what judges it" } else { color },
                        evidence_for_the_person(p)
                    ),
                    &format!(
                        "gdd approve {id} --of change --version 1 --who <person> --where <pull request or conversation>"
                    ),
                    now,
                );
            }
            ship_step(id, git)
        }
    }
}
