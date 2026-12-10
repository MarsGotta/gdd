//! A change's state: where its log stands ([`Progress`]), the order its steps may come in, and the
//! whole of it as a command takes it ([`derive`]), so no two commands can disagree about where a
//! change stands. It reads nothing itself: the log's entries and what git says are given to it.

use crate::blueprint::Blueprint;
use crate::closing::Standing;
use crate::git::Undone;
use crate::judged::GitView;
use crate::limits::{self, Limits};
use crate::log::{self, Entry, kind, result, step, str_of, ts};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// What a log is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LogKind {
    /// A change, with a brief step first.
    Change,
    /// Setting up checks or a zone's gate: `standing-checks`, `standing-checks-<gate>`, `gates-<zone>`.
    Setup,
    /// `blueprint`: preparing, adjusting, the exam and the approvals of the blueprint.
    Blueprint,
}

pub fn log_kind(id: &str) -> LogKind {
    if id == "blueprint" {
        LogKind::Blueprint
    } else if id == "standing-checks"
        || id.starts_with("standing-checks-")
        || id.starts_with("gates-")
    {
        LogKind::Setup
    } else {
        LogKind::Change
    }
}

pub(crate) fn is_proposal(id: &str) -> bool {
    ["adjust-", "explore-", "harden-"].iter().any(|prefix| id.starts_with(prefix))
}

pub(crate) fn product_id(id: &str) -> bool {
    crate::valid_id(id) && log_kind(id) == LogKind::Change && !is_proposal(id)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub line: usize,
    pub of: String,
    pub what: String,
    pub ts: Option<i64>,
    /// The kind of the event after it, which ended the wait, or `None` while it waits.
    pub ended_by: Option<String>,
    pub ended_at: Option<i64>,
    /// Whether what answered it was the answer it asked for: its approval, a waiver, an answer.
    pub answered: bool,
    /// Whether the change already had a brief when this question was asked.
    pub(crate) after_brief: bool,
    /// The agreed change ids, empty for a whole request or an answer written before decision 184.
    pub agreed_parts: Vec<String>,
    /// The answer to correct when it predates named parts.
    pub legacy_parts_line: Option<usize>,
    pub spent_limit: bool,
    /// The commit an ask of a person's review of the change showed them: their yes is for it.
    pub head: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GatesRun {
    pub line: usize,
    pub passed: bool,
    pub failed: Vec<String>,
    pub ran: Vec<String>,
    /// The checks it left for afterwards, by the emergency gate a person opened.
    pub left: Vec<String>,
    pub start: String,
    pub head: Option<String>,
    pub plan: Option<(String, String)>,
}

impl GatesRun {
    /// Whether these gates found what judges the change touched.
    pub fn seal_failed(&self) -> bool {
        self.failed.iter().any(|c| c == "seal")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub line: usize,
    pub verdict: String,
    pub head: Option<String>,
    pub start: Option<String>,
    pub color: Option<String>,
    /// The floor it logged: what the zones gave what the change touched.
    pub floor: Option<String>,
    /// The zones of what the change touched, as it logged them.
    pub zones: Vec<String>,
    /// What it left for the person who approves the change, under `EVIDENCE:`.
    pub evidence: Vec<String>,
    pub(crate) findings: Vec<String>,
}

/// A check a person left for afterwards, opening the emergency gate for it in this change: the
/// line of its `waiver` event, who opened the gate and why, in their words.
#[derive(Debug, Clone, PartialEq)]
pub struct Left {
    pub line: usize,
    pub check: String,
    pub who: String,
    pub why: String,
    /// The backlog item that keeps it in sight.
    pub backlog: String,
    /// The version of the brief it was given for, where it says: the decision that a red change
    /// ships with no way to undo it written holds for that version alone.
    pub version: Option<i64>,
    /// And the brief file itself, as it was then: a brief that changed under the same number is
    /// another brief.
    pub files: BTreeMap<String, String>,
    /// Where it opened the emergency gate: the blob of the blueprint the person had approved
    /// then, whose check is what the change owes. A waiver written before has none.
    pub blueprint: Option<String>,
    /// Its approval line in the blueprint log, recorded even when successive approvals share a second.
    pub blueprint_approval: Option<usize>,
    /// When it was written: the blob above counts only if the person's approval then named it.
    pub ts: Option<i64>,
    /// The commit of the main branch whose unjudged content it keeps (decision 212).
    pub at: Option<String>,
}

/// A check a change owed, run once it shipped: the line of that `gates` step and how it went.
#[derive(Debug, Clone, PartialEq)]
pub struct OwedRun {
    pub line: usize,
    pub check: String,
    pub passed: bool,
}

/// A person's lowering of the color, while it holds: the line of its `lower` event, the color it
/// lowered to, and why, in their words, which the next reviewer hears.
#[derive(Debug, Clone, PartialEq)]
pub struct Lowered {
    pub line: usize,
    pub to: String,
    pub why: String,
}

/// Keep the files that were checks when the change returned to them. A reseal
/// can bring new files, including product changes from the main branch.
#[derive(Debug, Clone)]
pub struct ChecksFix {
    pub tests_only: bool,
    /// It came from a check of the gates, such as one of planted faults, and not from a review.
    pub from_gates: bool,
    pub from_answer: bool,
    pub kept_seal: bool,
    pub line: usize,
    pub head: Option<String>,
    pub paths: BTreeSet<String>,
}

/// A person's verdict at Close, as a `close` event keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub line: usize,
    /// `yes`, `not-yet` or `no`.
    pub verdict: String,
    /// The layer recorded this no before any release held the change.
    pub before_use: bool,
    pub who: String,
    pub ts: Option<i64>,
}

/// The next step of a change: what to do, the exact command, and when it can't go on, why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Next {
    /// `brief`, `ask`, `wait`, `checks`, `build`, `gates`, `review`, `ship`, `close`, `done`, `stopped`,
    /// and once it shipped `in-use`, or `release` while no release holds it.
    pub step: String,
    pub say: String,
    pub command: String,
    /// When it is stopped: `cap-spent`, `needs-person`, `seal-broken`, `review-stop`, `cannot`...
    pub blocked: Option<String>,
}

/// Whether a step may be written: nothing, or the reason of the refusal and what is wrong.
pub type Allowed = Result<(), (&'static str, String)>;

/// Where a change stands, as the log keeps it, step by step. [`Progress::apply`] takes one event;
/// [`Progress::allows`] says whether an event may come next, which is how the layer refuses a step
/// out of order and how `verify` finds one in a log.
#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub kind: Option<LogKind>,
    pub events: usize,
    pub color: Option<String>,
    /// The floor its last brief step logged: what the zones gave the paths of its brief.
    pub floor: Option<String>,
    /// The last `lower` event, until a brief step raises the color above what it lowered it to.
    pub lowered: Option<Lowered>,
    pub planned: Option<String>,
    pub(crate) brief_color: Option<String>,
    pub(crate) scenarios_confirmed: bool,
    pub version: Option<i64>,
    pub base: Option<String>,
    pub start: Option<String>,
    pub brief_line: Option<usize>,
    pub(crate) drafted: bool,
    pub goal: Option<Value>,
    pub nature: Option<String>,
    pub raised_color: Option<String>,
    pub retires: bool,
    /// A report or Git found that an around change touched what judges it.
    pub around_judges: bool,
    pub brief_stopped: Option<String>,
    pub brief_files: BTreeMap<String, String>,
    pub(crate) round_zones: Option<Vec<String>>,
    pub(crate) round_protected: bool,
    pub(crate) unwatched: Vec<String>,
    pub(crate) protected_unwatched: bool,
    pub(crate) hidden_examples: bool,
    pub(crate) hidden_due: bool,
    pub(crate) setup_gates: BTreeSet<String>,
    pub(crate) uncovered_red: Vec<String>,
    pub(crate) gate_plan_line: Option<usize>,
    pub sealed: BTreeMap<String, String>,
    pub uncovered: Vec<String>,
    pub zones: Vec<String>,
    pub paths: Vec<String>,
    pub why: String,
    pub approvals: Vec<(usize, String, BTreeMap<String, String>)>,
    /// The commit each approval of the change itself names, by its line: what the person saw.
    pub approved_heads: BTreeMap<usize, String>,
    /// Who gave each approval, by its line, as they wrote their name, without case.
    pub approved_by: BTreeMap<usize, String>,
    pub(crate) seat: Option<(usize, String, String)>,
    /// Whom the zones the change touches name, in the blueprint it obeys: an approval its color
    /// asks for counts once each of them gave it. The log doesn't say it: [`derive`] sets it, and
    /// read from the log alone, as `verify` reads it, any approval counts, as before.
    pub answerers: Vec<Vec<String>>,
    /// The same for the person's review of the change, where the zones that count are the ones
    /// it touched, as its last review has them: one that appeared at build has its person too.
    pub change_answerers: Vec<Vec<String>>,
    /// Paths that defined what had to pass when the brief was last approved.
    approved_paths: Vec<String>,
    /// How the change closed when the brief was last approved.
    approved_closing: Option<Value>,
    pub checks_done: bool,
    pub(crate) scenario_checks: BTreeSet<String>,
    pub regression_gate: Option<String>,
    pub regression_passed: bool,
    pub checks_stopped: i64,
    pub checks_retry_level: Option<String>,
    pub checks_retry_environment: Option<String>,
    pub checks_line: Option<usize>,
    pub builds: i64,
    pub last_build: Option<(usize, bool)>,
    /// Product choices still in the change, when the builder reported them.
    pub decisions: Option<Vec<String>>,
    pub build_stop: Option<String>,
    pub builder_test_edits: Vec<String>,
    builder_raised_to_yellow: bool,
    pub last_gates: Option<GatesRun>,
    /// Gates that failed and a person's decision set aside, a lowering or a check left for
    /// afterwards: they are judged again, on the commit they judged and no other.
    pub set_aside: Option<GatesRun>,
    /// Every waiver of a check, in the order of the log: whether the gates leave it is the
    /// blueprint's `emergency` to say.
    pub left: Vec<Left>,
    /// What the change owed and ran once it shipped.
    pub owed_runs: Vec<OwedRun>,
    pub reviews: i64,
    pub last_review: Option<Review>,
    extra_review_at: Option<i64>,
    kept_review_line: Option<usize>,
    /// The review that returned sealed tests, kept through the merge and its gates.
    pub checks_fix: Option<ChecksFix>,
    pub stop_told: bool,
    pub asks: Vec<Ask>,
    /// The person answered a spent-limit question without granting more room.
    pub limit_deferred: bool,
    pub shipped: Option<(usize, String)>,
    pub shipped_at: Option<i64>,
    /// The commit of the main branch that holds what was judged, when the change's own commits
    /// aren't in it, as after a squash.
    pub shipped_in: Option<String>,
    /// What the main branch had changed where the change went in, and its gates never ran with:
    /// it shipped behind the main branch, by a merge nobody could refuse any more.
    pub shipped_behind: Vec<String>,
    pub landing_warnings: Vec<String>,
    /// What the last brief step says closes the change: its three lines, or why nothing does.
    pub closing: Option<Value>,
    /// What the brief step read under `## Undoing it` of a red brief: `{"undo": <how>}` or
    /// `{"no_way_back": <why>}`. `None` for a step written before the layer read it.
    pub undoing: Option<Value>,
    /// What the last brief takes as true of the outside without anyone having checked it.
    pub unchecked: Vec<String>,
    /// Every verdict a person gave once it was in use, in the order of the log.
    pub verdicts: Vec<Verdict>,
    pub last_ts: Option<i64>,
    pub checks_runs: i64,
    pub readings_n: i64,
    pub(crate) checks_read_brief: bool,
    pub(crate) whole_reading: bool,
    pub(crate) request_readings: u8,
    request_corrected: bool,
    reading_scope_expanded: bool,
    pub(crate) followup_gaps: Vec<String>,
    pub briefs: i64,
    /// Briefed while the project's gates were still being set up: its first gates wait for them
    /// and take them in (decision 140).
    pub alongside_standing: bool,
    /// The shipped change it fixes, when its brief says so (decision 143).
    pub fixes: Option<String>,
    pub undoes: Option<String>,
    /// The setup item of the backlog its gates wait for (decision 146).
    pub waits_for: Option<String>,
    /// When its first brief was written.
    pub briefed_at: Option<i64>,
    /// Gates runs since a brief said what it waits for: its first one takes in the main branch.
    pub gates_since_wait: usize,
    /// How many times its gates ran, whatever came after.
    pub gates_ever: usize,
    /// Whether a build came after the last brief or checks step, which start the judging over.
    pub built_since_seal: bool,
    pub(crate) build_merge: Option<String>,
    /// The person's request, word for word, when a brief step kept it.
    pub request: Option<String>,
    /// The line of the brief step from which the change is red, and whether a reading came after it.
    pub red_since: Option<usize>,
    pub read_since_red: bool,
    /// The parts of a split reading read since then.
    pub parts_read: Vec<String>,
    /// What the readings of the brief as it now stands left under `MISSING:`, until a version
    /// with other files or the seal of its checks.
    pub gaps: Vec<String>,
    pub(crate) gap_line: Option<usize>,
    /// The seal's moves the log records with a `seal` event.
    /// Whether the log knows a seal: a `seal` event, a brief step with its seal, or checks sealed.
    pub sealed_any: bool,
    /// The line of the last `seal` event: a setup log whose seal took the main branch in after
    /// its trial is tried again on what it holds now.
    pub seal_line: Option<usize>,
    /// Whether the person was told (an `ask --of stop`) that the last gates found the seal touched.
    pub seal_told: bool,
    /// Whether the seal moved since the last gates: a merge of the main branch into it, which the
    /// change's branch then takes in, is a new head no build step has to explain.
    pub seal_since_gates: bool,
    pub branch_checks: bool,
    /// Spans of the seal, from a commit to a later one, that held work no step had recorded
    /// when a `seal` event moved `<start>` past them: a role's report still counts them.
    pub unrecorded: Vec<(String, String)>,
    /// The last checks step that sealed: its log line and the change's color then.
    pub checked: Option<(usize, Option<String>)>,
    /// Every check a checks step sealed, with its hash.
    pub checks_sealed: BTreeMap<String, String>,
}

pub(crate) fn hashes(v: &Value) -> BTreeMap<String, String> {
    v.as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, x)| x.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

impl Progress {
    pub fn new(id: &str) -> Progress {
        Progress {
            kind: Some(log_kind(id)),
            ..Progress::default()
        }
    }

    /// Where a log stands: every event that counts, taken in its order.
    pub fn of(id: &str, entries: &[Entry]) -> Progress {
        let mut p = Progress::new(id);
        for (line, v) in log::events(entries) {
            p.apply(line, v);
        }
        p
    }

    pub fn nature(&self) -> &str {
        self.nature.as_deref().unwrap_or("new")
    }

    pub fn brief_approval_applies(&self) -> bool {
        self.color_now() == Some("red") || !self.builder_raised_to_yellow && matches!(self.nature(), "new" | "debt")
    }

    pub(crate) fn drafted_reading_due(&self, bp: &Blueprint) -> bool {
        if self.checks_read_brief || !self.drafted || !self.has_scenarios() || self.built_since_brief() {
            return false;
        }
        let color = self.color_now().unwrap_or_default();
        if bp.gate_key() == "checks" {
            color != "red" && !self.whole_reading && !self.brief_read(bp.splits_reading(color))
        } else if self.limits_readings(bp) {
            !self.protected_scenarios() && self.request_readings == 0
        } else {
            !self.protected_scenarios() && !self.whole_reading && !self.brief_read(bp.splits_reading(color))
        }
    }

    pub(crate) fn asks_brief_approval(&self, bp: &Blueprint) -> bool {
        let legacy = bp.gate_key() == "checks";
        let color = if legacy { self.color.as_deref() } else { self.brief_color.as_deref() };
        let explicit = color.is_some_and(|color| bp.color_asks(color, "brief-approval"));
        if legacy {
            return self.drafted && self.color_now() == Some("red") || self.brief_approval_applies() && explicit;
        }
        explicit || self.protected_scenarios() && !self.scenarios_confirmed
    }

    pub(crate) fn protected_scenarios(&self) -> bool {
        (self.floor.as_deref() == Some("red") || self.round_protected
            || self.checks_read_brief && self.color_now() == Some("red"))
            && self.has_scenarios()
    }

    pub(crate) fn checks_on_branch(&self) -> bool {
        self.branch_checks && !self.sealed_any
    }

    pub(crate) fn reads_in_checks(&self) -> bool {
        self.checks_read_brief && self.has_scenarios() && !self.protected_scenarios() && !self.checks_done
    }

    pub(crate) fn review_limit(&self, bp: &Blueprint) -> Option<i64> {
        self.checks_read_brief.then(|| bp.cap(self.color_now().unwrap_or_default(), "review_rounds")
            .filter(|rounds| *rounds > 0).unwrap_or(2))
    }

    pub(crate) fn review_exhausted(&self, bp: &Blueprint) -> bool {
        self.review_limit(bp).is_some_and(|max| self.reviews >= max) && self.extra_review_at != Some(self.reviews)
    }

    pub(crate) fn kept_review(&self) -> bool {
        self.last_review.as_ref().is_some_and(|review| review.verdict != "pass" && Some(review.line) == self.kept_review_line)
    }

    pub(crate) fn review_choice(words: &str) -> Option<&str> {
        let (choice, reason) = words.split_once(':').unwrap_or((words, ""));
        match choice {
            "ship" | "split" => Some(choice),
            "review" if !reason.trim().is_empty() => Some(choice),
            _ => None,
        }
    }

    pub(crate) fn has_scenarios(&self) -> bool {
        self.brief_files.keys().any(|file| file.ends_with(".feature"))
    }

    pub(crate) fn needs_person_review(&self, bp: &Blueprint) -> bool {
        let modern = bp.gate_key() == "gates";
        let color = if modern { self.color_now() } else { self.color.as_deref() };
        self.around_judges || self.protected_unwatched || color.is_some_and(|color| {
            bp.color_asks(color, "person-review")
                || modern && self.kind == Some(LogKind::Change) && color == "red"
        })
    }

    pub(crate) fn apply_round_color(&mut self, round: &Value) {
        let Some(color) = round["color"].as_str() else { return };
        self.color = Some(color.to_owned());
        self.round_zones = Some(strings(&round["zones"]));
        self.round_protected = round["floor"] == "red";
    }

    pub fn needs_first_checks(&self) -> bool {
        self.retires || matches!(self.nature(), "fix" | "checks" | "debt")
            || self.nature() == "new" && self.has_brief()
    }

    pub fn checks_only(&self) -> bool {
        matches!(self.nature(), "checks" | "debt")
    }

    pub fn skips_build(&self) -> bool {
        self.checks_only() || self.nature() == "undo"
    }

    pub fn ready_without_build(&self) -> bool {
        self.brief_line.is_some() && self.brief_stopped.is_none() && self.skips_build()
            && (!self.needs_first_checks() || self.checks_done)
    }

    pub fn fix_role(&self, findings: &Value) -> &'static str {
        let Some(items) = findings.as_array() else {
            return "build";
        };
        let sealed = |path: &str| self.checks_sealed.contains_key(path);
        let named = |word: &str| {
            let word = word.trim_matches(['*', '«', '»', '“', '”']);
            let file = crate::report::blocker_file(word);
            let path = file.unwrap_or(word).trim_start_matches("./");
            let path = if path.starts_with('/') {
                path.match_indices('/').map(|(i, _)| &path[i + 1..])
                    .find(|p| sealed(p) || self.brief_files.contains_key(*p))
                    .unwrap_or(path)
            } else {
                path
            };
            let check = sealed(path);
            let product = !check && file.is_some() && !path.ends_with(".feature")
                && !path.starts_with("gdd/") && !self.brief_files.contains_key(path)
                && !(path.starts_with('/') && path.contains("/gdd/"));
            (check, product)
        };
        let mut checks = false;
        let mut build = false;
        for finding in items {
            let what = str_of(finding, "what");
            let what = crate::report::ran_of(what).map_or(what, |(description, _)| description);
            let mut names_check = false;
            let parts = [what, str_of(finding, "where")].into_iter()
                .flat_map(|text| text.split(['`', '(', ')', '"', '<', '>']));
            for part in parts {
                // A delimited path can hold spaces, including in the clone's directory.
                if named(part.trim()).0 {
                    names_check = true;
                    continue;
                }
                for word in crate::report::blocker_words(part) {
                    let (check, product) = named(word);
                    names_check |= check;
                    build |= product;
                }
            }
            checks |= names_check;
            build |= !names_check;
        }
        if !checks {
            "build"
        } else if build {
            "checks-then-build"
        } else {
            "checks"
        }
    }

    /// The shipped change it fixes, and whether an adjustment record named that one since this change
    /// was briefed: an older record looked at something else (decision 143).
    pub fn fix_adjusted(&self, named: &BTreeMap<String, Vec<i64>>) -> Option<(String, bool)> {
        let f = self.fixes.clone()?;
        let since = self.briefed_at.unwrap_or(i64::MIN);
        let adjusted = named.get(&f).is_some_and(|ts| ts.iter().any(|t| *t >= since));
        Some((f, adjusted))
    }

    /// Whether whoever wrote the change's checks has to correct them now: a review or a check of
    /// the gates sent them back, and no seal answered it yet.
    pub fn needs_checks_fix(&self) -> bool {
        !self.kept_review() && self.checks_fix.as_ref().is_some_and(|f| {
            if f.from_gates {
                self.last_gates.as_ref().is_some_and(|g| g.line == f.line)
            } else if f.from_answer {
                !f.kept_seal && self.checked.as_ref().is_none_or(|(checked, _)| *checked < f.line)
            } else {
                self.last_review.as_ref().is_some_and(|r| r.verdict != "stop" || self.stop_told)
                    || self.built_since_seal && self.last_build.is_some_and(|(line, _)| line == f.line)
            }
        })
    }

    pub fn merging_checks_fix(&self) -> bool {
        self.checks_fix.is_some() && !self.built_since_seal
    }

    pub(crate) fn correcting_tests(&self) -> bool {
        self.needs_checks_fix() && self.checks_fix.as_ref().is_some_and(|f| f.tests_only)
    }

    /// The next part of a split reading nobody has read yet.
    pub fn next_part(&self) -> Option<&'static str> {
        crate::blueprint::READING_PARTS
            .into_iter()
            .find(|part| !self.parts_read.iter().any(|read| read == part))
    }

    /// Whether the brief got the reading its color asks for: a whole one, or each of its parts.
    pub fn brief_read(&self, split: bool) -> bool {
        self.read_since_red
            || if split {
                self.next_part().is_none()
            } else {
                !self.parts_read.is_empty()
            }
    }

    /// Whether a reading left gaps that no new version of the brief answers. They are settled
    /// before the person is asked and before its tests are written. A change with no brief file
    /// has no version to write and no tests of its own, so nothing holds it.
    pub fn gaps_open(&self) -> bool {
        !self.gaps.is_empty() && self.has_brief()
    }

    pub(crate) fn limits_readings(&self, bp: &Blueprint) -> bool {
        !self.checks_read_brief && bp.gate_key() == "gates" && !bp.splits_reading(self.color_now().unwrap_or_default())
    }

    pub(crate) fn followup_reading_due(&self) -> bool {
        self.request_readings == 1 && !self.followup_gaps.is_empty() && self.has_brief()
    }

    pub(crate) fn expanded_reading_due(&self) -> bool {
        self.reading_scope_expanded && self.has_scenarios()
    }

    pub(crate) fn reading_refusal(&self, bp: &Blueprint) -> Option<&'static str> {
        if self.checks_read_brief {
            return Some("the checks launch reads the brief, or the person confirms the scenarios in red");
        }
        if !self.limits_readings(bp) || self.request_readings == 0 || self.followup_reading_due() {
            return None;
        }
        Some(if self.request_readings == 1 && self.gaps_open() {
            "seal and log a revision that addresses the first reading's gaps before reading again"
        } else {
            "the request has had all its cold readings"
        })
    }

    pub fn has_brief(&self) -> bool {
        !self.brief_files.is_empty()
    }

    pub(crate) fn gate_plan(&self) -> Option<(&str, &str)> {
        self.gate_plan_line?;
        ["gdd/gates.yaml", "gdd/blueprint.md"].into_iter()
            .find_map(|file| self.checks_sealed.get(file).map(|hash| (file, hash.as_str())))
    }

    pub(crate) fn gate_plan_approved(&self) -> bool {
        let Some((file, hash)) = self.gate_plan() else { return true };
        let signed = |who: Option<&String>| self.gate_signatures(file, hash)
            .any(|line| who.is_none_or(|who| self.approved_by.get(&line) == Some(who)));
        if self.answerers.is_empty() {
            signed(None)
        } else {
            self.answerers.iter().all(|owners| owners.iter().any(|who| signed(Some(who))))
        }
    }

    pub(crate) fn gate_signatures<'a>(&'a self, file: &'a str, hash: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.approvals.iter().filter_map(move |(line, of, files)| {
            (of == "brief"
                && Some(*line) > self.gate_plan_line
                && files.get(file).is_some_and(|seen| seen == hash)
                && self.requirements().all(|(path, blob)| files.get(path) == Some(blob)))
                .then_some(*line)
        })
    }

    fn requirements(&self) -> impl Iterator<Item = (&String, &String)> {
        let has_scenarios = self.has_scenarios();
        self.brief_files
            .iter()
            .filter(move |(p, _)| !has_scenarios || p.ends_with(".feature"))
    }

    /// A version or waiver does not change approval. Adding or removing a scenario file, or
    /// changing one of its approved hashes, does.
    pub fn approved(&self) -> bool {
        let Some(brief_line) = self.brief_line else {
            return false;
        };
        if self.closing != self.approved_closing {
            return false;
        }
        if !self.brief_files.is_empty() && !self.requirements().map(|(p, _)| p).eq(&self.approved_paths) {
            return false;
        }
        // Each person the zones name answers for a different harm: one yes is one of theirs.
        let by = |who: Option<&String>| {
            let theirs = |line: &usize| who.is_none_or(|who| self.approved_by.get(line) == Some(who));
            let fresh = self.color.as_deref() == Some("red") && self.nature() != "new";
            let mut briefs = self.approvals.iter()
                .filter(|a| a.1 == "brief" && theirs(&a.0) && (!fresh || a.0 > brief_line));
            if self.brief_files.is_empty() {
                return briefs.any(|a| a.0 > brief_line);
            }
            let seen: BTreeMap<_, _> = briefs.flat_map(|a| &a.2).collect();
            self.requirements().all(|(path, hash)| seen.get(path) == Some(&hash))
        };
        match self.answerers.as_slice() {
            [] => by(None),
            named => named.iter().all(|owners| owners.iter().any(|who| by(Some(who)))),
        }
    }

    /// The approvals of the change itself since its last build, each with whether it still holds:
    /// the commit it names is the one the last gates judged, or the trial of a setup log. What a
    /// person approves is what they saw. One that names no commit, as older ones, holds as before.
    fn person_reviews(&self) -> impl Iterator<Item = (usize, bool)> + '_ {
        let after = self.last_build.map(|b| b.0).unwrap_or(0);
        let judged = self.judged_head();
        let holds = move |line: &usize| match (self.approved_heads.get(line), judged) {
            (Some(saw), Some(judged)) => saw == judged,
            _ => true,
        };
        let of_change = self.approvals.iter().filter(move |a| a.1 == "change" && a.0 > after);
        of_change.map(move |a| (a.0, holds(&a.0)))
    }

    /// The question about the change that waits for the person's yes: the last one asked, while
    /// neither an answer nor an approval of the change came after it. Their yes answers that one,
    /// however late it arrives, and no other: one asked again for a newer commit takes its place.
    /// Where the zones it touched name people, it waits until each of them has answered it.
    pub fn review_question(&self) -> Option<&Ask> {
        let asked = self.asks.iter().rev().find(|q| q.of == "change")?;
        if asked.ended_by.as_deref() == Some("answer") {
            return None;
        }
        let since: Vec<usize> = self.approvals.iter().filter(|a| a.1 == "change" && a.0 > asked.line).map(|a| a.0).collect();
        let gave = |who: &String| since.iter().any(|line| self.approved_by.get(line) == Some(who));
        (since.is_empty() || self.change_answerers.iter().any(|owners| !owners.iter().any(gave))).then_some(asked)
    }

    /// The zones the person's review of the change answers for: those it touched, as its last
    /// review has them, or the ones its brief planned while no review has.
    pub fn touched_zones(&self) -> &[String] {
        match &self.last_review {
            Some(review) if !review.zones.is_empty() => &review.zones,
            _ => self.round_zones.as_deref().unwrap_or(&self.zones),
        }
    }

    /// The commit a person's review is of: the one the last gates judged, or the trial of a
    /// setup log.
    pub fn judged_head(&self) -> Option<&str> {
        match self.kind {
            Some(LogKind::Setup) => self.last_review.as_ref().and_then(|r| r.head.as_deref()),
            _ => self.last_gates.as_ref().and_then(|g| g.head.as_deref()),
        }
    }

    /// Whether the person approved the change itself as its last gates judged it.
    pub fn person_reviewed(&self) -> bool {
        self.change_approved_by(|_| true)
    }

    pub(crate) fn change_approved_by(&self, approved: impl Fn(usize) -> bool) -> bool {
        let by = |who: Option<&String>| {
            let theirs = |line: &usize| who.is_none_or(|who| self.approved_by.get(line) == Some(who));
            self.person_reviews().any(|(line, holds)| holds && approved(line) && theirs(&line))
        };
        match self.change_answerers.as_slice() {
            [] => by(None),
            named => named.iter().all(|owners| owners.iter().any(|who| by(Some(who)))),
        }
    }

    /// The commit the person last approved, when the change moved on since and their approval no
    /// longer holds.
    pub fn review_outdated(&self) -> Option<&str> {
        let (line, holds) = self.person_reviews().last()?;
        (!holds && !self.person_reviewed())
            .then(|| self.approved_heads.get(&line).map(String::as_str))
            .flatten()
    }

    /// Whether anyone built the brief as it now is: a build written after its last brief step.
    /// A build of an earlier version doesn't count, because a new version is a brief nobody built.
    pub fn built_since_brief(&self) -> bool {
        matches!(
            (self.last_build, self.brief_line),
            (Some((built, _)), Some(brief)) if built > brief
        )
    }

    pub fn open_ask(&self) -> Option<&Ask> {
        self.asks.last().filter(|a| a.ended_by.is_none())
    }

    pub(crate) fn parts_answer(&self) -> Option<&Ask> {
        self.asks.iter().rev().find(|ask| ask.of == "parts" && ask.answered)
    }

    /// An agreement to split a written brief calls for a revision of that brief.
    pub(crate) fn parts_revision(&self) -> Option<&Ask> {
        let brief = self.brief_line?;
        self.parts_answer().filter(|ask| ask.after_brief && ask.line > brief && !ask.agreed_parts.is_empty())
    }

    /// The color its last review found, or what a person lowered that to since. Above the
    /// change's own, it sends the change back to Brief.
    pub fn found(&self) -> Option<&str> {
        self.last_review.as_ref()?.color.as_deref()
    }

    /// The color the change is held to now: its own, or the higher one its last review found.
    pub fn color_now(&self) -> Option<&str> {
        let own = self.color.as_deref()?;
        Some(self.found().map_or(own, |f| crate::higher(own, f)))
    }

    /// How a change that shipped behind the main branch says so, wherever it is looked at.
    pub fn behind_said(&self) -> Option<String> {
        let first = self.shipped_behind.first()?;
        let rest = match self.shipped_behind.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        Some(format!(
            "behind the main branch, which had changed {first}{rest} that its gates never ran with"
        ))
    }

    /// The verdict that closed the change: a yes or a no. A not-yet leaves it in use.
    pub fn closed_by(&self) -> Option<&Verdict> {
        self.verdicts
            .iter()
            .find(|v| matches!(v.verdict.as_str(), "yes" | "no"))
    }

    /// Gates that failed and no round answered: the last ones, or those a person's decision set
    /// aside to be judged again.
    pub fn failed_gates(&self) -> Option<&GatesRun> {
        let failed = self.last_gates.as_ref().filter(|g| !g.passed);
        failed.or(self.set_aside.as_ref())
    }

    /// The waiver that left a check for afterwards, the last one when there are several.
    pub fn left_by(&self, check: &str) -> Option<&Left> {
        self.left.iter().rev().find(|l| l.check == check)
    }

    /// What a change owes once it shipped: the checks the gates it shipped on left, until a run
    /// after the ship takes each one up. Pass or fail, that run settles it.
    pub fn owes(&self) -> Vec<String> {
        let Some(g) = self.last_gates.as_ref().filter(|_| self.shipped.is_some()) else {
            return vec![];
        };
        let ran = |check: &String| self.owed_runs.iter().any(|r| &r.check == check);
        g.left.iter().filter(|c| !ran(c)).cloned().collect()
    }

    /// Checks that were left, each with who left it, as a person reads it.
    pub fn left_said(&self, checks: &[String]) -> String {
        let said = |check: &String| match self.left_by(check) {
            Some(l) => format!("{check}, which {} left for afterwards (waiver, line {})", l.who, l.line),
            None => format!("{check}, which no waiver in the log left"),
        };
        checks.iter().map(said).collect::<Vec<_>>().join("; ")
    }

    /// Take one event, in the order of the log.
    pub fn apply(&mut self, line: usize, v: &Value) {
        self.events += 1;
        let t = ts(v);
        if let Some(t) = t {
            self.last_ts = Some(t);
        }
        let k = log::decision_kind(v);
        if kind(v) == "seat" {
            if self.allows_seat(v).is_err() {
                return;
            }
            if k == "seat" {
                self.seat = Some((line, str_of(v, "agent").into(), str_of(v, "who").into()));
                return;
            }
        }
        // What a change owed, run once it shipped, answers no question: one about its verdict
        // goes on waiting. Nor does a release, or a record the orchestrator keeps of its own work:
        // a question of the blueprint's log waits for the person through them.
        let project_gates = self.kind == Some(LogKind::Blueprint) && log::is_step(v, "gates");
        // Nor does the seal taking the main branch in: it changes nothing the person was asked.
        let merged_main = k == "seal" && str_of(v, "why").starts_with("merged ");
        let own_record = project_gates || merged_main || matches!(k, "goal" | "confirm" | "question")
            || k == "answer" && v["question"].is_u64()
            || k == "close" && v["goal_id"].is_string()
            || log::is_step(v, "reading") && !matches!(result(v), "pass" | "fix")
            || k == "step" && matches!(step(v), "release" | "adjust" | "exam" | "explore" | "prepare" | "research" | "inventory" | "judgment");
        if k != "ask"
            && k != "correction"
            && v["owed"] != true
            && !own_record
            && let Some(a) = self.asks.last_mut().filter(|a| a.ended_by.is_none())
        {
            a.ended_by = Some(if k == "step" {
                step(v).to_string()
            } else {
                kind(v).to_string()
            });
            a.ended_at = t;
            if a.spent_limit && k == "answer" {
                self.limit_deferred = true;
            }
            if k == "answer" && a.of == "review-limit" && v["of"] == "review-limit"
                && v["ask"].as_u64() == Some(a.line as u64)
            {
                match Self::review_choice(str_of(v, "what")) {
                    Some("review") => self.extra_review_at = Some(self.reviews),
                    Some("ship") => self.kept_review_line = self.last_review.as_ref().map(|review| review.line),
                    Some("split") => a.of = "parts".into(),
                    _ => {}
                }
            }
            if k == "answer" && a.of == "parts" && matches!(str_of(v, "of"), "parts" | "review-limit")
                && v["ask"].as_u64() == Some(a.line as u64)
            {
                if v.get("parts").is_none() {
                    a.legacy_parts_line = Some(line);
                } else if log::agreed_parts(&v["parts"]) {
                    a.agreed_parts = strings(&v["parts"]);
                }
            }
            a.answered = match k {
                "answer" => true,
                "approval" => str_of(v, "of") == a.of,
                "waiver" => a.of == "waiver" || a.of == "stop" || a.of == "decision",
                "lower" => a.of == "decision",
                "close" => a.of == "close",
                _ => false,
            };
        }
        match k {
            "answer" if v["question"].is_u64() && v["by"] == "person"
                && v["test_correction"].as_array().is_some_and(|paths| !paths.is_empty()) =>
            {
                self.checks_fix = Some(ChecksFix {
                    line,
                    tests_only: false,
                    from_gates: false,
                    from_answer: true,
                    kept_seal: false,
                    head: None,
                    paths: strings(&v["test_correction"]).into_iter().collect(),
                });
            }
            "answer" if v["of"] == "brief" => self.request_corrected = true,
            "correction" if self.shipped.is_none()
                && !self.has_brief()
                && self.undoing.is_none()
                && self.brief_line.is_some_and(|brief| v["line"].as_u64() == Some(brief as u64))
                && v["undoing"]["undo"].as_str().is_some_and(|undo| !undo.trim().is_empty()) =>
            {
                self.undoing = Some(v["undoing"].clone());
            }
            "ask" => {
                if matches!(str_of(v, "of"), "stop" | "review-limit")
                    && self
                        .last_review
                        .as_ref()
                        .is_some_and(|r| r.verdict == "stop")
                {
                    self.stop_told = true;
                }
                if str_of(v, "of") == "stop"
                    && self.last_gates.as_ref().is_some_and(GatesRun::seal_failed)
                {
                    self.seal_told = true;
                }
                if let Some(a) = self.asks.last_mut().filter(|a| a.ended_by.is_none()) {
                    a.ended_by = Some("ask".into());
                    a.ended_at = t;
                }
                self.asks.push(Ask {
                    line,
                    of: str_of(v, "of").into(),
                    what: str_of(v, "what").into(),
                    ts: t,
                    ended_by: None,
                    ended_at: None,
                    answered: false,
                    after_brief: self.brief_line.is_some(),
                    agreed_parts: vec![],
                    legacy_parts_line: None,
                    spent_limit: v["limits"].is_array() && str_of(v, "of") == "waiver",
                    head: v["head"].as_str().map(str::to_string),
                });
            }
            "waiver" if v["limit"].is_string() => self.limit_deferred = false,
            // A person opened the emergency gate for a check. Gates that failed on it are judged
            // again, and leave it where the blueprint lets an urgent change leave it; a seal
            // that broke still goes to the person.
            "waiver" => {
                let check = str_of(v, "gate");
                self.left.push(Left {
                    line,
                    check: check.into(),
                    who: str_of(v, "who").into(),
                    why: str_of(v, "why").into(),
                    backlog: str_of(v, "backlog").into(),
                    version: v["version"].as_i64(),
                    files: hashes(&v["files"]),
                    blueprint: v["blueprint"].as_str().filter(|b| log::is_hash(b)).map(str::to_string),
                    blueprint_approval: v["blueprint_approval"].as_u64().map(|n| n as usize),
                    ts: log::ts(v),
                    at: v["at"].as_str().map(str::to_string),
                });
                let failed_on_it =
                    |g: &GatesRun| !g.seal_failed() && g.failed.iter().any(|c| c == check);
                if self.last_gates.as_ref().is_some_and(failed_on_it) {
                    self.set_aside = self.last_gates.take();
                }
            }
            // A person lowered the color: the change's own and what its last review found come
            // down to it, never up, and nothing already done is undone. Gates that failed are
            // judged again, since the lower color may not ask for what failed; a seal that broke
            // still goes to the person.
            "lower" => {
                if let Some(to) = v["to"].as_str()
                    && let Some(rank) = crate::color_rank(to)
                {
                    let down = |color: &mut Option<String>| {
                        let above = color.as_deref().and_then(crate::color_rank);
                        if above.is_some_and(|now| now > rank) {
                            *color = Some(to.into());
                        }
                    };
                    down(&mut self.color);
                    if let Some(r) = &mut self.last_review {
                        down(&mut r.color);
                    }
                    self.lowered = Some(Lowered {
                        line,
                        to: to.into(),
                        why: str_of(v, "why").into(),
                    });
                    let failed = |g: &GatesRun| !g.passed && !g.seal_failed();
                    if self.last_gates.as_ref().is_some_and(failed) {
                        self.set_aside = self.last_gates.take();
                    }
                }
            }
            "approval" => {
                let of = str_of(v, "of");
                if of == "brief" {
                    self.approved_paths = self.requirements().map(|(p, _)| p.clone()).collect();
                    self.approved_closing = self.closing.clone();
                }
                self.approvals.push((line, of.into(), hashes(&v["files"])));
                self.approved_by.insert(line, owner_name(str_of(v, "who")));
                if let (Some(head), "change") = (v["head"].as_str(), of) {
                    self.approved_heads.insert(line, head.into());
                }
            }
            "answer" if v["scenario"].is_object() => {
                let revision = &v["scenario"];
                let (file, before, blob) = (str_of(revision, "file"), str_of(revision, "before"), str_of(revision, "blob"));
                if self.brief_files.get(file).is_some_and(|hash| hash == before)
                    && let Some(commit) = revision["seal"].as_str()
                {
                    if self.checks_done || !self.scenario_checks.is_empty() {
                        self.scenario_checks.insert(str_of(revision, "id").into());
                    }
                    self.brief_files.insert(file.into(), blob.into());
                    self.sealed.insert(file.into(), blob.into());
                    self.scenarios_confirmed = false;
                    self.start = Some(commit.into());
                    self.seal_line = Some(line);
                    self.built_since_seal = false;
                    self.checks_done = false;
                    self.last_gates = None;
                    self.last_review = None;
                }
            }
            "seal" => {
                if let Some(conflict) = v["build_merge"].as_str() {
                    self.build_merge = Some(conflict.into());
                    self.built_since_seal = false;
                    self.last_gates = None;
                    self.last_review = None;
                }
                self.sealed.extend(hashes(&v["files"]));
                self.sealed_any = true;
                self.seal_line = Some(line);
                self.seal_since_gates = true;
                if let Some(to) = v["to"].as_str() {
                    if let (Some(from), Some(start)) = (v["from"].as_str(), self.start.as_deref())
                        && from != start
                    {
                        self.unrecorded.push((start.to_string(), from.to_string()));
                    }
                    self.start = Some(to.into());
                }
            }
            "close" if v["goal_id"].is_null() => self.verdicts.push(Verdict {
                line,
                verdict: str_of(v, "verdict").into(),
                before_use: v["verdict"] == "no" && v["before_use"] == true,
                who: str_of(v, "who").into(),
                ts: t,
            }),
            "step" => self.apply_step(line, v),
            _ => {}
        }
    }

    fn apply_step(&mut self, line: usize, v: &Value) {
        match step(v) {
            "brief" => {
                self.branch_checks |= v["branch_checks"] == true;
                self.checks_read_brief |= v["checks_read_brief"] == true;
                self.limit_deferred = false;
                self.briefs += 1;
                self.scenario_checks.clear();
                self.drafted = v["drafted"] == true || self.drafted;
                self.alongside_standing |= str_of(v, "alongside") == "standing-checks";
                if self.briefed_at.is_none() {
                    self.briefed_at = ts(v);
                }
                // A brief says it again each version, and `null` takes it back (decision 146).
                if let Some(target) = v.get("undoes") {
                    self.undoes = target.as_str().map(str::to_owned);
                }
                if self.undoes.is_some() {
                    self.builder_test_edits = strings(&v["test_edits"]);
                }
                match v.get("fixes") {
                    Some(Value::String(f)) => self.fixes = Some(f.to_string()),
                    Some(Value::Null) => self.fixes = None,
                    _ => {}
                }
                match v.get("waits_for") {
                    Some(Value::String(w)) => {
                        self.waits_for = Some(w.to_string());
                        self.gates_since_wait = 0;
                    }
                    Some(Value::Null) => self.waits_for = None,
                    _ => {}
                }
                self.checks_fix = None;
                self.builder_raised_to_yellow = false;
                let color = v["color"]["color"]
                    .as_str()
                    .filter(|c| crate::color_rank(c).is_some())
                    .or_else(|| Some(result(v)).filter(|c| crate::color_rank(c).is_some()));
                let paths = strings(&v["color"]["paths"]);
                let old_color = self.lowered.as_ref().map(|lowered| lowered.to.as_str()).or(self.brief_color.as_deref());
                let raised = color.and_then(crate::color_rank)
                    .zip(old_color.and_then(crate::color_rank))
                    .is_some_and(|(new, old)| new > old);
                let widened = paths.iter().any(|path| !self.paths.contains(path));
                if !self.checks_read_brief && self.brief_line.is_some() && (raised || widened) {
                    self.reading_scope_expanded = true;
                    self.request_readings = 0;
                    self.followup_gaps.clear();
                }
                if result(v) == "stopped" {
                    self.brief_stopped = Some(str_of(&v["stop"], "reason").to_string());
                } else {
                    self.brief_stopped = None;
                    if let Some(nature) = v["nature"].as_str() {
                        self.nature = Some(nature.to_string());
                    }
                    if let Some(raised) = v["raised_color"].as_str() {
                        self.raised_color = Some(raised.to_string());
                    }
                    if let Some(retires) = v["retires"].as_bool() {
                        self.retires = retires;
                    }
                }
                if let Some(c) = color {
                    if self.planned.is_none() {
                        self.planned = Some(c.into());
                    }
                    if !self.checks_read_brief && c == "red" && self.color.as_deref() != Some("red") {
                        self.red_since = Some(line);
                        self.read_since_red = false;
                        self.parts_read.clear();
                    }
                    // A brief above what a person lowered the color to ends that lowering: the
                    // next reviewer no longer hears of it.
                    let above = |l: &Lowered| crate::color_rank(c) > crate::color_rank(&l.to);
                    if self.lowered.as_ref().is_some_and(above) {
                        self.lowered = None;
                    }
                    self.brief_color = Some(c.into());
                    self.color = Some(c.into());
                    self.floor = v["color"]["floor"]
                        .as_str()
                        .filter(|f| crate::color_rank(f).is_some())
                        .map(str::to_string);
                }
                let request = v["request"].as_str().filter(|r| !r.trim().is_empty());
                let goal = v.get("goal").filter(|g| g.is_object());
                let changed_request = v["request_changed"] == true
                    || request.zip(self.request.as_deref()).is_some_and(|(new, old)| new != old)
                    || goal.zip(self.goal.as_ref()).is_some_and(|(new, old)| new["id"] != old["id"]);
                if let Some(r) = request {
                    self.request = Some(r.to_string());
                }
                self.version = v["version"].as_i64().or(self.version);
                if self.base.is_none() {
                    self.base = v["color"]["base"].as_str().map(str::to_string);
                }
                self.paths = paths;
                self.zones = strings(&v["color"]["zones"]);
                self.uncovered = strings(&v["color"]["uncovered"]);
                self.why = str_of(&v["color"], "why").to_string();
                // The same files for the same request answer nothing.
                let files = hashes(&v["files"]);
                if changed_request || files != self.brief_files {
                    if changed_request || self.request_corrected {
                        self.request_readings = 0;
                        self.followup_gaps.clear();
                        self.request_corrected = false;
                        self.gaps.clear();
                    } else if self.request_readings == 1 && !self.gaps.is_empty() {
                        self.followup_gaps = std::mem::take(&mut self.gaps);
                    } else {
                        self.gaps.clear();
                    }
                    self.gap_line = None;
                    self.whole_reading = false;
                }
                self.scenarios_confirmed = v["scenarios_confirmed"] == true;
                self.brief_files = files;
                if let Some(goal) = goal {
                    self.goal = Some(goal.clone());
                }
                self.closing = v.get("closing").filter(|c| c.is_object()).cloned();
                self.undoing = v.get("undoing").filter(|u| u.is_object()).cloned();
                self.unchecked = v["unchecked"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|title| title.as_str().map(str::to_string))
                    .collect();
                if !self.checks_on_branch() {
                    self.sealed.extend(self.brief_files.clone());
                }
                if let Some(s) = v["seal"].as_str() {
                    self.start = Some(s.into());
                    self.sealed_any = true;
                } else if let Some(start) = v["branch_start"].as_str() {
                    self.start = Some(start.into());
                } else if self.start.is_none() {
                    self.start = self.base.clone();
                }
                self.brief_line = Some(line);
                self.checks_done = false;
                self.round_zones = None;
                self.round_protected = false;
                self.hidden_examples = false;
                self.regression_gate = None;
                self.regression_passed = false;
                self.checks_stopped = 0;
                self.checks_retry_level = None;
                self.checks_retry_environment = None;
                self.built_since_seal = false;
                self.build_stop = None;
                self.last_gates = None;
                self.set_aside = None;
                self.last_review = None;
                self.stop_told = false;
                self.seal_told = false;
            }
            "checks" => {
                self.checks_runs += 1;
                self.checks_line = Some(line);
                self.checks_retry_level = None;
                self.checks_retry_environment = None;
                if self.checks_read_brief && v["stop"]["brief"] == true {
                    self.gaps = strings(&v["missing"]);
                    self.gap_line = Some(line);
                } else if result(v) == "stopped" || v.get("stop").is_some() {
                    if v["stop"]["retry"] == true {
                        self.checks_retry_level = v["report"]["level"].as_str()
                            .filter(|level| ["light", "standard", "deep"].contains(level)).map(str::to_owned);
                        self.checks_retry_environment = v["report"]["environment"].as_str().map(str::to_owned);
                    } else if self.needs_checks_fix() && self.checks_fix.as_ref().is_some_and(|f| f.from_answer) {
                        // Kept the seal: the builder goes on with the answer. A question or a
                        // blocker keeps the correction open and counts like any stop of the role.
                        if v["stop"]["kept_seal"] == true {
                            if let Some(fix) = self.checks_fix.as_mut() {
                                fix.kept_seal = true;
                            }
                            self.built_since_seal = false;
                            self.build_stop = None;
                            self.last_gates = None;
                            self.last_review = None;
                            self.checks_stopped = 0;
                        } else {
                            self.checks_stopped += 1;
                        }
                    } else if self.needs_checks_fix() {
                        self.checks_fix = None;
                        self.checks_stopped = 0;
                    } else {
                        self.checks_stopped += 1;
                    }
                } else {
                    if v["seal"]["hidden_only"] != true || self.scenario_checks.is_empty() {
                        self.checks_done = true;
                    }
                    self.hidden_examples |= v["seal"]["hidden"].is_string();
                    if v["seal"]["hidden_only"] != true {
                        self.scenario_checks.clear();
                        self.regression_gate = v["regression_gate"].as_str().map(str::to_string);
                    }
                    self.regression_passed = false;
                    // The checks role got past what a reading found missing.
                    self.gaps.clear();
                    self.gap_line = None;
                    self.followup_gaps.clear();
                    self.reading_scope_expanded = false;
                    self.checks_stopped = 0;
                    self.unrecorded.clear();
                    if let Some(c) = v["seal"]["commit"].as_str() {
                        self.sealed_any |= !self.branch_checks || v["seal"]["ref"].as_str()
                            .is_some_and(|reference| reference.starts_with("gdd-seal/"));
                        if !self.checks_on_branch() || self.last_build.is_none() {
                            self.start = Some(c.into());
                        }
                        self.checked = Some((line, self.color.clone()));
                    }
                    let added = strings(&v["setup_gates"]);
                    if !added.is_empty() {
                        self.gate_plan_line = Some(line);
                        self.setup_gates.extend(added);
                    }
                    for file in strings(&v["checks_removed"]) {
                        self.checks_sealed.remove(&file);
                        self.builder_test_edits.retain(|edit| edit != &file);
                    }
                    for (p, h) in hashes(&v["seal"]["checks"]) {
                        if self.checks_on_branch() {
                            self.builder_test_edits.retain(|file| file != &p);
                        } else {
                            self.sealed.insert(p.clone(), h.clone());
                        }
                        self.checks_sealed.insert(p, h);
                    }
                    // A setup log has no brief: its color is the one its sealed paths give.
                    if let Some(c) = v["color"]["color"]
                        .as_str()
                        .filter(|c| crate::color_rank(c).is_some())
                    {
                        let c = match &self.color {
                            Some(old) => crate::higher(old, c).to_string(),
                            None => c.to_string(),
                        };
                        if self.planned.is_none() {
                            self.planned = Some(c.clone());
                        }
                        self.color = Some(c);
                        self.zones = strings(&v["color"]["zones"]);
                        self.uncovered = strings(&v["color"]["uncovered"]);
                        self.paths = strings(&v["color"]["paths"]);
                    }
                    if self.base.is_none() {
                        self.base = v["color"]["base"].as_str().map(str::to_string);
                    }
                    if v["seal"]["proof_only"] != true && (!self.checks_on_branch()
                        || self.checks_fix.as_ref().is_some_and(|fix| !fix.tests_only))
                    {
                        self.built_since_seal = false;
                        self.build_stop = None;
                    }
                    self.last_gates = None;
                    self.set_aside = None;
                    self.last_review = None;
                    self.seal_told = false;
                }
            }
            "build" => {
                self.apply_round_color(&v["round_color"]);
                self.builds += 1;
                if let Some(files) = v["test_edits"].as_array() {
                    self.builder_test_edits = files.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                }
                if !self.builder_test_edits.is_empty() || v["nature_review"].as_array().is_some_and(|files| !files.is_empty()) {
                    self.builder_raised_to_yellow |= self.color.as_deref() == Some("green");
                    let yellow = |c: Option<String>| Some(crate::higher(c.as_deref().unwrap_or("yellow"), "yellow").to_string());
                    self.color = yellow(self.color.take());
                    self.raised_color = yellow(self.raised_color.take());
                    self.floor = yellow(self.floor.take());
                    if self.lowered.as_ref().is_some_and(|lowered| lowered.to == "green") {
                        self.lowered = None;
                    }
                }
                self.around_judges |= v["around_judges"] == true;
                let stopped = result(v) == "stopped" || v.get("stop").is_some();
                if !stopped {
                    self.reading_scope_expanded = false;
                }
                self.build_stop = stopped.then(|| str_of(&v["stop"], "reason").to_string());
                self.last_build = Some((line, stopped));
                if v["seal_only"] != true
                    && let Some(d) = v["decisions"].as_array()
                {
                    self.decisions = Some(crate::report::bounded_lines(
                        d.iter().filter_map(Value::as_str),
                    ));
                }
                self.built_since_seal = true;
                self.build_merge = None;
                self.last_gates = None;
                self.set_aside = None;
                self.last_review = None;
                if v["proposes"].is_string() {
                    self.checks_fix = Some(ChecksFix { line, tests_only: false, from_gates: false, from_answer: false, kept_seal: false, head: None, paths: Default::default() });
                }
                self.stop_told = false;
                self.seal_told = false;
            }
            // What it owed, run once it shipped: the gates it shipped on stay as they were. A
            // step that isn't the run of what it owes pays nothing.
            "gates" if self.kind == Some(LogKind::Blueprint) => {}
            "gates" if v["owed"] == true => {
                let counts = self.owed_refused(v).is_none();
                for g in v["gates"].as_array().into_iter().flatten().filter(|_| counts) {
                    self.owed_runs.push(OwedRun {
                        line,
                        check: str_of(g, "gate").into(),
                        passed: str_of(g, "result") == "pass",
                    });
                }
            }
            "gates" => {
                self.apply_round_color(&v["round_color"]);
                self.unwatched = strings(&v["unwatched"]);
                self.protected_unwatched = v["protected_unwatched"] == true;
                self.set_aside = None;
                self.gates_ever += 1;
                self.gates_since_wait += 1;
                self.regression_passed = self.regression_gate.as_ref().is_some_and(|gate| {
                    v["gates"].as_array().into_iter().flatten()
                        .any(|ran| ran["gate"] == *gate && ran["result"] == "pass")
                });
                self.seal_told = false;
                self.seal_since_gates = false;
                let mut failed = vec![];
                let mut ran = vec![];
                if let Some(Value::Array(items)) = v.get("gates") {
                    for g in items {
                        let c = str_of(g, "gate").to_string();
                        // A check that only reports stops nothing (decision 145).
                        if str_of(g, "result") == "fail" && g["reports"] != true {
                            failed.push(c.clone());
                        }
                        ran.push(c);
                    }
                }
                let start = str_of(v, "start").to_string();
                if !start.is_empty() {
                    self.start = Some(start.clone());
                }
                let head = v["head"].as_str().map(str::to_string);
                // A check that judges the change's own tests sends them back (decision 142).
                if matches!(v["fix_role"].as_str(), Some("checks" | "checks-then-build")) {
                    self.checks_fix = Some(ChecksFix {
                        line,
                        tests_only: v["fix_role"] == "checks",
                        from_gates: true,
                        from_answer: false,
                        kept_seal: false,
                        head: head.clone(),
                        paths: self.checks_sealed.keys().cloned().collect(),
                    });
                }
                self.last_gates = Some(GatesRun {
                    line,
                    passed: failed.is_empty(),
                    failed,
                    ran,
                    left: strings(&v["left"]),
                    start,
                    head,
                    plan: v["plan_at"].as_str().zip(v["plan"].as_str())
                        .map(|(commit, plan)| (commit.into(), plan.into())),
                });
            }
            "review" => {
                self.reviews += 1;
                self.checks_fix =
                    matches!(v["fix_role"].as_str(), Some("checks" | "checks-then-build")).then(
                        || ChecksFix {
                            line,
                            tests_only: v["fix_role"] == "checks",
                            from_gates: false,
                            from_answer: false,
                            kept_seal: false,
                            head: self.last_gates.as_ref().and_then(|g| g.head.clone()),
                            paths: self.checks_sealed.keys().cloned().chain(
                                v["test_edits"].as_object().into_iter().flatten()
                                    .filter(|(_, answer)| *answer == "loosened")
                                    .map(|(path, _)| path.clone())
                            ).collect(),
                        },
                    );
                self.last_review = Some(Review {
                    line,
                    verdict: str_of(v, "verdict").to_string(),
                    head: v["color"]["head"].as_str().map(str::to_string),
                    start: v["color"]["start"].as_str().map(str::to_string),
                    color: v["color"]["color"].as_str().map(str::to_string),
                    floor: v["color"]["floor"].as_str().map(str::to_string),
                    zones: strings(&v["color"]["zones"]),
                    evidence: crate::report::bounded_lines(
                        v["evidence"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str),
                    ),
                    findings: crate::report::bounded_lines(v["findings"].as_array().into_iter().flatten()
                        .filter_map(|finding| finding["what"].as_str())),
                });
                self.stop_told = false;
            }
            "reading" => {
                if self.checks_read_brief || !matches!(result(v), "pass" | "fix") {
                    return;
                }
                self.readings_n += 1;
                if self.reading_scope_expanded && v["part"].is_null() {
                    self.reading_scope_expanded = false;
                    self.gaps.clear();
                    self.gap_line = None;
                }
                // Before the checks are sealed, what it found missing waits for an answer. The
                // lines reach the orchestrator and the person, so they are bounded, each once.
                if !self.checks_done {
                    let missing = strings(&v["missing"]);
                    for gap in crate::report::missing_lines(result(v), missing.iter().map(String::as_str)) {
                        if self.gaps.len() < 12 && !self.gaps.contains(&gap) {
                            self.gaps.push(gap);
                            self.gap_line = Some(line);
                        }
                    }
                }
                match v["part"].as_str() {
                    Some(part) => self.parts_read.push(part.into()),
                    None => {
                        if self.has_scenarios() {
                            self.request_readings = (self.request_readings + 1).min(2);
                        }
                        self.followup_gaps.clear();
                        self.whole_reading = true;
                        if self.red_since.is_some_and(|l| l < line) {
                            self.read_since_red = true;
                        }
                    }
                }
            }
            "ship" => {
                self.shipped = Some((line, str_of(v, "where").to_string()));
                self.shipped_at = ts(v);
                self.shipped_in = v["in"].as_str()
                    .filter(|_| v["judgment"].is_null() || v["matched"] == "content")
                    .map(str::to_string);
                self.shipped_behind = strings(&v["behind"]);
                self.landing_warnings = strings(&v["judgment"]["warnings"]);
            }
            _ => {}
        }
    }

    /// Whether this event may come next, and if not, the code and the reason.
    pub fn allows(&self, bp: Option<&Blueprint>, v: &Value) -> Allowed {
        match log::kind(v) {
            "step" if step(v) == "gates" && v["trigger"].is_string() => {
                if self.kind == Some(LogKind::Blueprint) && v["owed"] != true {
                    Ok(())
                } else {
                    Err(("out-of-order", "a project gate pass goes in the blueprint log".into()))
                }
            }
            "step" if step(v) == "gates" && v["owed"] == true => match self.owed_refused(v) {
                Some(why) => Err(("out-of-order", why)),
                None => Ok(()),
            },
            "step" if step(v) == "judgment" && v["kind"] == "goals"
                && self.kind == Some(LogKind::Blueprint) => Ok(()),
            "step" if step(v) == "ship" && v["judgment"].is_object()
                && self.kind != Some(LogKind::Blueprint) && self.shipped.is_none() => Ok(()),
            "step" => self.allows_round(
                bp, step(v), v["head"].as_str().filter(|_| !(self.checks_on_branch() && step(v) == "gates" && v["merged_main"] == true)),
                !strings(&v["setup_gates"]).is_empty(),
                v["unjudged"].is_string() && crate::ship::kept_unjudged(self, str_of(v, "head")).is_some(),
            ),
            "goal" if self.kind != Some(LogKind::Blueprint) => {
                Err(("out-of-order", "a goal is recorded in the blueprint log".into()))
            }
            "close" if v["goal_id"].is_string() => {
                if self.kind == Some(LogKind::Blueprint) {
                    Ok(())
                } else {
                    Err(("out-of-order", "a goal verdict goes in the blueprint log".into()))
                }
            }
            "close" => self.allows_close(str_of(v, "verdict")),
            "lower" => self.allows_lower(str_of(v, "to")),
            "seat" => self.allows_seat(v),
            _ => Ok(()),
        }
    }

    fn allows_seat(&self, v: &Value) -> Allowed {
        if self.kind != Some(LogKind::Change) || self.brief_line.is_none()
            || self.shipped.is_some() || self.brief_stopped.is_some()
        {
            return Err(("seat-out-of-order", "a seat is for an open, briefed product change".into()));
        }
        if v["action"] == "waiver" && (
            !crate::blueprint::CAP_KEYS.contains(&str_of(v, "limit"))
            || log::number_like(&v["to"]).is_none()
            || v["blueprint"].is_string()
        ) {
            return Err(("seat-scope", "a seated waiver can only raise a cap".into()));
        }
        if v["action"] != "assigned" && !self.seat.as_ref().is_some_and(|(line, agent, who)| {
            v["seat"].as_u64() == Some(*line as u64)
                && log::same_name(str_of(v, "agent"), agent) && log::same_name(str_of(v, "who"), who)
        }) {
            return Err(("seat-out-of-order", "the decision must name the active seat and its agent and person".into()));
        }
        Ok(())
    }

    /// A person lowers the color of a change that was briefed and hasn't shipped, while no other
    /// question waits for them: only downwards, and never under a floor the log holds, its brief's
    /// or its last review's. What it touched since is git's to say, and the command checks that
    /// before it writes.
    pub fn allows_lower(&self, to: &str) -> Allowed {
        if self.kind != Some(LogKind::Change) {
            return Err((
                "out-of-order",
                "a color lowered in a log that is no change: what sets up gates takes the color of what it seals".into(),
            ));
        }
        let (Some(_), Some(now)) = (self.brief_line, self.color_now()) else {
            return Err((
                "out-of-order",
                "a color lowered before the brief step that gives the change one".into(),
            ));
        };
        if self.shipped.is_some() {
            return Err((
                "out-of-order",
                format!("a color lowered after the change shipped, as {now}"),
            ));
        }
        if let Some(a) = self.open_ask().filter(|a| a.of != "decision") {
            return Err((
                "needs-person",
                format!(
                    "a color lowered while the question of line {}, of {}, waits for the person: its answer comes first",
                    a.line, a.of
                ),
            ));
        }
        let under = |color: &str| {
            matches!((crate::color_rank(to), crate::color_rank(color)), (Some(t), Some(c)) if t < c)
        };
        if !under(now) {
            return Err((
                "not-lower",
                format!("the change is {now}, and {to} is not lower"),
            ));
        }
        if let Some(floor) = self.floor.as_deref().filter(|f| under(f)) {
            return Err((
                "under-floor",
                format!("{to} is under {floor}, the floor its brief logged for its paths"),
            ));
        }
        let found = self.last_review.as_ref().and_then(|r| r.floor.as_deref());
        if let Some(floor) = found.filter(|f| under(f)) {
            return Err((
                "under-floor",
                format!("{to} is under {floor}, the floor its last review logged for what it touched"),
            ));
        }
        Ok(())
    }

    /// Why a `gates` step that says it ran what the change owes isn't that run, when it isn't.
    /// What an emergency left is run once the change shipped and while it owes it, on the commit
    /// its gates judged, or the one it shipped in when that one is gone, and it runs nothing else.
    fn owed_refused(&self, v: &Value) -> Option<String> {
        if self.shipped.is_none() {
            return Some("gates that run what the change owes, before it shipped: until then its own gates judge it".into());
        }
        let owes = self.owes();
        if owes.is_empty() {
            return Some("gates that run what the change owes, and it owes nothing".into());
        }
        let judged = self.last_gates.as_ref().and_then(|g| g.head.as_deref());
        let head = v["head"].as_str();
        if head.is_none() || (head != judged && head != self.shipped_in.as_deref()) {
            return Some(format!(
                "gates that say they ran what the change owes on {}, which is neither the commit its gates judged nor the one it shipped in",
                head.map_or("no commit", crate::git::short)
            ));
        }
        let mut ran = v["gates"].as_array().into_iter().flatten().map(|g| str_of(g, "gate"));
        ran.find(|check| !owes.iter().any(|o| o == check)).map(|check| {
            format!("gates that say they ran {check} as owed, and the change doesn't owe it")
        })
    }

    /// A verdict is given on a change in use, and the one that closes it is the last. A yes waits
    /// for what the change owes; a not yet and a no don't.
    fn allows_close(&self, verdict: &str) -> Allowed {
        if self.kind != Some(LogKind::Change) {
            return Err(("out-of-order", "only a change is closed".into()));
        }
        if self.shipped.is_none() {
            return Err((
                "out-of-order",
                "a verdict before the change shipped: it isn't in use yet".into(),
            ));
        }
        if let Some(v) = self.closed_by() {
            return Err((
                "out-of-order",
                format!(
                    "a verdict after the one that closed it (line {}, {}): what comes next is a new change",
                    v.line, v.verdict
                ),
            ));
        }
        let owes = self.owes();
        if verdict == "yes" && !owes.is_empty() {
            return Err((
                "out-of-order",
                format!(
                    "a yes while the change owes {}: what an emergency left runs first",
                    self.left_said(&owes)
                ),
            ));
        }
        Ok(())
    }

    /// Whether a step may be written next. `head` is the commit a gates step would judge.
    pub fn allows_step(&self, bp: Option<&Blueprint>, st: &str, head: Option<&str>) -> Allowed {
        self.allows_round(bp, st, head, false, false)
    }

    fn allows_round(&self, bp: Option<&Blueprint>, st: &str, head: Option<&str>, setting_up: bool, kept: bool) -> Allowed {
        let kind = self.kind.unwrap_or(LogKind::Change);
        if kind == LogKind::Blueprint {
            return match st {
                "prepare" | "research" | "adjust" | "exam" | "explore" | "release" | "inventory" => Ok(()),
                _ => Err(("out-of-order", format!("the project log cannot hold a {st} step"))),
            };
        }
        if kind == LogKind::Setup && matches!(st, "brief" | "build" | "reading") {
            return Err(("out-of-order", format!("a setup log cannot hold a product {st} step")));
        }
        if st == "build" && self.needs_checks_fix() {
            return Err((
                "out-of-order",
                "the checks agent corrects its sealed tests first".into(),
            ));
        }
        if self.needs_checks_fix()
            && (matches!(st, "gates" | "review" | "ship")
                && self.checks_fix.as_ref().is_some_and(|f| f.from_answer)
                || st == "gates" && self.last_review.is_none() && self.last_gates.is_none())
        {
            return Err((
                "out-of-order",
                "the checks role answers the test correction before judging the change".into(),
            ));
        }
        if st == "gates" && self.merging_checks_fix() && !self.skips_build() {
            if self.checks_fix.as_ref().is_some_and(|f| f.from_answer) {
                return Err((
                    "out-of-order",
                    "the builder reports a new round with the person's answer before its gates".into(),
                ));
            }
            return Err((
                "out-of-order",
                "the builder reports the merge of the corrected seal before its gates".into(),
            ));
        }
        if self.shipped.is_none() && bp.is_some_and(|bp| self.review_exhausted(bp))
            && (st == "review" || matches!(st, "checks" | "build" | "gates")
                && self.last_review.as_ref().is_some_and(|r| r.verdict != "pass") && !self.kept_review())
        {
            return Err(("review-limit", "the review limit was reached and the person decides how to proceed".into()));
        }
        self.held_by_what_sent_it_back(kind, st, head)?;
        let color = self.color.clone().unwrap_or_default();
        let asks =
            |check: &str| bp.is_some_and(|b| !color.is_empty() && b.color_asks(&color, check));
        if self.shipped.is_some() {
            return Err((
                "out-of-order",
                format!(
                    "the change already shipped: its log is closed, and a {st} step can't follow"
                ),
            ));
        }
        if matches!(st, "checks" | "build" | "gates" | "review" | "ship") && bp.is_some_and(|bp| self.drafted_reading_due(bp)) {
            return Err(("out-of-order", "the drafted scenarios need a cold reading first".into()));
        }
        if st == "reading" && self.checks_read_brief {
            return Err(("reading-complete", "the checks launch reads the brief, or the person confirms the scenarios in red".into()));
        }
        if self.checks_read_brief && self.gaps_open() && matches!(st, "checks" | "build" | "gates" | "review" | "ship") {
            return Err(("brief-gaps", format!("the checks role could not write a check: {}", self.gaps.join("; "))));
        }
        if matches!(st, "gates" | "review" | "ship") && (self.build_merge.is_some() || !self.scenario_checks.is_empty())
        {
            return Err(("out-of-order", "report the resolved merge or seal the corrected scenario's checks before running the gates".into()));
        }
        if matches!(st, "build" | "gates" | "review" | "ship") && !self.gate_plan_approved() {
            return Err(("needs-approval", "the person approves the new gate with the brief first".into()));
        }
        let modern = bp.is_some_and(|b| b.gate_key() == "gates");
        let asks_approval = bp.is_some_and(|b| self.asks_brief_approval(b));
        if kind == LogKind::Change && matches!(st, "gates" | "review" | "ship") && !self.approved()
            && (modern && asks_approval || !modern && self.nature() != "new" && color == "red" && (asks("brief-approval") || self.drafted && asks_approval))
        {
            return Err(("needs-approval", "the person must approve the brief before the change is judged or shipped".into()));
        }
        if self.hidden_due && matches!(st, "gates" | "review" | "ship") {
            return Err(("hidden-examples-missing", "the checks role supplies the hidden examples before judging".into()));
        }
        match st {
            "checks" | "reading" if kind == LogKind::Change => {
                if self.brief_line.is_none() {
                    return Err(("out-of-order", format!("a {st} step before the brief step")));
                }
                if st == "checks" && !setting_up
                    && asks_approval && !self.approved()
                {
                    return Err((
                        "needs-approval",
                        format!("checks before the person approved the brief, which {color} asks for"),
                    ));
                }
            }
            "build" => {
                if kind == LogKind::Change {
                    if self.brief_line.is_none() {
                        return Err(("out-of-order", "a build before the brief step: the color goes to the log before anyone builds".into()));
                    }
                    if self.skips_build() {
                        return Err(("out-of-order", format!("a {} change has no builder round", self.nature())));
                    }
                    if self.brief_stopped.is_some() {
                        return Err(("out-of-order", "a stopped brief must be taken up again before building".into()));
                    }
                    if asks_approval && !self.approved() && (!modern || !self.built_since_brief()) {
                        return Err((
                            "needs-approval",
                            format!(
                                "a build before the person approved the brief, which {color} asks for"
                            ),
                        ));
                    }
                    if self.needs_first_checks() && !self.checks_done {
                        return Err((
                            "out-of-order",
                            "a build before its checks were sealed".into(),
                        ));
                    }
                }
            }
            "gates" => {
                if kind == LogKind::Change
                    && if self.skips_build() { !self.ready_without_build() } else {
                        self.last_build.is_none() || self.gate_plan().is_some() && !self.built_since_seal
                    }
                {
                    return Err(("out-of-order", "gates before the brief and its required rounds are ready".into()));
                }
            }
            "review" => {
                if kind == LogKind::Setup && !self.checks_done {
                    return Err((
                        "out-of-order",
                        "a trial before the gates were set up and sealed".into(),
                    ));
                }
                if kind == LogKind::Change {
                    match &self.last_gates {
                        None => {
                            return Err((
                                "out-of-order",
                                "a review before the gates ran on the last build".into(),
                            ));
                        }
                        Some(g) if g.passed && self.regression_gate.is_some() && !self.regression_passed => {
                            return Err(("regression-unjudged", "the fix's regression check still needs a passing gates run".into()));
                        }
                        Some(g) if !g.passed => {
                            return Err((
                                "out-of-order",
                                format!(
                                    "a review after gates that failed ({})",
                                    g.failed.join(", ")
                                ),
                            ));
                        }
                        _ => {}
                    }
                }
            }
            "ship" => self.may_ship(kind, bp.is_some_and(|b| self.needs_person_review(b)), &color, kept)?,
            _ => {}
        }
        // Last, so that `verify`, which only warns of it in older logs, still finds what else is wrong.
        if matches!(st, "checks" | "build" | "gates" | "review" | "ship")
            && bp.is_some_and(|bp| self.limits_readings(bp) && (self.followup_reading_due() || self.expanded_reading_due()))
        {
            return Err(("reading-due", "finish the cold reading owed by this brief before starting another round".into()));
        }
        Ok(())
    }

    /// A review that sent the work back stands until a new round answers it, and so do gates that
    /// failed: until then nothing judges the same work again, and what stopped goes to the person
    /// before the round starts. These rules were only in what `next` names, and a step written
    /// without asking `next` went around them.
    fn held_by_what_sent_it_back(&self, kind: LogKind, st: &str, head: Option<&str>) -> Allowed {
        let sent_back = self.last_review.as_ref().filter(|r| r.verdict != "pass");
        let stop_untold = sent_back.is_some_and(|r| r.verdict == "stop") && !self.stop_told;
        let seal_untold =
            self.last_gates.as_ref().is_some_and(GatesRun::seal_failed) && !self.seal_told;
        let unanswered = self.open_ask().is_some_and(|a| a.of == "stop");
        // A new brief and new checks take a review and its gates out of the state, as a build
        // does: none of them is written before the person hears what stopped.
        if matches!(st, "brief" | "checks" | "build") {
            if stop_untold {
                return Err((
                    "out-of-order",
                    "a new round after a stop, before the person was told: a stop is never waived"
                        .into(),
                ));
            }
            if seal_untold {
                return Err((
                    "out-of-order",
                    "a new round after the gates found what judges the change touched, before the person was told".into(),
                ));
            }
            if unanswered {
                return Err((
                    "needs-person",
                    "a new round while the person hasn't answered what stopped the change".into(),
                ));
            }
        }
        // Gates that failed are answered by a round, and a round has a build step. On the same
        // commit they may run again; on another one, something moved the branch, and only the seal
        // taking the main branch in does that without a builder.
        if st == "gates"
            && kind == LogKind::Change
            && !self.seal_since_gates
            && let Some(g) = self.failed_gates()
            && let (Some(was), Some(now)) = (g.head.as_deref(), head)
            && was != now
        {
            return Err((
                "out-of-order",
                format!(
                    "gates on {}, after gates that failed on {}, with no build step since: the round that moved the branch is reported before it is judged",
                    crate::git::short(now),
                    crate::git::short(was)
                ),
            ));
        }
        if st == "gates" && kind == LogKind::Change && seal_untold {
            return Err((
                "out-of-order",
                "gates again after they found what judges the change touched, before the person was told".into(),
            ));
        }
        if let Some(r) = sent_back.filter(|_| !self.kept_review())
            && (st == "review" || st == "gates" && kind == LogKind::Change)
        {
            let needs = if r.verdict == "stop" {
                "the person is told, then a fix round"
            } else {
                "a fix round comes first"
            };
            return Err((
                "out-of-order",
                format!(
                    "{} after a review that said {}, with nothing built or sealed since: {needs}",
                    if st == "review" { "a review" } else { "gates" },
                    r.verdict
                ),
            ));
        }
        Ok(())
    }

    /// The review-order refusal that `--done` can turn into a decision about an existing merge.
    pub(crate) fn ship_without_review(&self) -> Option<&'static str> {
        if self.kind != Some(LogKind::Change) || self.kept_review() {
            return None;
        }
        match self.last_review.as_ref().map(|r| r.verdict.as_str()) {
            None => Some("a ship before its review passed"),
            Some("fix") => Some("a ship after a review that said fix"),
            _ => None,
        }
    }

    /// A change ships when its gates and its review passed on the same work, and after the
    /// person's review where its color asks for one. A waiver can record work already in main.
    fn may_ship(&self, kind: LogKind, person_reviews: bool, color: &str, kept: bool) -> Allowed {
        if kind == LogKind::Change {
            let Some(g) = &self.last_gates else {
                return Err(("out-of-order", "a ship before its gates passed".into()));
            };
            if !g.passed {
                return Err(("out-of-order", "a ship after gates that failed".into()));
            }
            // The waiver is the person's decision for the commit in main: it stands for the
            // review's verdict, never for the person's own review where the color asks for one.
            if let Some(why) = self.ship_without_review() {
                if !kept {
                    return Err(("out-of-order", why.into()));
                }
            } else {
                let Some(r) = &self.last_review else {
                    return Err(("out-of-order", "a ship before its review passed".into()));
                };
                if self.kept_review() {
                    if r.head.is_none() || r.head != g.head {
                        return Err(("out-of-order", "the person kept the finding for the reviewed commit, and the gates judged a different commit".into()));
                    }
                } else if r.verdict != "pass" {
                    return Err(("out-of-order", format!("a ship after a review that said {}", r.verdict)));
                }
                // A review before the last gates may hold for a later head that only brought
                // bookkeeping or the main branch: git says so, in `verify`.
                if let (Some(gh), Some(rh)) = (&g.head, &r.head)
                    && gh != rh
                    && r.line > g.line
                {
                    return Err(("out-of-order", "a ship whose gates and review judged different heads".into()));
                }
            }
        } else if self
            .last_review
            .as_ref()
            .is_none_or(|r| r.verdict != "pass")
        {
            return Err(("out-of-order", "a ship before its review passed".into()));
        }
        if person_reviews && !self.person_reviewed() {
            let why = match self.review_outdated() {
                Some(saw) => format!(
                    "a ship of a change that moved on after the person approved it at {}, which {color} asks for: their approval holds for the commit they saw",
                    crate::git::short(saw)
                ),
                None => format!("a ship before the person reviewed the change, which {color} asks for"),
            };
            return Err(("needs-approval", why));
        }
        Ok(())
    }
}

/// A change's state: where it stands, what its limits allow, and its next step.
#[derive(Debug, Clone)]
pub struct State {
    pub id: String,
    pub progress: Progress,
    pub limits: Limits,
    pub next: Next,
    pub git: GitView,
    /// The checks that passed on the current head, by the last gates run.
    pub passed_on_head: Vec<String>,
    /// Where it stands at Close, once it shipped.
    pub standing: Option<Standing>,
    /// Since when it is in use: its ship, or the release that first held it, where the blueprint
    /// counts from one. None before it ships and while no release holds it.
    pub since: Option<i64>,
    /// The revert of what it shipped, when the main branch holds one.
    pub undone: Option<Undone>,
    /// Where the blueprint counts from a release: which release put it in use, and at which places
    /// the last release holds it.
    pub released: crate::closing::Held,
}

impl State {
    pub fn facts(&self) -> Value {
        let p = &self.progress;
        json!({
            "id": self.id,
            "color": p.color,
            "lowered": p.lowered.as_ref().map(|l| l.line),
            "version": p.version,
            "nature": p.nature,
            "retires": p.retires,
            "goal": p.goal,
            "base": p.base,
            "start": p.start,
            "head": self.git.head,
            "branch": self.git.branch,
            "approved": p.approved(),
            "passed_on_head": self.passed_on_head,
            "review": p.last_review.as_ref().map(|r| r.verdict.clone()),
            "rounds": self.limits.line("rounds_per_change", "rounds").map(|l| l.used as i64),
            "open_ask": p.open_ask().map(|a| json!({"line": a.line, "of": a.of, "what": a.what})),
            "shipped": p.shipped.is_some(),
            "close": self.standing.as_ref().map(Standing::word),
            "stop": self.limits.stop,
            "judge": self.limits.judge,
            "next": {"step": self.next.step, "command": self.next.command, "blocked": self.next.blocked},
        })
    }
}

/// Derive a change's state from its log and from git, as of `now`. `named` holds when an adjustment
/// record first named each change as the one that let something through, from the blueprint's
/// log: this change, and the one it fixes. `released` is when a release first held what it
/// shipped, which only a blueprint that counts from a release reads.
#[allow(clippy::too_many_arguments)]
pub fn derive(
    id: &str,
    bp: &Blueprint,
    entries: &[Entry],
    journal: &[Value],
    git: GitView,
    named: &BTreeMap<String, Vec<i64>>,
    undone: Option<Undone>,
    released: crate::closing::Held,
    now: i64,
) -> State {
    let mut p = Progress::of(id, entries);
    // Whom the zones it touches name, each of whom approves what its color asks a person for.
    let who_for = |zones: &[String]| -> Vec<Vec<String>> {
        bp.answering_zones(zones).map(|zone| {
            zone.owner_choices().iter().map(|who| owner_name(who)).collect()
        }).collect()
    };
    p.answerers = who_for(&p.zones);
    p.change_answerers = who_for(p.touched_zones());
    // What a person approved holds for a judged head that only added the bookkeeping to the
    // commit they saw, and for no other: over a merge of the main branch they are asked again.
    if let Some(judged) = p.judged_head().map(str::to_string) {
        let kept = |saw: &&mut String| git.approved_same.iter().any(|(a, b)| a == *saw && *b == judged);
        for saw in p.approved_heads.values_mut().filter(kept) {
            *saw = judged.clone();
        }
    }
    p.around_judges = p.nature() == "around" && (p.around_judges || git.around_judges);
    let fix = p.fix_adjusted(named);
    let named = named.get(id).map(Vec::as_slice).unwrap_or(&[]);
    // A closed log counts to its last event; an open one to now.
    let until = if p.shipped.is_some() {
        p.last_ts.unwrap_or(now)
    } else {
        now
    };
    let mut lim = limits::count_entries(bp, id, entries, journal, until);
    if git.merge_changes_product
        && lim
            .line("rounds_per_change", "rounds")
            .is_some_and(|l| l.full)
    {
        lim.stop.push("rounds".into());
    }
    let passed_on_head = match (&p.last_gates, &git.head) {
        (Some(g), Some(h)) if g.passed && g.head.as_ref().is_none_or(|x| git.stands_for(x, h)) => {
            g.ran.clone()
        }
        (Some(g), None) if g.passed => g.ran.clone(),
        _ => vec![],
    };
    let since = crate::closing::since(&p, bp, released.since, now);
    let standing = crate::closing::standing(&p, bp, named, fix, undone.as_ref(), (since, released.rolled_back), now);
    let next = if p.shipped.is_some() {
        crate::closing::next(id, &p, standing.as_ref(), since, now)
    } else {
        crate::next::next_step(id, bp, &p, &lim, &git, now)
    };
    State {
        id: id.into(),
        standing,
        since,
        undone,
        released,
        progress: p,
        limits: lim,
        next,
        git,
        passed_on_head,
    }
}

pub(crate) fn owner_name(who: &str) -> String {
    let who = who.trim();
    who.strip_prefix('@').unwrap_or(who).to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_persons_approval_of_a_change_holds_for_the_commit_it_names() {
        let line = |rest: &str| format!(r#"{{"contract":"gdd/1","ts":"2026-11-10T10:00:00Z","brief":"x","event":{rest}}}"#);
        let gates = |head: &str| line(&format!(r#""step","step":"gates","start":"s","head":"{head}","gates":[]"#));
        let approval = |head: &str| line(&format!(r#""approval","who":"P","of":"change","files":{{}},"where":"x"{head}"#));
        let log = |lines: &[String]| Progress::of("x", &log::parse(&lines.join("\n")));
        let build = line(r#""step","step":"build","report":{"skill":"gdd-build","result":"done"}"#);
        // One that names no commit, as an older layer wrote it, holds after the last build.
        let older = log(&[build.clone(), gates("h1"), approval(""), gates("h2")]);
        assert!(older.person_reviewed() && older.review_outdated().is_none());
        // One that names the commit holds while that is what the last gates judged.
        let seen = log(&[build.clone(), gates("h1"), approval(r#","head":"h1""#)]);
        assert!(seen.person_reviewed());
        let moved = log(&[build.clone(), gates("h1"), approval(r#","head":"h1""#), gates("h2")]);
        assert!(!moved.person_reviewed());
        assert_eq!(moved.review_outdated(), Some("h1"));
        // Approved again as it is now, it holds, and nothing is outdated.
        let again = log(&[build, gates("h1"), approval(r#","head":"h1""#), gates("h2"), approval(r#","head":"h2""#)]);
        assert!(again.person_reviewed() && again.review_outdated().is_none());
    }
}
