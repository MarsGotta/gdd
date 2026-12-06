//! Close, the fourth moment: what a change's brief said would close it, and where a change that
//! shipped stands until someone looks. It reads nothing itself: the log's progress, the blueprint
//! and what the blueprint's log says are given to it.

use crate::blueprint::Blueprint;
use crate::git::{Reverts, Undone};
use crate::log::{self, Entry, step, str_of};
use crate::state::{LogKind, Next, Progress};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const DAY: i64 = 86_400;

/// The three verdicts of a `close` event. Only `yes` and `no` close the change.
pub const VERDICTS: [&str; 3] = ["yes", "not-yet", "no"];

/// What to add to a brief that doesn't say how it closes.
pub const FORM: &str = "## Closing it\n\nExpected: <what changes for whoever uses it>\nSignal: <what will show it, from where the builder can't write>\nWhere: <where it will be looked at>\n\nor, when the change promises nothing to whoever uses the product, the single line:\n\nNothing to close: <why>";

/// What a brief's `## Closing it` section says: the three lines, or why there is nothing to
/// close. An error says what is missing. A section quoted inside a fenced block doesn't count.
pub fn read(body: &str) -> Result<Value, String> {
    let mut fenced = false;
    let unfenced: String = body
        .lines()
        .filter(|l| {
            let mark = l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~");
            fenced ^= mark;
            !fenced && !mark
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let section = crate::project::section(&unfenced, "Closing it")
        .ok_or("it has no `## Closing it` section, or the section is empty")?;
    let value = |label: &str| {
        section
            .lines()
            .find_map(|l| l.trim().strip_prefix(label))
            .map(str::trim)
            .filter(|v| !v.is_empty() && crate::gates::unfilled(v).is_none())
    };
    let three = ["Expected:", "Signal:", "Where:"].map(value);
    match (value("Nothing to close:"), three) {
        (Some(why), [None, None, None]) => Ok(json!({"nothing": why})),
        (None, [Some(e), Some(s), Some(w)]) => Ok(json!({"expected": e, "signal": s, "where": w})),
        (Some(_), _) => {
            Err("it gives both the three lines and `Nothing to close:`: keep one of them".into())
        }
        (None, _) => Err(
            "its `## Closing it` needs Expected:, Signal: and Where:, each filled in, or the single line `Nothing to close: <why>`".into(),
        ),
    }
}

/// Whether a closing is one `read` gives: the three lines, or why there is nothing to close.
pub fn is_form(closing: &Value) -> bool {
    let text = |k: &str| closing[k].as_str().is_some_and(|v| !v.trim().is_empty());
    closing.as_object().is_some_and(|m| match m.len() {
        1 => text("nothing"),
        3 => ["expected", "signal", "where"].iter().all(|k| text(k)),
        _ => false,
    })
}

/// What the brief expected of the change, when it promised something.
pub fn expected(p: &Progress) -> Option<&str> {
    p.closing.as_ref()?.get("expected")?.as_str()
}

/// The line of a brief's closing a person approves with the rest, or `None` when it has none.
pub fn approval_line(closing: &Value) -> Option<String> {
    if let Some(why) = closing["nothing"].as_str() {
        return Some(format!("closes: nothing to close, {why}"));
    }
    closing["expected"].as_str().map(|e| {
        format!(
            "closes: expected {e}; signal {}; looked at {}",
            str_of(closing, "signal"),
            str_of(closing, "where")
        )
    })
}

/// Each time an adjustment record named a change as the one that let something through, in order.
pub fn named(blueprint_log: &[Entry]) -> BTreeMap<String, Vec<i64>> {
    let mut out: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for (_, v) in log::events(blueprint_log) {
        if log::is_step(v, "adjust")
            && let (Some(id), Some(t)) = (v["change"].as_str(), log::ts(v))
        {
            out.entry(id.to_string()).or_default().push(t);
        }
    }
    out
}

/// The commits a log says hold the change in the main branch: the head its gates passed on, the
/// head it shipped with, and the commit that holds its content when that head isn't there.
fn shipped_commits(entries: &[Entry]) -> Vec<String> {
    let events = log::events(entries);
    let last = |step: &str, key: &str| {
        let found = events.iter().rev().find(|(_, v)| log::is_step(v, step));
        found.and_then(|(_, v)| v[key].as_str().map(String::from))
    };
    [
        last("gates", "head"),
        last("ship", "head"),
        last("ship", "in"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The commit a log says the change went into the main branch with: where it landed, when its
/// own commits aren't there, or the head it shipped with, or the one its gates passed on.
pub fn shipped_in(entries: &[Entry]) -> Option<String> {
    shipped_commits(entries).pop()
}

/// The revert of what a log shipped, when the main branch holds one.
pub fn undone(reverts: &Reverts, entries: &[Entry]) -> Option<Undone> {
    reverts.of(&shipped_commits(entries)).cloned()
}

/// The reverts of what a log shipped, in the order the main branch made them: the revert of the
/// change, the revert of that revert, which brought its content back, the revert of that one,
/// and so on. What a release holds has the change's content when it holds an even number of them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Withdrawn {
    pub chain: Vec<String>,
}

impl Withdrawn {
    /// Whether a head leaves the change's content out: it holds an odd number of the chain.
    fn out_at(&self, head: &str, holds: &impl Fn(&str, &str) -> bool) -> bool {
        self.chain.iter().filter(|revert| holds(revert, head)).count() % 2 == 1
    }
}

/// What the main branch says of taking back what a log shipped, and of bringing it back.
pub fn withdrawn(reverts: &Reverts, entries: &[Entry]) -> Option<Withdrawn> {
    let mut chain = vec![undone(reverts, entries)?.by];
    // A revert of the last one, as long as there is one. No history turns back this often.
    while chain.len() < 64
        && let Some(next) = reverts.of(std::slice::from_ref(&chain[chain.len() - 1]))
        && !chain.contains(&next.by)
    {
        chain.push(next.by.clone());
    }
    Some(Withdrawn { chain })
}

/// Where a shipped change stands against the releases of the blueprint's log. A release's `where`
/// names a place, and what is in use at a place is what its last release holds: a change is in
/// use while the last release of one place holds it. The releases that name no place are one
/// place of their own, so a project that never names one has one place, its last release.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Held {
    /// Since when it is in use: the time of the first release, of any place, of the run of
    /// releases up to the last one during which one place's last release held what it shipped.
    /// `None` while no place's does.
    pub since: Option<i64>,
    /// The line of that release in the blueprint's log: two written in the same second are two.
    pub line: Option<usize>,
    /// A place's last release held it and none does now: it was rolled back, and is in use again
    /// from the next release that holds it.
    pub rolled_back: bool,
    /// The places whose last release holds it, and those whose last release doesn't, by name;
    /// `None` is where the releases name no place.
    pub at: Vec<Option<String>>,
    pub not_at: Vec<Option<String>>,
}

impl Held {
    /// Where it is in use and where it isn't, in a line, once a release names a place.
    pub fn places_said(&self) -> Option<String> {
        if self.at.iter().chain(&self.not_at).all(Option::is_none) {
            return None;
        }
        let list = |places: &[Option<String>]| {
            let named = places.iter().map(|p| p.as_deref().unwrap_or("(no --where)"));
            named.collect::<Vec<_>>().join(", ")
        };
        let mut said = vec![];
        if !self.at.is_empty() {
            said.push(format!("in use at {}", list(&self.at)));
        }
        if !self.not_at.is_empty() {
            said.push(format!("the last release at {} doesn't hold it", list(&self.not_at)));
        }
        Some(said.join("; "))
    }
}

/// Which release put what a log shipped in use, which `holds` asks git: one whose head holds the
/// commit it shipped in, whether that step was written before the `ship` step or after it, and
/// not its revert, unless that head holds the revert of the revert too. A later release that
/// doesn't hold it takes it out of use at its place, and out of use once no place's last release
/// holds it.
pub fn released(
    blueprint_log: &[Entry],
    entries: &[Entry],
    withdrawn: Option<&Withdrawn>,
    holds: impl Fn(&str, &str) -> bool,
) -> Held {
    let events = log::events(entries);
    let ship = events.iter().rev().find(|(_, v)| log::is_step(v, "ship"));
    let Some(shipped) = ship.and_then(|(_, v)| log::ts(v)) else {
        return Held::default();
    };
    // The last of them is where it landed in the main branch, when its own commits aren't there.
    let commit = shipped_commits(entries).pop();
    let taken_back = |head: &str| withdrawn.is_some_and(|w| w.out_at(head, &holds));
    let holds_it = |at: i64, head: &str| match &commit {
        Some(commit) => holds(commit, head) && !taken_back(head),
        // A ship that names no commit, as logs before 0.11 have: any release after it holds it.
        None => at >= shipped,
    };
    let mut held = Held::default();
    // Whether the last release of each place holds it.
    let mut places: BTreeMap<Option<String>, bool> = BTreeMap::new();
    for (line, v) in log::events(blueprint_log).into_iter().filter(|(_, v)| log::is_step(v, "release")) {
        let (Some(at), Some(head)) = (log::ts(v), v["head"].as_str()) else {
            continue;
        };
        let place = v["where"].as_str().map(str::trim).filter(|p| !p.is_empty()).map(str::to_string);
        places.insert(place, holds_it(at, head));
        if !places.values().any(|holds| *holds) {
            held = Held { rolled_back: held.rolled_back || held.since.is_some(), ..Held::default() };
        } else if held.since.is_none() {
            held = Held { since: Some(at), line: Some(line), ..Held::default() };
        }
    }
    for (place, holds) in places {
        if holds { held.at.push(place) } else { held.not_at.push(place) }
    }
    held
}

/// Since when a change that shipped is in use: its ship, or, where the blueprint's `closing.from`
/// is `release`, the first release that held it. `None` before it ships and while none holds it.
pub fn since(p: &Progress, bp: &Blueprint, released: Option<i64>, now: i64) -> Option<i64> {
    p.shipped.as_ref()?;
    if bp.closes_from_release() {
        released
    } else {
        Some(p.shipped_at.unwrap_or(now))
    }
}

/// The command that records that what the main branch holds is in use.
pub const RELEASE: &str = "gdd release --where \"<where it is in use>\"";

/// When a release is recorded: it is a fact of the world, never the orchestrator's guess.
pub const RELEASE_WHEN: &str = "Record the release only once what the main branch holds is in use, when the person says so or the release runs this itself, never on a guess";

pub(crate) fn product_signal(constitution: &str) -> Option<String> {
    let product = constitution.lines()
        .skip_while(|line| !line.trim().eq_ignore_ascii_case("## The product"))
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with("## "));
    let mut signal = None;
    let mut stop = None;
    for line in product {
        let line = line.trim().trim_start_matches("- ").trim_start_matches("**");
        let Some((label, value)) = line.split_once(':') else { continue };
        let value = value.trim().trim_start_matches("**").trim();
        if value.is_empty() || value.starts_with('<') || value.trim_end_matches('.').eq_ignore_ascii_case("not known yet") {
            continue;
        }
        match label.trim_end_matches("**").to_ascii_lowercase().as_str() {
            "how we'll know it serves" | "how we’ll know it serves" => signal = Some(value),
            "what would make us stop" | "what would make us stop?" => stop = Some(value),
            _ => {}
        }
    }
    signal.map(|signal| match stop {
        Some(stop) => format!("{signal} / What would make us stop? {stop}"),
        None => signal.to_owned(),
    })
}

pub(crate) fn release_goal(entries: &[Entry]) -> Option<(usize, &Value)> {
    log::events(entries).into_iter()
        .find(|(_, event)| step(event) == "release")
        .filter(|(_, event)| event["goal"]["id"].as_str().is_some_and(crate::valid_id))
}

/// Where a change that shipped stands at Close.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    /// A person's verdict closed it, or it closed by itself: how.
    Closed(String),
    /// It waits for a person's verdict, and why: what its brief expected, or what was recorded
    /// against a change that promised nothing before it closed by itself.
    Waiting(String),
    /// It promised nothing: it closes by itself at this time unless something is recorded against it.
    Quiet(i64),
    /// It fixed what this change shipped, and waits for an adjustment record that names it, with
    /// what should have caught it, even nothing (decision 143).
    Unadjusted(String),
    /// It shipped owing what an emergency left, each check with who left it: until its gates run
    /// that, it doesn't close by itself and takes no yes.
    Owing(String),
    /// It shipped where the blueprint counts from a release, and no release holds it yet: nobody
    /// uses it, so it doesn't close by itself and takes no yes.
    Unreleased,
    /// The same, and the main branch reverted what it shipped before any release held it: nobody
    /// used it, and no release of the main branch as it is will hold it.
    Reverted,
    /// A release held it and the last one doesn't: it was rolled back, and nobody uses it until
    /// a release holds it again.
    RolledBack,
}

impl Standing {
    /// One word for it, as the facts and the metrics carry it.
    pub fn word(&self) -> &'static str {
        match self {
            Standing::Closed(_) => "closed",
            Standing::Waiting(_) | Standing::Unadjusted(_) | Standing::Owing(_) => "waiting",
            Standing::Quiet(_) => "quiet",
            Standing::Unreleased | Standing::Reverted | Standing::RolledBack => "unreleased",
        }
    }
}

/// Maintenance finishes at ship. A later adjustment, owed failure or revert brings it back.
pub(crate) fn maintenance(p: &Progress) -> bool {
    p.nature() != "new" && p.goal.is_none() && p.fixes.is_none()
}

fn covers(v: &Value, goal: &str, change: &str) -> bool {
    log::kind(v) == "close" && v["goal_id"] == goal
        && v["changes"].as_array().is_some_and(|ids| ids.iter().any(|id| id == change))
}

/// The verdict given in one sitting covers the shipped members it names.
pub(crate) fn goal_verdict<'a>(entries: &'a [Entry], goal: &str, change: &str) -> Option<(usize, &'a Value)> {
    log::events(entries).into_iter().find(|(_, v)| {
        covers(v, goal, change) && matches!(str_of(v, "verdict"), "yes" | "no")
    })
}

pub(crate) fn resolve_goal_ask(p: &mut Progress, id: &str, entries: &[Entry]) {
    let Some(goal) = p.goal.as_ref().and_then(|v| v["id"].as_str()) else { return };
    let Some(ask) = p.asks.last_mut().filter(|a| a.of == "close" && a.ended_by.is_none()) else { return };
    if let Some((_, verdict)) = log::events(entries).into_iter()
        .find(|(_, v)| covers(v, goal, id) && log::ts(v) >= ask.ts)
    {
        ask.ended_by = Some("close".into());
        ask.ended_at = log::ts(verdict);
        ask.answered = true;
    }
}

pub(crate) fn apply_goal_verdict(state: &mut crate::state::State, entries: &[Entry], now: i64) {
    let p = &mut state.progress;
    let Some(goal) = p.goal.as_ref().and_then(|goal| goal["id"].as_str()) else { return };
    if p.shipped.is_none() {
        return;
    }
    let relevant = || log::events(entries).into_iter().rfind(|(_, v)| covers(v, goal, &state.id));
    if p.closed_by().is_none()
        && let Some((line, v)) = relevant()
    {
        let who = str_of(v, "who");
        let verdict = str_of(v, "verdict");
        p.verdicts.push(crate::state::Verdict {
            line, verdict: verdict.into(), who: who.into(), ts: log::ts(v), before_use: false,
        });
        if matches!(verdict, "yes" | "no") && p.owes().is_empty()
            && !matches!(state.standing, Some(Standing::Unadjusted(_))) {
            state.standing = Some(Standing::Closed(format!("{who} said {verdict} for goal {goal}, blueprint log line {line}")));
        }
    }
    resolve_goal_ask(p, &state.id, entries);
    state.next = next(&state.id, p, state.standing.as_ref(), state.since, now);
}

/// Where a change stands at Close, or `None` before it ships and for a log that is no change:
/// setting up checks promises nothing to anyone and has nothing to close. `named` is when an adjustment record
/// first named it, `undone` the revert of what it shipped, when the main branch holds one, and
/// `since` when it came into use ([`since`]), with whether the last release rolled it back. A log
/// from before the layer knew Close has no
/// closing, and a blueprint without `closing.days` gives no days: that change reads as before,
/// closed when it shipped.
pub fn standing(
    p: &Progress,
    bp: &Blueprint,
    named: &[i64],
    fix: Option<(String, bool)>,
    undone: Option<&Undone>,
    (since, rolled_back): (Option<i64>, bool),
    now: i64,
) -> Option<Standing> {
    p.shipped.as_ref()?;
    if p.kind != Some(LogKind::Change) {
        return None;
    }
    // What an emergency left comes first, a no included: nothing else moves the change, and
    // nothing takes it out of sight, until its gates run it.
    let owes = p.owes();
    if !owes.is_empty() {
        return Some(Standing::Owing(p.left_said(&owes)));
    }
    // A fix of what shipped closes once Adjust has looked at what let it through.
    if let Some((fixed, false)) = fix {
        return Some(Standing::Unadjusted(fixed));
    }
    if let Some(v) = p.closed_by() {
        return Some(Standing::Closed(format!(
            "{} said {}, line {}",
            v.who, v.verdict, v.line
        )));
    }
    if maintenance(p) {
        let shipped = p.shipped_at.unwrap_or(now);
        return Some(if undone.is_some() {
            Standing::Waiting("what it shipped was reverted".into())
        } else if owed_failed(p) || named.iter().any(|t| *t >= shipped) {
            Standing::Waiting("a failure was recorded after it shipped".into())
        } else {
            Standing::Closed("at ship".into())
        });
    }
    // Where the blueprint counts from a release, nobody uses it until one holds it.
    let Some(since) = since else {
        return Some(match (rolled_back, undone) {
            (true, _) => Standing::RolledBack,
            (false, Some(_)) => Standing::Reverted,
            (false, None) => Standing::Unreleased,
        });
    };
    if (bp.gate_key() == "gates" || p.nature() != "new")
        && let Some(goal) = p.goal.as_ref().filter(|goal| goal["implicit"] != true)
    {
        return Some(Standing::Waiting(format!("goal {}. {}", goal["id"], str_of(goal, "what"))));
    }
    if let Some(e) = expected(p) {
        return Some(Standing::Waiting(format!("expected: {e}")));
    }
    // What promised nothing waits once someone looked at it or asked about it.
    if let Some(v) = p.verdicts.last() {
        return Some(Standing::Waiting(format!(
            "it promised nothing, and {} said not yet",
            v.who
        )));
    }
    if p.open_ask().is_some_and(|a| a.of == "close") {
        return Some(Standing::Waiting(
            "it promised nothing, and the person was asked whether it helped".into(),
        ));
    }
    // A check it owed that failed on what it shipped counts against it, as a revert does,
    // whenever its run came.
    if owed_failed(p) {
        return Some(Standing::Waiting(
            "what it owed failed, so it no longer closes by itself".into(),
        ));
    }
    // Its days count from when it came into use, and what counts against it from its ship on.
    let shipped = p.shipped_at.unwrap_or(now);
    let until = since.saturating_add(bp.closing_days().saturating_mul(DAY));
    // Undone, or named once it shipped, before its days went by: with no days, nothing is.
    Some(if until > since && undone.is_some_and(|u| u.at < until) {
        Standing::Waiting("what it shipped was reverted, so it no longer closes by itself".into())
    } else if until > since && named.iter().any(|t| shipped <= *t && *t < until) {
        Standing::Waiting("an adjustment record names it, so it no longer closes by itself".into())
    } else if now >= until {
        Standing::Closed("by itself, with nothing recorded against it".into())
    } else {
        Standing::Quiet(until)
    })
}

/// Who looked last and what they said, when someone did.
pub fn last_look(p: &Progress, now: i64) -> Option<String> {
    p.verdicts.last().map(|v| {
        format!(
            "{} looked {} ago and said {}",
            v.who,
            crate::time::waited(now - v.ts.unwrap_or(now)),
            v.verdict
        )
    })
}

/// How the run of what a change owed went, once there is one: each check with what it gave, and
/// for one that failed, what fixes it.
pub fn owed_said(id: &str, p: &Progress) -> Option<String> {
    let line = p.owed_runs.last()?.line;
    let gave = |r: &crate::state::OwedRun| {
        format!("{} {}", r.check, if r.passed { "passed" } else { "failed" })
    };
    let each: Vec<String> = p.owed_runs.iter().map(gave).collect();
    let fix = if owed_failed(p) {
        format!(". It owes nothing more, and the fix is a change of its own: gdd brief <new id> --fixes {id} --paths <path>...")
    } else {
        String::new()
    };
    Some(format!(
        "what an emergency left ran once it shipped (line {line}): {}{fix}",
        each.join(", ")
    ))
}

/// Whether a check the change owed failed when it ran.
pub fn owed_failed(p: &Progress) -> bool {
    p.owed_runs.iter().any(|r| !r.passed)
}

/// What the orchestrator does about a change that waits for a verdict: nothing, until asked.
pub fn waits_note(id: &str) -> String {
    format!(
        "It stops nothing, and Close never starts by itself: say in one line of your summary that it waits, with no question and no offer to look. When the person asks to look at it, load gdd-close and run gdd close {id}"
    )
}

/// The command that records the person's verdict.
pub fn verdict_command(id: &str) -> String {
    format!(
        "gdd close {id} --verdict <yes, not-yet or no> --who <person> --where <conversation, commit or pull request> --saw \"<what they saw: their words, or what you showed them>\" --missing-gate \"<which gate was missing, or none>\""
    )
}

/// The next step of a change that shipped. Close never starts by itself: a change that waits
/// for a verdict names no command, and stops nothing. `since` is when it came into use.
pub fn next(
    id: &str,
    p: &Progress,
    standing: Option<&Standing>,
    since: Option<i64>,
    now: i64,
) -> Next {
    let (line, place) = p.shipped.clone().unwrap_or_default();
    let behind = p.behind_said().map_or(String::new(), |b| format!(", {b}"));
    let shipped = format!("it shipped ({place}), line {line}{behind}");
    let rest = |step: &str, say: String| Next {
        step: step.into(),
        say,
        command: String::new(),
        blocked: None,
    };
    // What it owes runs first, also while the person is asked for a verdict: a yes waits for it,
    // as it waits for a release to hold the change.
    let first = matches!(standing, Some(Standing::Owing(_) | Standing::Unreleased | Standing::Reverted | Standing::RolledBack));
    if let Some(a) = p.open_ask().filter(|a| a.of == "close" && !first && !matches!(standing, Some(Standing::Closed(_)))) {
        let waited =
            a.ts.map(|t| crate::time::waited(now - t))
                .unwrap_or_default();
        return Next {
            step: "wait".into(),
            say: format!(
                "waiting for the person's verdict since line {} ({waited}). It stops nothing, and only their words are a verdict: {}",
                a.line, a.what
            ),
            command: verdict_command(id),
            blocked: Some("needs-person".into()),
        };
    }
    let mut next = match standing {
        Some(Standing::Owing(what)) => Next {
            step: "gates".into(),
            say: format!(
                "{shipped}: it owes {what}. Run it now, on the commit its gates judged: until then it doesn't close by itself and takes no yes"
            ),
            command: format!("gdd gates {id}"),
            blocked: None,
        },
        Some(Standing::Unreleased) => Next {
            step: "release".into(),
            say: format!(
                "{shipped}: no release holds it yet, so nobody uses it: it doesn't close by itself and takes no yes. It stops nothing. {RELEASE_WHEN}"
            ),
            command: RELEASE.into(),
            blocked: None,
        },
        Some(Standing::RolledBack) => Next {
            step: "release".into(),
            say: format!(
                "{shipped}: the last release doesn't hold it, so it was rolled back and nobody uses it: it doesn't close by itself and takes no yes. It stops nothing, and its days start again from the release that holds it again. {RELEASE_WHEN}"
            ),
            command: RELEASE.into(),
            blocked: None,
        },
        Some(Standing::Reverted) => rest(
            "reverted",
            format!(
                "{shipped}: what it shipped was reverted before any release held it: nobody used it, so it doesn't close by itself and takes no yes. It stops nothing, and the person's no closes it: {}",
                verdict_command(id)
            ),
        ),
        Some(Standing::Waiting(why)) => {
            let in_use = crate::time::waited(now - since.unwrap_or(now));
            let looked = last_look(p, now).map_or(String::new(), |l| format!("; {l}"));
            rest(
                "in-use",
                format!(
                    "{shipped}: in use for {in_use}, with no verdict that closes it{looked}; {why}. {}",
                    waits_note(p.goal.as_ref().and_then(|goal| {
                        why.starts_with("goal ").then(|| str_of(goal, "id"))
                    }).unwrap_or(id))
                ),
            )
        }
        Some(Standing::Quiet(until)) => rest(
            "done",
            format!(
                "{shipped}: nothing to close, and it closes by itself in {} unless something is recorded against it",
                crate::time::waited(until - now)
            ),
        ),
        Some(Standing::Unadjusted(fixed)) => Next {
            step: "in-use".into(),
            say: format!(
                "{shipped}: it fixed what {fixed} shipped, and it closes once an adjustment record names {fixed}, with what should have caught it, even none. Propose that record to the person once, with gdd-adjust: what to record is theirs"
            ),
            command: format!(
                "gdd step blueprint adjust --change {fixed} --crack \"<what got through>\" --expected-gate <the gate that should have caught it, or none> --caught-by <who or what found it> --proposal \"<what you propose, or nothing>\" --result <proposed or approved>"
            ),
            blocked: None,
        },
        Some(Standing::Closed(how)) => rest("done", format!("{shipped}: closed, {how}")),
        None => rest("done", shipped),
    };
    // A check it owed that failed is said wherever the change's standing is.
    if let Some(said) = owed_said(id, p).filter(|_| owed_failed(p)) {
        next.say.push_str(&format!(". Tell the person: {said}"));
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_three_lines_or_nothing() {
        let three = "## Request\n\nx\n\n## Closing it\n\nExpected: fewer calls\nSignal: the call log\nWhere: the weekly report\n\n## Rules\n";
        assert_eq!(
            read(three).unwrap(),
            json!({"expected": "fewer calls", "signal": "the call log", "where": "the weekly report"})
        );
        assert_eq!(
            read("## Closing it\n\nNothing to close: it corrects a spelling\n").unwrap(),
            json!({"nothing": "it corrects a spelling"})
        );
    }

    #[test]
    fn refuses_what_is_missing_mixed_or_left_as_the_template() {
        assert!(read("## Request\n\nx\n").is_err());
        assert!(read("## Closing it\n\nExpected: a\nSignal: b\n").is_err());
        assert!(read("## Closing it\n\nExpected: a\nSignal: b\nWhere: <where>\n").is_err());
        assert!(
            read("## Closing it\n\nExpected: a\nSignal: b\nWhere: c\nNothing to close: d\n")
                .is_err()
        );
        assert!(read("## Closing it\n\nNothing to close:\n").is_err());
        // A section quoted in a fence is an example, not the brief's own.
        let quoted = "## Request\n\n```\n## Closing it\n\nNothing to close: x\n```\n";
        assert!(read(quoted).is_err());
        let after = format!("{quoted}\n## Closing it\n\nExpected: a\nSignal: b\nWhere: c\n");
        assert_eq!(read(&after).unwrap()["where"], "c");
    }

    #[test]
    fn a_change_is_in_use_while_the_last_release_of_one_place_holds_it() {
        let release = |day: &str, head: &str, place: &str| {
            let place = if place.is_empty() { String::new() } else { format!(r#","where":"{place}""#) };
            format!(r#"{{"contract":"gdd/1","ts":"2026-11-{day}T10:00:00Z","event":"step","step":"release","head":"{head}"{place}}}"#)
        };
        let change = log::parse(r#"{"contract":"gdd/1","ts":"2026-11-08T10:00:00Z","event":"step","step":"ship","where":"main","head":"new"}"#);
        let holds = |_: &str, head: &str| head == "new";
        let day = |d: &str| crate::time::parse(&format!("2026-11-{d}T10:00:00Z"));
        // A release that names no place is a place of its own, beside the named ones.
        let releases = log::parse(&[release("09", "new", "a"), release("10", "old", "b"), release("11", "old", "")].join("\n"));
        let held = released(&releases, &change, None, holds);
        assert_eq!((held.since, held.rolled_back), (day("09"), false));
        assert_eq!((held.at, held.not_at.clone()), (vec![Some("a".into())], vec![None, Some("b".into())]));
        assert_eq!(released(&releases, &change, None, holds).places_said().unwrap(), "in use at a; the last release at (no --where), b doesn't hold it");
        // With no place named, the last release is the one place, and nothing is said of places.
        let unnamed = log::parse(&[release("09", "new", ""), release("10", "old", "")].join("\n"));
        let held = released(&unnamed, &change, None, holds);
        assert_eq!((held.since, held.rolled_back, held.places_said()), (None, true, None));
    }

    #[test]
    fn a_release_holds_a_change_when_its_head_holds_where_it_landed() {
        let line = |ts: &str, rest: &str| {
            format!(r#"{{"contract":"gdd/1","ts":"2026-11-{ts}T10:00:00Z","event":"step",{rest}}}"#)
        };
        let release = |day: &str, head: &str| line(day, &format!(r#""step":"release","head":"{head}""#));
        let releases = log::parse(&[release("09", "r0"), release("11", "r1"), release("12", "r2")].join("\n"));
        let ship = r#""step":"ship","where":"main","head":"judged","in":"landed""#;
        let change = log::parse(&line("10", ship));
        let day = |d: &str| crate::time::parse(&format!("2026-11-{d}T10:00:00Z"));
        // Which places hold it is the test above's: here there is one, the releases that name none.
        let since = |releases: &[Entry], change: &[Entry], w: Option<&Withdrawn>, holds: &dyn Fn(&str, &str) -> bool| {
            Held { at: vec![], not_at: vec![], ..released(releases, change, w, holds) }
        };
        // The first release whose head holds where it landed, and its line in the log.
        let later = since(&releases, &change, None, &|c, head| c == "landed" && head != "r0");
        assert_eq!((later.since, later.line, later.rolled_back), (day("11"), Some(2), false));
        // One written before its ship counts from its own time.
        assert_eq!(since(&releases, &change, None, &|_, _| true).since, day("09"));
        assert_eq!(since(&releases, &change, None, &|c, head| c == "landed" && head == "r2").since, day("12"));
        assert_eq!(since(&releases, &change, None, &|c, _| c == "judged"), Held::default());
        // A later release that doesn't hold it rolls it back, and one after that starts it again.
        let back = since(&releases, &change, None, &|_, head| head != "r2");
        assert_eq!((back.since, back.rolled_back), (None, true));
        let again = since(&releases, &change, None, &|_, head| head != "r1");
        assert_eq!((again.since, again.line, again.rolled_back), (day("12"), Some(3), false));
        // A release that already holds its revert never put it in use, unless it holds the
        // revert of that revert too.
        let taken = Withdrawn { chain: vec!["revert".into()] };
        assert_eq!(since(&releases, &change, Some(&taken), &|_, _| true), Held::default());
        let brought = Withdrawn { chain: vec!["revert".into(), "restore".into()] };
        let restored_in_r2 = |c: &str, head: &str| c != "restore" || head == "r2";
        assert_eq!(since(&releases, &change, Some(&brought), &restored_in_r2).since, day("12"));
        // Reverted, restored and reverted again: out, however many turns the chain takes.
        let again = Withdrawn { chain: vec!["revert".into(), "restore".into(), "revert-2".into()] };
        assert_eq!(since(&releases, &change, Some(&again), &|_, _| true), Held::default());
        let out_in_r2 = |c: &str, head: &str| c != "revert-2" || head == "r2";
        let turned = since(&releases, &change, Some(&again), &out_in_r2);
        assert_eq!((turned.since, turned.rolled_back), (None, true));
        // A ship that names no commit, as older logs have, is held by any release after it.
        let old = log::parse(&line("10", r#""step":"ship","where":"main""#));
        assert_eq!(since(&releases, &old, None, &|_, _| false).since, day("11"));
        // No ship, no release: nothing holds it.
        assert_eq!(since(&releases, &[], None, &|_, _| true), Held::default());
        assert_eq!(since(&[], &change, None, &|_, _| true), Held::default());
    }

    #[test]
    fn a_closing_has_one_of_the_two_forms() {
        assert!(is_form(&json!({"nothing": "a rename"})));
        assert!(is_form(
            &json!({"expected": "a", "signal": "b", "where": "c"})
        ));
        for bad in [
            json!({}),
            json!({"expected": 1}),
            json!({"nothing": " "}),
            json!("x"),
        ] {
            assert!(!is_form(&bad), "{bad}");
        }
    }
}
