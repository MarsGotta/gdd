//! The seal: what judges a change, kept on its own branch.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Whether a path is one of the files that judge every change, which the team always approves:
/// the blueprint, the constitution, the project's gates, its runner and its counter, the
/// reviewer's exam, and the agents' own files. They change in Prepare or Adjust, with the
/// person's approval, so a seal carries no change to them: they reach it from the main branch.
/// The debt baseline isn't one: lowering it needs no approval, and a seal is its route. Case
/// doesn't tell them apart: on a disk that doesn't either, `agents.md` is `AGENTS.md`.
pub(crate) fn judges_every_change(path: &str) -> bool {
    const FILES: [&str; 12] = [
        "gdd/blueprint.md",
        "gdd/decisions.md",
        "gdd/gates.yaml",
        "gdd/protected",
        "gdd/trust.feature",
        ".github/codeowners",
        "gdd/constitution.md",
        "gdd/check.sh",
        "gdd/limits.sh",
        "gdd/exam.md",
        "agents.md",
        "claude.md",
    ];
    let path = path.to_lowercase();
    FILES.contains(&path.as_str()) || ["gdd/gates/", ".agents/", ".claude/"].iter().any(|d| path.starts_with(d))
}

/// What the blueprint's `seal` command protects, as its template names them.
pub(super) const SEALED_ROOTS: [&str; 7] = ["gdd", "features", "AGENTS.md", "CLAUDE.md", ".agents", ".claude", crate::blueprint::CODEOWNERS];

fn seal_merges(l: &Loaded) -> impl Iterator<Item = &str> {
    log::events(&l.entries).into_iter().rev().filter_map(|(_, event)| {
        event["to"].as_str().filter(|_| {
            log::kind(event) == "seal" && str_of(event, "why").starts_with("merged ")
        })
    })
}

/// A seal merge records its parents in Git, with the incoming main commit second.
pub(super) fn seal_main(l: &Loaded, tip: &str) -> Option<String> {
    let root = &l.project.root;
    seal_merges(l).find_map(|merged| {
        if merged != tip && !git::is_ancestor(root, merged, tip) {
            return None;
        }
        git::parents(root, merged).into_iter().nth(1)
    })
}

/// A path is main's alone if a merge took it from main and the change never named or edited it.
pub(super) fn incoming_seal_paths(l: &Loaded, tip: &str) -> R<BTreeSet<String>> {
    let merges: BTreeSet<_> = seal_merges(l).collect();
    let Some(base) = l.state.progress.base.as_deref().filter(|_| !merges.is_empty()) else {
        return Ok(BTreeSet::new());
    };
    let root = &l.project.root;
    let exclude_base = format!("^{base}");
    let history = git::out(root, &["rev-list", "--first-parent", "--parents",
        "--end-of-options", tip, &exclude_base])
        .map_err(|why| Fail::missing(format!("the seal history from {base} to {tip}"), why))?;
    let history: Vec<_> = history.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>()).collect();
    let main_tips: Vec<_> = history.iter().filter_map(|row| match row.as_slice() {
        [commit, _, main] if merges.contains(commit) => Some(*main),
        _ => None,
    }).collect();
    if main_tips.is_empty() {
        return Ok(BTreeSet::new());
    }

    // A hand merge can precede a recorded one. Its incoming parent is on the same main history.
    let mut args = vec!["rev-list", "--first-parent", "--end-of-options", &exclude_base];
    args.extend(main_tips);
    let main = git::out(root, &args)
        .map_err(|why| Fail::missing(format!("the main history merged into {tip}"), why))?;
    let main: BTreeSet<_> = main.lines().collect();
    let diff = |a, b| git::diff_names(root, a, b)
        .map_err(|why| Fail::missing(format!("the changes from {a} to {b}"), why));
    let mut incoming = BTreeSet::new();
    let mut own = BTreeSet::new();
    for row in history {
        let [commit, parent, rest @ ..] = row.as_slice() else { continue };
        let changed = diff(parent, commit)?;
        if let [other] = rest
            && main.contains(other)
        {
            let differs_from_main: BTreeSet<_> = diff(other, commit)?.into_iter().collect();
            for path in changed {
                if differs_from_main.contains(&path) {
                    own.insert(path);
                } else {
                    incoming.insert(path);
                }
            }
        } else {
            own.extend(changed);
        }
    }
    for (_, event) in log::events(&l.entries).into_iter().filter(|(_, v)| log::kind(v) == "seal") {
        own.extend(event["files"].as_object().into_iter().flat_map(|files| files.keys().cloned()));
    }
    incoming.retain(|path| !own.contains(path));
    Ok(incoming)
}

pub(super) fn test_files(l: &Loaded, bp: &Blueprint, paths: Vec<String>) -> R<Vec<String>> {
    let declared = crate::judged::declared_tests(&l.project.root, bp, &paths).map_err(|why| {
        Fail::refuse("bad-blueprint", why, "fix the tests pathspecs in the approved plan, then run gdd next")
    })?;
    let p = &l.state.progress;
    let named_test = |path: &String| crate::judged::test_path(path) || declared.contains(path);
    let incoming = if !p.checks_on_branch() && paths.iter().any(|path| p.checks_sealed.contains_key(path) && !named_test(path))
        && let Some(tip) = &p.start
    {
        incoming_seal_paths(l, tip)?
    } else {
        BTreeSet::new()
    };
    Ok(paths.into_iter().filter(|path| {
        !path.ends_with(".feature") && !p.brief_files.contains_key(path) && !judges_every_change(path)
            && (named_test(path) || p.checks_sealed.contains_key(path) && !incoming.contains(path))
    }).collect())
}

pub(super) fn debt_reduction(before: &str, after: &str) -> R<()> {
    let before = backlog::debt_rows(before);
    let after = backlog::debt_rows(after);
    let added = after.difference(&before).find(|row| !before.difference(&after).any(|old| {
        row.narrows(old)
    }));
    if let Some(row) = added {
        return Err(Fail::refuse(
            "debt-expanded",
            format!("gdd/debt.md adds a debt row for {} on {} ({})", row.kind, row.piece, row.what),
            "keep or narrow the existing debt rows in the seal. Have the person approve new debt in the plan on main",
        ));
    }
    Ok(())
}

pub(super) fn check_debt_seal(root: &Path, main: &str, seal: &str) -> R<()> {
    let file = "gdd/debt.md";
    let base = git::merge_base(root, main, seal).unwrap_or_else(|| main.into());
    let before = git::show(root, &base, file).unwrap_or_default();
    let after = git::show(root, seal, file).unwrap_or_default();
    debt_reduction(&before, &after)
}

pub(super) fn check_scenarios_on_seal(ctx: &Ctx, l: &Loaded, base: &str, seal: &str) -> R<()> {
    for file in changes(ctx, base, seal)?.into_iter().filter(|file| file.ends_with(".feature")) {
        if let Some(text) = git::show(&ctx.root, seal, &file) {
            let original = git::show(&ctx.root, base, &file).unwrap_or_default();
            super::brief::check_observed(&l.state.id, &file, &text, &original, (l.state.progress.nature() == "debt").then_some(&l.entries))?;
        }
    }
    Ok(())
}

pub(super) fn undo_target(
    l: &Loaded,
    id: &str,
    target: Option<&str>,
) -> R<state::Progress> {
    let instead = format!("run gdd brief {id} --nature undo --undoes <shipped-change>");
    let Some(target) = target else {
        return Err(Fail::refuse("undo-target-required", "an undo must name the shipped change it reverts", instead));
    };
    if target != id && crate::valid_id(target) && log_kind(target) == LogKind::Change {
        let p = state::Progress::of(target, &l.project.read_log(target));
        if p.shipped.is_some() {
            return Ok(p);
        }
    }
    Err(Fail::refuse("undo-target", format!("{target} is not a recorded shipped change for this undo"), instead))
}

/// Apply the inverse to the undo's base. Git supplies the clean result and identifies the
/// paths that can require a human resolution. Everything outside those paths must match.
pub(super) fn check_undo(ctx: &Ctx, l: &Loaded, start: &str, head: &str) -> R<()> {
    let id = &l.state.id;
    let target = l.state.progress.undoes.as_deref();
    let shipped = undo_target(l, id, target)?;
    let target = target.unwrap();
    let root = &ctx.root;
    let problem = |why: String| Fail::refuse("undo-diff", why, format!(
        "revert only {target} on the branch of {id}, resolve any conflicts within its paths, then run gdd gates {id}"
    ));
    let gates = shipped.last_gates.as_ref().and_then(|g| g.head.as_deref().map(|head| (&g.start, head)))
        .ok_or_else(|| problem(format!("the log of {target} has no judged diff")))?;
    let main = &l.state.git.main;
    let main_tip = git::branch_ref(main);
    let bound = crate::closing::shipped_in(&l.project.read_log(target));
    let stands = |commit: &str| commit == gates.1 || crate::judged::only_bookkeeping(root, target, gates.1, commit);
    // When the platform squashed or rebased, prove what landed at the recorded commit.
    // Main can have changed those same files since.
    let history = if git::is_ancestor(root, gates.1, &main_tip) {
        main_tip.as_str()
    } else {
        bound.as_deref().filter(|at| git::is_ancestor(root, at, &main_tip))
            .ok_or_else(|| problem(format!("the recorded ship of {target} is missing from {main}")))?
    };
    let landed = crate::ship::went_in(root, target, main, history, gates.0, gates.1, bound.as_deref(), &stands)
        .map_err(|why| problem(why.why))?;
    let (applied, before) = match landed {
        crate::ship::WentIn::Merged { merge, .. } => {
            let parent = git::parents(root, &merge).into_iter().next()
                .ok_or_else(|| problem(format!("cannot read the first parent of {merge}")))?;
            (merge, parent)
        }
        crate::ship::WentIn::Content { at, .. } => {
            let base = git::merge_base(root, gates.0, &at)
                .ok_or_else(|| problem(format!("cannot find where {target} left {main}")))?;
            (gates.1.to_owned(), base)
        }
        crate::ship::WentIn::FastForward { .. } => (gates.1.to_owned(), gates.0.clone()),
    };
    let base_arg = format!("--merge-base={applied}");
    let result = git::run(root, &git::guarded(&[
        "merge-tree", "--write-tree", "--no-messages", "--name-only", "-z", &base_arg, start, &before,
    ])).map_err(&problem)?;
    if !matches!(result.status.code(), Some(0 | 1)) {
        return Err(problem(String::from_utf8_lossy(&result.stderr).trim().to_owned()));
    }
    let output = String::from_utf8_lossy(&result.stdout);
    let mut fields = output.split_terminator('\0');
    let expected = fields.next().filter(|tree| log::is_hash(tree))
        .ok_or_else(|| problem(format!("Git could not compute the revert of {target}")))?;
    let conflicts: Vec<_> = fields.filter(|path| !path.is_empty()).collect();
    let accounting = |path: &str| path.starts_with("gdd/log/") || crate::judged::is_bookkeeping(path);
    let actual = changes(ctx, start, head)?;
    if let Some(path) = actual.iter().find(|path| accounting(path)) {
        return Err(problem(format!("the revert touches accounting file {path}")));
    }
    let different = changes(ctx, expected, head)?;
    if let Some(path) = different.iter().find(|path| {
        !conflicts.contains(&path.as_str())
            && !accounting(path)
    }) {
        return Err(problem(format!("{path} differs from the revert of {target}")));
    }
    if actual.is_empty() {
        return Err(problem(format!("the branch of {id} makes no revert of {target}")));
    }
    Ok(())
}

pub(super) fn mutation_gate(bp: &Blueprint, id: &str) -> bool {
    bp.mutates_tests(id)
}

pub(super) fn protected(l: &Loaded, paths: &[String]) -> Result<bool, String> {
    let start = l.state.progress.start.as_deref().or(l.state.git.main_tip.as_deref());
    let (zones, uncovered) = color::sort_paths_at(&l.project.root, &l.bp, paths, start)?;
    if l.bp.gate_key() == "gates" {
        return Ok(color::floor(&l.bp, &zones, &uncovered) == "red");
    }
    Ok(zones.contains_key(color::GATE_JUDGES) || l.bp
        .zones()
        .iter()
        .any(|zone| zone.color == "red" && zones.contains_key(&zone.id)))
}

pub(super) fn hidden_examples(l: &Loaded) -> Result<bool, String> {
    if log_kind(&l.state.id) != LogKind::Change
        || !matches!(
            l.bp.front["guarantee"].as_str(),
            Some("platform" | "engine")
        )
        || l.bp.front["hidden"].is_null() && l.bp.check("hidden").is_none()
    {
        return Ok(false);
    }
    let p = &l.state.progress;
    if l.bp.gate_key() == "gates" && p.paths.is_empty() && !p.built_since_brief() && !p.ready_without_build() {
        return Ok(true);
    }
    let mut paths = p.paths.clone();
    if let (Some(base), Some(head)) = (p.base.as_deref(), l.state.git.head.as_deref()) {
        let from = git::merge_base(
            &l.project.root,
            l.state.git.main_tip.as_deref().unwrap_or(base),
            head,
        )
        .unwrap_or_else(|| base.to_owned());
        paths.extend(git::diff_names(&l.project.root, &from, head)?);
    }
    let (zones, uncovered) = color::sort_paths_at(&l.project.root, &l.bp, &paths, p.start.as_deref())?;
    if l.bp.gate_key() == "gates" {
        return Ok(paths.is_empty() || color::floor(&l.bp, &zones, &uncovered) != "green");
    }
    Ok(zones.contains_key(color::GATE_JUDGES) || l.bp
            .zones()
            .iter()
            .any(|zone| zone.color != "green" && zones.contains_key(&zone.id))
        || paths.is_empty() && p.color.as_deref() == Some("red"))
}

/// Use the logged start (which includes the checks role's latest seal). Tests already there
/// belong to the project or checks role. A test first added on the build branch is the builder's.
pub(super) fn builder_test_edits(ctx: &Ctx, l: &Loaded, head: Option<&str>) -> R<Vec<String>> {
    let p = &l.state.progress;
    let (Some(start), Some(head)) = (&p.start, head) else {
        return Ok(vec![]);
    };
    let main = l.state.git.main_tip.as_deref().unwrap_or(start);
    let from = if p.sealed_any || l.state.git.seal_tip.is_some() { start } else { main };
    if p.checks_on_branch() {
        return builder_test_edits_at(ctx, l, &l.bp, start, head);
    }
    let base = git::merge_base(&ctx.root, from, head).unwrap_or_else(|| from.to_owned());
    let committed = l.project.checked_blueprint_at(&base)?;
    builder_test_edits_at(ctx, l, committed.as_ref().unwrap_or(&l.bp), &base, head)
}

pub(super) fn builder_test_edits_at(ctx: &Ctx, l: &Loaded, bp: &Blueprint, start: &str, head: &str) -> R<Vec<String>> {
    let mut paths = changes(ctx, start, head)?;
    let p = &l.state.progress;
    if p.checks_on_branch() {
        if let Some(main) = l.state.git.main_tip.as_deref() {
            crate::judged::omit_main_paths(&ctx.root, main, head, &mut paths);
        }
        paths.retain(|file| !p.checks_sealed.contains_key(file));
        paths.extend(p.checks_sealed.iter().filter(|(file, hash)| {
            git::blob_at(&ctx.root, head, file).as_ref() != Some(hash)
        }).map(|(file, _)| file.clone()));
        paths.sort();
    }
    let mut edits = test_files(l, bp, paths)?;
    if !edits.is_empty() {
        let judges = gates::judge_paths(&ctx.root, bp, Some(start)).map_err(Fail::usage)?;
        edits.retain(|path| !judges.contains(path)
            && (p.checks_on_branch() && p.checks_sealed.contains_key(path)
                || git::blob_at(&ctx.root, start, path).is_some()));
    }
    Ok(edits)
}

pub(super) fn test_correction_record(l: &Loaded) -> Option<&Value> {
    l.state.progress.last_build.and_then(|(line, _)| l.entries.get(line - 1))
        .and_then(Entry::event).filter(|event| event["test_scenarios"].is_object())
}

pub(super) fn test_corrections(
    ctx: &Ctx, l: &Loaded, files: &[String], report: &report::RoleReport,
) -> R<(BTreeMap<String, String>, Vec<String>)> {
    let id = &l.state.id;
    let instead = format!("report each correction as test-edit: <file> | <scenario-id> with proof, then run gdd report {id} build <file>");
    let fail = |why: String| Fail::refuse("test-edit-scenario", why, &instead);
    let p = &l.state.progress;
    let mut ids = super::brief::scenario_ids(&ctx.root, &p.brief_files);
    // A correction can refer to an existing scenario outside the change's brief.
    for commit in [p.start.as_deref(), p.base.as_deref().filter(|_| p.retires)].into_iter().flatten() {
        let paths = git::out(&ctx.root, &["ls-tree", "-r", "--name-only", "-z", commit, "--", "features/"])
            .map_err(&fail)?;
        let blobs = paths.split_terminator(char::from(0)).filter(|path| path.ends_with(".feature"))
            .filter_map(|path| Some((path.to_owned(), git::blob_at(&ctx.root, commit, path)?))).collect();
        ids.extend(super::brief::scenario_ids(&ctx.root, &blobs));
    }
    let mut scenarios = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut warn = |why| {
        if log::agile(&l.entries) {
            warnings.push(why);
            Ok(())
        } else {
            Err(fail(why))
        }
    };
    for edit in &report.test_edits {
        let Some((file, case)) = edit.rsplit_once('|') else {
            warn(format!("no scenario explains {edit}"))?;
            continue;
        };
        let (file, case) = (file.trim(), case.trim().trim_start_matches("@id:"));
        if !files.iter().any(|path| path == file) || !ids.contains(case)
            || scenarios.contains_key(file)
        {
            warn(format!("{edit} must name one changed test and an existing scenario that explains it"))?;
        } else {
            scenarios.insert(file.to_owned(), case.to_owned());
        }
    }
    for file in files.iter().filter(|file| !scenarios.contains_key(*file)) {
        warn(format!("no scenario explains the correction of {file}"))?;
    }
    Ok((scenarios, warnings))
}

pub(super) fn check_build_test_edits(ctx: &Ctx, l: &Loaded, edits: &[String], head: &str) -> R<()> {
    let p = &l.state.progress;
    let undo = p.nature() == "undo";
    let recorded = if undo { p.brief_line } else { p.last_build.map(|(line, _)| line) };
    let build_head = recorded.and_then(|line| l.entries.get(line - 1))
        .and_then(Entry::event).and_then(|event| event["head"].as_str());
    let same = if let Some(built) = build_head.filter(|built| *built != head && !edits.is_empty()) {
        changes(ctx, built, head)?.iter().all(|path| !edits.contains(path))
    } else {
        true
    };
    // Older reports could list a product path as a test. Keep their evidence for the tests
    // that still count, including the requirement that those files match the reported head.
    if same && (edits == p.builder_test_edits
        || edits == test_files(l, &l.bp, p.builder_test_edits.clone())?)
    {
        return Ok(());
    }
    let id = &l.state.id;
    let instead = if undo {
        let target = p.undoes.as_deref().unwrap_or("<shipped-change>");
        format!("check the revert on the change branch, record its test edits with gdd brief {id} --nature undo --undoes {target} --paths <paths>, then run gdd next {id}")
    } else {
        format!("report the build on the commit that changed those tests, then run gdd gates {id}: gdd report {id} build <file>")
    };
    Err(Fail::refuse(
        "test-edits-unreported",
        "the judged commit's edits to existing tests differ from the last build report",
        instead,
    ))
}

pub(super) fn sealed_paths(l: &Loaded, protects_tests: bool, touched: &[String]) -> R<Vec<String>> {
    let p = &l.state.progress;
    let incoming = p.start.as_deref().map(|tip| incoming_seal_paths(l, tip)).transpose()?.unwrap_or_default();
    let mut sealed: Vec<_> = p.sealed.keys().filter(|path| {
        p.brief_files.contains_key(*path) || !incoming.contains(*path)
    }).cloned().collect();
    if !protects_tests {
        let candidates = sealed.iter().chain(touched.iter()).cloned().collect();
        let tests = test_files(l, &l.bp, candidates)?;
        sealed.retain(|path| !tests.contains(path));
        // The template also names entire roots. Let a test within one change without
        // dropping protection for the rest of that root.
        sealed.extend(
            touched
                .iter()
                .filter(|path| {
                    tests.contains(path)
                        && path
                            .split_once('/')
                            .is_some_and(|(root, _)| SEALED_ROOTS.contains(&root))
                })
                .map(|path| format!(":(exclude,literal){path}")),
        );
    }
    Ok(sealed)
}

pub(super) fn seal_problem(
    ctx: &Ctx,
    l: &Loaded,
    start: &str,
    paths: &[String],
    protects_tests: bool,
) -> R<Option<String>> {
    let mut all = sealed_paths(l, true, &[])?;
    let judges = gates::judge_paths(&ctx.root, &l.bp, Some(start)).map_err(Fail::usage)?;
    all.extend(judges.iter().cloned());
    let tests = test_files(l, &l.bp, paths.to_vec())?;
    Ok(case_twin(&ctx.root, start, &all, paths).or_else(|| {
        let changed = paths.iter().find(|f| {
            f.ends_with(".feature")
                || judges_every_change(f)
                || judges.contains(*f)
                || l.state.progress.brief_files.contains_key(*f)
                || l.state.progress.gate_plan().is_some_and(|(file, _)| f.eq_ignore_ascii_case(file))
                || protects_tests && tests.contains(f)
        })?;
        Some(format!(
            "the seal protects {changed}: it changed on the build branch"
        ))
    }))
}

/// Why the seal fails for what a change touched, when one of those paths differs only by case
/// from a file the seal protects at `<start>`: a file under the roots its command names, or a
/// sealed path. The command compares names as they are spelled, and a checkout on a disk that
/// doesn't tell case apart reads `agents.md` or `tests/status.sh` as the protected file. It is
/// about twins of files: a path under a folder spelled like a protected root in another case,
/// with no such file there, is the project's own.
pub(super) fn case_twin(root: &Path, start: &str, sealed: &[String], touched: &[String]) -> Option<String> {
    // Five of the roots are never a project's own in any spelling: a path under `.Claude/` or
    // called `claude.md` lands in the protected place, whether a file is there yet or not.
    let own_root = |path: &&String| {
        let root = path.split('/').next().unwrap_or(path);
        SEALED_ROOTS.iter().filter(|sealed| **sealed != "features").find(|sealed| **sealed != root && sealed.to_lowercase() == root.to_lowercase())
    };
    if let Some((path, sealed)) = touched.iter().find_map(|path| Some((path, own_root(&path)?))) {
        return Some(format!(
            "the change touches {path}, which differs only by case from {sealed}, which the seal protects: where the disk doesn't tell case apart it is the same place"
        ));
    }
    let mut list = vec!["-c", "core.quotepath=false", "ls-tree", "-r", "--name-only", start, "--"];
    list.extend(SEALED_ROOTS);
    let under_roots = git::out(root, &list).unwrap_or_default();
    let protected: Vec<&str> = under_roots.lines().chain(sealed.iter().map(String::as_str)).collect();
    touched.iter().find_map(|path| {
        // Without case as a disk folds it, accents included: `Índice.txt` is `índice.txt`.
        let folded = path.to_lowercase();
        let twin = protected.iter().find(|file| **file != path && file.to_lowercase() == folded)?;
        Some(format!(
            "the change touches {path}, which differs only by case from {twin}, which the seal protects: where the disk doesn't tell case apart it is the same file"
        ))
    })
}

/// The refusal of a seal that would carry a change to one of them: `said` is what would, and
/// `first` what whoever seals does instead.
pub(super) fn judge_in_a_seal(id: &str, path: &str, said: &str, first: &str) -> Fail {
    Fail::refuse(
        "needs-approval",
        format!("{said}: {path} judges every change, and a seal carries none to it. It changes in Prepare or Adjust, with the person's approval, and reaches the main branch as the constitution says"),
        format!("{first}; what has to change in {path} is a proposal for the person (load gdd-prepare, or gdd-adjust), and once it is on the main branch it reaches this seal with: gdd seal {id} --merge-main"),
    )
}

/// How to take the seal's copy of a file back into the working copy, when the working copy holds
/// a version the seal held before and has replaced since, the main branch's included: sealed
/// again, it would undo what was sealed after it (decision 207).
pub(super) fn restore_from_seal(root: &Path, id: &str, tip: &str, file: &str) -> Option<String> {
    let file = color::clean_path(file).ok()?;
    let copy = git::hash_object(root, &file).ok()?;
    let sealed = git::blob_at(root, tip, &file)?;
    (copy != sealed && git::held_blob(root, tip, &file, &copy)).then(|| {
        format!("git restore --source gdd-seal/{id} --worktree -- {}", gates::quote(&file))
    })
}

/// The seal moves its ref without a checkout, so a worktree that has the branch checked out would
/// fall behind it without a word, and a commit made there would undo what the seal added. Only the
/// worktree running the command may hold it, and the engine never removes one (decision 209).
/// `again` is the command to run once the worktree lets it go.
pub(super) fn seal_not_checked_out(ctx: &Ctx, id: &str, again: &str, out: &mut Out) -> R<()> {
    free_branch(ctx, id, &format!("gdd-seal/{id}"), (None, None), again, out)
}

/// Let `branch` go from the worktree that has it checked out, when that is a copy of the change's
/// roles a role that no longer runs left: no other run works on the change, and its role's last
/// launch is over, which one launched by hand is only once it reported. The layer detaches it,
/// its files and commits kept, and goes on (decision 351); any other worktree is refused. The role
/// whose report is being read, `reporting`, has ended whatever the journal says, and the copy a
/// round being launched may take up again, `keep`, stays as it is.
pub(super) fn free_branch(
    ctx: &Ctx, id: &str, branch: &str, (reporting, keep): (Option<&str>, Option<&str>), again: &str, out: &mut Out,
) -> R<()> {
    let code = if branch == format!("gdd-seal/{id}") { "seal-checked-out" } else { "branch-checked-out" };
    // Where git can't tell, the branch doesn't move blind.
    let dir = match git::checked_out_in(&ctx.root, branch) {
        Ok(None) => return Ok(()),
        Ok(Some(dir)) => dir,
        Err(e) => {
            return Err(Fail::refuse(
                code,
                format!("git can't say whether a worktree has {branch} checked out ({e}), and it doesn't move blind"),
                format!("git worktree list --porcelain; once it answers, {again}"),
            ));
        }
    };
    // Whoever works from that very worktree sees what moves.
    let here = git::out(&ctx.root, &["rev-parse", "--show-toplevel"]).ok();
    let here = here.and_then(|h| std::fs::canonicalize(h).ok());
    if here.is_some() && here == std::fs::canonicalize(&dir).ok() {
        return Ok(());
    }
    let wt = gates::quote(&dir.to_string_lossy());
    let held = format!("{branch} is checked out in the worktree {}: moving it would leave that copy behind, and a commit there would undo the move", dir.display());
    let by_hand = format!("git worktree remove {wt}, or to keep its files: git -C {wt} switch --detach; then {again}");
    // The launch prompts put the copies in the project as this command sees it.
    let ours = here.as_ref().and_then(|project| super::shipping::role_copies(&ctx.root, project, id));
    let copy = std::fs::canonicalize(&dir).ok().filter(|dir| ours.is_some_and(|ours| ours(dir)));
    // `<id>-<role>-<round>`: the copy's name and the role whose copy it is.
    let name = copy.as_ref().and_then(|c| c.file_name()?.to_str().map(str::to_owned));
    // Before a round, its own copy is where it may work again, and a worktree that is no copy of
    // the change's roles is someone's own: the round copes with either as it did before.
    if keep.is_some() && (name.is_none() || name.as_deref() == keep) {
        return Ok(());
    }
    let role = name.as_deref().and_then(|n| n.strip_prefix(&format!("{id}-"))?.split_once('-').map(|(role, _)| role.to_owned()));
    let running = copy.is_some().then(|| crate::runs::automation_elsewhere(&ctx.root, id));
    let journal = ctx.root.join(Project::journal_rel(id));
    let by_hand_still = role.as_deref()
        .filter(|role| Some(*role) != reporting && !crate::journal::launch_ended(&journal, role));
    match (copy, running, by_hand_still) {
        (_, _, Some(role)) => Err(Fail::refuse(
            code,
            format!("{held}, and the {role} role launched by hand for {id} hasn't reported, so it may still write there"),
            format!("stop that {role} role if it still runs, then git -C {wt} switch --detach; then {again}"),
        )),
        (Some(copy), Some(Ok(false)), None) => {
            detach(&copy).map_err(|e| Fail::refuse(code, format!("{held}, and detaching it failed: {e}"), by_hand))?;
            out.say(format!(
                "detached the copy {}, which a role that no longer runs left with {branch} checked out: its files stay as they were",
                copy.display()
            ));
            Ok(())
        }
        (_, Some(Ok(true)), _) => Err(Fail::refuse(
            code,
            format!("{held}, and a run of the layer works on {id}, whose role may still write there"),
            format!("wait for that run to end, then {again}"),
        )),
        _ => Err(Fail::refuse(code, held, by_hand)),
    }
}

/// Detach a worktree's HEAD where it stands: no file, index or commit of it changes.
fn detach(dir: &Path) -> Result<(), String> {
    let head = git::commit_of(dir, "HEAD").ok_or("its HEAD names no commit")?;
    let why = "gdd: free the seal from a stopped role's copy";
    git::out(dir, &git::guarded(&["update-ref", "--no-deref", "-m", why, "HEAD", &head])).map(|_| ())
}

pub(super) fn brief_hash_problem(l: &Loaded, head: &str) -> Option<String> {
    let p = &l.state.progress;
    p.brief_files.iter().chain(p.checks_sealed.iter().filter(|(file, _)| {
        file.ends_with(".feature") && !p.brief_files.contains_key(*file)
    }))
        .find(|(file, hash)| git::blob_at(&l.project.root, head, file).as_ref() != Some(hash))
        .map(|(file, _)| format!("{file} differs from the brief or scenario hash in the log"))
}

pub(super) fn check_brief_hashes(l: &Loaded, head: &str) -> R<()> {
    if let Some(why) = brief_hash_problem(l, head) {
        let id = &l.state.id;
        return Err(Fail::refuse("brief-changed", why,
            format!("restore the logged brief and scenarios on the change branch, then follow gdd next {id}")));
    }
    Ok(())
}

pub(super) fn checks_branch(l: &Loaded, id: &str) -> String {
    // A checks role already working on a seal can still report it.
    if l.state.progress.checks_on_branch()
        && (l.state.progress.checked.is_some() || l.state.git.seal_tip.is_none()) {
        l.state.git.branch.clone().unwrap_or_else(|| format!("work/{id}"))
    } else {
        format!("gdd-seal/{id}")
    }
}

pub(super) fn check_brief_paths(l: &Loaded, files: &[String], start: &str) -> R<()> {
    let judges = gates::judge_paths(&l.project.root, &l.bp, Some(start)).map_err(Fail::usage)?;
    if let Some(file) = files.iter().find(|file| {
        let hidden = file.to_ascii_lowercase();
        hidden == ".gdd" || hidden.starts_with(".gdd/") || hidden == ".git" || hidden.starts_with(".git/")
            || judges_every_change(file) || judges.iter().any(|judge| file.eq_ignore_ascii_case(judge))
    }) {
        return Err(Fail::refuse("needs-approval", format!("{file} is not a change's brief or scenario"),
            "name the brief and scenario files, and have the person approve changes to the plan on main"));
    }
    Ok(())
}

pub(super) fn seal_brief(ctx: &Ctx, id: &str, base: &str, files: &[String], out: &mut Out) -> R<String> {
    git_commits(ctx)?;
    seal_not_checked_out(ctx, id, "run gdd brief again", out)?;
    let result = || -> Result<String, String> {
        let sealed = seal::seal(&ctx.root, id, base, files, &format!("Seal the brief of {id}"))?;
        if sealed.unchanged {
            let zero = "0".repeat(base.len());
            git::out(&ctx.root, &["update-ref", &seal::seal_ref(id), base, &zero])?;
        }
        Ok(sealed.commit)
    };
    result().map_err(|why| Fail::refuse("seal", why, format!("gdd next {id}")))
}

pub(super) fn branch_brief(ctx: &Ctx, l: &Loaded, id: &str, base: &str, files: &[String]) -> R<String> {
    let branch = ctx.branch.clone().or_else(|| l.state.git.branch.clone()).unwrap_or_else(|| format!("work/{id}"));
    let reference = git::branch_ref(&branch);
    if reference == git::branch_ref(&l.state.git.main) || reference.starts_with("refs/heads/gdd-seal/")
        || !reference.starts_with("refs/heads/") {
        return Err(Fail::usage("the brief needs a local change branch"));
    }
    git_commits(ctx)?;
    let result = || -> Result<String, String> {
        let old = git::commit_of(&ctx.root, &reference);
        let parent = old.as_deref().unwrap_or(base);
        let committed = seal::commit_files(&ctx.root, parent, files, &format!("Record the brief of {id}"))?;
        if let Some(old) = old {
            if !committed.unchanged {
                git::fast_forward(&ctx.root, &branch, &old, &committed.commit, false)?;
            }
        } else {
            let zero = "0".repeat(base.len());
            git::out(&ctx.root, &["update-ref", &reference, &committed.commit, &zero])?;
        }
        Ok(committed.commit)
    };
    result().map_err(|why| Fail::refuse("cannot", why, format!("gdd next {id}")))
}

pub fn seal_cmd(ctx: &Ctx, id: &str, files: &[String], merge_main: bool) -> Out {
    let mut out = run("seal", |out| {
        if log_kind(id) != LogKind::Setup {
            check_product_id(id)?;
        }
        let l = load(ctx, id)?;
        if log_kind(id) == LogKind::Setup && !merge_main {
            return Err(Fail::refuse(
                "out-of-order",
                format!(
                    "the seal of {id} is made by the checks role, on gdd-seal/{id}: {id} has no brief, and nothing else is sealed there"
                ),
                format!(
                    "gdd next {id}. What the person approves outside the role's work, such as a change to the blueprint, lands on the main branch as the constitution says, and reaches this seal with: gdd seal {id} --merge-main"
                ),
            ));
        }
        // What the project keeps in .gdd/, a throwaway draft among it, is never part of a change:
        // git leaves the folder out, and the seal, which writes its own index, would not.
        let kept = |f: &&String| color::clean_path(f).is_ok_and(|p| p == ".gdd" || p.starts_with(".gdd/"));
        if let Some(f) = files.iter().find(kept) {
            return Err(Fail::refuse(
                "seal",
                format!("{f} is in .gdd/, which git leaves out: the layer, the drafts and the evidence kept there are never part of a change"),
                format!("seal the brief and its scenarios: gdd seal {id} <files>"),
            ));
        }
        // Nor is what judges every change: a change's seal holds its brief, its scenarios, its
        // tests and what they need.
        let judges = |f: &&String| color::clean_path(f).is_ok_and(|p| judges_every_change(&p));
        if let Some(f) = files.iter().find(judges) {
            let f = f.trim_start_matches("./");
            return Err(judge_in_a_seal(
                id,
                f,
                &format!("{f} is not sealed for {id}"),
                &format!("seal the brief, its scenarios and what its tests need, without it: gdd seal {id} <files>"),
            ));
        }
        need_repo(ctx, "sealing needs git")?;
        git_writes(ctx)?;
        git_commits(ctx)?;
        seal_not_checked_out(ctx, id, "run this command again", out)?;
        // A seal that moved where no step recorded it is never taken in: a merge of main or a new
        // seal would make its commits the new <start>, and the join would hand them to the builder.
        if let Some((why, instead)) = super::gating::seal_moved(&l, id) {
            return Err(Fail::refuse("seal-moved", why, instead));
        }
        let main = git::main_branch(&ctx.root);
        let on_branch = l.state.progress.checks_on_branch() && l.state.progress.color_now() != Some("red");
        if on_branch && merge_main {
            return Err(Fail::refuse("no-seal", format!("{id} keeps its checks on the change branch"),
                format!("merge {main} into the change branch, then run gdd gates {id}")));
        }
        if merge_main {
            return merge_main_and_join(ctx, &l, id, &main, out);
        }
        let parent = match &l.state.git.seal_tip {
            Some(t) => t.clone(),
            None => match &l.state.progress.base {
                Some(b) => b.clone(),
                None => git::commit_of(&ctx.root, &git::branch_ref(&main)).ok_or(Fail::missing(
                    format!("refs/heads/{main}"),
                    format!("there is no {main} branch"),
                ))?,
            },
        };
        // The checks role's tests go back to an older version by its own hand only: sealed from a
        // copy that holds one, they would undo what it sealed after, as an orchestrator did in one
        // night (decision 207). The brief and its scenarios are the orchestrator's, and may go
        // back to an earlier version: a scenario cut, for one.
        if let Some(tip) = &l.state.git.seal_tip {
            let tests = &l.state.progress.checks_sealed;
            let theirs = |f: &&String| color::clean_path(f).is_ok_and(|p| tests.contains_key(&p));
            for f in files.iter().filter(theirs) {
                if let Some(restore) = restore_from_seal(&ctx.root, id, tip, f) {
                    return Err(Fail::refuse(
                        "older-copy",
                        format!("{f} in the working copy is a version gdd-seal/{id} held before and has replaced since: sealing it would undo what the checks role sealed after it"),
                        restore,
                    ));
                }
            }
        }
        if !files.is_empty() {
            let start = l.state.git.seal_tip.as_deref()
                .or(l.state.progress.start.as_deref()).or(l.state.git.main_tip.as_deref());
            let tools = gates::judge_paths(&ctx.root, &l.bp, start).map_err(Fail::usage)?;
            if let Some(file) = files.iter().find(|file| color::clean_path(file).is_ok_and(|path| {
                tools.iter().any(|tool| path.eq_ignore_ascii_case(tool))
            })) {
                return Err(Fail::refuse(
                    "needs-approval",
                    format!("{file} judges a gate and ordinary sealing cannot change it"),
                    format!("have the checks role report its sealed change with gdd report {id} checks <file>, or have the person approve it on main and run gdd seal {id} --merge-main"),
                ));
            }
        }
        if on_branch {
            return Err(Fail::refuse("no-seal", format!("{id} keeps its checks on the change branch"),
                format!("record the brief with gdd brief {id} <files>, then follow gdd next {id}")));
        }
        let debt = "gdd/debt.md";
        if files.iter().any(|file| color::clean_path(file).is_ok_and(|f| f.eq_ignore_ascii_case(debt))) {
            let main = git::branch_ref(&main);
            let base = git::merge_base(&ctx.root, &main, &parent).unwrap_or(main);
            let before = git::show(&ctx.root, &base, debt).unwrap_or_default();
            let after = std::fs::read_to_string(ctx.root.join(debt)).unwrap_or_default();
            debt_reduction(&before, &after)?;
        }
        for file in files.iter().filter(|file| file.ends_with(".feature")) {
            let relative = color::clean_path(file).map_err(Fail::usage)?;
            let path = ctx.root.join(&relative);
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let original = git::show(&ctx.root, &parent, &relative).unwrap_or_default();
            if text == original {
                continue;
            }
            let confirmations = (l.state.progress.nature() == "debt").then_some(l.entries.as_slice());
            super::brief::check_observed(id, file, &text, &original, confirmations)?;
        }
        let msg = format!("Seal {id}: what judges it, before anyone builds");
        let s = seal::seal(&ctx.root, id, &parent, files, &msg)
            .map_err(|e| Fail::refuse("seal", e, format!("gdd next {id}")))?;
        if s.unchanged {
            out.say(format!(
                "gdd-seal/{id} already holds these files as they are, at {}",
                git::short(&s.commit)
            ));
        } else {
            let sealed: Map<String, Value> =
                s.files.iter().map(|(f, h)| (f.clone(), json!(h))).collect();
            let line = log_seal_move(
                &l,
                id,
                Some(&s.parent),
                &s.commit,
                &format!("sealed {}", files.join(", ")),
                Some(sealed),
                None,
            )?;
            out.say(format!(
                "sealed on gdd-seal/{id}: commit {} on top of {}, written to the log, line {line}",
                s.commit,
                git::short(&s.parent)
            ));
            out.fact("line", line);
        }
        for (f, h) in &s.files {
            out.say(format!("  {f} {h}"));
        }
        out.say("the checkout and its index were not touched");
        out.say(format!(
            "when logging a new brief: gdd brief {id} {} [--goal <goal-id>] [--nature <nature>]",
            gates::quote_words(files)
        ));
        out.fact("ref", json!(format!("gdd-seal/{id}")));
        out.fact("commit", json!(s.commit));
        out.fact(
            "files",
            json!(
                s.files
                    .iter()
                    .map(|(f, h)| (f.clone(), json!(h)))
                    .collect::<Map<_, _>>()
            ),
        );
        Ok(())
    });
    if out.code == 0 && out.facts.contains_key("line") {
        handoff(ctx, id, "seal", &mut out);
    }
    out
}

fn merge_main_and_join(ctx: &Ctx, l: &Loaded, id: &str, main: &str, out: &mut Out) -> R<()> {
    let root = &ctx.root;
    let old = l.state.git.seal_tip.as_deref();
    let start = l.state.progress.start.as_deref();
    let retry = || format!("gdd seal {id} --merge-main");
    let tip = seal::merge_main_from(root, id, main, start).map_err(|why| Fail::refuse(
        "conflict", why,
        format!("settle it on gdd-seal/{id}: the orchestrator its brief and scenarios, the checks role its checks; then {}", retry()),
    ))?;
    out.fact("commit", tip.as_str());
    let moved = old != Some(tip.as_str());
    let branch = l.state.git.branch.as_deref();
    let change = branch.filter(|_| log_kind(id) == LogKind::Change && (moved || start == old));
    let local = change.and_then(|branch| {
        let reference = git::branch_ref(branch);
        let name = reference.strip_prefix("refs/heads/")?;
        if reference == git::branch_ref(main) || name.starts_with("gdd-seal/") {
            return None;
        }
        git::out(root, &["show-ref", "--verify", "--hash", &reference]).ok().map(|head| (name.to_owned(), head))
    });
    let join = local.as_ref().map(|(_, head)| seal::seal_merged_into(root, id, head, &tip));
    let conflict = join.as_ref().and_then(|join| join.as_ref().err()).filter(|why| why.starts_with("conflicts in "));
    let builder_conflict = conflict.filter(|_| !l.state.progress.skips_build());
    if moved || builder_conflict.is_some() && l.state.progress.build_merge.is_none() {
        let line = log_seal_move(l, id, old.or(start), &tip, &format!("merged {main}"), None, builder_conflict.map(String::as_str))?;
        out.fact("line", line);
        out.say(format!("gdd-seal/{id} is at {} with {main} merged in, written to the log, line {line}", git::short(&tip)));
    } else {
        out.say(format!("gdd-seal/{id} already holds {main}"));
    }
    if let Some((why, (branch, _))) = conflict.zip(local.as_ref()) {
        if builder_conflict.is_none() {
            return Err(Fail::refuse("conflict", why, format!("on {branch}, run git merge gdd-seal/{id}")));
        }
        out.say(format!("taking the seal into {branch} {why}"));
        if !out.facts.contains_key("line") {
            out.act(format!("gdd launch {id} build"));
        }
    } else if let (Some((branch, head)), Some(join)) = (local, join) {
        let refuse = |why| Fail::refuse("cannot-join-seal", why, retry());
        let new = join.map_err(refuse)?;
        if new != head {
            git::fast_forward(root, &branch, &head, &new, true).map_err(refuse)?;
            if !out.facts.contains_key("line") {
                let line = log_seal_move(l, id, Some(&tip), &tip, &format!("joined into {branch}"), None, None)?;
                out.fact("line", line);
            }
            out.say(format!("joined gdd-seal/{id} into {branch} as {}", git::short(&new)));
        }
    } else if log_kind(id) == LogKind::Change && (moved || start == old) {
        let why = branch.map_or_else(|| "no change branch exists".into(), |branch| format!("{branch} is not a local change branch"));
        out.say(format!("{why} for {id}"));
        if !out.facts.contains_key("line") {
            out.act(format!("gdd next {id}"));
        }
    }
    Ok(())
}

/// Write that the seal moved: its ref, the commit it was at (or was cut from), the new one and why.
fn log_seal_move(
    l: &Loaded,
    id: &str,
    from: Option<&str>,
    to: &str,
    why: &str,
    files: Option<Map<String, Value>>,
    conflict: Option<&str>,
) -> R<usize> {
    let mut m = obj(vec![
        ("ref", json!(format!("gdd-seal/{id}"))),
        ("from", json!(from)),
        ("to", json!(to)),
        ("why", json!(why)),
    ]);
    if let Some(conflict) = conflict {
        m.insert("build_merge".into(), json!(conflict));
    }
    if let Some(f) = files {
        m.insert("files".into(), Value::Object(f));
    }
    let ev = new_event(id, "seal", &time::now_string(), m);
    write(l, id, &ev)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_judges_every_change_is_told_without_case_and_the_debt_is_not_one() {
        for judge in ["gdd/blueprint.md", "GDD/Blueprint.md", "gdd/decisions.md", "agents.md", "AGENTS.md", "claude.MD", ".Claude/settings.json", "Gdd/gates/pay.feature"] {
            assert!(judges_every_change(judge), "{judge}");
        }
        for other in ["gdd/debt.md", "gdd/briefs/g1.md", "features/pay.feature", "docs/agents.md", "src/claude.md"] {
            assert!(!judges_every_change(other), "{other}");
        }
    }
}
