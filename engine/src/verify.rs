//! Integrity of the logs, for CI: what makes a log wrong (errors) and what makes it suspect
//! (warnings). The log-only part is pure; the git part asks git about the commits a log names.

use crate::blueprint::Blueprint;
use crate::limits;
use crate::log::{self, Entry, kind, step, str_of, ts};
use crate::state::{LogKind, Progress, log_kind};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub log: String,
    pub line: usize,
    /// `error` or `warning`.
    pub level: &'static str,
    /// A short code: `shape`, `order`, `needs-approval`, `time-backwards`, `same-second`, `cap-exceeded`, `void`...
    pub code: &'static str,
    pub what: String,
}

impl Finding {
    pub fn to_json(&self) -> Value {
        json!({"log": self.log, "line": self.line, "level": self.level, "code": self.code, "what": self.what})
    }
}

const TIMED: [&str; 5] = ["checks", "build", "gates", "review", "reading"];

/// Everything wrong or suspect in one log, from the log alone.
/// `layer` holds the lines a call of the layer wrote, by its journal ([`crate::journal::lines_written`]):
/// two of them in the same second, or a start the layer took from git, are no sign of a log
/// written afterwards.
pub fn check_log(
    id: &str,
    bp: Option<&Blueprint>,
    entries: &[Entry],
    layer: &std::collections::BTreeSet<usize>,
) -> Vec<Finding> {
    let mut f = Findings {
        log: id,
        list: vec![],
    };
    shapes(&mut f, id, entries);
    for entry in entries.iter().filter(|entry| entry.unconfirmed_cap) {
        f.push(entry.line, "error", "unjournaled-cap-waiver",
            "the cap waiver has no matching waiver in the engine journal. Ask the person or seated agent to record it with gdd waiver".into());
    }
    voids(&mut f, entries);
    let p = order_and_caps(&mut f, id, bp, entries, layer);
    open_asks(&mut f, &p, entries);
    // What an emergency left is in sight until its gates run it.
    let owes = p.owes();
    if let (Some((line, _)), false) = (&p.shipped, owes.is_empty()) {
        f.push(
            *line,
            "warning",
            "owes",
            format!("it shipped owing {}: gdd gates {id} runs it", p.left_said(&owes)),
        );
    }
    f.list
}

pub(crate) fn check_seat_launches(id: &str, entries: &[Entry], journal: &[Value]) -> Vec<Finding> {
    entries.iter().filter_map(|entry| {
        let event = entry.event()?;
        if log::kind(event) != "seat" || !matches!(event["action"].as_str(), Some("yes" | "waiver")) {
            return None;
        }
        let launched = event["by"] == "layer" && journal.iter().any(|call| {
            call["brief"] == id && call["exit"] == 0
                && crate::journal::seat_answer_receipt(call, event) && crate::journal::wrote(call, entry.line, event)
        });
        (!launched).then(|| Finding {
            log: id.into(), line: entry.line, level: "warning", code: "seat-not-launched",
            what: "this seat decision has no launch from the layer. Use gdd launch <id> seat --run for a pending seat decision".into(),
        })
    }).collect()
}

/// What a pass over one log finds.
struct Findings<'a> {
    log: &'a str,
    list: Vec<Finding>,
}

impl Findings<'_> {
    fn push(&mut self, line: usize, level: &'static str, code: &'static str, what: String) {
        self.list.push(Finding {
            log: self.log.into(),
            line,
            level,
            code,
            what,
        })
    }
}

/// Every line is an event of the contract, whole and in its shape.
fn shapes(f: &mut Findings, id: &str, entries: &[Entry]) {
    for e in entries {
        if e.blank {
            f.push(e.line, "warning", "blank", "an empty line".into());
        } else if let Some(err) = &e.error {
            f.push(e.line, "error", "json", err.clone());
        } else if let Some(v) = e.event() {
            let (errors, warnings) = log::shape(v, false);
            for x in errors {
                f.push(e.line, "error", "shape", x);
            }
            for x in warnings {
                f.push(e.line, "warning", "shape", x);
            }
            let b = str_of(v, "brief");
            if !b.is_empty() && b != id {
                f.push(
                    e.line,
                    "error",
                    "wrong-log",
                    format!("its brief is {b:?}, but it is in the log of {id}"),
                );
            }
        }
    }
}

/// A void takes a line out of the change's state. One of a line that judged the change is
/// said, for whoever reads the log. One of a line that sent the change back is the way around
/// that `gdd correct` refuses: in a log, it was written around the layer.
fn voids(f: &mut Findings, entries: &[Entry]) {
    for e in entries {
        let Some(c) = e.event() else { continue };
        if kind(c) != "correction" || c["void"] != json!(true) {
            continue;
        }
        let Some(n) = c["line"].as_u64().map(|n| n as usize) else {
            continue;
        };
        let Some(target) = entries.iter().find(|x| x.line == n).and_then(|x| x.event()) else {
            continue;
        };
        if let Some(why) = log::never_voided_in(entries, n, target) {
            f.push(e.line, "error", "void", format!("it voids line {n}, {why}"));
        } else if log::is_step(target, "adjust") && target["change"].is_string() {
            f.push(
                e.line,
                "warning",
                "void",
                format!(
                    "it voids line {n}, an adjustment record that names {}: a change of it that promised nothing may close by itself now",
                    str_of(target, "change")
                ),
            );
        } else if matches!(step(target), "gates" | "review") {
            f.push(
                e.line,
                "warning",
                "void",
                format!(
                    "it voids line {n}, a {} step that judged the change: {}",
                    step(target),
                    str_of(c, "what")
                ),
            );
        }
    }
}

/// The events in the order the log gives them: their times, each step after the one it needs,
/// no round past a cap, the gates from the seal, and each approval and waiver with what it names.
fn order_and_caps(
    f: &mut Findings,
    id: &str,
    bp: Option<&Blueprint>,
    entries: &[Entry],
    layer: &std::collections::BTreeSet<usize>,
) -> Progress {
    let events = log::events(entries);
    let voided = log::voided_events(entries);
    let mut p = Progress::new(id);
    let mut prev_ts: Option<(usize, i64)> = None;
    let mut prev_step: Option<(usize, String, Option<i64>)> = None;
    let mut approvals: Vec<(usize, String)> = vec![];
    for (i, (line, v)) in events.iter().enumerate() {
        let (line, v) = (*line, *v);
        let t = ts(v);
        if let (Some(t), Some((pl, pt))) = (t, prev_ts)
            && t < pt
        {
            f.push(
                line,
                "warning",
                "time-backwards",
                format!("its time is before line {pl}'s"),
            );
        }
        if let Some(t) = t {
            prev_ts = Some((line, t));
        }
        let st = step(v);
        if TIMED.contains(&st)
            && let Some((pl, ps, Some(pt))) = &prev_step
            && t == Some(*pt)
            && !(layer.contains(&line) && layer.contains(pl))
        {
            f.push(
                line,
                "warning",
                "same-second",
                format!(
                    "the {st} step is written in the same second as the {ps} step before it (line {pl}): a sign the log was written afterwards"
                ),
            );
        }
        if !st.is_empty() {
            prev_step = Some((line, st.to_string(), t));
        }
        // An older log holds the separate reading the layer no longer runs: it is read, never
        // judged as out of order (decision 410).
        if let Err((code, why)) = p.allows(bp, v).or_else(|e| if e.0 == "reading-complete" { Ok(()) } else { Err(e) }) {
            // Older runs could start this round before the pending reading.
            // So could a log from before the review limit hold more rounds (decision 402).
            let level = if matches!(code, "reading-due" | "review-limit") { "warning" } else { "error" };
            f.push(
                line,
                level,
                if code == "needs-approval" {
                    "needs-approval"
                } else if code == "reading-due" {
                    "reading-due"
                } else {
                    "order"
                },
                why,
            );
        }
        // A new round that started while a cap had no room and no waiver gave it more.
        if let Some(bp) = bp
            && (st == "build" || st == "checks")
            && log_kind(id) == LogKind::Change
        {
            let before: Vec<&Value> = events[..i].iter().map(|(_, v)| *v).collect();
            let at = events[..i].iter().rev().find_map(|(_, v)| ts(v)).or(t);
            // What a voided line used before this one still counts.
            let void: Vec<&Value> = voided
                .iter()
                .filter(|(n, _)| *n < line)
                .map(|(_, v)| *v)
                .collect();
            if let Some(at) = at {
                let lim = limits::count_with(bp, id, &before, &void, at);
                let full = lim.no_room_for(
                    st == "checks" && p.correcting_tests()
                        || st == "build" && p.merging_checks_fix() && v["seal_only"] == true,
                );
                if !full.is_empty() {
                    f.push(
                        line,
                        "warning",
                        "cap-exceeded",
                        format!(
                            "a new {st} step started with {} spent, and no waiver raised it",
                            full.join(", ")
                        ),
                    );
                }
            }
        }
        // A ship behind the main branch stays in sight: what went in is a tree no gate ran on.
        if st == "ship" && v["behind"].as_array().is_some_and(|b| !b.is_empty()) {
            let mut shipped = p.clone();
            shipped.apply(line, v);
            let said = shipped.behind_said().unwrap_or_default();
            f.push(line, "warning", "behind-main", format!("it shipped {said}"));
        }
        if st == "ship" {
            for warning in v["judgment"]["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                f.push(line, "warning", "unjudged", warning.to_owned());
            }
        }
        // Older ship records carry the waiver that was required when they were written.
        if st == "ship" && let Some(why) = v["unjudged"].as_str() {
            f.push(line, "warning", "unjudged", format!("it shipped with what nobody judged, which the person kept: {why}"));
            if crate::ship::kept_unjudged(&p, str_of(v, "head")).is_none() {
                f.push(line, "error", "unjudged", "it says the person kept what nobody judged, and no waiver of theirs since its gates names that commit".into());
            }
        }
        if st == "gates" {
            // A check is left only by the emergency gate, which a person opens with a waiver.
            // Whether the blueprint listed it then is git's to say, in `check_git`.
            for check in left_of(v).filter(|c| p.left_by(c).is_none()) {
                f.push(
                    line,
                    "error",
                    "left",
                    format!("its gates left {check}, and no waiver of it comes before: only a person can leave a gate for afterwards"),
                );
            }
            let start = str_of(v, "start");
            if let Some(expected) = &p.start
                && !start.is_empty()
                && start != expected
                && !layer.contains(&line)
            {
                f.push(
                    line,
                    "warning",
                    "start",
                    format!("its start {start} is not the seal's tip the log had then, {expected}"),
                );
            }
        }
        match kind(v) {
            "approval" => {
                let key = format!("{}|{}|{}|{}", str_of(v, "of"), v["version"], v["files"], v["head"]);
                if let Some((first, _)) = approvals.iter().find(|(_, k)| *k == key) {
                    f.push(
                        line,
                        "warning",
                        "approval-twice",
                        format!("the same approval as line {first}, written twice"),
                    );
                }
                approvals.push((line, key));
            }
            "waiver" => {
                let limit = v.get("limit").and_then(Value::as_str);
                let check = str_of(v, "gate");
                let is_check = bp.is_some_and(|b| b.check(check).is_some());
                let words = format!("{} {}", check, str_of(v, "why")).to_lowercase();
                let about_a_limit = crate::blueprint::CAP_KEYS.iter().any(|k| words.contains(k))
                    || ["limit", "minutes", "rounds", "tokens", "cap"]
                        .iter()
                        .any(|w| words.contains(w));
                match limit {
                    None if !is_check && about_a_limit && limits::cap_grants(v).next().is_none() => f.push(
                        line,
                        "warning",
                        "waiver-unseen",
                        format!(
                            "a waiver of {check:?} without \"limit\" and \"to\": the counter can't see what it raised"
                        ),
                    ),
                    Some(l) if v.get("to").and_then(log::number_like).is_none() => f.push(
                        line,
                        "warning",
                        "waiver-unseen",
                        format!(
                            "a waiver of {l} without a number in \"to\": the counter can't see it"
                        ),
                    ),
                    Some(l)
                        if !crate::blueprint::CAP_KEYS.contains(&l) && l != "lines_per_change" =>
                    {
                        f.push(
                            line,
                            "warning",
                            "waiver-unseen",
                            format!("a waiver of {l:?}, which is not a cap of the blueprint"),
                        )
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        p.apply(line, v);
    }
    p
}

/// Questions that never got what they asked for.
fn open_asks(f: &mut Findings, p: &Progress, entries: &[Entry]) {
    let events = log::events(entries);
    for a in &p.asks {
        let wanted = match a.of.as_str() {
            "brief" | "change" | "blueprint" | "gates" | "debt" => Some("approval"),
            "waiver" => Some("waiver"),
            _ => None,
        };
        match (&a.ended_by, wanted) {
            (None, _) => f.push(
                a.line,
                "warning",
                "ask-open",
                format!("an ask of {} still waits for its answer", a.of),
            ),
            (Some(end), Some("waiver")) if end == "answer" => {}
            (Some(_), Some(w)) => {
                let got = events.iter().any(|(l, v)| {
                    *l > a.line && log::decision_kind(v) == w && (w == "waiver" || str_of(v, "of") == a.of)
                });
                if !got {
                    f.push(
                        a.line,
                        "warning",
                        "ask-unanswered",
                        format!("an ask of {} that no {w} ever answered", a.of),
                    );
                }
            }
            _ => {}
        }
    }
}

/// The checks a gates step says it left for afterwards.
fn left_of(v: &Value) -> impl Iterator<Item = &str> {
    v["left"].as_array().into_iter().flatten().filter_map(Value::as_str)
}

/// What git says against a log: sealed blobs, the commit that shipped, the commits gates judged,
/// and what the blueprint let an urgent change leave at each of them. `bp` is today's blueprint.
pub fn check_git(
    root: &Path,
    id: &str,
    bp: Option<&Blueprint>,
    entries: &[Entry],
    main: &str,
) -> Vec<Finding> {
    let mut c = GitCheck {
        root,
        id,
        bp,
        main,
        entries,
        found: Findings {
            log: id,
            list: vec![],
        },
    };
    let main_tip = crate::git::commit_of(root, &crate::git::branch_ref(main));
    let mut p = Progress::new(id);
    for (line, v) in log::events(entries) {
        // A line written where another branch was taken for the main one, by `GDD_MAIN`.
        if let Some(taken) = v["main"].as_str().filter(|taken| *taken != main) {
            let what = format!("it was written with {taken} taken for the main branch, and here it is {main}");
            c.found.push(line, "warning", "main", what);
        }
        let revision = &v["scenario"];
        if log::kind(v) == "answer"
            && let (Some(commit), Some(file), Some(blob)) = (revision["seal"].as_str(), revision["file"].as_str(), revision["blob"].as_str())
        {
            c.sealed(line, commit, &json!({file: blob}));
        }
        match step(v) {
            "brief" => {
                if let Some(s) = v["seal"].as_str().or_else(|| v["branch_start"].as_str()) {
                    c.sealed(line, s, &v["files"]);
                }
                if let Some(b) = v["color"]["base"].as_str()
                    && crate::git::commit_of(root, b).is_none()
                {
                    c.found.push(
                        line,
                        "error",
                        "base-missing",
                        format!("its base {b} isn't in this repository"),
                    );
                }
            }
            "checks" => {
                if let Some(commit) = v["seal"]["commit"].as_str() {
                    c.sealed(line, commit, &v["seal"]["checks"]);
                }
            }
            "gates" => {
                c.gates(line, v, &p);
                c.left(line, v);
                c.owed(line, v, &p);
            }
            "ship" => {
                c.shipped_in_main(line, v, &p, main_tip.as_deref());
                c.shipped_what_was_judged(line, v, &p, main_tip.as_deref());
            }
            "release" => c.release(line, v, main_tip.as_deref()),
            "research" => c.research(line, v),
            _ => {}
        }
        p.apply(line, v);
    }
    c.found.list
}

/// One pass over a log with git: where the repository is, whose log it is, and what it finds.
struct GitCheck<'a> {
    root: &'a Path,
    id: &'a str,
    bp: Option<&'a Blueprint>,
    main: &'a str,
    entries: &'a [Entry],
    found: Findings<'a>,
}

impl GitCheck<'_> {
    /// A seal's commit is in the repository, and holds each file with the hash the log gives.
    fn sealed(&mut self, line: usize, commit: &str, files: &Value) {
        use crate::git;
        if git::commit_of(self.root, commit).is_none() {
            self.found.push(
                line,
                "error",
                "seal-missing",
                format!("the seal's commit {commit} isn't in this repository"),
            );
            return;
        }
        let Some(m) = files.as_object() else { return };
        for (path, h) in m {
            let Some(h) = h.as_str() else { continue };
            match git::blob_at(self.root, commit, path) {
                Some(b) if b == h => {}
                Some(b) if h.len() >= 7 && b.starts_with(h) => self.found.push(
                    line,
                    "warning",
                    "short-hash",
                    format!(
                        "{path} is logged with the abbreviated hash {h}; git hash-object gives {b}"
                    ),
                ),
                Some(b) => self.found.push(
                    line,
                    "error",
                    "seal-hash",
                    format!("{path} at {commit} is {b}, not the logged {h}"),
                ),
                None => self.found.push(
                    line,
                    "error",
                    "seal-hash",
                    format!("{path} isn't at {commit}, where the log says it was sealed"),
                ),
            }
        }
    }

    /// The gates started from the seal's tip of that time, and the head they judged starts there.
    fn gates(&mut self, line: usize, v: &Value, p: &Progress) {
        use crate::git;
        let root = self.root;
        let start = str_of(v, "start");
        if v["merged_main"] == true {
            let from_main = p.failed_gates().and_then(|run| run.head.as_deref())
                .zip(v["head"].as_str()).zip(v["plan_at"].as_str())
                .is_some_and(|((was, head), main)| crate::judged::took_in_main(root, was, head, main));
            if !from_main {
                self.found.push(line, "error", "order", "a merge of main did not account for the work since the failed gates".into());
            }
        }
        if !start.is_empty() && git::commit_of(root, start).is_none() {
            self.found.push(
                line,
                "error",
                "start-missing",
                format!("its start {start} isn't in this repository"),
            );
        } else if let Some(expected) = &p.start
            && !start.is_empty()
            && start != expected
            && !git::is_ancestor(root, expected, start)
        {
            self.found.push(
                line,
                "error",
                "start",
                format!(
                    "its start {start} is not the seal's tip at that time, {expected}, nor a later one"
                ),
            );
        }
        if let Some(h) = v["head"].as_str()
            && !start.is_empty()
            && git::commit_of(root, h).is_some()
            && !git::is_ancestor(root, start, h)
        {
            self.found.push(
                line,
                "error",
                "start",
                format!("the head it judged, {h}, doesn't start from {start}"),
            );
        }
    }

    /// What the gates left was on the blueprint's list when they ran: the list as the commit they
    /// judged holds it, which the gates read too, so a list shortened later leaves older logs
    /// right. Today's list is read only when the repository doesn't hold that commit.
    fn left(&mut self, line: usize, v: &Value) {
        use crate::git;
        let judged = v["head"].as_str().filter(|h| git::commit_of(self.root, h).is_some());
        let (listed, when) = match (judged, self.bp) {
            (Some(head), _) => (
                crate::project::Project::open(self.root)
                    .blueprint_at(head)
                    .map_or(vec![], |then| then.may_leave()),
                "didn't list at the commit they judged",
            ),
            (None, Some(now)) => (
                now.may_leave(),
                "doesn't list today, and the repository doesn't hold the commit they judged",
            ),
            (None, None) => return,
        };
        for check in left_of(v).filter(|c| !listed.iter().any(|l| l == c)) {
            self.found.push(
                line,
                "error",
                "left",
                format!("its gates left {check}, which the blueprint's emergency.may_leave {when}"),
            );
        }
    }

    /// What a change owes runs on the commit its gates judged: on the one it shipped in only
    /// once the repository no longer holds that one. And each check of it runs as the blueprint
    /// its waiver names has it, where the waiver names one.
    fn owed(&mut self, line: usize, v: &Value, p: &Progress) {
        use crate::git;
        if v["owed"] == true {
            self.owed_as_waived(line, v, p);
        }
        let judged = p.last_gates.as_ref().and_then(|g| g.head.as_deref());
        let head = v["head"].as_str();
        if v["owed"] == true
            && head != judged
            && head == p.shipped_in.as_deref()
            && let Some(judged) = judged.filter(|j| git::commit_of(self.root, j).is_some())
        {
            self.found.push(
                line,
                "error",
                "owed",
                format!(
                    "it ran what the change owes on the commit it shipped in, and the repository holds {}, the commit its gates judged: what it owes runs there",
                    git::short(judged)
                ),
            );
        }
    }

    /// An owed step ran each check with the command the blueprint its waiver names gives it,
    /// filled as the gates fill it, or with the approved main blueprint used at payment.
    /// Older runs can lack both references.
    fn owed_as_waived(&mut self, line: usize, v: &Value, p: &Progress) {
        use crate::project::WaiverApproval;
        let project = crate::project::Project::open(self.root);
        let sealed: Vec<String> = p.sealed.keys().cloned().collect();
        // The recorded base suffices to expand a command the layer already ran.
        let start = str_of(v, "start");
        let fill = crate::gates::Fill { start, since: start, base: p.base.as_deref(), sealed: &sealed, touched: &[] };
        let journal = crate::journal::read(&project.journal_path(self.id));
        let payment = journal.iter().find(|j| {
            j["brief"] == self.id && j["command"] == "gates" && crate::journal::wrote(j, line, v)
        });
        for ran in v["gates"].as_array().into_iter().flatten() {
            let check = str_of(ran, "gate");
            let Some(w) = p.left_by(check) else { continue };
            let paid_from = payment.and_then(|j| j["owed_from_main"][check].as_str());
            let approval = project.waiver_approval(w, p, self.entries, &journal);
            let (bp, level) = match (w.blueprint.as_deref(), approval) {
                (_, WaiverApproval::Unresolved(why)) => {
                    self.found.push(line, "error", "owed", format!("the historical approval of {check} cannot be confirmed: {why}"));
                    continue;
                }
                (None, _) => {
                    // A historical run without either reference reads as before.
                    let Some(blob) = paid_from else { continue };
                    (project.blueprint_blob(blob), "error")
                }
                (_, WaiverApproval::Confirmed(blob)) => (project.blueprint_blob(blob), "error"),
                (Some(blob), pin) => {
                    let (severity, why) = match pin {
                        WaiverApproval::Unconfirmed if project.has_log("blueprint") => ("error", "which no approval of the person named when it was written"),
                        _ => ("warning", "which its place in the log cannot confirm"),
                    };
                    self.found.push(line, severity, "owed", format!(
                        "the waiver of {check} names the blueprint {}, {why}: what it owes is paid from the main branch's approved blueprint",
                        crate::git::short(blob)
                    ));
                    if let Some(blob) = paid_from {
                        (project.blueprint_blob(blob), "error")
                    } else {
                        // An export without its payment receipt can be compared with the last
                        // approved blueprint on main, but that comparison cannot disprove an old run.
                        let main = crate::git::branch_ref(self.main);
                        let bp = project.last_blueprint_approval().and_then(|(_, blob)| blob)
                            .filter(|b| project.held_config_blob(&main, b))
                            .and_then(|b| project.blueprint_blob(&b));
                        (bp, "warning")
                    }
                }
            };
            let Some(bp) = bp else {
                self.found.push(line, "warning", "owed", format!("the approved blueprint for the owed gate {check} is unavailable"));
                continue;
            };
            let owed = bp.check(check).and_then(|gate| {
                let command = gate.command?;
                if !command.contains("<touched>") {
                    return crate::gates::fill(&command, &fill).ok();
                }
                let head = str_of(v, "head");
                let from = crate::git::merge_base(self.root, fill.start, head);
                let files = crate::git::diff_names(self.root, from.as_deref().unwrap_or(fill.start), head).ok()?;
                let touched = crate::gates::paths_for(self.root, &files, &gate.when).ok()?;
                crate::gates::fill(&command, &crate::gates::Fill { touched: &touched, ..fill }).ok()
            });
            let Some(owed) = owed else {
                self.found.push(line, level, "owed", format!("the approved blueprint gives no command for the owed gate {check}"));
                continue;
            };
            if owed != str_of(ran, "command") {
                let what = if level == "warning" {
                    format!("the payment journal is missing its blueprint for {check}: the currently approved command differs, so this run cannot be confirmed")
                } else {
                    format!("it ran {check} as owed with {}, and its waiver was given for {owed}, the gate as the blueprint it names has it", str_of(ran, "command"))
                };
                self.found.push(line, level, "owed", what);
            }
        }
    }

    /// The commit a `ship` step names is in the main branch, or the main branch holds what it held.
    fn shipped_in_main(&mut self, line: usize, v: &Value, p: &Progress, main_tip: Option<&str>) {
        use crate::git;
        let (root, id, main) = (self.root, self.id, self.main);
        if v["judgment"].is_object() {
            // A line says nothing about itself: the layer's own journal must hold its receipt.
            let journal = crate::journal::read(&crate::project::Project::open(root).journal_path(id));
            if !journal.iter().any(|j| j["brief"] == id && j["command"] == "ship" && crate::journal::wrote(j, line, v)) {
                // With no journal at all nothing can be confirmed or denied; with one, the line is forged.
                let level = if journal.is_empty() { "warning" } else { "error" };
                self.found.push(line, level, "not-merged", format!("the recorded landing of {} has no receipt from the layer's journal: it was not written by gdd ship", str_of(v, "head")));
                if level == "error" {
                    return;
                }
            }
            let at = str_of(v, "in");
            let head = str_of(v, "head");
            let on_main = main_tip.is_some_and(|tip| crate::ship::on_main_line(root, at, tip));
            let work = if v["matched"] == "content" {
                git::commit_of(root, head).is_none() && log::is_hash(head)
                    || git::merge_base(root, at, head).is_some_and(|base| {
                        git::diff_names(root, &base, head).is_ok_and(|mut paths| {
                            paths.retain(|file| !crate::judged::is_bookkeeping(file));
                            crate::ship::same_landed_files(root, head, at, &paths)
                        })
                    })
            } else {
                git::is_ancestor(root, head, at)
            };
            if !on_main || !work {
                self.found.push(line, "error", "not-merged", format!("Git does not show the recorded landing of {head} at {at} on {main}"));
            }
            return;
        }
        let w = str_of(v, "where");
        let first = w
            .split(|c: char| c.is_whitespace() || c == ',' || c == '(')
            .next()
            .unwrap_or("");
        let head = v["head"].as_str().map(str::to_string).or_else(|| {
            (first.len() >= 7 && first.len() <= 64 && first.chars().all(|c| c.is_ascii_hexdigit()))
                .then(|| first.to_string())
        });
        // A change merged by squash or rebase: up to the commit of the main branch it names,
        // the commits that brought it hold exactly what was judged, and nothing else.
        let by_content = |h: &str, m: &str| -> Result<(), String> {
            let at = v["in"].as_str().unwrap_or("");
            if git::commit_of(root, at).is_none() || !git::is_ancestor(root, at, m) {
                return Err(format!("{at:?} is not a commit of {main}"));
            }
            let start = if p.kind == Some(LogKind::Setup) {
                p.last_review.as_ref().and_then(|r| r.start.clone())
            } else {
                p.last_gates.as_ref().map(|g| g.start.clone())
            };
            crate::ship::by_content(root, id, main, at, &start.unwrap_or_default(), h)
                .map(|_| ())
                .map_err(|n| n.why)
        };
        // Squashed, and its branch gone with the commits only it held: what the log can still be
        // held to is that the main branch holds the commit it landed in.
        let landed = |m: &str| {
            let at = v["in"].as_str().and_then(|at| git::commit_of(root, at));
            v["matched"] == "content" && at.is_some_and(|at| git::is_ancestor(root, &at, m))
        };
        match (head, main_tip) {
            (Some(h), Some(m)) => match git::commit_of(root, &h) {
                None if landed(m) => {}
                None => self.found.push(
                    line,
                    "error",
                    "not-merged",
                    format!("the commit it shipped, {h}, isn't in this repository"),
                ),
                Some(c) if v["matched"] == "content" => {
                    if let Err(why) = by_content(&c, m) {
                        self.found.push(
                            line,
                            "error",
                            "not-merged",
                            format!(
                                "it shipped {h} matched by content, and {main} doesn't hold it: {why}"
                            ),
                        );
                    }
                }
                Some(c) if !git::is_ancestor(root, &c, m) => self.found.push(
                    line,
                    "error",
                    "not-merged",
                    format!("the commit it shipped, {h}, is not in {main}"),
                ),
                _ => {}
            },
            (None, _) => self.found.push(
                line,
                "warning",
                "ship-unknown",
                format!("it shipped at {w:?}, which names no commit git can check"),
            ),
            (_, None) => self.found.push(
                line,
                "warning",
                "ship-unknown",
                format!("there is no {main} branch to check the ship against"),
            ),
        }
    }

    /// The head a `release` step names is a commit of the main branch: what that branch held
    /// there is what the step says is in use.
    fn release(&mut self, line: usize, v: &Value, main_tip: Option<&str>) {
        use crate::git;
        let (root, main) = (self.root, self.main);
        let head = str_of(v, "head");
        let Some(tip) = main_tip else {
            let what = format!("there is no {main} branch to check the release against");
            return self.found.push(line, "warning", "release-unknown", what);
        };
        if !git::commit_of(root, head).is_some_and(|c| git::is_ancestor(root, &c, tip)) {
            self.found.push(
                line,
                "error",
                "release",
                format!("its head {head} is no commit of {main}: a release says that what {main} holds at a commit is in use"),
            );
        }
    }

    /// Each copy a `research` step recorded is still the one the working copy holds, where it was
    /// or moved as it was from `gdd/context/` to `gdd/sources/`. One that changed or went since is
    /// said, and the log is right all the same: it says what was read then.
    fn research(&mut self, line: usize, v: &Value) {
        for s in v["sources"].as_array().into_iter().flatten() {
            let (path, blob) = (str_of(s, "path"), str_of(s, "blob"));
            let moved = path.strip_prefix("gdd/context/").map(|rest| format!("gdd/sources/{rest}"));
            // Only a copy in those folders is read: the layer records no other.
            let held = |path: &str| research_copy(path)
                && crate::git::hash_object(self.root, path).ok().as_deref() == Some(blob);
            if !held(path) && !moved.is_some_and(|moved| held(&moved)) {
                self.found.push(
                    line,
                    "warning",
                    "research-source",
                    format!(
                        "{path} is no longer the copy the research step recorded ({}): it changed or went since",
                        crate::git::short(blob)
                    ),
                );
            }
        }
    }

    /// What shipped is what was judged, or differs from it only in the bookkeeping; a review
    /// before the last gates holds only when nothing after it touched the change's files.
    fn shipped_what_was_judged(&mut self, line: usize, v: &Value, p: &Progress, main_tip: Option<&str>) {
        use crate::judged;
        if v["judgment"].is_object() {
            return;
        }
        let (root, id) = (self.root, self.id);
        let g = p.last_gates.as_ref().and_then(|g| g.head.clone());
        let kept = v["unjudged"].is_string();
        // And only what --done would let them keep: nothing that wrote the layer's own logs.
        let start = p.last_gates.as_ref().map(|g| g.start.as_str()).unwrap_or_default();
        let review_open = p.ship_without_review().is_some();
        if kept
            && let (Some(h), Some(g)) = (v["head"].as_str(), &g)
            && (!matches!(
                crate::ship::went_in_at(root, id, self.main, start, g, h, review_open),
                Err(crate::ship::NotIn { code: "unjudged", at: Some(at), .. }) if at == h
            ) || review_open && main_tip.is_some_and(|tip| !crate::ship::on_main_line(root, h, tip)))
        {
            self.found.push(line, "error", "unjudged", format!("what it kept at {h} nobody keeps: it wrote the layer's own logs or backlog, or isn't where the change went in with what nobody judged"));
        }
        if let (Some(h), Some(g)) = (v["head"].as_str(), &g)
            && h != g
            && !kept
            && !judged::only_bookkeeping(root, id, g, h)
        {
            self.found.push(
                line,
                "error",
                "unjudged",
                format!(
                    "it shipped {h}, which differs from {g}, the commit its gates judged, in more than the bookkeeping"
                ),
            );
        }
        if !(kept && review_open)
            && let (Some(r), Some(g)) = (p.last_review.as_ref(), &g)
            && let Some(rh) = &r.head
            && rh != g
            && !judged::only_bookkeeping(root, id, rh, g)
            && !judged::review_carries(
                root,
                rh,
                g,
                r.start.as_deref(),
                &judged::GitView::of(root, id, None, None),
            )
        {
            self.found.push(
                line,
                "error",
                "unjudged",
                format!(
                    "its review judged {rh}, and what came after it, up to {g}, touched the files the change touches: it needs a review of its own"
                ),
            );
        }
    }
}

/// Whether a path names a copy of what was looked up: a file under `gdd/sources/`, where Prepare
/// keeps what it read, or under `gdd/context/`, where what the gates read is kept.
pub(crate) fn research_copy(path: &str) -> bool {
    ["gdd/sources/", "gdd/context/"].iter().any(|folder| {
        path.strip_prefix(folder).is_some_and(|rest| rest.split('/').all(|part| !matches!(part, "" | "." | "..")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bp() -> Blueprint {
        Blueprint::parse("---\ncontract: gdd/1\nchecks:\n  - id: tests\n    type: machine\n    command: t\ncolors:\n  yellow:\n    checks: [brief-approval, tests, review]\n    limits:\n      rounds_per_change: 1\n      minutes_per_change: 45\n      fix_rounds_per_gate: 2\n---\n").unwrap()
    }

    fn line(min_sec: &str, rest: &str) -> String {
        format!(
            "{{\"contract\":\"gdd/1\",\"ts\":\"2026-11-10T10:{min_sec}Z\",\"brief\":\"x\",{rest}}}"
        )
    }

    const R: &str = r#""report":{"skill":"s","result":"done"}"#;

    fn brief() -> String {
        line(
            "00:00",
            r#""event":"step","step":"brief","report":{"skill":"gdd-brief","result":"yellow"},"color":{"base":"b0","color":"yellow"},"files":{"gdd/briefs/x.md":"1111111111111111111111111111111111111111","features/x.feature":"2222222222222222222222222222222222222222"},"seal":"s1""#,
        )
    }

    fn codes(text: &str) -> Vec<&'static str> {
        check_log("x", Some(&bp()), &log::parse(text), &Default::default())
            .iter()
            .map(|f| f.code)
            .collect()
    }

    #[test]
    fn a_build_before_its_approval() {
        let t = [
            brief(),
            line(
                "01:00",
                &format!(
                    r#""event":"step","step":"checks",{R},"seal":{{"commit":"s2","checks":{{}}}}"#
                ),
            ),
            line("02:00", &format!(r#""event":"step","step":"build",{R}"#)),
        ]
        .join("\n");
        assert!(codes(&t).contains(&"needs-approval"));
    }

    #[test]
    fn same_second_and_backwards_and_unknown() {
        let approval = line(
            "00:30",
            r#""event":"approval","who":"p","of":"brief","version":1,"files":{"features/x.feature":"2222222222222222222222222222222222222222"},"where":"conversation""#,
        );
        let t = [
            brief(),
            approval.clone(),
            approval,
            line("01:00", &format!(r#""event":"step","step":"checks",{R},"seal":{{"commit":"s2","checks":{{}}}}"#)),
            line("02:00", &format!(r#""event":"step","step":"build",{R}"#)),
            line("02:00", r#""event":"step","step":"gates","start":"s2","gates":[{"check":"tests","seconds":1,"result":"pass"}]"#),
            line("01:59", r#""event":"step","step":"review","report":{"skill":"r","result":"pass"},"verdict":"pass""#),
            line("03:00", r#""event":"note""#),
            "not json".into(),
        ]
        .join("\n");
        let c = codes(&t);
        assert!(c.contains(&"same-second"), "{c:?}");
        assert!(c.contains(&"time-backwards"), "{c:?}");
        assert!(c.contains(&"approval-twice"), "{c:?}");
        assert!(c.contains(&"shape"), "{c:?}");
        assert!(c.contains(&"json"), "{c:?}");
    }

    #[test]
    fn ship_before_gates_and_a_round_past_its_cap() {
        let approval = line(
            "00:30",
            r#""event":"approval","who":"p","of":"brief","version":1,"files":{"features/x.feature":"2222222222222222222222222222222222222222"},"where":"conversation""#,
        );
        let t = [
            brief(),
            approval,
            line("01:00", &format!(r#""event":"step","step":"checks",{R},"seal":{{"commit":"s2","checks":{{}}}}"#)),
            line("02:00", &format!(r#""event":"step","step":"build",{R}"#)),
            line("03:00", r#""event":"step","step":"gates","start":"s2","gates":[{"check":"tests","seconds":1,"result":"fail"}]"#),
            line("04:00", &format!(r#""event":"step","step":"build",{R}"#)),
            line("05:00", r#""event":"step","step":"gates","start":"s2","gates":[{"check":"tests","seconds":1,"result":"fail"}]"#),
            line("06:00", &format!(r#""event":"step","step":"build",{R}"#)),
            line("07:00", r#""event":"step","step":"ship","where":"x","color":"yellow""#),
            line("08:00", r#""event":"ask","of":"brief","what":"y""#),
        ]
        .join("\n");
        let c = codes(&t);
        assert!(c.contains(&"cap-exceeded"), "{c:?}");
        assert!(c.contains(&"order"), "{c:?}");
        assert!(c.contains(&"ask-open"), "{c:?}");
    }
}

