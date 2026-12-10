//! Run the gates that apply on one commit.

use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Place {
    Worktree,
    Clone,
    Checked,
    Ci,
}

enum Pass<'a> {
    Change(Option<&'a DebtComparison<'a>>, Option<Box<GateCopy<'a>>>),
    Probe(Option<&'a str>),
    Project(&'a str),
}

impl Place {
    fn label(self) -> &'static str {
        match self {
            Self::Worktree => "a fresh worktree",
            Self::Clone => "a fresh clone",
            Self::Checked => "a checked directory",
            Self::Ci => "ci",
        }
    }
}

/// The private folder of one run's outputs (see [`crate::runs`]); when the usual one can't be
/// trusted, it says so and uses a fresh one.
pub(super) fn runs_dir(root: &Path, id: &str, what: &str, out: &mut Out) -> R<PathBuf> {
    let stamp = time::now_string().replace(':', "");
    let (dir, note) = crate::runs::for_run(root, id, what, &stamp)
        .map_err(|e| crate::project::write_refusal(&e)
            .unwrap_or_else(|| Fail::missing("a private folder for the outputs", e.to_string())))?;
    if let Some(n) = note {
        out.say(n);
    }
    Ok(dir)
}

/// The tip of `gdd-seal/<id>` as the remotes hold it, and the ref's name, when every remote that
/// has it agrees on one commit.
fn remote_seal(root: &Path, id: &str) -> Option<(String, String)> {
    let listed = git::out(
        root,
        &[
            "for-each-ref",
            "--format=%(objectname) %(refname:short)",
            "refs/remotes/",
        ],
    )
    .ok()?;
    let suffix = format!("/gdd-seal/{id}");
    let found: Vec<(&str, &str)> = listed
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter(|(_, name)| name.ends_with(&suffix))
        .collect();
    let (tip, name) = found.first()?;
    found
        .iter()
        .all(|(t, _)| t == tip)
        .then(|| (tip.to_string(), name.to_string()))
}

/// The `<start>` gates judge against, from git and not from the log: the tip of `gdd-seal/<id>`
/// What is said of a seal whose ref isn't where the log recorded it, and the way on.
fn seal_moved_said(id: &str, name: &str, tip: &str, logged: &str) -> (String, String) {
    (
        format!(
            "{name} is at {}, and the log's <start> is {}: the seal moved where the layer didn't record it",
            git::short(tip),
            git::short(logged)
        ),
        format!(
            "the seal moves only through gdd seal {id} and the checks role's report (gdd report {id} checks); if nobody you launched moved it, tell the person"
        ),
    )
}

/// The local seal of a log, where its ref isn't the commit the log recorded for it and the checks
/// role isn't the next to work on it, which moves it before its report records it. On `rule`
/// nothing stops a builder from moving that ref: nothing reads the blueprint from there, and the
/// commands that would go on say so, or refuse as the gates do.
pub(super) fn seal_moved(l: &Loaded, id: &str) -> Option<(String, String)> {
    let tip = l.state.git.seal_tip.as_deref()?;
    let logged = l.state.progress.start.as_deref()?;
    // A log that sets up checks has its seal for a branch: the ship's bookkeeping goes on it.
    let of_a_change = l.state.progress.kind == Some(LogKind::Change);
    let recorded = l.state.progress.sealed_any || !l.state.progress.sealed.is_empty();
    (of_a_change && recorded && tip != logged && l.state.next.step != "checks")
        .then(|| seal_moved_said(id, &format!("gdd-seal/{id}"), tip, logged))
}

/// (a remote's, when there is no local one), or, with nothing sealed, the commit of the main
/// branch the head was last brought up to (the
/// base, or a later one). The log's `<start>` must agree with it, else nothing is judged: a log
/// line can say anything, and a `<start>` that holds checks someone loosened passes the seal check.
fn judged_start(ctx: &Ctx, l: &Loaded, head: &str, out: &mut Out) -> R<String> {
    let id = &l.state.id;
    let p = &l.state.progress;
    let logged = p.start.clone().ok_or(Fail::refuse(
        "out-of-order",
        "no brief step: no <start>",
        way_on(l, id),
    ))?;
    if p.checks_on_branch() {
        if head != logged && l.state.git.main_tip.as_deref().is_some_and(|tip| git::is_ancestor(&ctx.root, head, tip)) {
            return Err(Fail::refuse("unjudged", format!("the head of {id} is already in {}", l.state.git.main),
                format!("record what reached main with gdd ship {id} --done")));
        }
        return Ok(logged);
    }
    let main = git::main_branch(&ctx.root);
    // In CI there is often no local gdd-seal/<id>: the platform's, as its remote holds it, is the one.
    let seal = l
        .state
        .git
        .seal_tip
        .clone()
        .map(|t| (t, format!("gdd-seal/{id}")))
        .or_else(|| remote_seal(&ctx.root, id));
    if let Some((tip, name)) = &seal {
        if tip != &logged {
            let (said, way) = seal_moved_said(id, name, tip, &logged);
            return Err(Fail::refuse("seal-moved", format!("{said}, so nothing judges from it"), way));
        }
        return Ok(tip.clone());
    }
    if p.sealed_any || !p.sealed.is_empty() {
        return Err(Fail::refuse(
            "seal-missing",
            format!(
                "the log says gdd-seal/{id} is at {}, and git has no gdd-seal/{id}, nor one its remotes agree on: the gates judge from the seal, never from the log alone",
                git::short(&logged)
            ),
            format!(
                "fetch it as a local branch (git fetch <remote> gdd-seal/{id}:gdd-seal/{id}), then gdd gates {id}"
            ),
        ));
    }
    let mb = git::merge_base(&ctx.root, head, &git::branch_ref(&main)).ok_or(Fail::missing(
        format!("a commit both {} and {main} hold", git::short(head)),
        format!("{} shares no commit with {main}", git::short(head)),
    ))?;
    // Merged before its gates ran, it meets the main branch at its own head: judged from there,
    // nothing differs and everything passes.
    if mb == head {
        return Err(Fail::refuse(
            "unjudged",
            format!(
                "{}, the head of {id}, is already in {main}: it was merged before its gates ran, so it would be judged against itself, and {main} holds work no gate judged",
                git::short(head)
            ),
            format!(
                "record what reached main with gdd ship {id} --done"
            ),
        ));
    }
    if mb != logged && !git::is_ancestor(&ctx.root, &logged, &mb) {
        return Err(Fail::refuse(
            "start-mismatch",
            format!(
                "nothing is sealed, so <start> is where {} meets {main}, {}; the log says {}, which is not there nor before it",
                git::short(head),
                git::short(&mb),
                git::short(&logged)
            ),
            format!("tell the person: the log of {id} doesn't match git"),
        ));
    }
    if mb != logged {
        out.say(format!(
            "nothing sealed and {main} merged in: <start> is {}",
            git::short(&mb)
        ));
    }
    Ok(mb)
}

/// The same change, with the blueprint as `<start>` holds it, which is the one the gates read: the
/// seal's, or the main branch's where nothing is sealed. An edit of the copy that nobody committed
/// changes nothing of what judges a change, and what the person approved reaches the change with
/// the main branch. A start that holds no blueprint leaves the copy's, the only one there is.
fn judged_from_start(l: Loaded, start: &str, out: &mut Out) -> R<Loaded> {
    if l.state.progress.checks_on_branch() && l.state.progress.color_now() != Some("red") {
        return Ok(l);
    }
    let Some(bp) = l.project.checked_blueprint_at(start)? else {
        out.say(format!(
            "<start> {} holds no blueprint the layer can read, so the gates read the copy's: commit it on the main branch, and nothing but what is committed judges a change",
            git::short(start)
        ));
        return Ok(l);
    };
    let copy = l.project.blueprint().ok().and_then(|copy| l.project.config_blob_in_copy(&copy).ok());
    let on_seal = l.state.progress.gate_plan().is_some_and(|(file, hash)| {
        git::blob_at(&l.project.root, start, file).as_deref() == Some(hash)
            && copy.is_some() && copy == l.state.progress.base.as_deref()
                .and_then(|base| l.project.config_blob_at(base))
    });
    if copy != l.project.config_blob_at(start) && !on_seal {
        out.say("the gates read the blueprint as <start> holds it, and the copy's differs: an edit nobody committed judges nothing, and what the main branch holds reaches the change when it takes the main branch in");
    }
    Ok(Loaded { bp, ..l })
}

pub(super) fn check_gate_reasons(
    l: &Loaded, candidate: &Blueprint, previous: Option<&Blueprint>, seal: Option<&str>, instead: &str,
) -> R<()> {
    if candidate.gate_key() != "gates" {
        return Ok(());
    }
    let project = &l.project;
    let root = &project.root;
    let file_exists = |path: &str| match seal {
        Some(tip) => git::tree_paths(root, tip, &[path.to_string()].into_iter().collect())
            .is_ok_and(|files| files.iter().any(|file| file == path)),
        None => project.path(path).canonicalize().is_ok_and(|file| {
            root.canonicalize().is_ok_and(|root| file.starts_with(root)) && file.is_file()
        }),
    };
    let backlog = || std::fs::read_to_string(project.path("gdd/backlog.md")).unwrap_or_default();
    let cited_event = |reference: &str| {
        let (id, line) = reference.rsplit_once(':')?;
        let id = id.strip_prefix("gdd/log/").and_then(|path| path.strip_suffix(".jsonl")).unwrap_or(id);
        let line = line.parse::<usize>().ok()?;
        if !crate::valid_id(id) {
            return None;
        }
        let entries = project.read_log(id);
        let event = log::events(&entries).into_iter().find(|(n, _)| *n == line)?.1;
        let progress = state::Progress::of(id, entries.get(..line)?);
        Some(event["verdict"].is_string() || matches!(progress.nature(), "fix" | "undo"))
    };
    let scenario_exists = |scenario: &str| {
        let in_brief = |p: &state::Progress, tip: &str| {
            let files = p.brief_files.iter().filter(|(path, blob)| {
                git::blob_at(root, tip, path).as_ref() == Some(*blob)
            }).map(|(path, blob)| (path.clone(), blob.clone())).collect();
            super::brief::scenario_ids(root, &files).contains(scenario)
        };
        match seal {
            Some(tip) => in_brief(&l.state.progress, tip),
            None => project.log_ids().iter().filter(|id| state::product_id(id)).any(|id| {
                let progress = state::Progress::of(id, &project.read_log(id));
                progress.start.as_deref().is_some_and(|tip| in_brief(&progress, tip))
            }),
        }
    };
    let mut existing = previous.map(Blueprint::checks).unwrap_or_default();
    for gate in candidate.checks().into_iter().filter(|gate| gate.kind == "machine" && gate.id != "seal") {
        let old = existing.iter().position(|old| old.id == gate.id && old.kind == gate.kind)
            .map(|index| existing.remove(index));
        if old.is_some_and(|old| previous.is_some_and(|bp| bp.gate_key() == "checks")
            || old.scope == gate.scope && old.why == gate.why)
        {
            continue;
        }
        let refuse = |why: String| Fail::refuse("invalid-gate-addition", format!("gate {} {why}", gate.id), instead);
        if gate.scope.is_empty() {
            return Err(refuse("needs scope: form, piece, together, whole, or a list of these".into()));
        }
        let why = gate.why.as_deref().ok_or_else(|| refuse("needs why: floor or a reason with its reference".into()))?;
        if why == "floor" {
            if gate.scope.iter().any(|scope| matches!(scope, crate::blueprint::Scope::Form | crate::blueprint::Scope::Whole)) {
                continue;
            }
            return Err(refuse("can use why: floor for form and whole checks".into()));
        }
        let Some((reason, reference)) = why.split_once(':').filter(|(_, reference)| !reference.trim().is_empty()) else {
            return Err(refuse(format!("has an invalid reason {why:?}")));
        };
        let item_exists = || backlog::items(&backlog()).iter().any(|item| item.id == reference);
        let exists = match reason {
            "scenario" => scenario_exists(reference),
            "escaped" => item_exists() || cited_event(reference) == Some(true),
            "irreversible" => item_exists() || cited_event(reference).is_some()
                || candidate.zones().iter().any(|zone| zone.irreversible && zone.id == reference)
                || color::clean_path(reference).is_ok_and(|path| file_exists(&path)),
            // A copy of what was looked up or the project's recipe; a bare name is one in gdd/context/.
            "norm" => color::clean_path(reference).is_ok_and(|path| {
                let named = crate::verify::research_copy(&path) || path.starts_with("gdd/recipes/");
                file_exists(&if named { path } else { format!("gdd/context/{path}") })
            }),
            _ => return Err(refuse(format!("has an invalid reason {why:?}"))),
        };
        if !exists {
            return Err(refuse(format!("cites {why:?}, which could not be found")));
        }
    }
    Ok(())
}

pub(super) fn check_plan_gate_reasons(l: &Loaded) -> R<()> {
    if l.bp.gate_key() != "gates" {
        return Ok(());
    }
    let previous = l.project.last_approved_blueprint().or_else(|| {
        l.state.git.main_tip.as_deref().and_then(|tip| l.project.blueprint_at(tip))
    });
    check_gate_reasons(l, &l.bp, previous.as_ref(), None, &format!(
        "give each new machine gate its scope and a why with an existing reference, then show the person the plan and run {}", l.project.approval_command()
    ))
}

pub fn gates_cmd(ctx: &Ctx, id: &str, at: Option<&Path>, only: Option<&str>, list: bool, install: bool) -> Out {
    run_change(ctx, id, "gates", |out| {
        let install = at.is_none() || install;
        if only == Some("hidden") {
            return Err(Fail::refuse(
                "hidden-gate",
                "the hidden examples run only at judgment so the builder cannot probe them",
                format!("probe with gdd gates {id} --only, or have the judge run gdd gates {id}"),
            ));
        }
        let l = if only.is_some() {
            let l = load(ctx, id)?;
            l.project.require_change_approval_at(id, &l.state.progress, l.state.git.main_tip.as_deref())?;
            l
        } else {
            load_attempt(ctx, id, "gates", out)?
        };
        need_repo(ctx, "the gates judge a commit")?;
        if at.is_none() && !list {
            git_writes(ctx)?;
        }
        if let Some(check) = only {
            return probe(ctx, l, id, at, Some(check).filter(|check| !check.is_empty()), install, out);
        }
        // Once it shipped, its gates run only what an emergency left for afterwards.
        if !l.state.progress.owes().is_empty() {
            return owed_gates(ctx, &l, id, at, list, install, out);
        }
        // The commit it would judge goes into what the state is asked: gates that failed don't
        // run again on another commit before the round that moved the branch is reported.
        let report_head = l.state.git.head.as_deref().filter(|_| !l.state.git.main_after_failed_gates);
        allowed(&l, id, "gates", report_head)?;
        // Nor after the seal took the main branch in, when the branch brought more than the seal.
        if l.state.git.seal_brought_more {
            return Err(Fail::refuse(
                "out-of-order",
                "gates after gates that failed, on a branch that took the seal in and something else with it, with no build step since: the round that moved the branch is reported before it is judged",
                way_on(&l, id),
            ));
        }
        if let Some(hold) = super::brief::standing_hold(ctx, &l, id)? {
            let code = if hold.blocked.as_deref() == Some("waits-for") { "waits-for" } else { "project-gates" };
            return Err(Fail::refuse(code, hold.say, hold.command));
        }
        let head = gate_head(&l, id)?.to_owned();
        if !l.state.limits.stop.is_empty() {
            return Err(Fail::refuse(
                "cap-spent",
                format!(
                    "{} no room left, and no finished build waits to be judged",
                    l.state.limits.stop.join(", ")
                ),
                cap_way_on(&l),
            ));
        }
        if l.state.limits.spent {
            out.say("a cap has no room left, but a finished build is judged all the same: no new round starts after it");
        }
        let start = gate_start(ctx, &l, &head, out)?;
        if l.state.progress.checks_on_branch() && l.state.progress.color_now() == Some("red")
            && (l.state.progress.checks_done || !l.state.progress.brief_files.is_empty())
        {
            return Err(Fail::refuse("not-sealed", "the change reached red and needs a seal",
                format!("seal the brief and checks with gdd seal {id} <files>, then follow gdd next {id}")));
        }
        // What an emergency may leave is the list the person approved, in the copy and in the
        // main branch, which may have grown since the change started.
        let copy = l.project.blueprint().unwrap_or_else(|_| l.bp.clone());
        let l = judged_from_start(l, &start, out)?;
        // The plan guard already checked main's approval, and `allowed` the brief's approval.
        if !l.state.progress.checks_on_branch()
            && let Some((file, hash)) = l.state.progress.gate_plan()
            && !approved_gate_plan_at(&l, &start, file, hash)
        {
            let main = &l.state.git.main;
            return Err(Fail::refuse(
                "needs-approval",
                format!("the seal's {file} differs from the plans approved on {main} and with the brief"),
                format!("on gdd-seal/{id}, restore {main}'s approved {file} and keep the unchanged brief-approved gates that {main} lacks (git show {hash}). Keep the approved scenarios, seal a new version of the brief with gdd seal {id} <brief files>, log it with gdd brief {id} <brief files>, and follow gdd next {id}"),
            ));
        }
        if l.state.progress.checks_on_branch() && !list {
            super::sealing::check_brief_hashes(&l, &head)?;
        }
        let edits = if l.state.progress.checks_only() && l.state.progress.checks_on_branch() {
            Vec::new()
        } else {
            super::sealing::builder_test_edits_at(ctx, &l, &l.bp, &start, &head)?
        };
        super::sealing::check_build_test_edits(ctx, &l, &edits, &head)?;
        if l.state.progress.nature() == "undo" {
            super::sealing::check_undo(ctx, &l, &start, &head)?;
        }
        let main = git::branch_ref(&l.state.git.main);
        if l.state.progress.sealed_any || l.state.git.seal_tip.is_some() {
            super::sealing::check_debt_seal(&ctx.root, &main, &start)?;
            if l.state.progress.nature() != "new"
                && let Some(base) = git::merge_base(&ctx.root, &main, &start)
            {
                super::sealing::check_scenarios_on_seal(ctx, &l, &base, &start)?;
            }
        }
        let paths = touched(ctx, &start, &head)?;
        l.project.check_gate_coverage(&l.bp, || Ok(paths.clone()))?;
        let p = &l.state.progress;
        let hidden_commit = if list { None } else { sealed_hidden_commit(&l) };
        let checks = p.checks_done || hidden_commit.is_some()
            || l.bp.gate_key() == "checks" && log_kind(id) == LogKind::Change
                && !matches!(p.nature(), "tidy" | "text" | "around" | "undo");
        let hidden_required = !list && checks && super::sealing::hidden_examples(&l).map_err(Fail::usage)?;
        let include_hidden = !list && checks && (hidden_required || hidden_commit.is_some()
            || !matches!(l.bp.front["guarantee"].as_str(), Some("platform" | "engine")));
        let direct = gate_touch_paths(&l, &paths)?;
        let mut selected = direct.clone();
        let mut prepared = None;
        let mut affected = None;
        if let Some(command) = l.bp.affected().filter(|_| !list) {
            let mut copy = GateCopy::open(ctx, id, at, (&head, l.bp.env()), out)?;
            let seal = [planned_seal(ctx, &l, &start, &paths)?];
            let commands = fill_commands(ctx, &l, id, &start, (&direct, &direct), &seal)?;
            copy.seal = run_checks((&copy.dir, &copy.env, &copy.outputs), (&seal, &commands.filled), &[], &[], false,
                (None, &mut Vec::new(), &mut Vec::new()), out);
            if copy.seal.iter().all(|gate| gate.passed) {
                copy.install(l.bp.install().filter(|_| install).as_deref(), (&format!("gdd gates {id}"), &head), out)?;
                affected = Some(match affected_paths(&copy, command, &start, &head, &selected) {
                    Ok(found) => {
                        let mapped = found.len();
                        selected.extend(found);
                        selected.sort();
                        selected.dedup();
                        json!({"used": true, "paths": mapped})
                    }
                    Err(why) => {
                        out.say(format!("The dependency map {why}. Running all touch gates."));
                        json!({"used": false, "why": why})
                    }
                });
            }
            prepared = Some(Box::new(copy));
        }
        let fallback = affected.as_ref().is_some_and(|map| map["used"] == false);
        let mut plan = plan_for(ctx, &l, id, &start, (&paths, &direct, &selected), include_hidden, fallback)?;
        let expanded = (fallback && plan.iter().any(|gate| gate.skipped.is_none() && gate.command.contains("<touched>")))
            .then(|| git::tree_paths(&ctx.root, &head, &Default::default()))
            .transpose().map_err(|why| Fail::missing("the paths of the judged commit", why))?;
        let commands = fill_commands(ctx, &l, id, &start, (&direct, expanded.as_deref().unwrap_or(&selected)), &plan)?;
        let left = leave(ctx, &l, &copy, id, &head, &mut plan)?;
        // A check that only reports runs and is written, and its failure stops nothing, except on
        // red: the blueprint's `state: reports`, or a quarantine by the person's rule (decision 145).
        let legacy = l.bp.gate_key() == "checks";
        let red = l.state.progress.color_now() == Some("red");
        // On the product the review judged, with only the sealed tests corrected, what a check that
        // only reports said then still maps it: in one run, five minutes of mutation each round
        // for a map the reviewer of that round doesn't read (decision 154).
        if legacy && !red && changed_tests(&l, &head).is_some() {
            for p in plan.iter_mut().filter(|p| p.skipped.is_none() && !super::sealing::mutation_gate(&l.bp, &p.check)) {
                if let Some(line) = still_maps(&l, &p.check) {
                    p.skipped = Some(format!("the product is the one reviewed, with only its sealed tests corrected: what it said at the gates of line {line} {STILL_MAPS}"));
                }
            }
        }
        let quarantined = super::gate_states::quarantined(&l.project, &l.bp, id);
        let mut reporting: Vec<String> = if red {
            vec![]
        } else {
            l.bp.checks()
                .into_iter()
                .filter(|c| !l.state.progress.setup_gates.contains(&c.id)
                    && (c.reports() || quarantined.contains(&c.id)))
                .map(|c| c.id)
                .collect()
        };
        // What the blueprint has report is the reviewer's map on every color, red included, where
        // it blocks: its output is kept longer, whatever it exits with (decision 150).
        let mut maps: Vec<String> = l.bp.checks().into_iter().filter(|c| c.reports()).map(|c| c.id).collect();
        for gate in plan.iter().filter(|p| super::sealing::mutation_gate(&l.bp, &p.check)) {
            if !red {
                reporting.push(gate.check.clone());
            }
            maps.push(gate.check.clone());
        }
        let order = gates::order_by_cost(&mut plan, &l.entries, l.bp.cheap_seconds());
        if list {
            list_gates(&plan, &commands.filled, out);
            return Ok(());
        }
        let runs_hidden = plan.iter().any(|gate| gate.check == "hidden" && gate.skipped.is_none());
        check_hidden_examples(ctx, id, &l.bp, &head, hidden_commit, hidden_required || runs_hidden && !l.bp.front["hidden"].is_null())?;
        out.say(format!("order: {order}"));
        out.fact("order", order);
        let debt = comparison_debt(&l, &paths, &plan, &commands)?;
        let Judged { installed, ran, skipped, place, outputs, debt_paid, debt_found, slow } =
            judge(ctx, (l.bp.install().filter(|_| install), l.bp.env()), id, at, &head, (&plan, &commands.filled), &reporting, &maps, Pass::Change(debt.as_ref(), prepared), out)?;
        // A check that passed and failed on this same commit is flaky: with the person's rule of
        // quarantine it reports from its next run on, for a while; this run counts as it came out.
        let flaky = super::gate_states::flaky_now(&l.entries, &head, &ran);
        let failed: Vec<&str> = ran.iter().filter(|r| r.blocks()).map(|r| r.check.as_str()).collect();
        if failed.is_empty() && let Some(gate) = plan.iter().find(|gate| {
            (gate.check == "seal" || l.bp.check(&gate.check).is_some_and(|check| check.kind == "machine"))
                && !reporting.contains(&gate.check)
                && !left.contains(&gate.check)
                && !gate.skipped.as_deref().is_some_and(|why| {
                    why.starts_with(gates::NOT_TOUCHED) || why == gates::NO_TOUCHED_TESTS
                })
                && !ran.iter().any(|run| run.check == gate.check)
        }) {
            let why = gate.skipped.as_deref().unwrap_or("it did not run");
            out.fact("passed", false);
            out.fact("gates", check_facts(&ran));
            out.fact("skipped", json!(skipped));
            return Err(Fail::refuse(
                "gates-incomplete",
                format!("the applicable blocking gate {} was skipped because {why}", gate.check),
                format!("check the gate and its prerequisites in {}, then run gdd gates {id} again", l.bp.config_path()),
            ));
        }
        let passed = failed.is_empty();
        let used = affected.as_ref().is_some_and(|map| map["used"] == true);
        let select = |gate: &mut Value, id: &str| {
            if !legacy && let Some(planned) = plan.iter().find(|row| row.check == id) {
                gate["selected_by"] = json!(planned.selected_by);
                gate["affected_used"] = json!(used && id != "seal" && planned.scope != Some(crate::blueprint::Scope::Form));
            }
        };
        let mapped = affected.is_some();
        let gates: Vec<Value> = ran.iter().map(|run| {
            let mut gate = run.to_json();
            select(&mut gate, &run.check);
            if super::sealing::mutation_gate(&l.bp, &run.check) {
                gate["mutation"] = json!(true);
            }
            gate
        }).collect();
        let mut m = obj(vec![
            ("step", json!("gates")),
            ("start", json!(start)),
            ("where", json!(place)),
            ("head", json!(head)),
            ("gates", json!(gates)),
        ]);
        if l.state.progress.checks_on_branch()
            && let Some(at) = l.state.git.main_tip.as_deref()
            && let Some(plan) = l.project.config_blob_at(at)
        {
            m.insert("plan".into(), json!(plan));
            m.insert("plan_at".into(), json!(at));
        }
        if l.state.git.main_after_failed_gates {
            m.insert("merged_main".into(), json!(true));
        }
        if !slow.is_empty() {
            m.insert("slow_gates".into(), json!(slow));
        }
        if let Some(affected) = affected {
            out.fact("affected", affected.clone());
            m.insert("affected".into(), affected);
        }
        if !debt_found.is_empty() {
            out.fact("debt_found", json!(debt_found));
            m.insert("debt_found".into(), json!(debt_found));
        }
        if !legacy && log_kind(id) == LogKind::Change {
            let p = &l.state.progress;
            let from = if p.checks_only() { p.base.as_deref().unwrap_or(&start) } else { &start };
            let paths = super::brief::round_paths(ctx, p, from, &head)?;
            let watchers: Vec<_> = ran.iter().filter(|run| run.check != "seal")
                .filter_map(|run| l.bp.check(&run.check))
                .filter(|gate| gate.kind == "machine")
                .collect();
            let tests_only = |gate: &crate::blueprint::Check| super::sealing::mutation_gate(&l.bp, &gate.id);
            let mut unwatched = super::brief::unwatched_paths(
                &ctx.root, paths, watchers.iter().filter(|gate| !tests_only(gate)).map(|gate| gate.when.as_slice())
            )?;
            if !unwatched.is_empty() && watchers.iter().any(tests_only) {
                let tests = mutation_tests(ctx, &l, &start)?;
                for gate in watchers.iter().filter(|gate| tests_only(gate)) {
                    let checked = gates::paths_for(&ctx.root, &tests, &gate.when).map_err(Fail::usage)?;
                    unwatched.retain(|path| !checked.contains(path));
                }
            }
            let crossed = watchers.is_empty();
            if !unwatched.is_empty() {
                out.say(format!("paths that crossed no gate: {}", unwatched.join(", ")));
            }
            if crossed && passed {
                m.insert("result".into(), json!("crossed no gate"));
                out.say("this change crossed no gate apart from the seal");
                out.fact("result", "crossed no gate");
            }
            let protected_unwatched = super::sealing::protected(&l, &unwatched).map_err(Fail::usage)?;
            m.insert("unwatched".into(), json!(unwatched));
            m.insert("protected_unwatched".into(), json!(protected_unwatched));
            m.insert("crossed_no_gate".into(), json!(crossed));
            if let Some(c) = super::brief::actual_color(ctx, &l)? {
                let prior = state::Progress::of(id, &l.entries);
                m.insert("round_color".into(), super::brief::round_color(&c, prior.color_now()));
            }
            out.fact("unwatched", json!(unwatched));
            out.fact("crossed_no_gate", crossed);
        }
        if !debt_paid.is_empty() {
            m.insert("debt_paid".into(), json!(debt_paid));
            out.fact("debt_paid", json!(debt_paid));
            for paid in &debt_paid {
                out.say(format!("Paid failure debt for {} on {}. {}", paid["gate"], paid["piece"], paid["what"]));
            }
        }
        // A failure of a gate that judges the change's own tests goes back to whoever wrote them
        // (decision 142).
        let to_checks = failed
            .iter()
            .filter(|c| l.bp.check(c).is_some_and(|k| k.fails_to_checks()))
            .count();
        if to_checks > 0 {
            let role = if to_checks == failed.len() { "checks" } else { "checks-then-build" };
            m.insert("fix_role".into(), json!(role));
            out.act(format!(
                "a gate that judges the change's own tests failed: it goes back to whoever wrote them ({role})"
            ));
        }
        let mut skipped = skipped;
        for gate in &mut skipped {
            if let Some(id) = gate["gate"].as_str().map(str::to_string)
                && mapped
            {
                select(gate, &id);
            }
        }
        out.fact("skipped", json!(&skipped));
        if !skipped.is_empty() {
            m.insert("skipped".into(), json!(skipped));
        }
        // What a person left for afterwards: the change ships owing it.
        out.fact("left", json!(&left));
        if !left.is_empty() {
            m.insert("left".into(), json!(left));
        }
        if let Some(i) = installed {
            m.insert("install".into(), i);
        }
        if !flaky.is_empty() {
            m.insert("flaky".into(), json!(flaky));
        }
        let ev = new_event(id, "step", &time::now_string(), m);
        let line = write(&l, id, &ev)?;
        for check in &flaky {
            let can = l.bp.check(check).is_some_and(|c| c.quarantinable());
            let rule = match l.bp.quarantine() {
                _ if !can => "it keeps blocking: the seal and the tests of a change's own scenarios never go into quarantine".to_string(),
                Some(n) if red => format!("on red it keeps blocking; on green and yellow it reports instead of blocking for the next {n} changes started after this one, as the blueprint's quarantine says"),
                Some(n) => format!("it keeps blocking for this change, and reports instead of blocking for the next {n} changes started after it, as the blueprint's quarantine says"),
                None => "it keeps blocking: the blueprint has no quarantine".into(),
            };
            out.say(format!(
                "{check} passed and failed on the same commit, {}: {rule}",
                git::short(&head)
            ));
            super::thresholds::add(
                &l.project.root,
                &l.bp,
                &format!("adjust-flaky-{check}"),
                &format!("{check} passed and failed on the same commit {}; {rule}. Find why its answer changes{}", git::short(&head), super::thresholds::or_reduce(&l.bp, check, "propose retiring it")),
                out,
            );
        }
        out.say(format!(
            "judged {} from {} in {place}; wrote the gates step, line {line}; outputs in {}",
            git::short(&head),
            git::short(&start),
            outputs.display()
        ));
        out.fact("head", json!(head));
        out.fact("start", json!(start));
        if out.facts.get("crossed_no_gate") != Some(&Value::Bool(true)) || !passed {
            out.fact("passed", passed);
        }
        out.fact("line", line);
        let mut checks = check_facts(&ran);
        for (gate, run) in checks.as_array_mut().into_iter().flatten().zip(&ran) {
            select(gate, &run.check);
        }
        out.fact("gates", checks);
        if !passed {
            out.code = 1;
        }
        Ok(())
    })
}

fn list_gates(plan: &[gates::Planned], commands: &std::collections::BTreeMap<String, String>, out: &mut Out) {
    let rows: Vec<_> = plan.iter().filter(|p| p.check != "hidden" && p.skipped.is_none()).map(|p| {
        json!({"id": p.check, "command": commands[&p.check]})
    }).collect();
    out.data = Some(format!("{}\n", json!(rows)));
}

fn sealed_hidden_commit(l: &Loaded) -> Option<&str> {
    let journal = crate::journal::read(&l.project.journal_path(&l.state.id));
    let written = crate::journal::lines_written(&journal, &l.entries);
    log::events(&l.entries).into_iter().rev()
        .take_while(|(line, _)| Some(*line) != l.state.progress.brief_line)
        .find(|(line, event)| written.contains(line) && log::step(event) == "checks" && event["seal"].is_object())
        .and_then(|(_, event)| event["seal"]["hidden"].as_str())
}

fn check_hidden_examples(
    ctx: &Ctx, id: &str, bp: &Blueprint, head: &str, commit: Option<&str>, required: bool,
) -> R<()> {
    if commit.is_none() && !required {
        return Ok(());
    }
    let missing = |why| Fail::refuse(
        "hidden-examples-missing",
        why,
        format!("make its Git repository available to the judge and have the checks role record hidden: <commit> for {id}"),
    );
    let visible = |why| Fail::refuse(
        "hidden-examples-visible",
        why,
        "have the checks role record fresh hidden examples in a judge-only repository with paths absent from the builder's branch",
    );
    let commit = commit.filter(|commit| log::is_hash(commit))
        .ok_or_else(|| missing("the judge needs the recorded commit holding the hidden examples"))?;
    let judge = bp.front["hidden"].as_str().map(|path| ctx.root.join(path));
    let builder_has = |object| git::run(&ctx.root, &["--no-replace-objects", "cat-file", "-e", object])
        .is_ok_and(|output| output.status.success());
    if judge.is_some() && builder_has(commit) {
        return Err(visible("the hidden examples commit is readable in the builder's Git repository"));
    }
    let root = judge.as_deref().unwrap_or(&ctx.root);
    let hidden = git::commit_of(root, commit)
        .filter(|resolved| resolved.eq_ignore_ascii_case(commit))
        .and_then(|commit| git::blobs_at(root, &commit).ok())
        .ok_or_else(|| missing("the judge cannot read the recorded hidden examples commit"))?;
    if hidden.is_empty() {
        return Err(missing("the recorded hidden examples commit has an empty tree"));
    }
    if judge.is_some() && hidden.values().any(|blob| builder_has(blob)) {
        return Err(visible("a hidden example blob is readable in the builder's Git repository"));
    }
    let builder = git::blobs_at(&ctx.root, head).map_err(|why| Fail::refuse(
        "cannot",
        format!("the judge could not read the builder's tree to check for hidden examples: {why}"),
        "fetch the change head and run the judgment again",
    ))?;
    let blobs: std::collections::BTreeSet<_> = builder.values().collect();
    if hidden.iter().any(|(path, blob)| builder.contains_key(path) || blobs.contains(blob)) {
        return Err(visible("the hidden example paths or contents are in the head being judged"));
    }
    Ok(())
}

pub fn project_gates_cmd(ctx: &Ctx, trigger: &str, at: Option<&Path>) -> Out {
    run("gates", |out| {
        let id = "blueprint";
        need_repo(ctx, "project gates run on the main branch")?;
        if at.is_none() {
            git_writes(ctx)?;
        }
        let main = git::main_branch(&ctx.root);
        let command = format!("gdd gates --{trigger}");
        let head = git::commit_of(&ctx.root, &git::branch_ref(&main)).ok_or_else(|| Fail::refuse(
            "missing",
            format!("there is no head of {main} here"),
            format!("fetch {main} and run {command}"),
        ))?;
        let project = Project::open(&ctx.root);
        project.require_current_approval()?;
        let bp = project.checked_blueprint_at(&head)?.ok_or_else(|| Fail::refuse(
            "bad-blueprint",
            format!("{main} at {} holds no readable GDD plan", git::short(&head)),
            format!("bring the approved blueprint to {main}, then run {command}"),
        ))?;
        let entries = project.read_log(id);
        let state = state::derive(id, &bp, &entries, &[], GitView::default(), &Default::default(), None, Default::default(), time::now());
        let l = Loaded { project, bp, entries, state, fresh_launch: None };
        let mut plan = vec![];
        for mut gate in l.bp.checks().into_iter().filter(|c| {
            c.kind == "machine" && c.id != "hidden" && (trigger == "whole" || c.triggered_by(trigger))
        }) {
            if matches!(trigger, "whole" | "schedule") && gate.run_whole.is_some() {
                gate.command = gate.run_whole.take();
            }
            if gate.command.is_none() && gate.id != "seal" {
                return Err(Fail::refuse(
                    "bad-blueprint",
                    format!("gate {} has no command for the {trigger} pass", gate.id),
                    format!("give the gate a command in the approved blueprint, then run {command}"),
                ));
            }
            gate.runs = "each round".into();
            plan.push(gates::Planned::machine(gate, &|_| true));
        }
        out.fact("head", head.as_str());
        out.fact("trigger", trigger);
        if plan.is_empty() {
            out.fact("gates", json!([]));
            out.fact("passed", false);
            return Err(Fail::refuse(
                "no-gates",
                format!("no gate ran for the {trigger} pass on {main}"),
                format!("check the machine gates and their triggers in {}, then run {command}", l.bp.config_path()),
            ));
        }
        gates::order_by_cost(&mut plan, &l.entries, l.bp.cheap_seconds());
        let commands = fill_commands(ctx, &l, &format!("--{trigger}"), &head, (&[], &[]), &plan)?;
        let Judged { installed, ran, place, outputs, slow, .. } = judge(
            ctx, (l.bp.install().filter(|_| at.is_none()), l.bp.env()), id, at, &head, (&plan, &commands.filled), &[], &[], Pass::Project(trigger), out,
        )?;
        let mut fields = obj(vec![
            ("step", json!("gates")),
            ("trigger", json!(trigger)),
            ("start", json!(head)),
            ("head", json!(head)),
            ("where", json!(place)),
            ("gates", json!(ran.iter().map(gates::Ran::to_json).collect::<Vec<_>>())),
        ]);
        if let Some(i) = installed {
            fields.insert("install".into(), i);
        }
        if !slow.is_empty() {
            fields.insert("slow_gates".into(), json!(slow));
        }
        let line = write(&l, id, &new_event(id, "step", &time::now_string(), fields))?;
        out.say(format!("ran {trigger} gates on {main} at {}; wrote the blueprint log, line {line}; outputs in {}", git::short(&head), outputs.display()));
        out.fact("line", line);
        out.fact("gates", check_facts(&ran));
        let failures: Vec<_> = ran.iter().filter(|r| !r.passed).collect();
        out.fact("passed", failures.is_empty());
        if failures.is_empty() {
            return Ok(());
        }
        let shipped = if trigger == "after-ship" {
            let previous = log::events(&l.entries).into_iter().rev()
                .filter(|(_, event)| log::is_step(event, "gates") && event["trigger"] == trigger)
                .filter_map(|(_, event)| event["head"].as_str())
                .find(|commit| *commit != head);
            l.project.log_ids().into_iter().filter(|id| log_kind(id) == LogKind::Change).filter(|id| {
                let entries = l.project.read_log(id);
                log::events(&entries).iter().any(|(_, event)| log::is_step(event, "ship"))
                    && crate::closing::shipped_in(&entries).is_some_and(|commit|
                        git::is_ancestor(&ctx.root, &commit, &head)
                            && !previous.is_some_and(|base| git::is_ancestor(&ctx.root, &commit, base)))
            }).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let shipped = if shipped.is_empty() {
            String::new()
        } else {
            format!(" Review shipped changes: {}. Decide whether the product or the gate needs a fix.", shipped.join(", "))
        };
        let mut opened = vec![];
        change_backlog(&ctx.root, |text| {
            let mut board = text.to_owned();
            let existing = backlog::items(text);
            for gate in &failures {
                let id = format!("gate-failure-{head}-{}", gate.check);
                let failure = format!("Gate {} failed on {head} during the ", gate.check);
                if existing.iter().any(|item| item.id == id
                    || item.id.starts_with("gate-failure-") && item.what.starts_with(&failure))
                {
                    continue;
                }
                let tail = crate::report::bounded_lines(gate.tail.lines()).join(" / ").replace('|', "&#124;");
                let item = backlog::Item {
                    id,
                    what: format!("{failure}{trigger} pass.{shipped} {tail}"),
                    color: "yellow".into(),
                    state: "todo".into(),
                    ..backlog::Item::default()
                };
                board = backlog::add(&board, &item).map_err(Fail::usage)?;
                opened.push(item.id);
            }
            Ok((!opened.is_empty()).then_some(board))
        }).map_err(|fail| Fail::refuse(
            "backlog",
            format!("the failures are recorded in the blueprint log at line {line}, but the backlog couldn't be updated. {}", fail.why),
            "repair gdd/backlog.md, then use gdd backlog add to open the work from that log line",
        ))?;
        if opened.is_empty() {
            out.say("the backlog already has these gate failures at this commit");
        } else {
            out.say(format!("opened {}. Run gdd backlog list to see the work", opened.join(", ")));
        }
        out.fact("opened", json!(opened));
        out.code = 1;
        Ok(())
    })
}

fn gate_head<'a>(l: &'a Loaded, id: &str) -> R<&'a str> {
    l.state.git.head.as_deref().ok_or_else(|| Fail::missing(
        format!("the branch of {id}"),
        format!("no branch for {id} (work/{id}, gdd-build/{id} or build/{id}): pass --branch or --head"),
    ))
}

fn gate_start(ctx: &Ctx, l: &Loaded, head: &str, out: &mut Out) -> R<String> {
    let start = judged_start(ctx, l, head, out)?;
    if !git::is_ancestor(&ctx.root, &start, head) {
        return Err(Fail::refuse(
            "wrong-start",
            format!("{} doesn't start from <start> {}", git::short(head), git::short(&start)),
            if l.state.progress.checks_on_branch() {
                "restore the change branch on top of the checks commit"
            } else {
                "merge the seal's tip into the change's branch first"
            },
        ));
    }
    Ok(start)
}

fn check_facts(ran: &[gates::Ran]) -> Value {
    json!(ran.iter().map(|r| {
        let mut fact = json!({
            "gate": r.check, "result": r.result(), "seconds": r.seconds, "exit": r.exit,
        });
        if let Some(ids) = &r.junit_failures {
            fact["failure_ids"] = json!(ids);
        }
        fact
    }).collect::<Vec<_>>())
}

fn probe(ctx: &Ctx, l: Loaded, id: &str, at: Option<&Path>, check: Option<&str>, install: bool, out: &mut Out) -> R<()> {
    let label = check.unwrap_or("the row");
    out.say(format!("probe of {label}, with no pass spent. To judge the change, run gdd gates {id}"));
    out.fact("probe", label);
    out.journal = Some(json!({"probe": label}));
    let head = gate_head(&l, id)?.to_owned();
    let start = gate_start(ctx, &l, &head, out)?;
    if l.state.progress.checks_on_branch() {
        super::sealing::check_brief_hashes(&l, &head)?;
    }
    let l = judged_from_start(l, &start, out)?;
    let touched = touched(ctx, &start, &head)?;
    let selected = gate_touch_paths(&l, &touched)?;
    let plan = if let Some(check) = check {
        single_probe_plan(ctx, &l, id, check, &start, &touched, out)?
    } else {
        let mut plan = plan_for(ctx, &l, id, &start, (&touched, &selected, &selected), false, false)?;
        if !plan.iter().any(|gate| gate.check == "seal") {
            plan.insert(0, planned_seal(ctx, &l, &start, &touched)?);
        }
        gates::order(&mut plan, &l.entries);
        plan
    };
    let commands = fill_commands(ctx, &l, id, &start, (&selected, &selected), &plan)?;
    out.journal = Some(json!({"probe": label, "head": head, "start": start}));
    out.fact("head", head.as_str());
    out.fact("start", start.as_str());
    let Judged { ran, skipped, place, outputs, .. } =
        judge(ctx, (l.bp.install().filter(|_| install), l.bp.env()), id, at, &head, (&plan, &commands.filled), &[], &[], Pass::Probe(check), out)?;
    let passed = ran.iter().all(|r| r.passed);
    out.say(format!("probed {} in {place}. Outputs in {}", git::short(&head), outputs.display()));
    out.fact("skipped", skipped);
    out.fact("passed", passed);
    out.code = i32::from(!passed);
    Ok(())
}

fn single_probe_plan(
    ctx: &Ctx, l: &Loaded, id: &str, check: &str, start: &str, touched: &[String], out: &mut Out,
) -> R<Vec<gates::Planned>> {
    let mut plan = vec![planned_seal(ctx, l, start, touched)?];
    if check != "seal" {
        let c = l.bp.check(check).filter(|c| c.kind == "machine").ok_or_else(|| {
            let mut ids = vec!["seal".to_string()];
            ids.extend(l.bp.checks().into_iter()
                .filter(|c| !matches!(c.id.as_str(), "seal" | "hidden") && c.kind == "machine" && c.command.is_some())
                .map(|c| c.id));
            Fail::refuse(
                "unknown-gate",
                format!("{check:?} does not name a machine gate in the blueprint"),
                format!("use gdd gates {id} --only <gate> with one of {}", ids.join(", ")),
            )
        })?;
        if c.command.is_none() {
            return Err(Fail::refuse(
                "bad-blueprint",
                format!("the machine gate {check} has no command"),
                format!("give it a command in {} and have the person approve the plan", l.bp.config_path()),
            ));
        }
        let mut selected = gates::Planned::machine(c, &|specs| {
            git::match_paths(&ctx.root, touched, specs).map(|m| !m.is_empty()).unwrap_or(true)
        });
        if let Some(why) = selected.skipped.take() {
            out.say(format!("the path filter would skip {check} ({why}). The probe runs it anyway"));
        }
        selected.tier = "each round".into();
        plan.push(selected);
    }
    Ok(plan)
}

/// What one run of the gates gave: what the blueprint's install said, what ran, what was left out
/// and why, the kind of place it ran in and where its outputs are.
struct Judged {
    installed: Option<Value>,
    ran: Vec<gates::Ran>,
    skipped: Vec<Value>,
    place: &'static str,
    outputs: PathBuf,
    debt_paid: Vec<Value>,
    debt_found: Vec<Value>,
    slow: Map<String, Value>,
}

struct GateCopy<'a> {
    root: &'a Path,
    dir: PathBuf,
    /// The plan's `env`, which its install and its gates get.
    env: Vec<(String, String)>,
    place: Place,
    _temp: Option<tempfile::TempDir>,
    outputs: PathBuf,
    installed: Option<Value>,
    seal: Vec<gates::Ran>,
}

impl<'a> GateCopy<'a> {
    fn open(ctx: &'a Ctx, id: &str, at: Option<&Path>, (head, env): (&str, Vec<(String, String)>), out: &mut Out) -> R<Self> {
        let outputs = runs_dir(&ctx.root, id, "gates", out)?;
        let (dir, place, _temp) = place_for(ctx, at, head)?;
        Ok(Self { root: &ctx.root, dir, env, place, _temp, outputs, installed: None, seal: vec![] })
    }

    fn install(&mut self, command: Option<&str>, judgment: (&str, &str), out: &mut Out) -> R<()> {
        self.installed = command.map(|cmd| {
            install_in((&self.dir, &self.env), &self.outputs, cmd, judgment, crate::blueprint::CHECK_TIMEOUT, out)
        }).transpose()?;
        Ok(())
    }
}

impl Drop for GateCopy<'_> {
    fn drop(&mut self) {
        if matches!(self.place, Place::Worktree) {
            let _ = git::worktree_remove(self.root, &self.dir);
        }
    }
}

fn affected_paths(copy: &GateCopy<'_>, command: &str, start: &str, head: &str, touched: &[String]) -> Result<Vec<String>, String> {
    let fill = gates::Fill { start, since: start, base: None, sealed: &[], touched };
    let command = gates::fill(command, &fill).map_err(|marker| format!("has an unfilled {marker}"))?;
    let stdout = copy.outputs.join("affected.paths");
    // Reserve the file with the same private-output rules as a gate before passing it to the shell.
    crate::runs::create_new(&stdout).map_err(|error| format!("could not save its paths ({error})"))?;
    let command = format!("(\n{command}\n) > {}", gates::quote(&stdout.to_string_lossy()));
    let output = copy.outputs.join("affected.stderr");
    started("affected", &output);
    let ran = gates::run_check((&copy.dir, &copy.env), "affected", &command, &output, 5,
        crate::blueprint::CHECK_TIMEOUT, gates::PAST_ITS_TIMEOUT);
    if !ran.passed {
        return Err(ran.exit.map_or_else(|| "could not finish".into(), |exit| format!("exited {exit}")));
    }
    let text = std::fs::read_to_string(stdout).map_err(|error| format!("could not read its paths ({error})"))?;
    let candidates: std::collections::BTreeSet<_> = text.lines()
        .map(|line| line.trim_start_matches("./"))
        .filter(|line| !line.trim().is_empty() && !line.starts_with('/') && !line.contains('\0')
            && line.split('/').all(|part| !matches!(part, "" | "." | "..")))
        .map(str::to_string).collect();
    if candidates.is_empty() {
        return Err("printed no usable tracked paths".into());
    }
    let tracked = git::tree_paths(copy.root, head, &candidates).map_err(|why| format!("could not match its paths ({why})"))?;
    let found: Vec<_> = tracked.into_iter().filter(|path| candidates.contains(path)).collect();
    if found.is_empty() { Err("printed no usable tracked paths".into()) } else { Ok(found) }
}

/// Run a plan on one commit: in the directory given, or in a fresh copy with what `install`, the
/// blueprint's, gives it.
#[allow(clippy::too_many_arguments)]
fn judge(
    ctx: &Ctx,
    (install, env): (Option<String>, Vec<(String, String)>),
    id: &str,
    at: Option<&Path>,
    head: &str,
    (plan, commands): (&[gates::Planned], &std::collections::BTreeMap<String, String>),
    reporting: &[String],
    maps: &[String],
    pass: Pass<'_>,
    out: &mut Out,
) -> R<Judged> {
    let command = match &pass {
        Pass::Probe(Some(check)) => format!("gdd gates {id} --only {}", gates::quote(check)),
        Pass::Probe(None) => format!("gdd gates {id} --only"),
        Pass::Project(trigger) => format!("gdd gates --{trigger}"),
        Pass::Change(..) => format!("gdd gates {id}"),
    };
    let probe = matches!(pass, Pass::Probe(_));
    let project = matches!(pass, Pass::Project(_));
    let (debt, prepared) = match pass { Pass::Change(debt, copy) => (debt, copy), _ => (None, None) };
    let ready = prepared.is_some();
    let mut copy = match prepared {
        Some(copy) => *copy,
        None => GateCopy::open(ctx, id, at, (head, env), out)?,
    };
    // The seal runs first in every pass: a probe consults it before spending time preparing the
    // selected check, and nothing the judged copy holds, such as its install script, runs before
    // the seal finds that copy untouched (decision 394).
    let (seal, checks) = plan.split_at(usize::from(plan.first().is_some_and(|gate| gate.check == "seal")));
    let mut debt_paid = Vec::new();
    let mut debt_found = Vec::new();
    let mut ran = std::mem::take(&mut copy.seal);
    if !ready {
        ran = run_checks(
            (&copy.dir, &copy.env, &copy.outputs), (seal, commands), reporting, maps, false, (None, &mut debt_paid, &mut debt_found), out,
        );
    }
    let installed = (|| -> R<_> {
        if ran.iter().any(gates::Ran::blocks) || ((probe || project) && checks.is_empty()) {
            return Ok(None);
        }
        if !ready {
            copy.install(install.as_deref(), (&command, head), out)?;
        }
        ran.extend(run_checks(
            (&copy.dir, &copy.env, &copy.outputs), (checks, commands), reporting, maps, project, (debt, &mut debt_paid, &mut debt_found), out,
        ));
        Ok(copy.installed.take())
    })();
    if let Some(j) = &mut out.journal {
        let checks = check_facts(&ran);
        j["gates"] = checks.clone();
        out.fact("gates", checks);
    }
    let installed = installed?;
    let blocking: Vec<_> = ran.iter().filter(|r| r.blocks()).cloned().collect();
    let skipped = show_skipped(plan, &ran, &blocking, out);
    // "Command not found" in a fresh copy nobody prepared is the copy lacking what the check
    // needs, not the change failing: nothing is written, and no round is counted.
    if !project && at.is_none()
        && install.is_none()
        && let Some(r) = ran
            .iter()
            .find(|r| r.check != "seal" && r.exit == Some(127))
    {
        return Err(Fail::refuse(
            "environment",
            format!(
                "the gate {} ended with exit 127, command not found: the fresh copy lacks what it needs, such as the project's dependencies or the toolchain it pins. It judged nothing, and nothing was written",
                r.check
            ),
            format!(
                "run the gates where the dependencies are installed: {command} --at <a directory with {} checked out, and clean>. For good, the blueprint names the command that installs them (install: <command>) and puts a pinned toolchain first on the gates' PATH (env: PATH: <its bin folder>:$PATH), a change to the blueprint the person approves",
                git::short(head)
            ),
        ));
    }
    let slow = if probe { Map::new() } else { metrics::slow_gates(&Project::open(&ctx.root), &ran) };
    if !slow.is_empty() {
        for run in &ran {
            if let Some(median) = slow.get(&run.check).and_then(|v| v["median_seconds"].as_f64()) {
                out.say(metrics::slow_gate_line(&run.check, run.seconds.unwrap_or_default(), median));
            }
        }
        out.fact("slow_gates", json!(slow));
    }
    Ok(Judged {
        installed,
        ran,
        skipped,
        place: copy.place.label(),
        outputs: copy.outputs.clone(),
        debt_paid,
        debt_found,
        slow,
    })
}

/// The checks an urgent change may leave for afterwards: those the blueprint's `emergency` lists
/// in the copy and in the main branch as well, so an edit of the copy alone opens nothing.
pub(super) fn leavable(ctx: &Ctx, bp: &Blueprint) -> R<Vec<String>> {
    let main = git::branch_ref(&git::main_branch(&ctx.root));
    let on_main = Project::open(&ctx.root).checked_blueprint_at(&main)?.map(|b| b.may_leave()).unwrap_or_default();
    Ok(bp.may_leave().into_iter().filter(|c| on_main.contains(c)).collect())
}

/// The one blueprint the emergency gate reads, as its blob: the one of the person's last
/// approval, which the main branch has to hold, and the copy too where a check is left. An agent
/// that commits another blueprint, names another branch as the main one or voids that approval
/// opens nothing: no older approval stands in for the last.
pub(super) fn approved_blueprint(ctx: &Ctx, project: &Project, in_copy_too: bool) -> R<(usize, String)> {
    let main = git::main_branch(&ctx.root);
    let main_ref = git::branch_ref(&main);
    project.checked_blueprint_at(&main_ref)?;
    let copy = in_copy_too.then(|| project.blueprint()).transpose()?;
    let in_copy = copy.as_ref().and_then(|bp| project.config_blob_in_copy(bp).ok());
    let on_main = project.config_blob_at(&main_ref);
    let approve = || format!("show the person the plan and record their approval: {}", project.approval_command());
    let (wrong, way) = match project.last_blueprint_approval().and_then(|(line, blob)| blob.map(|b| (line, b))) {
        None => (
            "the blueprint has no approval of the person's that counts now".to_string(),
            approve(),
        ),
        Some((_, approved)) if in_copy_too && in_copy.as_ref() != Some(&approved) => (
            "the blueprint in this copy is not the one the person last approved".to_string(),
            approve(),
        ),
        Some((_, approved)) if on_main.as_ref() != Some(&approved) => (
            format!("the blueprint in {main} is not the one the person last approved"),
            format!("the blueprint they approved reaches {main} as any change to it does, shipped with their yes; then run this again"),
        ),
        Some(approved) => return Ok(approved),
    };
    Err(Fail::refuse(
        "needs-approval",
        format!("{wrong}: a waiver to leave a gate for afterwards uses the last approved blueprint"),
        way,
    ))
}

/// How a change takes in what reached the main branch after it started.
fn take_main_in(l: &Loaded, id: &str, main: &str) -> String {
    if l.state.git.seal_tip.is_some() {
        format!("gdd seal {id} --merge-main, then merge the seal into the change's branch")
    } else {
        format!("merge {main} into the change's branch")
    }
}

/// Take out of a plan what a person left for afterwards: a check an urgent change may leave, with
/// its waiver in this log. Returns the checks left. A waiver of a check the blueprint doesn't
/// list, or no longer lists, changes nothing: the check runs. The list is read from one
/// blueprint, the one the person last approved, and what an emergency may leave is set
/// beforehand: the commit these gates judge holds that blueprint too, or the change started
/// under an earlier one and takes the main branch in first.
fn leave(
    ctx: &Ctx,
    l: &Loaded,
    copy: &Blueprint,
    id: &str,
    head: &str,
    plan: &mut [gates::Planned],
) -> R<Vec<String>> {
    if l.bp.gate_key() == "gates" && l.state.progress.color_now() == Some("red") {
        return Ok(vec![]);
    }
    let leavable = leavable(ctx, copy)?;
    let mut left = vec![];
    for p in plan.iter_mut().filter(|p| p.skipped.is_none() && leavable.contains(&p.check)) {
        if l.state.progress.setup_gates.contains(&p.check) {
            continue;
        }
        let Some(w) = l.state.progress.left_by(&p.check) else {
            continue;
        };
        let (_, approved) = approved_blueprint(ctx, &l.project, true)?;
        if l.project.config_blob_at(head).as_ref() != Some(&approved) {
            let main = git::main_branch(&ctx.root);
            return Err(Fail::refuse(
                "needs-approval",
                format!(
                    "the blueprint at {}, the commit these gates judge, is not the one the person last approved: what an urgent change may leave is set before it starts, in the blueprint it carries",
                    git::short(head)
                ),
                format!(
                    "the change takes in the blueprint they approved: {}, then gdd gates {id}",
                    take_main_in(l, id, &main)
                ),
            ));
        }
        p.skipped = Some(format!(
            "{} left it for afterwards (waiver, line {}): the change owes it once it ships",
            w.who, w.line
        ));
        left.push(p.check.clone());
    }
    Ok(left)
}

/// Pay with the waiver's corroborated blueprint, or record the approved main blob used instead.
fn owed_from(ctx: &Ctx, l: &Loaded, id: &str, check: &str) -> R<(Blueprint, Option<String>)> {
    use crate::project::WaiverApproval;
    let p = &l.state.progress;
    let approval = p.left_by(check).map(|w| {
        let journal = crate::journal::read(&l.project.journal_path(id));
        l.project.waiver_approval(w, p, &l.entries, &journal)
    });
    let (blob, from_main) = match approval {
        Some(WaiverApproval::Confirmed(blob)) => (blob.to_owned(), false),
        Some(WaiverApproval::Unresolved(why)) => return Err(Fail::refuse(
            "ambiguous-approval",
            format!("{id} owes {check}: {why}"),
            format!("tell the person that {check} is still owed. Recover its approval history and judged commit where available; no replacement gate ran"),
        )),
        _ => (approved_blueprint(ctx, &l.project, false)?.1, true),
    };
    match l.project.blueprint_blob(&blob) {
        Some(bp) => Ok((bp, from_main.then_some(blob))),
        None => Err(Fail::missing(
            format!("the blueprint {blob}"),
            format!(
                "{id} owes {check}, left under the blueprint {}, which this repository doesn't hold: fetch it first. Until then {id} takes no yes, and a person's no still closes it: {}",
                git::short(&blob),
                crate::closing::verdict_command(id)
            ),
        )),
    }
}

/// What a change owes once it shipped: the checks an emergency left, each one by its id, run on
/// the commit its gates judged and in the same kind of place. It is no round and uses no cap.
/// Pass or fail, the change owes nothing after it: a check that fails counts against it, as a
/// revert does, and is fixed by a change of its own.
fn owed_gates(ctx: &Ctx, l: &Loaded, id: &str, at: Option<&Path>, list: bool, prepare: bool, out: &mut Out) -> R<()> {
    let p = &l.state.progress;
    let owes = p.owes();
    let held = |commit: &String| git::commit_of(&ctx.root, commit).is_some();
    let judged = p.last_gates.as_ref().and_then(|g| g.head.clone()).filter(held);
    // Once the repository no longer holds the commit its gates judged, as after a squash with the
    // branch gone, it runs on the commit of the main branch the change shipped in.
    let Some(head) = judged.clone().or_else(|| p.shipped_in.clone().filter(held)) else {
        return Err(Fail::missing(
            format!("the commit the gates of {id} judged"),
            format!(
                "this repository holds neither it nor a commit the change shipped in, and what the change owes runs on one of them: fetch it first. Until then {id} takes no yes, and a person's no still closes it: {}",
                crate::closing::verdict_command(id)
            ),
        ));
    };
    let on = match judged {
        Some(_) => "the commit its gates judged",
        None => "the commit it shipped in, since the one its gates judged is gone",
    };
    let mut plan = vec![];
    let (mut install, mut env) = (None, vec![]);
    let mut from_main = Map::new();
    for (n, check) in owes.iter().enumerate() {
        let (bp, fallback) = owed_from(ctx, l, id, check)?;
        if !list && check == "hidden" {
            check_hidden_examples(ctx, id, &bp, &head, sealed_hidden_commit(l), !bp.front["hidden"].is_null())?;
        }
        if let Some(blob) = fallback {
            from_main.insert(check.clone(), json!(blob));
        }
        // They were left under one approved blueprint as a rule: its install is the first one's.
        if n == 0 {
            (install, env) = (bp.install(), bp.env());
        }
        let Some(mut gate) = bp.check(check).filter(|c| c.kind == "machine" && c.command.is_some()) else {
            return Err(Fail::refuse(
                "bad-blueprint",
                format!(
                    "{id} owes {check}, and the blueprint the person last approved doesn't define it as a machine gate with a command: what was left is run, never dropped"
                ),
                format!(
                    "tell the person: until a blueprint they approve defines {check} again it takes no yes, and their no still closes it: {}",
                    crate::closing::verdict_command(id)
                ),
            ));
        };
        gate.runs = "each round".into();
        plan.push(gates::Planned::machine(gate, &|_| true));
    }
    let start = p.last_gates.as_ref().map_or(String::new(), |g| g.start.clone());
    gates::order(&mut plan, &[]);
    let paths = if plan.iter().any(|p| p.command.contains("<touched>")) {
        touched(ctx, &start, &head)?
    } else {
        vec![]
    };
    let commands = fill_commands(ctx, l, id, &start, (&paths, &paths), &plan)?;
    if list {
        list_gates(&plan, &commands.filled, out);
        return Ok(());
    }
    // Nothing stops the rest here: every check it owes runs, whatever another one gives, since
    // they are all of one tier and the seal is never owed. None of them only reports: what it
    // owed passes or fails.
    let Judged { installed, ran, place, outputs, slow, .. } =
        judge(ctx, (install.filter(|_| prepare), env), id, at, &head, (&plan, &commands.filled), &[], &[], Pass::Change(None, None), out)?;
    let mut m = obj(vec![
        ("step", json!("gates")),
        ("start", json!(start)),
        ("where", json!(place)),
        ("head", json!(head)),
        ("gates", json!(ran.iter().map(gates::Ran::to_json).collect::<Vec<_>>())),
        ("owed", json!(true)),
    ]);
    if let Some(i) = installed {
        m.insert("install".into(), i);
    }
    if !slow.is_empty() {
        m.insert("slow_gates".into(), json!(slow));
    }
    let line = write(l, id, &new_event(id, "step", &time::now_string(), m))?;
    out.say(format!(
        "ran what {id} owed on {}, {on}, in {place}; wrote the gates step, line {line}, with owed; outputs in {}",
        git::short(&head),
        outputs.display()
    ));
    let failed: Vec<&str> = ran.iter().filter(|r| !r.passed).map(|r| r.check.as_str()).collect();
    if failed.is_empty() {
        out.say(format!("{id} owes nothing now"));
        // The item a waiver named may keep other work in sight too: setting it is the
        // orchestrator's, never the layer's.
        let mut items: Vec<&str> = owes.iter().filter_map(|c| p.left_by(c)).map(|w| w.backlog.as_str()).collect();
        items.sort();
        items.dedup();
        for item in items.iter().filter(|item| !item.is_empty()) {
            out.say(format!(
                "its waiver named {item} in the backlog to keep this in sight: where nothing else waits on that item, gdd backlog done {item}"
            ));
        }
    } else {
        out.say(format!(
            "{} failed, and it is recorded: {id} owes nothing more, and from here on it waits for the person's verdict and never closes by itself. The fix is a change of its own: tell the person, then gdd brief <new id> --fixes {id} --paths <path>...",
            failed.join(", ")
        ));
        out.code = 1;
    }
    out.fact("head", json!(head));
    out.fact("start", json!(start));
    if !from_main.is_empty() {
        out.journal = Some(json!({"owed_from_main": from_main}));
    }
    out.fact("owed", true);
    out.fact("passed", failed.is_empty());
    out.fact("line", line);
    Ok(())
}

/// How a gates step says it left out a check that only reports, for the map it gave before.
pub(super) const STILL_MAPS: &str = "still maps it";

/// The gates line whose output of a check that only reports still maps the product: its last run,
/// passed, on the commit the review judged. One that failed, ran on another product, or comes before
/// gates that sent the tests back maps nothing of this one (decision 154).
fn still_maps(l: &Loaded, check: &str) -> Option<usize> {
    let fix = l.state.progress.checks_fix.as_ref().filter(|f| !f.from_gates)?;
    l.bp.check(check).filter(|c| c.reports())?;
    let line = last_ran(l, check)?;
    let (_, v) = log::events(&l.entries).into_iter().find(|(n, _)| *n == line)?;
    let ran = v["gates"].as_array()?.iter().find(|g| str_of(g, "gate") == check)?;
    (v["head"].as_str() == fix.head.as_deref() && str_of(ran, "result") == "pass").then_some(line)
}

/// The line of the last gates step where a check ran.
pub(super) fn last_ran(l: &Loaded, check: &str) -> Option<usize> {
    log::events(&l.entries)
        .into_iter()
        .rev()
        .find(|(_, v)| {
            step(v) == "gates"
                && v["gates"]
                    .as_array()
                    .is_some_and(|g| g.iter().any(|g| str_of(g, "gate") == check))
        })
        .map(|(line, _)| line)
}

/// Tests on the seal also count for touch activation, even though the build diff starts there.
pub(super) fn gate_touch_paths(l: &Loaded, touched: &[String]) -> R<Vec<String>> {
    let mut selected = touched.to_vec();
    if l.bp.gate_key() == "gates" {
        let sealed = l.state.progress.checks_sealed.keys().cloned().collect();
        selected.extend(super::sealing::test_files(l, &l.bp, sealed)?);
        selected.sort();
        selected.dedup();
    }
    Ok(selected)
}

/// The repository's own plumbing at its root, which tells git what to ignore and editors how to indent:
/// it ships nothing, so no touch gate has to watch it, even on red. Vivarium's first builder ignored `target/`
/// and `node_modules/`, and the layer asked for another checks round for it.
fn plumbing(path: &str) -> bool {
    matches!(path, ".gitignore" | ".editorconfig")
}

pub(super) fn uncovered_red_paths(l: &Loaded, paths: &[String]) -> R<Vec<String>> {
    let gates = l.bp.checks();
    let watching = || gates.iter().filter(|gate| gates::product_touch_gate(&l.bp, gate));
    if paths.is_empty() || watching().any(|gate| gate.when.is_empty()) {
        return Ok(vec![]);
    }
    let tests = super::sealing::test_files(l, &l.bp, paths.to_vec())?;
    let judges = gates::judge_paths(&l.project.root, &l.bp, l.state.progress.start.as_deref())
        .map_err(Fail::usage)?;
    let paths = paths.iter().filter(|path| !path.ends_with(".feature") && !plumbing(path)
        && !tests.contains(path) && !super::sealing::judges_every_change(path)
        && !gates::ci_path(path) && !judges.iter().any(|judge| path.eq_ignore_ascii_case(judge)))
        .cloned().collect();
    super::brief::unwatched_paths(
        &l.project.root, paths, watching().map(|gate| gate.when.as_slice()),
    )
}

/// The gates that apply to the change, with the seal's checks before they run.
fn plan_for(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    start: &str,
    (touched, direct, selected): (&[String], &[String], &[String]),
    include_hidden: bool,
    fallback: bool,
) -> R<Vec<gates::Planned>> {
    let color = l
        .state
        .progress
        .color
        .clone()
        .unwrap_or_else(|| "yellow".into());
    let modern = l.bp.gate_key() == "gates";
    let paths_for = |form| if form { direct } else { selected };
    let matches: BTreeMap<_, _> = if modern {
        l.bp.checks().into_iter()
            .filter(|gate| gate.kind == "machine" && gate.id != "seal" && gate.triggered_by("touch") && !gate.when.is_empty())
            .map(|gate| (gate.scope.iter().copied().max() == Some(crate::blueprint::Scope::Form), gate.when))
            .collect::<std::collections::BTreeSet<_>>().into_iter()
            .map(|(form, when)| {
                let paths = git::match_paths(&ctx.root, paths_for(form), &when).ok();
                ((form, when), paths)
            }).collect()
    } else {
        BTreeMap::new()
    };
    let touched_by = |gate: &crate::blueprint::Check| {
        fallback || if modern {
            let form = gate.scope.iter().copied().max() == Some(crate::blueprint::Scope::Form);
            matches.get(&(form, gate.when.clone())).and_then(Option::as_ref).is_none_or(|paths| !paths.is_empty())
        } else {
            git::match_paths(&ctx.root, selected, &gate.when).map(|paths| !paths.is_empty()).unwrap_or(true)
        }
    };
    let zone_checks = if l.bp.gate_key() == "checks" {
        legacy_zone_gates(ctx, l, id, start, touched)?
    } else {
        vec![]
    };
    let color = if l.state.git.nature_expands.is_empty() { &color } else { crate::higher(&color, "yellow") };
    let mut plan = gates::plan(&l.bp, color, &touched_by, &zone_checks);
    if modern {
        for gate in plan.iter_mut().filter(|gate| gate.check != "seal") {
            let form = gate.scope == Some(crate::blueprint::Scope::Form);
            let paths = if gate.looks_at.is_empty() {
                paths_for(form)
            } else {
                matches.get(&(form, gate.looks_at.clone())).and_then(Option::as_deref).unwrap_or_default()
            };
            gate.selected_by = paths.iter().take(50).cloned().collect();
        }
    }
    if fallback {
        for gate in plan.iter_mut().filter(|gate| gate.check != "seal" && gate.skipped.is_none()) {
            if let Some(whole) = l.bp.check(&gate.check).and_then(|gate| gate.run_whole) {
                gate.command = whole;
            }
        }
    }
    if l.state.progress.nature() == "new" && log_kind(id) == LogKind::Change
        && plan.iter().any(|gate| l.bp.check(&gate.check).is_some_and(|gate| gate.why.as_deref() == Some("floor")))
        && !crate::ship::has_shipped_new(&l.project, Some(id))
    {
        for gate in &mut plan {
            if gate.skipped.as_deref().is_some_and(|why| why.starts_with(gates::NOT_TOUCHED))
                && l.bp.check(&gate.check).is_some_and(|gate| gate.why.as_deref() == Some("floor"))
            {
                gate.skipped = None;
            }
        }
    }
    if !include_hidden {
        plan.retain(|gate| gate.check != "hidden");
    }
    if plan.iter().any(|gate| super::sealing::mutation_gate(&l.bp, &gate.check)) {
        let files = mutation_tests(ctx, l, start)?;
        for gate in plan.iter_mut().filter(|gate| super::sealing::mutation_gate(&l.bp, &gate.check)) {
            let selected = gates::paths_for(&ctx.root, &files, &gate.looks_at).map_err(Fail::usage)?;
            gate.skipped = selected.is_empty().then(|| gates::NO_TOUCHED_TESTS.into());
            gate.selected_by = selected.iter().take(50).cloned().collect();
            if l.bp.gate_key() == "checks" {
                gate.tier = "before review".into();
            }
        }
    }
    // The seal's command names what it protects as it is spelled: a path that differs only by
    // case gets past it, and on a disk that doesn't tell case apart it is the protected file.
    if let Some(seal) = plan.iter_mut().find(|p| p.check == "seal") {
        *seal = planned_seal(ctx, l, start, touched)?;
    }
    // A check whose `runs` is neither tier would be left out without a word, and the gates
    // could pass without it: a slip of the pen in the blueprint is no way to drop a check.
    if let Some(p) = plan
        .iter()
        .find(|p| p.check != "seal" && p.tier != "each round" && p.tier != "before review")
    {
        return Err(Fail::refuse(
            "bad-blueprint",
            format!(
                "the gate {} runs {:?} in the blueprint, which is neither `each round` nor `before review`: as written it would never run",
                p.check, p.tier
            ),
            format!(
                "correct its tier in {}, have the person approve the plan, then run gdd gates {id}", l.bp.config_path()
            ),
        ));
    }
    Ok(plan)
}

fn planned_seal(ctx: &Ctx, l: &Loaded, start: &str, touched: &[String]) -> R<gates::Planned> {
    let mut seal = gates::Planned::seal(&l.bp);
    if l.state.progress.checks_on_branch() {
        seal.command = ":".into();
        let head = gate_head(l, &l.state.id)?;
        let main = l.state.git.main_tip.as_deref().and_then(|main| git::merge_base(&ctx.root, head, main));
        let judges = gates::judge_paths(&ctx.root, &l.bp, l.state.git.main_tip.as_deref()).map_err(Fail::usage)?;
        let p = &l.state.progress;
        let changed = touched.iter().filter(|file| {
            let new_scenario = file.ends_with(".feature") && !p.brief_files.contains_key(*file)
                && !p.checks_sealed.contains_key(*file);
            new_scenario || super::sealing::judges_every_change(file)
                || judges.iter().any(|judge| file.eq_ignore_ascii_case(judge))
        });
        seal.fails_for = super::sealing::brief_hash_problem(l, head).or_else(|| {
            changed.into_iter().find(|file| {
                main.as_deref().is_none_or(|main| git::blob_at(&ctx.root, head, file) != git::blob_at(&ctx.root, main, file))
            }).map(|file| format!("what judges the change was touched: {file}"))
        });
        return Ok(seal);
    }
    let protects_tests = super::sealing::protected(l, touched).map_err(Fail::usage)?;
    seal.fails_for = super::sealing::seal_problem(ctx, l, start, touched, protects_tests)?;
    Ok(seal)
}

fn legacy_zone_gates(ctx: &Ctx, l: &Loaded, id: &str, start: &str, touched: &[String]) -> R<Vec<String>> {
    let merged_main = l.state.progress.checks_on_branch().then(|| {
        git::merge_base(&ctx.root, l.state.git.head.as_deref()?, l.state.git.main_tip.as_deref()?)
    }).flatten();
    let start = merged_main.as_deref().unwrap_or(start);
    let mut zone_checks = vec![];
    let (hit, _) = color::sort_paths(&ctx.root, &l.bp, touched)
        .map_err(|e| Fail::missing("the zones of the paths it touched", e))?;
    for z in l.bp.zones() {
        let (true, Some(file)) = (hit.contains_key(&z.id), &z.gates) else {
            continue;
        };
        // A gates file that isn't there would leave the zone's own checks out without a word.
        let Some(text) = git::blob_bytes(&ctx.root, start, file) else {
            let main = git::main_branch(&ctx.root);
            let fix = if git::blob_bytes(&ctx.root, &git::branch_ref(&main), file).is_none() {
                "write it, or take the zone's gates field out of the blueprint, with the person's yes".to_string()
            } else {
                format!(
                    "it reached {main} after the change started: {}",
                    take_main_in(l, id, &main)
                )
            };
            return Err(Fail::refuse(
                "bad-blueprint",
                format!(
                    "the change touches zone {}, whose rules file {file} isn't in its start {}: the zone's own gates would never run",
                    z.id,
                    git::short(start)
                ),
                fix,
            ));
        };
        let text = String::from_utf8_lossy(&text);
        zone_checks.extend(gates::zone_gate_checks(&text));
    }
    Ok(zone_checks)
}

/// Mutation targets come from the whole change, including the checks role's work.
fn mutation_tests(ctx: &Ctx, l: &Loaded, start: &str) -> R<Vec<String>> {
    let paths = if l.state.id == "blueprint" {
        git::out(&ctx.root, &["ls-tree", "-r", "-z", "--name-only", start])
            .map_err(Fail::usage)?.split_terminator('\0').map(str::to_owned).collect()
    } else {
        let Some(head) = l.state.git.head.as_deref() else { return Ok(vec![]) };
        let from = l.state.git.main_tip.as_deref().or(l.state.progress.base.as_deref()).unwrap_or(start);
        touched(ctx, from, head)?
    };
    super::sealing::test_files(l, &l.bp, paths)
}

struct GateCommands<'a> {
    filled: BTreeMap<String, String>,
    start: &'a str,
    since: String,
    base: Option<String>,
    sealed: Vec<String>,
}

impl GateCommands<'_> {
    fn fill(&self, command: &str, touched: &[String]) -> Result<String, String> {
        gates::fill(command, &gates::Fill {
            start: self.start, since: &self.since, base: self.base.as_deref(),
            sealed: &self.sealed, touched,
        })
    }
}

/// Fill each applicable gate's command and reject missing arguments before any gate runs.
fn fill_commands<'a>(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    start: &'a str,
    (direct, touched): (&[String], &[String]),
    plan: &[gates::Planned],
) -> R<GateCommands<'a>> {
    let mut sealed = Vec::new();
    if !l.state.progress.checks_on_branch() && plan.iter().any(|p| p.check == "seal") {
        sealed = super::sealing::sealed_paths(l, super::sealing::protected(l, touched).map_err(Fail::usage)?, touched)?;
        let judges = gates::judge_paths(&ctx.root, &l.bp, Some(start)).map_err(Fail::usage)?;
        sealed.extend(judges.into_iter().map(|path| format!(":(literal){path}")));
    }
    let base = l
        .state
        .progress
        .base
        .clone()
        .filter(|b| log::is_hash(b) && git::commit_of(&ctx.root, b).is_some());
    let project = l.state.id == "blueprint";
    // A project pass has no change baseline. A git diff from the empty tree sees every path.
    let since = if project && plan.iter().any(|p| p.command.contains("<since>")) {
        git::out(&ctx.root, &["hash-object", "-t", "tree", "/dev/null"]).map_err(Fail::usage)?
    } else {
        start.to_owned()
    };
    let mut commands = GateCommands {
        filled: BTreeMap::new(), start, since, base: base.or_else(|| project.then(|| start.to_owned())), sealed,
    };
    let mutation = plan.iter().any(|gate| gate.skipped.is_none() && super::sealing::mutation_gate(&l.bp, &gate.check))
        .then(|| mutation_tests(ctx, l, start)).transpose()?;
    for p in plan.iter().filter(|p| p.skipped.is_none()) {
        let raw = if p.check == "seal" && p.command.is_empty() { gates::SEAL_COMMAND } else { &p.command };
        let paths = if raw.contains("<touched>") {
            let paths = if super::sealing::mutation_gate(&l.bp, &p.check) {
                mutation.as_deref().unwrap_or_default()
            } else if l.bp.gate_key() == "gates" && p.scope == Some(crate::blueprint::Scope::Form) {
                direct
            } else {
                touched
            };
            gates::paths_for(&ctx.root, paths, &p.looks_at).map_err(|why| Fail::refuse(
                "bad-blueprint",
                format!("git could not match the files gate {} looks at: {why}", p.check),
                format!("check its looks_at pathspecs in {}, then run gdd gates {id} again", l.bp.config_path()),
            ))?
        } else {
            std::borrow::Cow::Borrowed(touched)
        };
        let filled = commands.fill(raw, &paths).map_err(|held| {
            Fail::refuse(
                "unfilled",
                format!(
                    "the command of the gate {} holds {held}. The layer fills <start>, <since>, <base>, <touched> and <sealed paths> when it has their values",
                    p.check
                ),
                format!(
                    "write the gate's real command in {}, have the person approve the plan, then run gdd gates {id}", l.bp.config_path()
                ),
            )
        })?;
        commands.filled.insert(p.check.clone(), filled);
    }
    Ok(commands)
}

/// A checked directory or a fresh copy at the given commit. Keep its temporary folder alive
/// while the gates run.
fn place_for(
    ctx: &Ctx,
    at: Option<&Path>,
    head: &str,
) -> R<(PathBuf, Place, Option<tempfile::TempDir>)> {
    match at {
        Some(d) => {
            git::clean_at(d, head).map_err(|e| {
                Fail::refuse(
                    "wrong-commit",
                    format!("{}: {e}", d.display()),
                    "check out the change's head in a clean directory, or leave out --at",
                )
            })?;
            let place = if std::env::var("CI").is_ok() {
                Place::Ci
            } else {
                Place::Checked
            };
            Ok((d.to_path_buf(), place, None))
        }
        None => {
            let tmp = tempfile::Builder::new()
                .prefix("gdd-gates-")
                .tempdir()
                .map_err(|e| Fail::missing("a temporary folder for the gates", e.to_string()))?;
            let d = tmp.path().join("tree");
            match git::worktree_add(&ctx.root, &d, head) {
                Ok(()) => Ok((d, Place::Worktree, Some(tmp))),
                Err(worktree) => {
                    let clone = tmp.path().join("clone");
                    git::clone_at(&ctx.root, &clone, head).map_err(|e| {
                        Fail::missing(
                            format!("a worktree or clone of {head}"),
                            format!("{worktree}\n{e}"),
                        )
                    })?;
                    Ok((clone, Place::Clone, Some(tmp)))
                }
            }
        }
    }
}

/// Give a fresh copy what the checks need, with the blueprint's `install`, in the seconds a check
/// with no `timeout` gets. If it fails, or is stopped there, the copy can't judge anything, and
/// that isn't the change failing: nothing is written, no round counts.
fn install_in(
    (dir, env): (&Path, &[(String, String)]),
    outputs: &Path,
    cmd: &str,
    (command, head): (&str, &str),
    timeout: u64,
    out: &mut Out,
) -> R<Value> {
    let file = outputs.join("install.out");
    started("install", &file);
    let r = gates::run_check((dir, env), "install", cmd, &file, 5, timeout, gates::PAST_AN_INSTALL);
    let said = format!(
        "{:<10} {} exit {} in {} s",
        "install",
        if r.passed { "done" } else { "FAILED" },
        r.exit
            .map(|e| e.to_string())
            .unwrap_or_else(|| "none".into()),
        r.seconds.unwrap_or(0.0),
    );
    eprintln!("{said}, output in {}", file.display());
    out.say(said);
    if !r.passed {
        return Err(Fail::refuse(
            "environment",
            format!(
                "the fresh copy couldn't be prepared: the blueprint's install, `{cmd}`, ended with exit {}: {}. The gates that need the install did not run and no gates step was written. Its output is in {}",
                r.exit
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "none".into()),
                r.tail.lines().last().unwrap_or(""),
                outputs.join("install.out").display()
            ),
            format!(
                "if it is the environment (no network, a registry that is down), try once more, or run the gates where the dependencies are installed: {command} --at <a directory with {} checked out, and clean>. Exit 127 is a command the copy can't find: a toolchain the project pins goes first on the gates' PATH through the plan's env (env: PATH: <its bin folder>:$PATH), a change to the plan the person approves. If the change broke it, it is the builder's to fix: tell the person",
                git::short(head)
            ),
        ));
    }
    Ok(json!({"command": cmd, "seconds": r.seconds, "exit": r.exit}))
}

/// Said on standard error as a check starts, with the file its output goes to: a whole suite can
/// take many minutes, and the gates' own lines come only at their end (decision 216).
fn started(check: &str, output: &Path) {
    eprintln!("{check:<10} started, output in {}", output.display());
}

struct DebtComparison<'a> {
    root: &'a Path,
    plan: &'a [gates::Planned],
    commands: &'a GateCommands<'a>,
    base: Option<String>,
    install: Option<String>,
    env: Vec<(String, String)>,
    pieces: BTreeMap<String, Vec<String>>,
    outstanding: Vec<backlog::Debt>,
    paid: Vec<backlog::Debt>,
}

/// Compare with the portion of main the branch has taken in. A seal still uses its recorded
/// merges, because its new checks do not establish that they failed beforehand.
fn debt_base(l: &Loaded) -> Option<String> {
    let journal = crate::journal::read(&l.project.journal_path(&l.state.id));
    let written = crate::journal::lines_written(&journal, &l.entries);
    let mut events = log::events(&l.entries).into_iter().filter(|(line, _)| written.contains(line));
    let (_, brief) = events.find(|(_, event)| log::is_step(event, "brief") && log::result(event) != "stopped")?;
    if l.state.progress.checks_on_branch() {
        let base = brief["color"]["base"].as_str().filter(|at| log::is_hash(at))?;
        let root = &l.project.root;
        let main = l.state.git.main_tip.as_deref()?;
        let head = l.state.git.head.as_deref()?;
        if git::is_ancestor(root, main, head) && git::is_ancestor(root, base, main) {
            return Some(main.into());
        }
        // An older base by itself proves no merge: the builder could have started where a
        // failure existed after briefing and main has since fixed it.
        let merged = git::first_parents(root, base, head).ok()?.iter().rev().find_map(|commit| {
            git::parents(root, commit).into_iter().skip(1).find(|parent| {
                git::is_ancestor(root, parent, main) && git::is_ancestor(root, base, parent)
            })
        });
        return merged.or_else(|| Some(base.into()));
    }
    let merged = events.rfind(|(_, event)| {
        log::kind(event) == "seal" && str_of(event, "why").starts_with("merged ")
    });
    let base = match merged {
        Some((_, event)) => event["to"].as_str(),
        None => brief["seal"].as_str().or_else(|| brief["color"]["base"].as_str()),
    };
    base.filter(|commit| log::is_hash(commit)).map(str::to_owned)
}

fn comparison_debt<'a>(
    l: &'a Loaded, paths: &[String], plan: &'a [gates::Planned],
    commands: &'a GateCommands<'a>,
) -> R<Option<DebtComparison<'a>>> {
    let compares: Vec<_> = plan.iter().filter(|p| {
        p.check != "seal" && p.skipped.is_none()
            && l.bp.front[l.bp.gate_key()].as_array().into_iter().flatten()
                .any(|gate| gate["id"] == p.check && gate["debt"] == "compare")
    }).collect();
    if compares.is_empty() {
        return Ok(None);
    }
    let main = git::branch_ref(&l.state.git.main);
    let root = &l.project.root;
    let problem = |why| Fail::refuse("bad-debt", why, "fix the path patterns in gdd/debt.md on main and bring the seal up to date");
    let mut pieces = BTreeMap::new();
    let mut outstanding = Vec::new();
    let mut paid = Vec::new();
    let (rows, payments) = backlog::debt_status(&l.project, &main);
    for plan in compares {
        let seen = gates::paths_for(root, paths, &plan.looks_at).map_err(&problem)?;
        for (source, relevant) in [(&rows, &mut outstanding), (&payments, &mut paid)] {
            for row in source.iter().filter(|row| row.kind == "failures" && row.gate == plan.check) {
                if !git::match_paths(root, &seen, std::slice::from_ref(&row.piece)).map_err(&problem)?.is_empty() {
                    relevant.push(row.clone());
                }
            }
        }
        pieces.insert(plan.check.clone(), seen.into_owned());
    }
    Ok(Some(DebtComparison {
        root, plan, commands, base: debt_base(l),
        install: l.bp.install(), env: l.bp.env(), pieces, outstanding, paid,
    }))
}

impl DebtComparison<'_> {
    fn reproduce(&self, base: &str, gate: &gates::Planned, command: &str, output: &Path, out: &mut Out) -> Option<(std::collections::BTreeSet<String>, PathBuf)> {
        let tmp = tempfile::tempdir().ok()?;
        let dir = tmp.path().join("tree");
        git::clone_at(self.root, &dir, base).ok()?;
        if let Some(install) = &self.install {
            let path = output.with_extension("base-install.out");
            started("install (base)", &path);
            if !gates::run_check((&dir, &self.env), "install", install, &path, 5, crate::blueprint::CHECK_TIMEOUT, gates::PAST_AN_INSTALL).passed {
                return None;
            }
        }
        // Recreate the gate's inputs in the same dependency order as the judged pass.
        let active = || self.plan.iter().filter(|p| p.check != "seal" && p.skipped.is_none());
        let mut dependencies: std::collections::BTreeSet<_> = gate.after.iter().map(String::as_str).collect();
        for producer in active().rev() {
            if dependencies.contains(producer.check.as_str()) {
                dependencies.extend(producer.after.iter().map(String::as_str));
            }
        }
        for producer in active().filter(|p| dependencies.contains(p.check.as_str())) {
            let path = output.with_extension(format!("base-{}.out", producer.check));
            let command = self.commands.filled.get(&producer.check)?;
            started(&format!("{} (base)", producer.check), &path);
            let mut run = super::inventory::with_junit(&dir, producer.junit.as_deref(), &path, || {
                gates::run_check((&dir, &self.env), &producer.check, command, &path, 5, producer.timeout, gates::PAST_ITS_TIMEOUT)
                    .failing_for(producer.fails_for.as_ref())
            });
            run.failing_on(&path, &producer.fails_on);
            if !run.passed {
                if producer.junit.is_some() && run.junit_failures.is_none() {
                    out.say(format!("{} on base. {}", producer.check, run.tail.lines().last().unwrap_or_default()));
                }
                return None;
            }
        }
        let path = output.with_extension("base.out");
        started(&format!("{} (base)", gate.check), &path);
        let mut run = super::inventory::with_junit(&dir, gate.junit.as_deref(), &path, || {
            gates::run_check((&dir, &self.env), &gate.check, command, &path, 5, gate.timeout, gates::PAST_ITS_TIMEOUT)
        });
        if run.failing_on(&path, &gate.fails_on) || gate.fails_for.is_some() {
            return None;
        }
        if gate.junit.is_some() {
            if run.junit_failures.is_none() {
                out.say(format!("{} on base. {}", gate.check, run.tail.lines().last().unwrap_or_default()));
            }
            return matches!(run.exit, Some(0..=125)).then_some((run.junit_failures?, path.with_extension("xml")));
        }
        if run.passed || !matches!(run.exit, Some(1..=125)) {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        let (ids, _) = super::inventory::failure_lines(&String::from_utf8_lossy(&bytes), gate.custom_failure_ids);
        Some((ids, path))
    }
}

fn compare_failures(
    ran: &mut gates::Ran, gate: &gates::Planned, command: &str, output: &Path, debt: &DebtComparison<'_>,
    (paid, found): (&mut Vec<Value>, &mut Vec<Value>), out: &mut Out,
) {
    let Some(pieces) = debt.pieces.get(&ran.check) else { return };
    let rows = debt.outstanding.iter().filter(|row| row.gate == ran.check);
    if ran.passed {
        paid.extend(rows.map(backlog::Debt::record));
        return;
    }
    let Some(exit @ 0..=125) = ran.exit else { return };
    let Ok(bytes) = std::fs::read(output) else { return };
    let text = String::from_utf8_lossy(&bytes);
    let (failures, unknown) = if gate.junit.is_some() {
        let Some(ids) = ran.junit_failures.clone() else { return };
        let unknown = super::inventory::junit_diagnostics(&text, gate.custom_failure_ids, &ids, ran.junit_counts, exit);
        (ids, unknown)
    } else {
        if exit == 0 {
            return;
        }
        super::inventory::failure_lines(&text, gate.custom_failure_ids)
    };
    let mut new = failures.clone();
    for row in rows {
        if failures.contains(&row.what) {
            new.remove(&row.what);
            out.say(format!("Warning. {} still owes {} on {}.", ran.check, row.what, row.piece));
        } else if !failures.is_empty() && unknown.is_empty() {
            paid.push(row.record());
        }
    }
    let eligible = |id: &str| !debt.paid.iter().any(|row| row.gate == ran.check && row.what == id);
    if !pieces.is_empty() && new.iter().any(|id| eligible(id))
        && let Some(base) = debt.base.as_deref()
    {
        let narrowed = if gate.command.contains("<touched>") {
            let to_reproduce = new.iter().filter(|id| eligible(id)).cloned().collect();
            super::inventory::failed_files(debt.root, base, &to_reproduce, &text, gate, ran)
                .and_then(|files| debt.commands.fill(&gate.command, &files).ok())
        } else {
            None
        };
        let command = narrowed.as_deref().unwrap_or(command);
        if let Some((baseline_failures, base_output)) = debt.reproduce(base, gate, command, output, out) {
            for failure in new.clone().into_iter().filter(|id| eligible(id) && baseline_failures.contains(id)) {
                for piece in pieces {
                    let row = backlog::Debt { piece: format!(":(literal){piece}"), kind: "failures".into(),
                        gate: ran.check.clone(), what: failure.clone() };
                    let mut proof = row.record();
                    proof["base"] = json!(base);
                    proof["command"] = json!(command);
                    proof["output"] = json!(base_output);
                    found.push(proof);
                }
                new.remove(&failure);
                out.say(format!("Warning. {} already failed on base {}. {}.", ran.check, git::short(base), failure));
            }
        }
    }
    ran.debt_clear = !failures.is_empty() && new.is_empty() && unknown.is_empty();
    ran.reports |= ran.debt_clear;
    for failure in new.into_iter().chain(unknown) {
        out.say(format!("{} found a new or unrecognized failure. {failure}", ran.check));
    }
}

/// Run the computed order. A seal failure stops the pass, and the before-review tier waits for a
/// clean result from the gates already run.
fn run_checks(
    (dir, env, outputs): (&Path, &[(String, String)], &Path),
    (plan, commands): (&[gates::Planned], &std::collections::BTreeMap<String, String>),
    reporting: &[String],
    maps: &[String],
    project: bool,
    (debt, paid, found): (Option<&DebtComparison<'_>>, &mut Vec<Value>, &mut Vec<Value>),
    out: &mut Out,
) -> Vec<gates::Ran> {
    let mut ran: Vec<gates::Ran> = vec![];
    let mut lower_failed = None;
    for p in plan.iter().filter(|p| p.skipped.is_none()) {
        if lower_failed.is_some_and(|scope| p.scope > scope) {
            continue;
        }
        // A check that only reports never stops the tiers after it (decision 145).
        if !project && p.check != "seal" && p.tier == "before review" && ran.iter().any(gates::Ran::blocks) {
            continue;
        }
        if p.after.iter().any(|id| {
            plan.iter().any(|gate| gate.check == *id && gate.skipped.is_none())
                && !ran.iter().any(|gate| gate.check == *id)
        }) {
            continue;
        }
        let command = commands.get(&p.check).cloned().unwrap_or_default();
        let lines = if maps.contains(&p.check) { gates::MAP_LINES } else { 5 };
        let output = outputs.join(format!("{}.out", p.check));
        started(&p.check, &output);
        let mut r = super::inventory::with_junit(dir, p.junit.as_deref(), &output, || {
            gates::run_check((dir, env), &p.check, &command, &output, lines, p.timeout, gates::PAST_ITS_TIMEOUT)
                .failing_for(p.fails_for.as_ref())
        });
        let policy_failed = r.failing_on(&output, &p.fails_on) || p.fails_for.is_some();
        r.reports = reporting.contains(&p.check);
        if let Some(debt) = debt && !policy_failed {
            compare_failures(&mut r, p, &command, &output, debt, (paid, found), out);
        }
        let said = format!(
            "{:<10} {} exit {} in {} s",
            r.check,
            if r.blocks() { "FAIL" } else { r.result() },
            r.exit
                .map(|e| e.to_string())
                .unwrap_or_else(|| "none".into()),
            r.seconds.unwrap_or(0.0),
        );
        eprintln!("{said}, output in {}", output.display());
        if r.passed || r.tail.is_empty() {
            out.say(said);
        } else {
            out.say(format!("{said}: {}", r.tail.lines().last().unwrap_or("")));
        }
        if r.blocks() {
            lower_failed = Some(lower_failed.map_or(p.scope, |scope| scope.min(p.scope)));
        }
        let failed_seal = r.check == "seal" && r.blocks() && (!project || plan.iter().any(|gate| gate.scope.is_some()));
        ran.push(r);
        if failed_seal {
            out.say(
                "the seal failed: what judges the change was touched, so nothing else counts",
            );
            return ran;
        }
    }
    ran
}

pub(super) fn show_skipped(
    plan: &[gates::Planned],
    ran: &[gates::Ran],
    blocking: &[gates::Ran],
    out: &mut Out,
) -> Vec<Value> {
    let blocked = blocking
        .first()
        .map(|r| format!("{} failed first", r.check));
    let mut skipped = vec![];
    for p in plan {
        if ran.iter().any(|r| r.check == p.check) {
            continue;
        }
        if let Some(why) = p.skipped.as_ref().or(blocked.as_ref()) {
            out.say(format!("{:<10} skipped: {why}", p.check));
            skipped.push(json!({"gate": p.check, "why": why}));
        }
    }
    skipped
}

/// The configuration can be either approved file or their approved combination.
pub(super) fn approved_gate_plan_at(l: &Loaded, start: &str, file: &str, approved: &str) -> bool {
    let root = &l.project.root;
    let Some(sealed) = git::blob_at(root, start, file) else { return false };
    sealed == approved || l.state.git.main_tip.as_deref()
        .and_then(|tip| git::blob_at(root, tip, file))
        .is_some_and(|main| sealed == main
            || main_with_approved_gates(root, (&sealed, &main, approved), &l.state.progress.setup_gates))
}

/// Whether a seal's gate configuration is the main branch's with the gates the person approved
/// with the brief, as a merge of the main branch leaves it once both moved: the person approved
/// one half through Adjust and the other with the brief (decision 389). The added gates must be
/// the rows approved, and the rest the main branch's, with the `install` of either.
fn main_with_approved_gates(root: &Path, (sealed, main, approved): (&str, &str, &str), added: &std::collections::BTreeSet<String>) -> bool {
    let read = |blob: &str| git::blob_text(root, blob).and_then(|text| crate::blueprint::read_yaml(&text).ok());
    let (Some(mut sealed), Some(mut main), Some(approved)) = (read(sealed), read(main), read(approved)) else {
        return false;
    };
    // A gate the main branch's plan also names is the main branch's: only one it doesn't have
    // counts as the brief's, so the brief's version can never replace one approved through Adjust.
    let on_main: std::collections::BTreeSet<String> = main["gates"].as_array().into_iter().flatten()
        .filter_map(|row| row["id"].as_str().map(str::to_owned)).collect();
    let ours = |row: &Value| row["id"].as_str().is_some_and(|id| added.contains(id) && !on_main.contains(id));
    let rows = |config: &Value| -> Vec<Value> { config["gates"].as_array().into_iter().flatten().filter(|row| ours(row)).cloned().collect() };
    let new = added.iter().filter(|id| !on_main.contains(id.as_str())).count();
    if new == 0 || rows(&sealed) != rows(&approved) || rows(&sealed).len() != new {
        return false;
    }
    let install = sealed.get("install").cloned();
    if install.is_some() && install != main.get("install").cloned() && install != approved.get("install").cloned() {
        return false;
    }
    for config in [&mut sealed, &mut main] {
        if let Some(object) = config.as_object_mut() {
            object.shift_remove("install");
            if let Some(gates) = object.get_mut("gates").and_then(Value::as_array_mut) {
                gates.retain(|row| !ours(row));
            }
        }
    }
    sealed == main
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_install_that_waits_for_ever_is_stopped_and_judges_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut out = Out::new("gates");
        let stopped = install_in((dir.path(), &[]), dir.path(), "sleep 30", ("gdd gates g1", "abc"), 2, &mut out);
        let fail = stopped.unwrap_err();
        assert_eq!(fail.reason, "environment");
        let said = fail.lines.join("\n");
        assert!(
            said.contains("ended with exit none: stopped after 2 seconds, with everything it started: the blueprint's install gets the time of a gate with no timeout"),
            "{said}"
        );
    }
}
