//! The seal: what judges a change, kept on its own branch.

use super::*;

/// Whether a path is one of the files that judge every change, which the team always approves:
/// the blueprint, the constitution, the project's gates, its runner and its counter, the
/// reviewer's exam, and the agents' own files. They change in Prepare or Adjust, with the
/// person's approval, so a seal carries no change to them: they reach it from the main branch.
/// The debt baseline isn't one: lowering it needs no approval, and a seal is its route. Case
/// doesn't tell them apart: on a disk that doesn't either, `agents.md` is `AGENTS.md`.
pub(crate) fn judges_every_change(path: &str) -> bool {
    const FILES: [&str; 11] = [
        "gdd/blueprint.md",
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

pub(super) fn test_file(l: &Loaded, path: &str) -> bool {
    let p = &l.state.progress;
    !path.ends_with(".feature")
        && !p.brief_files.contains_key(path)
        && !judges_every_change(path)
        && (crate::judged::test_path(path) || p.checks_sealed.contains_key(path))
}

pub(super) fn mutation_gate(bp: &Blueprint, id: &str) -> bool {
    id != "seal"
        && bp.front[bp.gate_key()]
            .as_array()
            .into_iter()
            .flatten()
            .any(|gate| gate["id"] == id && gate["mutates"] == "touched-tests")
}

pub(super) fn protected(l: &Loaded, paths: &[String]) -> Result<bool, String> {
    let (zones, _) = color::sort_paths(&l.project.root, &l.bp, paths)?;
    Ok(l.bp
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
    let (zones, uncovered) = color::sort_paths(&l.project.root, &l.bp, &paths)?;
    Ok((!uncovered.is_empty() || paths.is_empty()) && l.bp.split()
        || l.bp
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
    let start = if p.sealed_any { start } else { main };
    let base = git::merge_base(&ctx.root, start, head).unwrap_or_else(|| start.to_string());
    Ok(changes(ctx, &base, head)?
        .into_iter()
        .filter(|path| {
            test_file(l, path)
                && (p.checks_sealed.contains_key(path)
                    || git::blob_at(&ctx.root, &base, path).is_some())
        })
        .collect())
}

pub(super) fn sealed_paths(l: &Loaded, protects_tests: bool, touched: &[String]) -> Vec<String> {
    let mut sealed: Vec<_> = l
        .state
        .progress
        .sealed
        .keys()
        .filter(|path| protects_tests || !test_file(l, path))
        .cloned()
        .collect();
    if !protects_tests {
        // The template also names entire roots. Let a test within one change without
        // dropping protection for the rest of that root.
        sealed.extend(
            touched
                .iter()
                .filter(|path| {
                    test_file(l, path)
                        && path
                            .split_once('/')
                            .is_some_and(|(root, _)| SEALED_ROOTS.contains(&root))
                })
                .map(|path| format!(":(exclude,literal){path}")),
        );
    }
    sealed
}

pub(super) fn seal_problem(
    ctx: &Ctx,
    l: &Loaded,
    start: &str,
    paths: &[String],
    protects_tests: bool,
) -> Option<String> {
    let all = sealed_paths(l, true, &[]);
    case_twin(&ctx.root, start, &all, paths).or_else(|| {
        let changed = paths.iter().find(|f| {
            f.ends_with(".feature")
                || judges_every_change(f)
                || l.state.progress.brief_files.contains_key(*f)
                || l.state.progress.gate_plan().is_some_and(|(file, _)| f.eq_ignore_ascii_case(file))
                || protects_tests && test_file(l, f)
        })?;
        Some(format!(
            "the seal protects {changed}: it changed on the build branch"
        ))
    })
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
fn seal_not_checked_out(ctx: &Ctx, id: &str) -> R<()> {
    // Where git can't tell, the seal doesn't move blind.
    let dir = match git::checked_out_in(&ctx.root, &format!("gdd-seal/{id}")) {
        Ok(None) => return Ok(()),
        Ok(Some(dir)) => dir,
        Err(e) => {
            return Err(Fail::refuse(
                "seal-checked-out",
                format!("git can't say whether a worktree has gdd-seal/{id} checked out ({e}), and the seal doesn't move blind"),
                "git worktree list --porcelain; once it answers, run this command again",
            ));
        }
    };
    // Whoever seals from that very worktree sees what it seals.
    let here = git::out(&ctx.root, &["rev-parse", "--show-toplevel"]).ok();
    let here = here.and_then(|h| std::fs::canonicalize(h).ok());
    if here.is_some() && here == std::fs::canonicalize(&dir).ok() {
        return Ok(());
    }
    let wt = gates::quote(&dir.to_string_lossy());
    Err(Fail::refuse(
        "seal-checked-out",
        format!("gdd-seal/{id} is checked out in the worktree {}: moving it would leave that copy behind the seal, and a commit there would undo what this one seals", dir.display()),
        format!("git worktree remove {wt}, or to keep its files: git -C {wt} switch --detach; then run this command again"),
    ))
}

pub fn seal_cmd(ctx: &Ctx, id: &str, files: &[String], merge_main: bool) -> Out {
    run_change(ctx, id, "seal", |out| {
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
        seal_not_checked_out(ctx, id)?;
        let main = git::main_branch(&ctx.root);
        if merge_main {
            let old = l.state.git.seal_tip.clone();
            let tip = seal::merge_main(&ctx.root, id, &main)
                .map_err(|e| {
                    Fail::refuse(
                        "conflict",
                        e,
                        format!("settle it on gdd-seal/{id}: the orchestrator its brief and scenarios, the checks role its checks; then gdd seal {id} --merge-main again"),
                    )
                })?;
            if old.as_deref() == Some(tip.as_str()) {
                out.say(format!("gdd-seal/{id} already holds {main}: nothing moved"));
            } else {
                let line = log_seal_move(
                    &l,
                    id,
                    old.as_deref(),
                    &tip,
                    &format!("merged {main}"),
                    None,
                )?;
                out.say(format!("gdd-seal/{id} is at {} with {main} merged in, written to the log, line {line}: merge it into the change's branch, and the next gdd gates judges from it", git::short(&tip)));
                out.fact("line", line);
            }
            out.fact("commit", json!(tip));
            return Ok(());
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
        for file in files.iter().filter(|file| file.ends_with(".feature")) {
            let relative = color::clean_path(file).map_err(Fail::usage)?;
            let path = ctx.root.join(&relative);
            if let Ok(text) = std::fs::read_to_string(&path) {
                let original = git::show(&ctx.root, &parent, &relative).unwrap_or_default();
                if text != original {
                    let debt = (l.state.progress.nature() == "debt").then_some(l.entries.as_slice());
                    super::brief::check_observed(id, file, &text, &original, debt)?;
                }
            }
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
            files
                .iter()
                .map(|p| gates::quote(p))
                .collect::<Vec<_>>()
                .join(" ")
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
    })
}

/// Write that the seal moved: its ref, the commit it was at (or was cut from), the new one and why.
fn log_seal_move(
    l: &Loaded,
    id: &str,
    from: Option<&str>,
    to: &str,
    why: &str,
    files: Option<Map<String, Value>>,
) -> R<usize> {
    let mut m = obj(vec![
        ("ref", json!(format!("gdd-seal/{id}"))),
        ("from", json!(from)),
        ("to", json!(to)),
        ("why", json!(why)),
    ]);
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
        for judge in ["gdd/blueprint.md", "GDD/Blueprint.md", "agents.md", "AGENTS.md", "claude.MD", ".Claude/settings.json", "Gdd/gates/pay.feature"] {
            assert!(judges_every_change(judge), "{judge}");
        }
        for other in ["gdd/debt.md", "gdd/briefs/g1.md", "features/pay.feature", "docs/agents.md", "src/claude.md"] {
            assert!(!judges_every_change(other), "{other}");
        }
    }
}
