//! The commands. Each takes what it was called with and returns what it says ([`Out`]); `main.rs`
//! only parses the arguments, prints and journals.

use crate::backlog;
use crate::blueprint::{Blueprint, READING_PARTS};
use crate::color;
use crate::gates;
use crate::git;
use crate::judged::GitView;
use crate::launch::{self, Adapter};
use crate::limits;
use crate::log::{self, Entry, new_event, step, str_of};
use crate::metrics;
use crate::out::{Fail, Out, R};
use crate::project::Project;
use crate::report::{self, RoleReport};
use crate::seal;
use crate::state::{self, LogKind, State, log_kind};
use crate::time;
use crate::verify;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod alongside;
mod brief;
mod closing;
mod counting;
mod events;
mod gate_states;
mod gating;
mod inventory;
mod items;
mod judging;
mod launching;
mod layer_review;
mod measuring;
mod next;
mod own_steps;
mod proving;
mod reports;
mod run;
pub(crate) mod sealing;
mod shipping;
mod thresholds;
mod verifying;
mod waiting;
mod zones;

pub use brief::*;
pub use closing::*;
pub use counting::*;
pub use events::*;
pub use gating::*;
pub use inventory::*;
pub use items::*;
pub use judging::judge_cmd;
pub use launching::*;
pub use measuring::*;
pub use next::*;
pub use own_steps::*;
pub use proving::*;
pub use reports::*;
pub use run::{
    AUTOMATION, automation_guard, automation_refusal, begin_automation, finish_run_ship, run_cmd, stopped_event,
    stopped_from,
};
pub use sealing::*;
pub use shipping::*;
pub use thresholds::seat;
pub use verifying::*;
pub use waiting::*;
pub use zones::*;

/// What every command shares: the project's root and how to find a change's branch.
#[derive(Debug, Clone, Default)]
pub struct Ctx {
    pub root: PathBuf,
    /// The agents' environment of the blueprint's `levels` to launch in.
    pub env: Option<String>,
    /// The change's branch, when it isn't `work/<id>`, `gdd-build/<id>` or `build/<id>`.
    pub branch: Option<String>,
    /// The commit to judge, instead of the branch's tip.
    pub head: Option<String>,
}

pub struct UsageArgs<'a> {
    pub environment: &'a str,
    pub session: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub model: Option<&'a str>,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub seconds: Option<f64>,
}

pub fn usage(ctx: &Ctx, a: &UsageArgs) -> Out {
    run("usage", |out| {
        let is_identifier = |s: &str| !s.is_empty() && s.len() <= 256
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/:+@".contains(&b));
        if !is_identifier(a.environment) || !is_identifier(a.session) || !a.model.is_none_or(is_identifier) {
            return Err(Fail::refuse("usage", "environment, session and model take identifiers",
                "run gdd usage --help and pass the identifiers supplied by the hook"));
        }
        if a.seconds.is_some_and(|seconds| !seconds.is_finite() || seconds < 0.0) {
            return Err(Fail::refuse("usage", "seconds must be a finite nonnegative number",
                "run gdd usage --help and pass the elapsed seconds supplied by the hook"));
        }
        let reading = json!({
            "environment": a.environment, "session": a.session, "model": a.model,
            "from": a.from, "to": a.to, "input": a.input, "output": a.output,
            "cache_read": a.cache_read, "cache_write": a.cache_write, "seconds": a.seconds,
        });
        if crate::journal::usage_window(&reading).is_none() {
            return Err(Fail::refuse("usage", "from and to must be UTC times in chronological order",
                "pass --from and --to in YYYY-MM-DDTHH:MM:SSZ form, with optional fractional seconds"));
        }
        match crate::journal::record_usage(&ctx.root, &reading) {
            Ok(recorded) => out.fact("recorded", recorded),
            Err(fail) => {
                out.fact("recorded", false);
                out.fact("why", &*fail.why);
                out.fact("instead", fail.instead.as_deref());
            }
        }
        Ok(())
    })
}

pub fn upgrade_blueprint(ctx: &Ctx, split: bool) -> Out {
    run("upgrade-blueprint", |out| {
        const FILE: &str = "gdd/blueprint.md";
        let path = ctx.root.join(FILE);
        let repair = |why: String| Fail::refuse(
            "bad-blueprint",
            format!("{FILE}: {why}"),
            format!("fix {FILE}, then run gdd upgrade-blueprint{} again", if split { " --split" } else { "" }),
        );
        if split && !path.exists() && ctx.root.join(crate::blueprint::PLAN_FILES[0]).is_file() {
            Project::open(&ctx.root).blueprint()?;
            out.say("the blueprint already uses the three plan files");
            out.fact("upgraded", false);
            return Ok(());
        }
        let path = crate::project::write_path(&ctx.root, &path, false).map_err(|e| crate::out::io(&path, e))?;
        let metadata = std::fs::symlink_metadata(&path).map_err(|e| crate::out::io(&path, e))?;
        let old = std::fs::read_to_string(&path).map_err(|e| crate::out::io(&path, e))?;
        let before = Blueprint::parse(&old).map_err(&repair)?;
        if let Some((why, instead)) = before.gate_problem() {
            return Err(repair(format!("{why}. {instead}")));
        }
        if split {
            if before.uncovered_is_red() {
                return Err(Fail::refuse(
                    "bad-blueprint",
                    "gdd/blueprint.md counts paths no zone covers as red. The split format defaults to yellow",
                    "keep gdd/blueprint.md, or have the person write a protected catch-all line and its owner when preparing a split plan by hand",
                ));
            }
            for file in crate::blueprint::PLAN_FILES {
                let to = ctx.root.join(file);
                crate::project::write_path(&ctx.root, &to, false).map_err(|e| crate::out::io(&to, e))?;
            }
            prepare_upgrade_journal(ctx)?;
            return zones::split_blueprint(ctx, &path, &old, &before, out).map_err(repair);
        }
        let Some(new) = crate::blueprint::upgrade(&old).map_err(repair)? else {
            out.say(format!("{FILE} already uses gdd/2"));
            out.fact("upgraded", false);
            return Ok(());
        };
        let after = Blueprint::parse(&new).map_err(&repair)?;
        let temp = tempfile::tempdir().map_err(|e| crate::out::io(&path, e))?;
        for (dir, text) in [("before", &old), ("after", &new)] {
            let copy = temp.path().join(dir).join(FILE);
            std::fs::create_dir_all(copy.parent().unwrap()).and_then(|_| std::fs::write(&copy, text))
                .map_err(|e| crate::out::io(&copy, e))?;
        }
        let diff = git::run(temp.path(), &[
            "diff", "--no-index", "--no-color", "--no-ext-diff", "--no-textconv", "--no-prefix",
            "--", "before/gdd/blueprint.md", "after/gdd/blueprint.md",
        ]).map_err(Fail::usage)?;
        if diff.status.code() != Some(1) {
            return Err(Fail::refuse(
                "cannot",
                "could not produce the blueprint diff",
                "check that git diff --no-index works, then run gdd upgrade-blueprint again",
            ));
        }
        prepare_upgrade_journal(ctx)?;
        let write = || -> std::io::Result<()> {
            use std::io::Write;
            let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            file.write_all(new.as_bytes())?;
            file.as_file().set_permissions(metadata.permissions())?;
            if std::fs::read_to_string(&path)? != old {
                return Err(std::io::Error::other("the blueprint changed while it was being upgraded"));
            }
            file.persist(crate::project::write_path(&ctx.root, &path, false)?)?;
            Ok(())
        };
        write().map_err(|e| crate::out::io(&path, e))?;
        let diff = String::from_utf8_lossy(&diff.stdout);
        out.say(diff.strip_suffix('\n').unwrap_or(&diff));
        show_upgrade_gates(ctx, &before, &after, out);
        out.act(format!("the upgraded blueprint needs the person's approval like any edit. {APPROVE_BLUEPRINT}"));
        out.fact("upgraded", true);
        Ok(())
    })
}

fn prepare_upgrade_journal(ctx: &Ctx) -> R<()> {
    if !crate::journal::disabled() {
        crate::journal::check_path(&ctx.root, None)?;
        let path = ctx.root.join("gdd/log");
        if let Err(error) = crate::project::write_dir(&ctx.root, &path, true)
            && let Some(fail) = crate::project::write_refusal(&error)
        {
            return Err(fail);
        }
    }
    Ok(())
}

fn show_upgrade_gates(ctx: &Ctx, before: &Blueprint, after: &Blueprint, out: &mut Out) {
    for gate in after.checks().into_iter().filter(|gate| gate.kind == "machine" && gate.id != "seal") {
        if gate.before_review() {
            out.say(format!("{}: before review runs in the expensive tier", gate.id));
        }
        if after.mutates_tests(&gate.id) && !before.mutates_tests(&gate.id) {
            out.say(format!("{}: mutation runs with mutates: touched-tests", gate.id));
        }
    }
    for color in ["green", "yellow", "red"] {
        if after.split() {
            let kept = after.color_checks(color);
            let removed = before.color_checks(color).into_iter()
                .filter(|id| !kept.contains(id) && (id == "seal" || before.check(id).is_some_and(|gate| gate.kind == "machine")))
                .collect::<Vec<_>>();
            if !removed.is_empty() {
                out.say(format!("Removed machine gates from colors.{color}.gates ({})", removed.join(", ")));
            }
        }
        if let Some(level) = before.front["colors"][color]["level"].as_str() {
            out.say(format!("colors.{color}.level ({level}) gives way to work levels: light for mechanical work, standard for build and checks, deep for review and judgments"));
        }
    }
    for key in crate::blueprint::CAP_KEYS.into_iter().chain(["lines_per_change"]) {
        if ["green", "yellow", "red"].iter().any(|color| before.cap_own(color, key).is_some())
            && let Some(cap) = after.cap_all(key)
        {
            out.say(format!("limits.{key} is {cap}, the strictest cap"));
        }
    }
    match recent_colors(ctx, after) {
        Ok(counts) => {
            out.say(format!("Last {} commits on main under the converted plan: {} red, {} yellow, {} green",
                counts.iter().sum::<u64>(), counts[0], counts[1], counts[2]));
            out.fact("recent_colors", json!({"red": counts[0], "yellow": counts[1], "green": counts[2]}));
        }
        Err(why) => out.say(format!("Could not count recent colors on main ({why})")),
    }
    let gate_ids = |bp: &Blueprint, color: &str, zone_gates: &[String]| {
        let mut plan = crate::gates::plan(bp, color, &|_| true, zone_gates);
        crate::gates::order(&mut plan, &[]);
        plan.into_iter().filter(|gate| gate.skipped.is_none()).map(|gate| gate.check).collect::<Vec<_>>()
    };
    out.say("Machine gates before and after conversion, with all path filters matched");
    let mut comparison = Map::new();
    for color in ["green", "yellow", "red"] {
        let old = gate_ids(before, color, &[]);
        let new = gate_ids(after, color, &[]);
        out.say(format!("{color}: [{}] -> [{}]", old.join(", "), new.join(", ")));
        comparison.insert(color.into(), json!({"before": old, "after": new}));
    }
    out.fact("machine_gates", comparison);
    if before.gate_key() == "checks" {
        for zone in before.zones() {
            let Some(file) = zone.gates else { continue };
            if let Some(text) = git::show(&ctx.root, "HEAD", &file) {
                let tags = crate::gates::zone_gate_checks(&text);
                let old = gate_ids(before, &zone.color, &tags);
                let new = gate_ids(after, &zone.color, &[]);
                out.say(format!("{} when touching {}: [{}] -> [{}]", zone.color, zone.id, old.join(", "), new.join(", ")));
            } else {
                out.say(format!("{} when touching {}: before conversion its zone gates require {file} at the change's start", zone.color, zone.id));
            }
        }
    }
}

fn recent_colors(ctx: &Ctx, bp: &Blueprint) -> Result<[u64; 3], String> {
    let main = git::branch_ref(&git::main_branch(&ctx.root));
    let history = git::run(&ctx.root, &[
        "log", "--first-parent", "--diff-merges=first-parent", "--root", "-n", "100",
        "--format=%x00", "--name-only", "--no-renames", "-z", &main, "--",
    ])?;
    if !history.status.success() {
        return Err(String::from_utf8_lossy(&history.stderr).trim().to_owned());
    }
    let mut commits = Vec::new();
    let mut files = Vec::new();
    let mut started = false;
    let mut empty = false;
    for field in history.stdout.split(|byte| *byte == 0) {
        if field.is_empty() {
            if empty {
                if started {
                    commits.push(std::mem::take(&mut files));
                }
                started = true;
            }
            empty = !empty;
        } else {
            let name = String::from_utf8_lossy(field);
            let name = if files.is_empty() { name.strip_prefix('\n').unwrap_or(&name) } else { &name };
            files.push(name.to_owned());
            empty = false;
        }
    }
    if started {
        commits.push(files);
    }
    color::history_colors(&ctx.root, bp, &commits)
}

fn check_id(id: &str) -> R<()> {
    if crate::valid_id(id) {
        Ok(())
    } else {
        Err(Fail::usage(format!(
            "{id:?} is not an id: lowercase letters, digits and hyphens"
        )))
    }
}

/// A product change has its own log. Setup and the project use theirs for other steps.
fn check_product_id(id: &str) -> R<()> {
    check_id(id)?;
    if state::product_id(id) {
        return Ok(());
    }
    let way = if log_kind(id) == LogKind::Setup {
        "choose a product id, or add this setup item with gdd backlog add --setup"
    } else {
        "choose a product id of its own"
    };
    Err(Fail::refuse("reserved-id", format!("{id} is reserved for the project"), way))
}

struct Loaded {
    project: Project,
    /// The blueprint every command reads for this log: the copy's, or for a change in flight the
    /// one its gates read ([`judging_blueprint`]). A draft in the copy changes nothing of it.
    bp: Blueprint,
    entries: Vec<Entry>,
    state: State,
    /// Reason for a clean launch, carried to the step its report writes.
    fresh_launch: Option<Value>,
}

/// The blueprint a change obeys, which is never the copy's: an edit of the copy that nobody
/// committed decides nothing for a change. Its brief reads the one the main branch holds, and
/// everything after it the one its gates read, which is what its start holds, until it takes the
/// main branch in: its color, what a report must prove, the order of its steps and its caps all
/// read that one. A log that sets up checks obeys the committed blueprint the same way: the one
/// its seal holds, or the main branch's. Once it shipped, Close reads the one the main branch
/// holds. `None` for the blueprint's own log, and for a project whose blueprint was never
/// committed, which has only the copy's: only then does a copy that doesn't parse stop a command.
fn judging_blueprint(ctx: &Ctx, project: &Project, id: &str, entries: &[Entry], gv: &GitView) -> R<Option<Blueprint>> {
    let p = state::Progress::of(id, entries);
    // The blueprint's own log is where the copy's is prepared and approved: it reads the copy.
    if log_kind(id) == LogKind::Blueprint {
        return Ok(None);
    }
    let main = git::branch_ref(&git::main_branch(&ctx.root));
    // Once it shipped, Close reads the project's own: the one the main branch holds.
    if p.shipped.is_some() {
        return project.checked_blueprint_at(gv.main_tip.as_deref().unwrap_or(&main));
    }
    let brought_to = |head: &String| git::merge_base(&ctx.root, head, &main);
    // Before its brief it has no start of its own, sealed or not: the main branch's is the one.
    // A setup log has no brief: it obeys what its seal holds, which is cut from the main branch.
    let started = p.brief_line.is_some() || log_kind(id) == LogKind::Setup;
    // Only from commits the log recorded: a seal is read where its `seal` event or its checks
    // step left it, never where its ref points now, which on `rule` a builder can move to a
    // commit with a blueprint of its own. With nothing sealed, from the main branch.
    let sealed = p.sealed_any || !p.sealed.is_empty();
    let own = || match sealed {
        true => p.start.clone(),
        false => gv.head.as_ref().and_then(brought_to).or(p.start.clone()),
    };
    let start = started.then(own).flatten();
    project.checked_blueprint_at(&start.unwrap_or(main))
}

/// What to say where the copy's blueprint isn't the one a change obeys: it decides nothing.
fn copy_differs(l: &Loaded) -> Option<&'static str> {
    let copy = l.project.blueprint().ok()?;
    (copy.front != l.bp.front || copy.split_zones != l.bp.split_zones).then_some(
        "the copy's blueprint differs from the one this change obeys, which is the main branch's at its brief and afterwards the one its gates read: an edit nobody committed decides nothing for a change. When the copy's is the one the person approved, commit it to the main branch as the constitution says, and then brief",
    )
}

/// `--head` names a commit and `--branch` a branch: a value that starts with `-` would reach git
/// as one of its options, and is refused.
fn check_refs(ctx: &Ctx) -> R<()> {
    for (flag, v) in [("--head", &ctx.head), ("--branch", &ctx.branch)] {
        if let Some(v) = v
            && v.starts_with('-')
        {
            return Err(Fail::usage(format!(
                "{flag} {v:?} starts with -: it names a commit or a branch, never an option of git"
            )));
        }
    }
    Ok(())
}

/// `--head` names the commit the state is derived on: one that names nothing is never the branch.
fn check_head(ctx: &Ctx) -> R<()> {
    if let Some(h) = &ctx.head
        && git::is_repo(&ctx.root)
        && git::commit_of(&ctx.root, h).is_none()
    {
        return Err(Fail::missing(
            h.clone(),
            format!("--head {h} names no commit here"),
        ));
    }
    Ok(())
}

fn load(ctx: &Ctx, id: &str) -> R<Loaded> {
    load_state(ctx, id, false)
}

fn load_state(ctx: &Ctx, id: &str, recording_landing: bool) -> R<Loaded> {
    check_id(id)?;
    check_refs(ctx)?;
    let project = Project::open(&ctx.root);
    let copy = project.blueprint();
    check_head(ctx)?;
    let entries = project.read_log(id);
    let shipped = entries
        .iter()
        .any(|e| e.event().is_some_and(|v| log::is_step(v, "ship")));
    if !recording_landing && !shipped && copy.as_ref().is_err_and(|e| e.reason == "plan-conflict")
        && !state::Progress::of(id, &entries).checks_on_branch()
    {
        return Err(copy.unwrap_err());
    }
    let gv = GitView::for_log(
        &ctx.root,
        id,
        ctx.branch.as_deref(),
        ctx.head.as_deref(),
        &entries,
    );
    let blueprint_log = if shipped { project.read_log("blueprint") } else { vec![] };
    let named = crate::closing::named(&blueprint_log);
    // A revert in the main branch counts against a change in use, as an adjustment record does,
    // and a release that already holds it never put the change in use.
    let reverts = shipped.then(|| crate::git::Reverts::read(&ctx.root)).flatten();
    let undone = reverts.as_ref().and_then(|r| crate::closing::undone(r, &entries));
    let withdrawn = reverts.as_ref().and_then(|r| crate::closing::withdrawn(r, &entries));
    // The copy's is read only where nothing else is: half written, it stops no change that
    // doesn't read it.
    let bp = if recording_landing {
        gv.main_tip.as_deref().and_then(|tip| project.blueprint_at(tip))
            .or_else(|| copy.ok()).unwrap_or_else(Blueprint::unwritten)
    } else {
        let progress = state::Progress::of(id, &entries);
        let plan = if progress.checks_on_branch() && progress.color_now() != Some("red") {
            gv.main_tip.as_deref().map(|at| project.checked_blueprint_at(at)).transpose()?.flatten()
        } else {
            judging_blueprint(ctx, &project, id, &entries, &gv)?
        };
        match plan {
            Some(obeyed) => obeyed,
            // The blueprint's own log records context before the plan is written.
            None if log_kind(id) == LogKind::Blueprint && !project.has_blueprint() => Blueprint::unwritten(),
            None => copy?,
        }
    };
    let released = released(&ctx.root, &bp, &blueprint_log, &entries, withdrawn.as_ref());
    let now = time::now();
    let journal = crate::journal::read(&project.journal_path(id));
    let state = state::derive(id, &bp, &entries, &journal, gv, &named, undone, released, now);
    let mut l = Loaded { project, bp, entries, state, fresh_launch: None };
    if recording_landing {
        return Ok(l);
    }
    l.state.git.tests_only = crate::judged::only_tests(&ctx.root, &l.bp, id, &l.state.progress, &l.state.git);
    let p = &l.state.progress;
    let modern = l.bp.gate_key() == "gates" && p.kind == Some(LogKind::Change) && p.shipped.is_none();
    let declared_irreversible = p.undoing.as_ref().is_some_and(|read| read["no_way_back"].is_string());
    if modern && declared_irreversible {
        l.state.progress.color = Some("red".into());
        l.state.progress.floor = Some("red".into());
    }
    let p = &l.state.progress;
    if modern && (p.built_since_brief() || p.ready_without_build())
        && let Some(c) = brief::actual_color(ctx, &l)? {
            let irreversible = color::irreversible_file(&ctx.root, &l.bp, &c.paths).map_err(Fail::usage)?;
            if c.color == "red" {
                l.state.progress.uncovered_red = gating::uncovered_red_paths(&l, &c.paths)?;
            }
            let p = &mut l.state.progress;
            if irreversible.is_some() && p.undoing.as_ref().is_none_or(|undoing| undoing["no_way_back"].is_null()) {
                p.undoing = None;
            }
            p.apply_round_color(&brief::round_color(&c, p.color_now()));
            p.change_answerers = l.bp.answering_zones(p.touched_zones()).map(|zone| {
                zone.owner_choices().iter().map(|who| state::owner_name(who)).collect()
            }).collect();
        }
    let p = &l.state.progress;
    if modern && p.has_scenarios() && !p.hidden_examples && p.checks_done {
        l.state.progress.hidden_due = sealing::hidden_examples(&l).map_err(Fail::usage)?;
    }
    let state = &mut l.state;
    if modern {
        state.next = crate::next::next_step(id, &l.bp, &state.progress, &state.limits, &state.git, now);
    }
    if !state.progress.uncovered_red.is_empty()
        && matches!(state.next.step.as_str(), "gates" | "review" | "ship")
    {
        state.next = state::Next {
            step: "checks".into(),
            say: format!("red product paths need a touch gate before shipping ({})", state.progress.uncovered_red.join(", ")),
            command: format!("gdd launch {id} checks"),
            blocked: None,
        };
    }
    crate::closing::apply_goal_verdict(state, &blueprint_log, now);
    Ok(l)
}

/// When a release first held what a log shipped, where the blueprint counts from one: git says
/// which release holds it. Nothing is asked of git where the blueprint counts from the ship.
fn released(
    root: &Path,
    bp: &Blueprint,
    blueprint_log: &[Entry],
    entries: &[Entry],
    withdrawn: Option<&crate::closing::Withdrawn>,
) -> crate::closing::Held {
    let holds = |commit: &str, head: &str| git::is_ancestor(root, commit, head);
    if !bp.closes_from_release() {
        return crate::closing::Held::default();
    }
    crate::closing::released(blueprint_log, entries, withdrawn, holds)
}

/// Who answers for what can go wrong in the zones a change touches, as a line and as a fact:
/// said where the change waits for a person. Nothing once it shipped, where its verdict is
/// `closing.who`'s, and nothing where none of its zones names anyone.
fn who_answers(bp: &Blueprint, p: &state::Progress) -> Option<(String, Value)> {
    let named = bp.who_answers(p.round_zones.as_deref().unwrap_or(&p.zones));
    if named.is_empty() || p.shipped.is_some() {
        return None;
    }
    let each: Vec<String> = named.iter().map(|(zone, who)| format!("{who} for zone {zone}")).collect();
    let fact: Map<String, Value> = named.into_iter().map(|(zone, who)| (zone, json!(who))).collect();
    Some((
        format!("who answers for what can go wrong there: {}", each.join("; ")),
        Value::Object(fact),
    ))
}

/// Whom the zones a change touches name whose approval of its brief, or of the change, the log
/// doesn't hold, once someone gave one: each answers for a different harm, so the approval counts
/// once each of them gave it, and until then the change waits. A zone that names nobody is
/// covered by any approval. `giving` is who gives one now, before the log holds it.
fn approvals_missing(l: &Loaded, of: &str, giving: Option<&str>) -> Option<(String, Value)> {
    let p = &l.state.progress;
    let since = if of == "brief" { p.brief_line } else { p.last_build.map(|b| b.0) }.unwrap_or(0);
    let lines = l.entries.iter().skip(since).filter_map(Entry::event);
    let approvals = lines.filter(|v| log::decision_kind(v) == "approval" && str_of(v, "of") == of);
    let gave: Vec<String> = approvals.map(|v| str_of(v, "who")).chain(giving).map(state::owner_name).collect();
    let zones = if of == "change" { p.touched_zones() } else { &p.zones };
    let missing: Vec<_> = l.bp.answering_zones(zones)
        .filter(|zone| !zone.owner_choices().iter().any(|who| gave.contains(&state::owner_name(who))))
        .map(|zone| (zone.id, zone.who.unwrap())).collect();
    if gave.is_empty() || missing.is_empty() || p.shipped.is_some() {
        return None;
    }
    let each: Vec<String> = missing.iter().map(|(zone, who)| format!("{who} for zone {zone}")).collect();
    let fact: Map<String, Value> = missing.into_iter().map(|(zone, who)| (zone, json!(who))).collect();
    Some((
        format!("the approval of the {of} waits for {}: the blueprint names them, and theirs isn't in the log", each.join("; ")),
        Value::Object(fact),
    ))
}

/// Keep the refs the command actually judged, including when a role moved them during --run.
fn load_attempt(ctx: &Ctx, id: &str, step: &str, out: &mut Out) -> R<Loaded> {
    let mut l = load(ctx, id)?;
    if matches!(step, "brief" | "gates" | "review" | "build" | "checks" | "reading" | "ship")
        && !(step == "gates" && !l.state.progress.owes().is_empty())
    {
        l.project.require_change_approval_at(id, &l.state.progress, l.state.git.main_tip.as_deref())?;
    }
    out.attempt = Some(crate::journal::attempt(step, &l.state.git, &l.entries));
    if step == "gates"
        && l.state.progress.shipped.is_none()
        && let Some((paths, color)) = brief::touched_color(ctx, &l)?
    {
        out.fact("touched", json!(paths));
        out.fact("touched_color", color.as_str());
        // A blueprint carried on the branch cannot change which waivers need its approval.
        let carried_blueprint = paths.iter().any(|p| p.eq_ignore_ascii_case("gdd/blueprint.md"));
        let waived_gate = l.state.progress.left.iter().any(|w| l.bp.check(&w.check).is_some());
        if l.bp.gate_key() == "checks" && (!carried_blueprint || !waived_gate) {
            l.state.progress.color = Some(color);
        }
    }
    Ok(l)
}

/// A fresh reviewer sees the product commit the gates judged. Bookkeeping added since then
/// is the orchestrator's work and would otherwise raise the touched color of the change.
fn review_head(l: &Loaded) -> Option<&str> {
    l.state
        .progress
        .last_gates
        .as_ref()
        .and_then(|g| g.head.as_deref())
        .or(l.state.git.head.as_deref())
}

/// The prompt and report identify the same gate run, even when gates ran twice at one commit.
/// A bare commit can identify the review only while the actual branch tip still stands for it.
fn review_stamp(l: &Loaded) -> Option<(String, Option<&str>)> {
    let read = review_head(l)?;
    let line = l.state.progress.last_gates.as_ref().map_or(0, |g| g.line);
    let git = &l.state.git;
    let branch_tip = git
        .branch
        .as_ref()
        .and_then(|b| crate::git::commit_of(&l.project.root, &crate::git::branch_ref(b)));
    let tip = branch_tip.as_ref().or(git.head.as_ref())?;
    let stamp = format!("{read} (gates line {line}, branch {tip})");
    Some((stamp, git.stands_for(read, tip).then_some(read)))
}

fn changed_tests(l: &Loaded, head: &str) -> Option<Vec<String>> {
    crate::judged::changed_tests(&l.project.root, &l.state.id, &l.state.progress, head)
}

/// What records the person's approval of the blueprint as the copy holds it.
const APPROVE_BLUEPRINT: &str = "show the person the blueprint as it is and ask for their yes (gdd ask blueprint --of blueprint \"<what changed, in a line>\"), then record it: gdd approve blueprint --of blueprint --version <n> --who <person> --where <conversation, commit or pull request> gdd/blueprint.md";

/// The blueprint as the main branch holds it, which an edit of the copy alone doesn't change.
fn main_blueprint(ctx: &Ctx) -> Option<Blueprint> {
    let main = git::branch_ref(&git::main_branch(&ctx.root));
    Project::open(&ctx.root).blueprint_at(&main)
}

/// Refuse a step the state doesn't allow yet, with what moves the work instead. `head` is the
/// commit a gates step would judge.
fn allowed(l: &Loaded, id: &str, step: &str, head: Option<&str>) -> R<()> {
    if l.state.progress.reads_in_checks() && matches!(step, "checks" | "build" | "gates" | "review" | "ship")
        && let Some((line, q, _)) = waiting::role_questions(&l.entries)
            .find(|(_, q, answer)| q["brief_reading"] == true && answer.is_none())
    {
        return Err(Fail::refuse("brief-question", str_of(q, "what"),
            format!("gdd next {id} shows how to answer question {line}, or record a revised brief")));
    }
    if matches!(step, "reading" | "checks" | "build" | "gates" | "review" | "ship")
        && (l.state.progress.parts_revision().is_some()
            || l.state.progress.open_ask().is_some_and(|ask| ask.of == "parts"))
    {
        let next = &l.state.next;
        return Err(Fail::refuse(next.blocked.as_deref().unwrap_or("out-of-order"), &next.say, &next.command));
    }
    if l.state.git.tests_only && matches!(step, "build" | "gates" | "review" | "ship") {
        return Err(Fail::refuse("checks-only", format!("{id} only edits tests, which belong to the checks role"),
            format!("gdd brief {id} --nature checks")));
    }
    if l.bp.gate_key() == "gates" && matches!(step, "checks" | "build")
        && (l.state.next.step == "reading"
            || l.state.progress.limits_readings(&l.bp) && l.state.progress.gaps_open()
            || l.state.next.step == "brief" && l.state.progress.nature() == "new"
                && l.state.progress.has_brief() && !l.state.progress.has_scenarios())
    {
        return Err(Fail::refuse("out-of-order", &l.state.next.say, &l.state.next.command));
    }
    if matches!(step, "gates" | "review" | "ship")
        && l.state.next.blocked.as_deref() == Some("nature-mismatch")
    {
        return Err(Fail::refuse("nature-mismatch", &l.state.next.say, &l.state.next.command));
    }
    if matches!(step, "gates" | "review" | "ship") && !l.state.progress.uncovered_red.is_empty() {
        return Err(Fail::refuse(
            "gate-coverage",
            format!("red product paths need a touch gate before shipping ({})", l.state.progress.uncovered_red.join(", ")),
            way_on(l, id),
        ));
    }
    l.state
        .progress
        .allows_step(Some(&l.bp), step, head)
        .map_err(|(code, why)| Fail::refuse(code, why, way_on(l, id)))
}

/// Append one event the layer built, after the state allowed it. Returns its line.
fn write(l: &Loaded, id: &str, event: &Value) -> R<usize> {
    l.state
        .progress
        .allows(Some(&l.bp), event)
        .map_err(|(code, why)| Fail::refuse(code, why, way_on(l, id)))?;
    // Read, check and append with nothing between: under a lock on the log, which must still be
    // the one this command read. Of two commands at once, the second would have passed a check
    // only one of them should, and reported the first one's line.
    crate::journal::check_path(&l.project.root, Some(id))?;
    let path = l.project.log_path(id);
    let options = &mut std::fs::OpenOptions::new();
    options.read(true).create(true).append(true);
    let mut file = crate::project::open_write(&l.project.root, &path, options, true)
        .map_err(|e| crate::out::io(&path, e))?;
    file.lock().map_err(|e| crate::out::io(&path, e))?;
    let project_pass = id == "blueprint" && log::is_step(event, "gates") && event["trigger"].is_string();
    if !project_pass && l.project.read_log(id).len() != l.entries.len() {
        return Err(Fail::refuse(
            "log-moved",
            format!("another command wrote to gdd/log/{id}.jsonl while this one ran: what this one checked is no longer what the log holds, and nothing was written"),
            format!("gdd next {id}, and then this command again if it is still the next one"),
        ));
    }
    let mut named = event.clone();
    if l.entries.is_empty() {
        named["flow"] = json!("agile");
    }
    if l.bp.gate_key() == "gates" && log::is_step(event, "build")
        && event["stop"].is_null()
        && let Some(mut c) = brief::actual_color(&Ctx { root: l.project.root.clone(), ..Ctx::default() }, l)?
    {
        if event["test_edits"].as_array().is_some_and(|paths| !paths.is_empty()) {
            c.color = crate::higher(&c.color, "yellow").into();
        }
        let prior = state::Progress::of(id, &l.entries);
        named["round_color"] = brief::round_color(&c, prior.color_now());
    }
    if let Some(fresh) = &l.fresh_launch {
        named["report"]["fresh"] = fresh.clone();
    }
    // Which branch was taken for the main one, when it isn't the one the repository shows.
    if let Some(main) = git::main_taken(&l.project.root) {
        named["main"] = json!(main);
    }
    let event = &named;
    log::append_event(&mut file, event).map_err(|e| {
        if log::is_step(event, "adjust") && e.kind() == std::io::ErrorKind::InvalidInput {
            return Fail::usage(e.to_string());
        }
        Fail::refuse("bad-shape", e.to_string(), "")
    })
}

/// What moves the work after a refusal: the command of the next step, or, when the log is closed
/// or its next step has no command, what to do instead. Never nothing.
fn way_on(l: &Loaded, id: &str) -> String {
    let n = &l.state.next;
    // Its command is run when the release happens, never to get past a refusal.
    if n.step == "release" {
        return format!(
            "{id} shipped, and no release holds it yet: anything more is a new change, with an id of its own; once what the main branch holds is in use, {}",
            crate::closing::RELEASE
        );
    }
    if !n.command.is_empty() {
        return n.command.clone();
    }
    if n.step == "done" {
        if l.state.progress.kind == Some(LogKind::Blueprint) {
            return "the blueprint's log has steps of its own: gdd step blueprint <research, prepare, adjust, exam or explore>, gdd ask blueprint, gdd approve blueprint".into();
        }
        return format!(
            "{id} shipped and is closed: anything more is a new change, with an id of its own (gdd brief <new id> --paths <path>...)"
        );
    }
    if n.step == "close" {
        return format!(
            "{id} shipped and waits for the person's verdict: gdd close {id} shows what to look at; anything more is a new change, with an id of its own"
        );
    }
    format!("gdd next {id}")
}

fn point_to_next(l: &Loaded, fail: Fail, out: &mut Out) {
    let instead = fail.instead.as_deref().unwrap_or(&l.state.next.command);
    out.say(format!("{}. {instead}", fail.why));
    out.fact("blocked", fail.reason);
    out.fact("why", fail.why.as_ref());
    out.fact("instead", instead);
}

/// What to do when a cap is spent, as `next` says it: who gives more room, and the command.
fn cap_way_on(l: &Loaded) -> String {
    let next = &l.state.next;
    format!("{} Run: {}", next.say, next.command)
}

/// The paths that differ between two commits, or which two git couldn't compare.
fn changes(ctx: &Ctx, a: &str, b: &str) -> R<Vec<String>> {
    git::diff_names(&ctx.root, a, b)
        .map_err(|e| Fail::missing(format!("the changes from {a} to {b}"), e))
}

/// The paths a change itself touched up to `head`: from where its branch left `<start>`, never
/// from `<start>` as it is now. Once the seal takes the main branch in, `<start>` holds what
/// others shipped, and a plain difference would count their paths as the change's.
fn touched(ctx: &Ctx, start: &str, head: &str) -> R<Vec<String>> {
    let from = git::merge_base(&ctx.root, start, head).unwrap_or_else(|| start.to_string());
    changes(ctx, &from, head)
}

/// The backlog's path and its text, or that it is missing.
fn read_backlog(ctx: &Ctx) -> R<(PathBuf, String)> {
    let path = ctx.root.join("gdd/backlog.md");
    let text = std::fs::read_to_string(&path)
        .map_err(|_| Fail::missing("gdd/backlog.md", "gdd/backlog.md is missing"))?;
    Ok((path, text))
}

/// Read the backlog, change it and write it back, all under one lock on the file. Of two commands
/// at the same moment the second reads what the first wrote, so what either says it added or set
/// is in the file. `change` gives the new text, or `None` to leave the file as it is.
fn change_backlog(root: &Path, change: impl FnOnce(&str) -> R<Option<String>>) -> R<()> {
    let (mut file, text) = locked_backlog(root)?;
    if let Some(new) = change(&text)? {
        write_backlog(root, &mut file, &new)?;
    }
    Ok(())
}

fn locked_backlog(root: &Path) -> R<(std::fs::File, String)> {
    use std::io::Read;
    let path = root.join("gdd/backlog.md");
    let options = &mut std::fs::OpenOptions::new();
    options.read(true).write(true);
    let mut file = crate::project::open_write(root, &path, options, false)
        .map_err(|e| crate::out::io(&path, e))?;
    let io = |e| crate::out::io(&path, e);
    file.lock().map_err(io)?;
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(io)?;
    Ok((file, text))
}

fn write_backlog(root: &Path, file: &mut std::fs::File, text: &str) -> R<()> {
    use std::io::{Seek, Write};
    file.rewind()
        .and_then(|_| file.write_all(text.as_bytes()))
        .and_then(|_| file.set_len(text.len() as u64))
        .map_err(|e| crate::out::io(&root.join("gdd/backlog.md"), e))
}

/// Refuse where there is no git repository, saying what needed one.
fn need_repo(ctx: &Ctx, what: &str) -> R<()> {
    if git::is_repo(&ctx.root) {
        return Ok(());
    }
    Err(Fail::missing(
        "a git repository",
        format!("{what}: this is not a git repository"),
    ))
}

/// The words of the refusal when git can't write here.
pub const CANNOT_WRITE: &str = "git can't write a ref here: nothing can be sealed or built";

/// Refuse, before anything is sealed or built, when git can't write a ref in this repository.
fn git_writes(ctx: &Ctx) -> R<()> {
    if !git::is_repo(&ctx.root) {
        return Ok(());
    }
    git::can_write_ref(&ctx.root).map_err(|e| {
        let mut f = Fail::refuse(
            "cannot",
            CANNOT_WRITE,
            "work where git can write (its .git folder, and its refs), then run it again",
        );
        f.lines
            .push(format!("git said: {}", e.lines().last().unwrap_or("")));
        f
    })
}

/// The words of the refusal when git won't read the repository that is here.
pub const WONT_READ: &str = "git won't read the repository here: nothing can be checked against it";

/// Refuse, before any command runs, where there is a repository and git won't read it, as it won't
/// one another user owns: a checkout in a CI container, most often. Taken for no repository at
/// all, `verify` would check the logs alone, without git, and pass.
pub fn git_reads(ctx: &Ctx) -> Option<Fail> {
    let (said, safe) = git::refuses(&ctx.root)?;
    let instead = match safe {
        Some(top) => format!(
            "if this copy is the one to trust, tell git so (git config --global --add safe.directory {}), then run it again",
            top.display()
        ),
        None => format!(
            "git -C {} status says why: settle it, then run it again",
            ctx.root.display()
        ),
    };
    let mut f = Fail::refuse("cannot", WONT_READ, instead);
    f.lines.push(format!("git said: {said}"));
    Some(f)
}

/// The words of the refusal when git has nobody to write a commit as.
pub const NO_AUTHOR: &str = "git has no name and email to write a commit with here: nothing can be sealed, built or shipped";

/// What moves it: the name and the email are the person's to give, never made up.
const SET_AUTHOR: &str = "ask the person whose name and email the commits of this copy carry, set them in this repository (git config user.name \"<name>\", git config user.email \"<email>\"), then run it again";

/// Refuse, before a commit is written or a role that commits is launched, when git has no author
/// here. A machine nobody set up, such as a CI runner or a fresh container, has none.
fn git_commits(ctx: &Ctx) -> R<()> {
    if !git::is_repo(&ctx.root) {
        return Ok(());
    }
    git::identity(&ctx.root).map_err(|e| {
        let mut f = Fail::refuse("cannot", NO_AUTHOR, SET_AUTHOR);
        f.lines
            .push(format!("git said: {}", e.lines().last().unwrap_or("")));
        f
    })
}

fn obj(pairs: Vec<(&str, Value)>) -> Map<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn run<F: FnOnce(&mut Out) -> R<()>>(command: &str, f: F) -> Out {
    let mut out = Out::new(command);
    match f(&mut out) {
        Ok(()) => out,
        Err(fail) => out.with_fail(fail),
    }
}

/// A command that wrote a log line hands off from the new state, even when its gates failed.
/// Computing the next step here makes no invocation or journal entry of its own.
fn run_change<F: FnOnce(&mut Out) -> R<()>>(ctx: &Ctx, id: &str, command: &str, f: F) -> Out {
    let mut out = run(command, f);
    if out.facts.contains_key("line") && out.journal.as_ref().is_none_or(|j| !j["cap_waiver"].is_string()) {
        handoff(ctx, id, command, &mut out);
    }
    out
}

/// Cap waivers can affect the handoff once their journal receipt exists.
pub fn finish(ctx: &Ctx, out: &mut Out) {
    if let Some(id) = out.journal.as_ref().and_then(|j| j["cap_waiver"].as_str()).map(str::to_owned) {
        handoff(ctx, &id, "waiver", out);
    }
    shipping::finish(ctx, out);
}

fn handoff(ctx: &Ctx, id: &str, command: &str, out: &mut Out) {
    match next::load_next(ctx, id) {
        Ok(l) => {
            if let Some(round) = out.facts["line"].as_u64()
                .and_then(|line| l.entries.get(line.saturating_sub(1) as usize))
                .and_then(Entry::event).and_then(|event| event.get("round_color"))
            {
                if round["rose"] == true {
                    out.say(format!("the color rose to {} from what this round touched", str_of(round, "color")));
                    out.fact("rose", true);
                }
                let paths: Vec<_> = round["paths"].as_array().into_iter().flatten()
                    .filter_map(Value::as_str).map(str::to_owned).collect();
                alongside::warn_touched(ctx, id, &paths, out);
            }
            if log_kind(id) == LogKind::Change && l.state.progress.shipped.is_none() {
                items::note_touch_checks(ctx, &l, id, out);
            }
            if command == "gates" && !l.state.limits.slow.is_empty() {
                out.say(format!(
                    "past its seconds, for the backlog: {}",
                    l.state.limits.slow.join(", ")
                ));
            }
            // Whatever command left the approval as the next step, the agent writes its
            // message from what that command printed. A seal comes before its brief: the
            // lines the log holds then are the ones of the version before.
            if command != "seal" {
                brief::show_approval(&l, id, out);
            }
            let next = l.state.next;
            if id == "blueprint" && next.step == "done" {
                return;
            }
            out.fact("next", next.step.as_str());
            out.fact("next_command", next.command.as_str());
            out.next = Some(next);
        }
        Err(fail) => {
            // The event already happened. A failed read must never invite a second write.
            out.lines.extend(fail.lines);
            out.say(format!(
                "the log line was written; to read the next step: gdd next {id}"
            ));
        }
    }
}
