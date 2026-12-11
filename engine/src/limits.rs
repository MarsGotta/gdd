//! What the blueprint's limits still allow one change, counted from its log.
//!
//! The change log and the journal of launches determine what the change spent.

use crate::blueprint::Blueprint;
use crate::log::{any_kv, kind, number_like, result, step, str_of, tokens_in, ts};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn is_cap_waiver(event: &Value) -> bool {
    crate::log::decision_kind(event) == "waiver"
        && (event["limit"].is_string() || event["caps"].is_object())
}

pub(crate) fn cap_grants(event: &Value) -> impl Iterator<Item = (&str, i64)> {
    let legacy = event["limit"].as_str()
        .filter(|cap| !cap.is_empty() && cap.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        .zip(number_like(&event["to"]));
    let bundled = event["caps"].as_object().into_iter().flatten()
        .filter(|(cap, _)| crate::blueprint::CAP_KEYS.contains(&cap.as_str()))
        .filter_map(|(cap, to)| Some((cap.as_str(), to.as_i64()?)));
    legacy.into_iter().chain(bundled)
}

pub(crate) fn uses_measured_minutes<'a>(bp: &Blueprint, id: &str, events: impl IntoIterator<Item = &'a Value>) -> bool {
    if crate::state::log_kind(id) != crate::state::LogKind::Change {
        return false;
    }
    let mut events = events.into_iter().peekable();
    bp.counts_judged_rounds()
        || bp.parallel().is_some() && events.peek().is_some_and(|v| step(v) != "brief")
        || events.any(|v| match kind(v) {
            "step" if step(v) == "brief" => v["waits_for"].is_string() || v["parts"]["part_of"].is_string(),
            "answer" if v["of"] == "parts" => v["parts"].as_array()
                .is_some_and(|parts| parts.iter().skip(1).any(|part| part == id)),
            _ => false,
        })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: &'static str,
    pub key: &'static str,
    /// What was used. Whole for counts and minutes, with fractions for seconds.
    pub used: f64,
    pub cap: Option<i64>,
    pub raised: bool,
    /// No room left: for a tier of seconds, past it.
    pub full: bool,
    /// A tier of seconds, which stops nothing.
    pub tier: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limits {
    pub color: String,
    pub lines: Vec<Line>,
    pub stop: Vec<String>,
    pub slow: Vec<String>,
    /// `gates`, `review`, `ship` or empty.
    pub judge: String,
    /// A cap has no room left while a finished build waits to be judged.
    pub spent: bool,
    pub minutes: i64,
    pub(crate) measured_minutes: bool,
    pub(crate) agile: bool,
    /// Seconds recorded waiting for a person or a tool's usage limit.
    pub waited: i64,
    pub step_minutes: BTreeMap<String, f64>,
    pub builds: i64,
    pub checks: i64,
    pub brief_versions: usize,
    pub repetitions: Vec<String>,
    pub repetition_notice: Option<String>,
    pub judged_rounds: bool,
    /// Recorded waivers, including old line waivers. Only caps on rounds, time and cost can stop work.
    pub raised: BTreeMap<String, i64>,
    /// The reports of launched roles, and how many of them gave no tokens: what those launches
    /// spent is unknown, never zero.
    pub reports: i64,
    pub no_tokens: i64,
}

impl Limits {
    pub fn line(&self, key: &str, name: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.key == key && l.name == name)
    }

    /// The caps with no room left, those in `stop` and those held for a build being judged.
    pub fn no_room(&self) -> Vec<&'static str> {
        self.no_room_for(false)
    }

    pub(crate) fn no_room_for(&self, checks_fix: bool) -> Vec<&'static str> {
        self.lines
            .iter()
            .filter(|l| l.full && !l.tier && !(checks_fix && !self.judged_rounds && l.name == "rounds"))
            .map(|l| l.name)
            .collect()
    }

    /// The lines the counter prints, in its order and words.
    pub fn text(&self) -> Vec<String> {
        let mut out = vec![];
        if !self.color.is_empty() {
            out.push(format!("color {}", self.color));
        }
        for l in &self.lines {
            let used = l.used.trunc() as i64;
            match l.cap {
                None => out.push(format!("{} {} (no cap)", l.name, used)),
                Some(c) => {
                    let raised = if l.raised { ", raised by a waiver" } else { "" };
                    let full = match (l.full, l.tier) {
                        (true, true) => ", past it: to the backlog for adjusting",
                        (true, false) => ", no room left",
                        _ => "",
                    };
                    out.push(format!("{} {} of {}{}{}", l.name, used, c, raised, full));
                }
            }
        }
        let after = if self.spent {
            "; a cap above has no room left, so no new round starts after it"
        } else {
            ""
        };
        match self.judge.as_str() {
            "gates" => out.push(format!(
                "the last build is waiting for its gates: run them{after}"
            )),
            "review" => out.push(format!(
                "the last build passed its gates and is waiting for its review: launch it{after}"
            )),
            "ship" => out.push(format!(
                "the last build passed its review and is waiting to ship{after}"
            )),
            _ => {}
        }
        out
    }

    /// What the tokens line can't say, where the blueprint caps them: how many reports gave none.
    /// It is the layer's own line, beside the counter's, and changes nothing of what the count
    /// stops or lets through: the layer never guesses a spend.
    pub fn tokens_unknown(&self) -> Option<String> {
        self.line("tokens_per_change", "tokens")?;
        (self.no_tokens > 0).then(|| {
            format!(
                "{} of {} role reports gave no tokens: the real spend is unknown, and the cap counts only what was reported",
                self.no_tokens, self.reports
            )
        })
    }

    /// The facts of the counter's last line, and what was used of each cap.
    pub fn facts(&self) -> Value {
        let used: serde_json::Map<String, Value> = self
            .lines
            .iter()
            .map(|l| {
                (
                    l.name.to_string(),
                    json!({"key": l.key, "used": l.used, "cap": l.cap, "raised": l.raised, "full": l.full}),
                )
            })
            .collect();
        json!({"color": self.color, "stop": self.stop, "slow": self.slow, "judge": self.judge, "caps": used, "minutes": self.minutes, "waited_seconds": self.waited})
    }
}

/// What one `gates` step took: the seconds of its checks of each round, those of its checks before
/// the review, and whether one of the latter ran.
fn gates_cost(v: &Value, late: &[String]) -> (f64, f64, bool) {
    let (mut each, mut before, mut late_ran) = (0f64, 0f64, false);
    if let Some(Value::Array(items)) = v.get("gates") {
        for g in items {
            if g["mutation"] == true {
                continue;
            }
            let Some(c) = g.get("gate").and_then(Value::as_str) else {
                continue;
            };
            let s = g
                .get("seconds")
                .and_then(Value::as_f64)
                .filter(|s| *s >= 0.0)
                .unwrap_or(0.0);
            if late.iter().any(|x| x == c) {
                late_ran = true;
                before += s;
            } else {
                each += s;
            }
        }
    }
    (each, before, late_ran)
}

/// The step an event counts as. What a change owed and ran once it shipped is no round: it uses
/// no cap and leaves nothing waiting to be judged.
fn counted_step(v: &Value) -> &str {
    if v["owed"] == true { "" } else { step(v) }
}

/// What a log's events add up to, before any cap is read.
#[derive(Default)]
struct Tally {
    first: Option<i64>,
    previous: Option<i64>,
    step_seconds: BTreeMap<String, f64>,
    measured_seconds: f64,
    /// The seconds the layer itself measured for each step it wrote from a launch, by the step's
    /// time: the cap trusts these, never seconds a report states (decision 384).
    layer_seconds: BTreeMap<String, f64>,
    asked: i64,
    waiting: bool,
    waited: i64,
    // A change that shipped is over: its minutes stop there, not at the clock.
    shipped: Option<i64>,
    builds: i64,
    seal_merges: i64,
    fixing_checks: bool,
    checks: i64,
    review: i64,
    gates: i64,
    judged_rounds: i64,
    late_runs: i64,
    tokens: i64,
    reports: i64,
    no_tokens: i64,
    most_each: f64,
    most_before: f64,
    next_up: String,
    /// What the last gates failed on, when the seal wasn't part of it: a person's lowering has
    /// them judge again, and so does the emergency gate a person opens for one of those checks.
    again: Vec<String>,
    color: String,
    raised: BTreeMap<String, i64>,
}

impl Tally {
    /// An event that counts: it moves the clock, the color, the caps a waiver raised and what
    /// waits to be judged, and it uses what it uses.
    fn take(&mut self, v: &Value, late: &[String]) {
        if kind(v) == "seat" && v["action"] == "assigned" {
            return;
        }
        let t = ts(v);
        // A pause while a person's answer was awaited is already left out with that wait.
        let was_waiting = self.waiting;
        let mut elapsed = None;
        if let Some(t) = t {
            elapsed = self.previous.replace(t).map(|previous| {
                if self.waiting { 0.0 } else { (t - previous).max(0) as f64 }
            });
            if self.first.is_none() {
                self.first = Some(t);
            }
            let independent = kind(v) == "question" || kind(v) == "answer" && v["question"].is_u64()
                || step(v) == "judgment";
            if self.waiting && self.shipped.is_none() && !independent {
                self.waited += t - self.asked;
                self.waiting = false;
            }
        }
        // A wait for a tool's usage limit counts no minutes either (decision 375).
        if kind(v) == "pause"
            && self.shipped.is_none()
            && !was_waiting
            && let (Some(end), Some(from)) = (t, v["from"].as_str().and_then(crate::time::parse))
        {
            self.waited += (end - from).max(0);
        }
        if kind(v) == "ask"
            && self.shipped.is_none()
            && let Some(t) = t
        {
            self.asked = t;
            self.waiting = true;
        }
        if is_cap_waiver(v) {
            self.raised.extend(cap_grants(v).map(|(cap, to)| (cap.to_owned(), to)));
        }
        let st = counted_step(v);
        if self.shipped.is_none() {
            self.time_step(v, elapsed);
        }
        if st == "ship"
            && let Some(t) = t
        {
            self.shipped = Some(t);
        }
        if st == "brief" && crate::color_rank(result(v)).is_some() {
            self.color = result(v).to_string();
        }
        if st == "build" && v["test_edits"].as_array().is_some_and(|files| !files.is_empty()) {
            self.color = crate::higher(&self.color, "yellow").into();
        }
        // A person lowered it: its caps are the lower color's from here on, never a higher one's,
        // and a build whose gates failed waits to be judged again, as a finished build always is.
        if kind(v) == "lower"
            && let Some(to) = crate::color_rank(str_of(v, "to"))
        {
            if crate::color_rank(&self.color).is_some_and(|held| to < held) {
                self.color = str_of(v, "to").to_string();
            }
            if !self.again.is_empty() {
                self.next_up = "gates".into();
                self.again.clear();
            }
        }
        // A person left for afterwards a check those gates failed on: the same build is judged again.
        if crate::log::decision_kind(v) == "waiver"
            && !is_cap_waiver(v)
            && self.again.iter().any(|c| c == str_of(v, "gate"))
        {
            self.next_up = "gates".into();
            self.again.clear();
        }
        match st {
            "gates" => {
                let ran = v["gates"].as_array().into_iter().flatten();
                let failed = ran.filter(|g| str_of(g, "result") == "fail");
                self.again = failed.map(|g| str_of(g, "gate").to_string()).collect();
                if self.again.iter().any(|c| c == "seal") {
                    self.again.clear();
                }
            }
            "brief" | "checks" | "build" | "review" | "ship" => self.again.clear(),
            _ => {}
        }
        match st {
            "review" => self.fixing_checks = v["fix_role"] == "checks",
            // A check that judges the change's tests sent them back from the gates (decision 142).
            "gates" if v["fix_role"] == "checks" => self.fixing_checks = true,
            "checks" if result(v) == "stopped" || v.get("stop").is_some() => {
                self.fixing_checks = false
            }
            "brief" | "build" | "ship" => self.fixing_checks = false,
            _ => {}
        }
        // What the last of these steps leaves waiting to be judged.
        let waits = |yes: bool, what: &str| if yes { what.into() } else { String::new() };
        match st {
            "brief" | "checks" | "ship" => self.next_up.clear(),
            "build" => self.next_up = waits(!any_kv(v, "result", "stopped"), "gates"),
            "gates" => self.next_up = waits(!any_kv(v, "result", "fail"), "review"),
            "review" => self.next_up = waits(any_kv(v, "verdict", "pass"), "ship"),
            _ => {}
        }
        self.used(v, late);
    }

    /// An event a correction voided decides nothing, but what it used was used.
    fn take_void(&mut self, v: &Value, late: &[String]) {
        if let Some(t) = ts(v) {
            self.first = Some(self.first.map_or(t, |f| f.min(t)));
        }
        if self.shipped.is_none_or(|end| ts(v).is_some_and(|at| at <= end)) {
            self.time_step(v, None);
        }
        self.used(v, late);
    }

    fn time_step(&mut self, v: &Value, elapsed: Option<f64>) {
        let step = counted_step(v);
        if !matches!(step, "judgment" | "reading" | "checks" | "build" | "gates" | "review") {
            return;
        }
        let measured = |value: &Value| value.as_f64().filter(|s| *s >= 0.0);
        let seconds = if step == "gates" {
            let mut timings = v["gates"].as_array().into_iter().flatten()
                .filter_map(|gate| measured(&gate["seconds"]))
                .chain(measured(&v["install"]["seconds"]))
                .peekable();
            timings.peek().is_some().then(|| timings.sum())
        } else {
            measured(&v["report"]["seconds"])
        };
        // The cap counts what the layer measured: the gates it ran, or the launch that wrote the
        // step. A step it didn't measure, such as a role launched by hand whose report states its
        // own seconds, counts the time since the event before it, less a wait for the person.
        let layer = if step == "gates" {
            seconds
        } else {
            v["ts"].as_str().and_then(|at| self.layer_seconds.get(&format!("{at} {step}"))).copied()
        };
        self.measured_seconds += layer.or(elapsed).unwrap_or_default();
        *self.step_seconds.entry(step.into()).or_default() += seconds.or(elapsed).unwrap_or_default();
    }

    /// What an event used, voided or not: a launch, a time sent back, the seconds of its checks
    /// and its tokens.
    fn used(&mut self, v: &Value, late: &[String]) {
        match counted_step(v) {
            "build" => {
                self.builds += 1;
                self.seal_merges += i64::from(v["seal_only"] == true);
            }
            "checks" => self.checks += 1,
            "review" if any_kv(v, "verdict", "fix") => self.review += 1,
            "gates" => {
                if v["probe"].is_null() {
                    self.judged_rounds += 1;
                }
                if any_kv(v, "result", "fail") {
                    self.gates += 1;
                }
                let (each, before, late_ran) = gates_cost(v, late);
                if late_ran {
                    self.late_runs += 1;
                }
                self.most_each = self.most_each.max(each);
                self.most_before = self.most_before.max(before);
            }
            _ => {}
        }
        self.tokens += tokens_in(v);
        // A launched role's report, with its tokens or without them: a step the layer did itself
        // launched nobody.
        if matches!(counted_step(v), "checks" | "build" | "review" | "reading" | "judgment") && v["by"] != "layer" {
            self.reports += 1;
            self.no_tokens += i64::from(!v["report"]["tokens"].is_number());
        }
    }

    /// The minutes of work up to `now`, or to the ship, without the waits for a person.
    fn minutes(&self, now: i64) -> i64 {
        let end = match self.shipped {
            Some(s) => s,
            None if self.waiting => self.asked,
            None => now,
        };
        match self.first {
            None => 0,
            Some(f) => ((end - f - self.waited) as f64 / 60.0).trunc() as i64,
        }
    }
}

/// The minutes a change spent once its gates all passed: from the first `gates` step that failed
/// nothing since its last brief to the ship, or to `now`, without the waits for a person, counted
/// as its minutes of work are. None before such a step, and for a brief that stopped. It informs
/// and caps nothing: in one run a change had its gates passing at 7.8 minutes and shipped at 24.3
/// with the same product (decision 108). A new brief, after a color that rose, starts it again.
pub fn minutes_after_gates_passed(events: &[(usize, &Value)], now: i64) -> Option<i64> {
    let brief = events.iter().rposition(|(_, v)| step(v) == "brief");
    if brief.is_some_and(|b| result(events[b].1) == "stopped") {
        return None;
    }
    let since = brief.map_or(0, |b| b + 1);
    let from = since
        + events[since..]
            .iter()
            .position(|(_, v)| step(v) == "gates" && !any_kv(v, "result", "fail"))?;
    let mut t = Tally::default();
    for (_, v) in &events[from..] {
        t.take(v, &[]);
    }
    Some(t.minutes(now))
}

/// Count a change's events up to `now` (the time of the count, or of the end of a closed log).
#[cfg(test)]
pub fn count(bp: &Blueprint, events: &[&Value], now: i64) -> Limits {
    count_with(bp, "a-change", events, &[], now)
}

/// A refused or cut launch can have run for minutes without leaving a step.
pub(crate) fn launches_without_step(journal: &[Value]) -> impl Iterator<Item = (&Value, &str, f64)> {
    journal.iter().filter_map(|call| {
        let launch = &call["launch"];
        if call["command"] != "launch" || (call["exit"].as_i64() == Some(0) && !call["report_pending"].is_object())
            || launch["ran"] != true || call["wrote"]["step"].is_string()
        {
            return None;
        }
        let seconds = launch["seconds"].as_f64().filter(|s| *s >= 0.0)?;
        Some((call, launch["role"].as_str()?, seconds))
    })
}

/// Count a log's entries up to `now`, with the launches that never reached the log.
pub fn count_entries(bp: &Blueprint, id: &str, entries: &[crate::log::Entry], journal: &[Value], now: i64) -> Limits {
    let events = crate::log::events(entries);
    let values: Vec<&Value> = events.iter().map(|(_, v)| *v).collect();
    let void = crate::log::voided_events(entries);
    let void: Vec<&Value> = void.iter().map(|(_, v)| *v).collect();
    let mut limits = count_with_journal(bp, id, &values, &void, journal, now);
    limits.agile = bp.gate_key() == "gates" && crate::log::agile(entries);
    limits.repetitions = crate::report::repeated_obstacles(id, entries, bp);
    limits.repetition_notice = crate::report::repeats(id, entries, None, bp);
    limits
}

/// The same, with the events a correction voided. They decide nothing: no color, no cap raised, no
/// build waiting to be judged, no wait for a person. But what they used was used, and it still
/// counts: a round, a build sent back, a run before the review, its seconds and its tokens.
/// Otherwise voiding a round would give it back, and a cap would hold nothing.
pub fn count_with(
    bp: &Blueprint,
    id: &str,
    events: &[&Value],
    void: &[&Value],
    now: i64,
) -> Limits {
    count_with_journal(bp, id, events, void, &[], now)
}

fn count_with_journal(
    bp: &Blueprint,
    id: &str,
    events: &[&Value],
    void: &[&Value],
    journal: &[Value],
    now: i64,
) -> Limits {
    let late: Vec<String> = bp
        .checks()
        .into_iter()
        .filter(|c| c.before_review())
        .map(|c| c.id)
        .collect();
    let mut l = Limits::default();
    // Only the layer's own receipt of a launch that wrote a step of this change, its role that
    // step's, counts; the first for a step stands, and a later line can't replace it.
    let mut layer_seconds = BTreeMap::new();
    for call in journal {
        let (launch, wrote) = (&call["launch"], &call["wrote"]);
        let own = call["schema"] == crate::journal::SCHEMA && call["brief"] == id && call["command"] == "launch"
            && call["exit"] == 0 && call["refused"].is_null() && launch["ran"] == true
            && wrote["event"] == "step" && wrote["step"].is_string() && launch["role"] == wrote["step"];
        if let (true, Some(at), Some(seconds)) = (own, wrote["ts"].as_str(), launch["seconds"].as_f64().filter(|s| *s >= 0.0)) {
            layer_seconds.entry(format!("{at} {}", str_of(wrote, "step"))).or_insert(seconds);
        }
    }
    let mut t = Tally { layer_seconds, ..Tally::default() };
    for v in events {
        t.take(v, &late);
    }
    for v in void {
        t.take_void(v, &late);
    }
    let judged_rounds = bp.counts_judged_rounds();
    let measured_minutes = uses_measured_minutes(bp, id, events.iter().copied());
    let minutes = if measured_minutes {
        let end = t.shipped.unwrap_or(now);
        let without_step = launches_without_step(journal)
            .filter(|(call, role, _)| *role != "seat" && ts(call).is_some_and(|at| at <= end))
            .map(|(_, _, seconds)| seconds)
            .sum::<f64>();
        ((t.measured_seconds + without_step) / 60.0) as i64
    } else {
        t.minutes(now)
    };
    let Tally {
        waited,
        step_seconds,
        builds,
        checks,
        review,
        gates,
        late_runs,
        tokens,
        reports,
        no_tokens,
        most_each,
        most_before,
        mut next_up,
        color,
        raised,
        ..
    } = t;
    let cap_of = |key: &str| -> (Option<i64>, bool) {
        if let Some(r) = raised.get(key) {
            return (Some(*r), true);
        }
        (bp.cap(&color, key), false)
    };
    let judged = !next_up.is_empty();
    let mut stop = vec![];
    let mut spent = false;
    let mut lines = vec![];
    let mut report =
        |name: &'static str, used: f64, key: &'static str, past: bool, judged: bool| {
            let (cap, raised) = cap_of(key);
            let full = cap.is_some_and(|c| {
                if past {
                    used > c as f64
                } else {
                    used >= c as f64
                }
            });
            let held = full && judged;
            if held {
                spent = true;
            } else if full {
                stop.push(name.to_string());
            }
            lines.push(Line {
                name,
                key,
                used,
                cap,
                raised,
                full,
                tier: false,
            });
        };
    // Older plans count retries by whoever builds. In setup, that is the checks role.
    let rounds = if judged_rounds {
        t.judged_rounds
    } else if crate::state::log_kind(id) == crate::state::LogKind::Setup {
        (checks - 1).max(0)
    } else {
        (builds - t.seal_merges - 1).max(0)
    };
    report(
        "rounds",
        rounds as f64,
        "rounds_per_change",
        false,
        judged || !judged_rounds && t.fixing_checks,
    );
    if !judged_rounds {
        report(
            "sent back by the gates",
            gates as f64,
            "fix_rounds_per_gate",
            true,
            judged,
        );
        report(
            "sent back by the review",
            review as f64,
            "fix_rounds_per_gate",
            true,
            judged,
        );
    }
    report(
        "minutes",
        minutes as f64,
        "minutes_per_change",
        false,
        judged,
    );
    if !judged_rounds && cap_of("runs_before_review").0.is_some() {
        report(
            "runs before the review",
            late_runs as f64,
            "runs_before_review",
            false,
            judged && next_up != "gates",
        );
    }
    if cap_of("tokens_per_change").0.is_some() {
        report("tokens", tokens as f64, "tokens_per_change", false, judged);
    }
    let mut slow = vec![];
    for (name, used, key) in [
        (
            "seconds of the gates of a round",
            most_each,
            "seconds_each_round",
        ),
        (
            "seconds of the gates before the review",
            most_before,
            "seconds_before_review",
        ),
    ] {
        let (cap, raised) = cap_of(key);
        let Some(c) = cap else { continue };
        let past = used > c as f64;
        if past {
            slow.push(name.to_string());
        }
        lines.push(Line {
            name,
            key,
            used,
            cap,
            raised,
            full: past,
            tier: true,
        });
    }
    if !stop.is_empty() {
        next_up.clear();
    }
    l.color = color;
    l.lines = lines;
    l.stop = stop;
    l.slow = slow;
    l.judge = next_up;
    l.spent = spent;
    l.minutes = minutes;
    l.measured_minutes = measured_minutes;
    l.waited = waited;
    l.step_minutes = step_seconds.into_iter()
        .map(|(step, seconds)| (step, (seconds / 0.6).round() / 100.0))
        .collect();
    l.builds = builds;
    l.checks = checks;
    l.brief_versions = events.iter().filter(|v| step(v) == "brief" && result(v) != "stopped").count();
    l.judged_rounds = judged_rounds;
    l.raised = raised;
    l.reports = reports;
    l.no_tokens = no_tokens;
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bp() -> Blueprint {
        let t = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/legacy-blueprint.md"),
        )
        .unwrap();
        let t = t.replace(
            "  - id: review\n",
            "  - id: e2e\n    type: machine\n    command: sh e2e.sh\n    runs: before review\n  - id: review\n",
        );
        Blueprint::parse(&t).unwrap()
    }

    fn ev(minute: i64, rest: &str) -> Value {
        crate::log::parse(&format!(
            "{{\"contract\":\"gdd/1\",\"ts\":\"2026-11-10T{:02}:{:02}:00Z\",\"brief\":\"x\",{}}}",
            10 + minute / 60,
            minute % 60,
            rest
        )).pop().and_then(|e| e.value).unwrap()
    }

    const BRIEF: &str = r#""event":"step","step":"brief","report":{"skill":"gdd-brief","result":"yellow","tokens":10}"#;
    const ASK: &str = r#""event":"ask","of":"decision","what":"a rounding""#;
    const APPROVAL: &str = r#""event":"approval","who":"Person","of":"brief""#;
    const CHECKS: &str = r#""event":"step","step":"checks","report":{"result":"sealed"}"#;
    const BUILD: &str = r#""event":"step","step":"build","report":{"result":"done"}"#;
    const FAIL: &str = r#""event":"step","step":"gates","gates":[{"check":"seal","seconds":1,"result":"pass"},{"check":"tests","seconds":20,"result":"fail"}]"#;

    fn run(events: &[Value], now_minute: i64) -> Limits {
        let refs: Vec<&Value> = events.iter().collect();
        let now = crate::time::parse("2026-11-10T10:00:00Z").unwrap() + now_minute * 60;
        count(&bp(), &refs, now)
    }

    #[test]
    fn waits_for_a_person_are_left_out() {
        let l = run(
            &[
                ev(0, BRIEF),
                ev(5, ASK),
                ev(65, APPROVAL),
                ev(70, CHECKS),
                ev(75, BUILD),
                ev(80, ASK),
            ],
            200,
        );
        let text = l.text();
        assert!(text.contains(&"color yellow".to_string()));
        assert!(text.contains(&"rounds 0 of 3".to_string()));
        assert!(text.contains(&"minutes 20 of 45".to_string()), "{text:?}");
        assert!(l.stop.is_empty());
        assert_eq!(l.judge, "gates");
    }

    /// A wait for a tool's usage limit counts no minutes (decision 375).
    #[test]
    fn a_wait_for_a_tools_limit_is_left_out() {
        let pause = r#""event":"pause","from":"2026-11-10T10:10:00Z","why":"usage limit""#;
        let l = run(&[ev(0, BRIEF), ev(5, CHECKS), ev(70, pause), ev(75, BUILD)], 80);
        assert!(l.text().contains(&"minutes 20 of 45".to_string()), "{:?}", l.text());
    }

    #[test]
    fn older_changes_can_wait_for_admission_or_an_earlier_part() {
        let checks = r#""event":"step","step":"checks","report":{"result":"sealed","seconds":120}"#;
        let answer = r#""event":"answer","of":"decision","ask":1,"what":"Yes""#;
        let part = format!(r#"{BRIEF},"parts":{{"part_of":"parent"}}"#);
        // What a report states counts for nothing: with no launch the layer measured, the checks
        // step counts the minutes since the event before it, not the wait before the brief.
        for (mut events, since) in [(vec![ev(0, ASK), ev(1, answer), ev(50, BRIEF)], 7), (vec![ev(0, &part)], 57)] {
            assert_eq!(run(&events, 55).minutes, 0);
            events.push(ev(57, checks));
            assert_eq!(run(&events, 58).minutes, since);
        }
    }

    #[test]
    fn a_finished_build_is_still_judged() {
        let mut e = vec![ev(0, BRIEF), ev(1, CHECKS)];
        for m in [2, 4, 6, 8] {
            e.push(ev(m, BUILD));
            e.push(ev(m + 1, FAIL));
        }
        let mut waiting = e[..e.len() - 1].to_vec();
        waiting.push(ev(9, ASK));
        let l = run(&waiting, 9);
        assert!(l.stop.is_empty());
        assert_eq!(l.judge, "gates");
        assert!(l.spent);
        assert!(l.text().iter().any(|t| t == "rounds 3 of 3, no room left"));
        e.push(ev(10, ASK));
        let l = run(&e, 10);
        assert!(l.stop.contains(&"rounds".to_string()));
        assert!(l.stop.contains(&"sent back by the gates".to_string()));
        assert_eq!(l.judge, "");
    }

    #[test]
    fn a_check_left_after_it_failed_has_the_build_judged_again() {
        let mut e = vec![ev(0, BRIEF), ev(1, CHECKS)];
        for m in [2, 4, 6, 8] {
            e.push(ev(m, BUILD));
            e.push(ev(m + 1, FAIL));
        }
        let left = |check: &str| {
            let waiver = r#""event":"waiver","who":"Person","why":"x","backlog":"b","check":"#;
            ev(10, &format!("{waiver}\"{check}\""))
        };
        // No round is left, and the gates failed on tests: leaving another check changes nothing.
        e.push(left("lint"));
        assert_eq!(run(&e, 10).judge, "");
        e.push(left("tests"));
        let l = run(&e, 10);
        assert!(l.stop.is_empty() && l.spent, "{:?}", l.text());
        assert_eq!(l.judge, "gates");
    }

    #[test]
    fn what_a_change_owed_and_ran_once_shipped_uses_no_cap() {
        let pass = r#""event":"step","step":"gates","gates":[{"check":"tests","seconds":2,"result":"pass"}]"#;
        let ship = r#""event":"step","step":"ship","where":"main""#;
        let owed = r#""event":"step","step":"gates","owed":true,"gates":[{"check":"e2e","seconds":900,"result":"fail"}]"#;
        let shipped = [ev(0, BRIEF), ev(1, CHECKS), ev(2, BUILD), ev(3, pass), ev(4, ship)];
        let mut owing = shipped.to_vec();
        owing.push(ev(9, owed));
        assert_eq!(run(&owing, 9), run(&shipped, 9));
    }

    #[test]
    fn seal_merges_spend_review_returns_without_spending_build_rounds() {
        let mut events = vec![ev(0, BRIEF), ev(1, CHECKS), ev(2, BUILD)];
        for round in 1..=3 {
            events.push(ev(
                3 * round,
                r#""event":"step","step":"review","verdict":"fix","fix_role":"checks""#,
            ));
            let limits = run(&events, 3 * round);
            assert_eq!(
                limits.line("rounds_per_change", "rounds").unwrap().used,
                0.0
            );
            assert_eq!(
                limits.stop.contains(&"sent back by the review".to_string()),
                round == 3
            );
            if round < 3 {
                events.push(ev(3 * round + 1, CHECKS));
                events.push(ev(
                    3 * round + 2,
                    r#""event":"step","step":"build","report":{"result":"done"},"seal_only":true"#,
                ));
            }
        }
    }

    #[test]
    fn the_time_after_the_gates_passed_leaves_out_the_waits() {
        let pass = r#""event":"step","step":"gates","gates":[{"check":"tests","result":"pass"}]"#;
        let ship = r#""event":"step","step":"ship","where":"main""#;
        let mut e = vec![ev(0, BRIEF), ev(1, CHECKS), ev(2, BUILD), ev(5, FAIL)];
        let at = |e: &[Value], minute: i64| {
            let lines: Vec<(usize, &Value)> = e.iter().enumerate().collect();
            let now = crate::time::parse("2026-11-10T10:00:00Z").unwrap() + minute * 60;
            minutes_after_gates_passed(&lines, now)
        };
        assert_eq!(at(&e, 9), None);
        e.extend([ev(6, BUILD), ev(10, pass), ev(14, ASK)]);
        assert_eq!(at(&e, 40), Some(4), "an open question stops the clock");
        e.extend([ev(44, APPROVAL), ev(50, ship)]);
        assert_eq!(
            at(&e, 90),
            Some(10),
            "to the ship, without the 30 minutes waited"
        );
        // The color rose and a new brief came: the clock starts at the gates that passed after it.
        let rebriefed = [
            ev(0, BRIEF),
            ev(2, BUILD),
            ev(3, pass),
            ev(5, BRIEF),
            ev(10, CHECKS),
            ev(50, BUILD),
            ev(60, pass),
            ev(62, ship),
        ];
        assert_eq!(at(&rebriefed, 90), Some(2));
        assert_eq!(at(&rebriefed[..5], 90), None);
        let stopped = r#""event":"step","step":"brief","report":{"result":"stopped"},"stop":{"reason":"dropped"}"#;
        let dropped = [ev(0, BRIEF), ev(2, BUILD), ev(3, pass), ev(4, stopped)];
        assert_eq!(at(&dropped, 60 * 24), None, "a dropped change says nothing");
    }

    #[test]
    fn a_waiver_raises_a_cap() {
        let w = r#""event":"waiver","who":"Person","check":"minutes_per_change","why":"x","backlog":"b","limit":"minutes_per_change","to":"60""#;
        let l = run(
            &[
                ev(0, BRIEF),
                ev(1, CHECKS),
                ev(2, BUILD),
                ev(50, FAIL),
                ev(51, w),
                ev(53, ASK),
            ],
            99,
        );
        assert!(l.stop.is_empty(), "{:?}", l.text());
        assert!(
            l.text()
                .contains(&"minutes 53 of 60, raised by a waiver".to_string())
        );
    }
}
