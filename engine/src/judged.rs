//! What git says about a change: its branch and its head, the seal's tip, and whether a commit
//! still stands for the one its gates or its review judged, when only the layer's own bookkeeping
//! or a merge that touched nothing of the change came after it.

use crate::log::Entry;
use crate::state::{LogKind, Progress, hashes, log_kind};
use std::collections::BTreeMap;

/// What git says about a change now. Without git, everything is `None`.
#[derive(Debug, Clone, Default)]
pub struct GitView {
    pub available: bool,
    pub branch: Option<String>,
    /// The tip of the change's branch: the commit its gates judge.
    pub head: Option<String>,
    pub seal_tip: Option<String>,
    pub nature_mismatch: Vec<String>,
    pub nature_expands: Vec<String>,
    pub tests_only: bool,
    pub around_judges: bool,
    pub merge_changes_product: bool,
    /// Past gates that failed, the seal moved and the head took it in together with something
    /// else: a round nobody reported, which is before it is judged.
    pub seal_brought_more: bool,
    /// The main branch: its name, its tip, and what it changed since the head last took it in,
    /// the layer's bookkeeping apart. While there is any, a local merge would make a tree no gate
    /// ran on. Empty for a setup log, which ships its seal, and once a change shipped.
    pub main: String,
    pub main_tip: Option<String>,
    pub behind_main: Vec<String>,
    pub checks_on_branch: bool,
    pub gate_plan_changed: bool,
    pub main_after_failed_gates: bool,
    /// Whether the repository has a remote, which says how it likely ships.
    pub has_remote: bool,
    /// Pairs of a commit that was judged and a commit that stands for it: the second differs from
    /// the first only in the orchestrator's bookkeeping, or by a merge of the main branch that
    /// touched none of the files the change touches.
    pub same: Vec<(String, String)>,
    /// Pairs of a commit a person approved and the judged commit that only added the
    /// orchestrator's bookkeeping to it: their approval carries over that, and over nothing else.
    /// A merge of the main branch, which a review may carry over, asks the person again.
    pub approved_same: Vec<(String, String)>,
}

pub(crate) fn test_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.starts_with("features/") || path.ends_with(".feature") || path.contains("/features/step_definitions/")
        || path.rsplit_once('/').is_some_and(|(dirs, _)| dirs.split('/').any(|part| {
        matches!(part, "test" | "tests" | "__tests__" | "testdata" | "spec" | "specs" | "e2e")
            || name.ends_with(".swift") && part.ends_with("Tests")
    })) || name == "tests.py" || name.contains(".test.") || name.contains(".spec.")
        || name.starts_with("test_") || name.rsplit_once('.').is_some_and(|(stem, ext)| {
            stem.ends_with("_test") || stem.ends_with("-test") || ext == "test"
        })
}

pub(crate) fn declared_tests(
    root: &std::path::Path,
    bp: &crate::blueprint::Blueprint,
    paths: &[String],
) -> Result<Vec<String>, String> {
    let Some(tests) = bp.front.get("tests") else { return Ok(vec![]) };
    let tests = tests.as_array().ok_or("tests must list Git pathspecs")?
        .iter().map(|test| test.as_str().filter(|s| !s.trim().is_empty())
            .map(str::to_owned).ok_or("tests must list nonempty Git pathspecs"))
        .collect::<Result<Vec<_>, _>>()?;
    crate::git::match_paths(root, paths, &tests)
}

fn code_path(path: &str) -> bool {
    std::path::Path::new(path).extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
        matches!(ext.to_ascii_lowercase().as_str(),
            "rs" | "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" | "vue" | "svelte"
            | "py" | "rb" | "go" | "java" | "kt" | "kts" | "swift" | "php" | "cs" | "fs"
            | "c" | "h" | "cc" | "hh" | "cpp" | "hpp" | "m" | "mm" | "scala"
            | "sh" | "bash" | "zsh" | "fish" | "ps1" | "lua" | "sql" | "ex" | "exs"
            | "html" | "htm" | "css" | "scss" | "sass" | "less"
        )
    })
}

fn surrounding_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    path.split('/').any(|part| matches!(part, "doc" | "docs" | "documentation" | ".github" | ".gitlab" | "ci"))
        || name.starts_with("readme") || name.starts_with("changelog") || name.starts_with("license")
        || name.ends_with(".md") || name.ends_with(".rst") || name.ends_with(".feature")
}

pub(crate) fn only_tests(
    root: &std::path::Path, bp: &crate::blueprint::Blueprint, id: &str, p: &Progress, gv: &GitView,
) -> bool {
    if bp.gate_key() != "gates" || p.shipped.is_some() || p.skips_build() || p.brief_line.is_none()
        || p.brief_stopped.is_some() || p.kind != Some(LogKind::Change)
    {
        return false;
    }
    let from = if p.sealed_any { p.start.as_deref() } else { gv.main_tip.as_deref() };
    let Some((from, head)) = from.zip(gv.head.as_deref()) else { return false };
    let Some(base) = crate::git::merge_base(root, from, head) else { return false };
    let Ok(mut paths) = crate::git::diff_names(root, &base, head) else { return false };
    let brief = format!("gdd/briefs/{id}.md");
    paths.retain(|file| file != &brief && !bookkeeping_known(root, id, head, file));
    let declared = declared_tests(root, bp, &paths).unwrap_or_default();
    !paths.is_empty() && paths.iter().all(|file| !file.ends_with(".feature")
        && (test_path(file) || declared.contains(file)))
}

/// The orchestrator's bookkeeping, by name: what the layer itself commits as bookkeeping. That is
/// `gdd/backlog.md`, and the files directly in `gdd/log/` named `<id>.jsonl` or
/// `<id>.engine.jsonl` for a valid id; nothing in a subfolder, nothing with another name.
pub fn is_bookkeeping(path: &str) -> bool {
    if path == "gdd/backlog.md" {
        return true;
    }
    let Some(name) = path.strip_prefix("gdd/log/") else {
        return false;
    };
    name.strip_suffix(".engine.jsonl")
        .or_else(|| name.strip_suffix(".jsonl"))
        .is_some_and(crate::valid_id)
}

/// The bookkeeping commits the layer made for a change, as its journal in the working copy keeps
/// them: each commit with the blob of every file it changed.
pub(crate) fn bookkeeping_commits(
    root: &std::path::Path,
    id: &str,
) -> Vec<(String, BTreeMap<String, String>)> {
    if !crate::valid_id(id) {
        return vec![];
    }
    crate::journal::read(&root.join(crate::project::Project::journal_rel(id)))
        .iter()
        .filter(|j| j["command"] == "ship")
        .filter_map(|j| {
            let b = &j["bookkeeping"];
            Some((b["commit"].as_str()?.to_string(), hashes(&b["files"])))
        })
        .collect()
}

/// Compare the reviewed tree with the actual head holding the corrected seal.
pub(crate) fn changed_tests(
    root: &std::path::Path,
    id: &str,
    p: &Progress,
    head: &str,
) -> Option<Vec<String>> {
    let fix = p.checks_fix.as_ref().filter(|f| f.tests_only)?;
    let seal = p.start.as_deref()?;
    if p.checked.as_ref()?.0 <= fix.line || !crate::git::is_ancestor(root, seal, head) {
        return None;
    }
    let before = fix.head.as_deref()?;
    let mut paths = crate::git::diff_names(root, before, head).ok()?;
    paths.retain(|f| !bookkeeping_known(root, id, head, f));
    let built = crate::git::diff_names(root, seal, head).ok()?;
    paths
        .iter()
        .all(|p| fix.paths.contains(p) && !built.contains(p))
        .then_some(paths)
}

/// Whether a bookkeeping file holds, at `commit`, content the orchestrator's bookkeeping of `id` had:
/// the working copy's (both absent counts), or a blob a bookkeeping commit of the layer put there.
/// For commits of the main branch a squash or a rebase made, which descend from none of the layer's.
pub fn bookkeeping_known(root: &std::path::Path, id: &str, commit: &str, path: &str) -> bool {
    if !is_bookkeeping(path) {
        return false;
    }
    let at = crate::git::blob_at(root, commit, path);
    let copy = root
        .join(path)
        .is_file()
        .then(|| crate::git::hash_object(root, path).ok())
        .flatten();
    at == copy
        || at.is_some_and(|blob| {
            bookkeeping_commits(root, id)
                .iter()
                .any(|(_, files)| files.get(path) == Some(&blob))
        })
}

/// Whether a bookkeeping file holds, at `b`, what the orchestrator's bookkeeping holds: the blob
/// of the working copy's file (both absent counts), or the blob a bookkeeping commit of the layer
/// put there, that commit being between `a` and `b`.
fn bookkeeping_holds(
    root: &std::path::Path,
    a: &str,
    b: &str,
    path: &str,
    commits: &[(String, BTreeMap<String, String>)],
) -> bool {
    let at_b = crate::git::blob_at(root, b, path);
    let copy = root
        .join(path)
        .is_file()
        .then(|| crate::git::hash_object(root, path).ok())
        .flatten();
    if at_b == copy {
        return true;
    }
    let Some(blob) = at_b else { return false };
    commits.iter().any(|(c, files)| {
        files.get(path) == Some(&blob)
            && crate::git::is_ancestor(root, a, c)
            && crate::git::is_ancestor(root, c, b)
    })
}

/// A direct merge that changed the branch only by taking files as main held them.
pub(crate) fn took_in_main(root: &std::path::Path, before: &str, head: &str, main: &str) -> bool {
    use crate::git;
    let parents = git::parents(root, head);
    let [first, incoming] = parents.as_slice() else { return false };
    if first != before || !git::is_ancestor(root, incoming, main) {
        return false;
    }
    let changes = git::diff_names(root, before, head);
    let differs = git::diff_names(root, incoming, head);
    changes.is_ok_and(|changes| differs.is_ok_and(|differs| changes.iter().all(|file| !differs.contains(file))))
}

pub(crate) fn omit_main_paths(root: &std::path::Path, main: &str, head: &str, paths: &mut Vec<String>) {
    if let Some(base) = crate::git::merge_base(root, main, head)
        && let Ok(own) = crate::git::diff_names(root, &base, head)
    {
        paths.retain(|file| own.contains(file));
    }
}

impl GitView {
    /// Why a local merge of `id` waits, and the way on, while the main branch holds changes its
    /// head doesn't: take them through its seal.
    pub fn behind(&self, id: &str) -> Option<(String, String)> {
        let first = self.behind_main.first()?;
        let (main, branch) = (&self.main, self.branch.as_deref().unwrap_or("its branch"));
        let rest = match self.behind_main.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        Some((
            format!(
                "{main} changed {first}{rest} since {branch} last took it in, and the gates of {id} never ran with it"
            ),
            if self.checks_on_branch {
                format!("on {branch}, run git merge {}, then gdd gates {id}", crate::gates::quote(main))
            } else {
                format!("bring the change up to date with gdd seal {id} --merge-main, then follow gdd next {id}")
            },
        ))
    }

    /// Whether `now` stands for the commit `judged`: the same commit, or one that changed nothing
    /// a judge looks at since.
    pub fn stands_for(&self, judged: &str, now: &str) -> bool {
        judged == now || self.same.iter().any(|(a, b)| a == judged && b == now)
    }

    /// Look at git for a change and its log: as [`GitView::of`], and which commits stand for the
    /// ones its last gates and its last review judged.
    pub fn for_log(
        root: &std::path::Path,
        id: &str,
        branch: Option<&str>,
        head: Option<&str>,
        entries: &[Entry],
    ) -> GitView {
        let mut gv = GitView::of(root, id, branch, head);
        if !gv.available {
            return gv;
        }
        let p = Progress::of(id, entries);
        gv.checks_on_branch = p.checks_on_branch();
        gv.gate_plan_changed = gv.checks_on_branch && p.last_gates.as_ref()
            .and_then(|run| run.plan.as_ref()).is_some_and(|(at, plan)| {
                gv.main_tip.as_deref().is_some_and(|tip| {
                    tip != at && crate::project::Project::open(root).config_blob_at(tip).as_ref() != Some(plan)
                })
            });
        if p.checks_only() && branch.is_none() && head.is_none() {
            if !gv.checks_on_branch {
                gv.branch = gv.seal_tip.as_ref().map(|_| format!("gdd-seal/{id}"));
                gv.head = gv.seal_tip.clone();
            } else if !p.checks_done {
                gv.head = None;
            }
        }
        if p.brief_stopped.is_none() && p.shipped.is_none()
            && !matches!(p.nature(), "new" | "undo")
            && let (Some(head), Some(main)) = (&gv.head, &gv.main_tip)
        {
            let from = if !p.sealed_any && !p.checks_on_branch() || p.checks_only() || p.nature() == "around" {
                main
            } else {
                p.start.as_ref().unwrap_or(main)
            };
            let base = crate::git::merge_base(root, from, head).unwrap_or_else(|| from.clone());
            let mut paths = crate::git::diff_names(root, &base, head).unwrap_or_default();
            if p.checks_on_branch() && from != main {
                omit_main_paths(root, main, head, &mut paths);
            }
            let bp = crate::project::Project::open(root).blueprint_at(&base);
            let declared = bp.as_ref().and_then(|bp| declared_tests(root, bp, &paths).ok()).unwrap_or_default();
            let tests = |file: &String| test_path(file) || declared.contains(file)
                || p.checks_on_branch() && p.checks_sealed.contains_key(file);
            gv.nature_expands = paths.iter().filter(|file| {
                !tests(file) && !surrounding_path(file) && !is_bookkeeping(file)
                    && crate::git::blob_at(root, &base, file).is_none()
                    && crate::git::blob_at(root, head, file).is_some()
            }).cloned().collect();
            if p.nature() == "around" {
                gv.around_judges = paths.iter().any(|f| {
                    p.sealed.contains_key(f) || tests(f) || crate::commands::judges_every_change(f)
                });
                gv.nature_expands.extend(paths.iter().filter(|f| {
                    code_path(f) && !tests(f) && !surrounding_path(f)
                }).cloned());
                gv.nature_expands.sort();
                gv.nature_expands.dedup();
            } else {
                paths.retain(|f| match p.nature() {
                    "text" | "tidy" => {
                        (p.nature() == "text" && code_path(f) && !tests(f))
                            || (tests(f) && bp.as_ref().is_none_or(|bp| bp.gate_key() == "checks"))
                    }
                    "fix" => false,
                    _ => !bookkeeping_known(root, id, head, f) && (
                        !(tests(f) || f.ends_with(".feature") || f == "gdd/debt.md" || *f == format!("gdd/briefs/{id}.md"))
                            || p.start.as_ref().is_none_or(|start| {
                                crate::git::blob_at(root, start, f) != crate::git::blob_at(root, head, f)
                            })
                    ),
                });
                gv.nature_mismatch = paths;
            }
        }
        if log_kind(id) != LogKind::Setup
            && p.shipped.is_none()
            && let (Some(main), Some(head)) = (gv.main_tip.as_deref(), gv.head.as_deref())
            && let Some(base) = crate::git::merge_base(root, main, head)
        {
            gv.behind_main = crate::git::diff_names(root, &base, main).unwrap_or_default();
            gv.behind_main.retain(|p| !is_bookkeeping(p));
        }
        if p.merging_checks_fix()
            && let Some(before) = p
                .checks_fix
                .as_ref()
                .filter(|f| f.tests_only)
                .and_then(|f| f.head.as_deref())
            && let Some(head) = gv.head.as_deref()
        {
            gv.merge_changes_product = head != before
                && !only_bookkeeping(root, id, before, head)
                && changed_tests(root, id, &p, head).is_none();
        }
        if gv.checks_on_branch
            && let Some(was) = p.failed_gates().and_then(|run| run.head.as_deref())
            && let (Some(head), Some(main)) = (gv.head.as_deref(), gv.main_tip.as_deref())
        {
            gv.main_after_failed_gates = was != head && took_in_main(root, was, head, main);
        }
        // Past gates that failed, a seal can move the branch without a round to report.
        if p.seal_since_gates
            && let Some(was) = p.failed_gates().and_then(|g| g.head.as_deref())
            && let (Some(head), Some(tip)) = (gv.head.as_deref(), gv.seal_tip.as_deref())
            && was != head
        {
            gv.seal_brought_more = !crate::seal::only_took_in(root, was, tip, head);
        }
        let g = p.last_gates.as_ref().and_then(|g| g.head.clone());
        let r = p.last_review.as_ref().and_then(|r| r.head.clone());
        let r_start = p.last_review.as_ref().and_then(|r| r.start.clone());
        let mut same = vec![];
        // What a person approved, against the commit judged since: the gates run again on the
        // head that carries the bookkeeping judge the same work.
        if let Some(judged) = p.judged_head() {
            for saw in p.approved_heads.values().filter(|saw| saw.as_str() != judged) {
                if only_bookkeeping(root, id, saw, judged) {
                    gv.approved_same.push((saw.clone(), judged.to_string()));
                }
            }
        }
        if let Some(h) = gv.head.clone() {
            for j in [&g, &r].into_iter().flatten() {
                if j != &h && only_bookkeeping(root, id, j, &h) {
                    same.push((j.clone(), h.clone()));
                }
            }
        }
        if let (Some(r), Some(g)) = (&r, &g)
            && r != g
            && (only_bookkeeping(root, id, r, g)
                || review_carries(root, r, g, r_start.as_deref(), &gv))
        {
            same.push((r.clone(), g.clone()));
            if let Some(h) = gv.head.clone()
                && h != *g
                && only_bookkeeping(root, id, g, &h)
            {
                same.push((r.clone(), h));
            }
        }
        gv.same = same;
        gv
    }
}

/// Whether `b` differs from `a` only in the orchestrator's bookkeeping of change `id`, `a` being in
/// `b`'s history: every path that differs is a bookkeeping file by name ([`is_bookkeeping`]), and
/// holds at `b` the working copy's content or what the layer's own bookkeeping commit put there.
/// A file a builder put under `gdd/log/` is neither, and the head that carries it is not judged.
/// Nor is a merge that brought the main branch in and kept none of it: the files are the same, and
/// what each commit that came in changed counts too.
pub fn only_bookkeeping(root: &std::path::Path, id: &str, a: &str, b: &str) -> bool {
    if !crate::git::is_ancestor(root, a, b) {
        return false;
    }
    let (Ok(names), Ok(came_in)) = (
        crate::git::diff_names(root, a, b),
        crate::git::changed_since(root, a, b),
    ) else {
        return false;
    };
    if !names.iter().chain(&came_in).all(|p| is_bookkeeping(p)) {
        return false;
    }
    let commits = bookkeeping_commits(root, id);
    names
        .iter()
        .all(|p| bookkeeping_holds(root, a, b, p, &commits))
}

/// Whether `at` holds exactly what `judged` holds in every file the change touched from `start` to
/// `judged`, blob by blob: how a change merged by squash or by rebase, whose commits aren't in the
/// main branch, is still found there. Returns how many files it compared, or the first that differs.
pub fn holds_judged(
    root: &std::path::Path,
    start: &str,
    judged: &str,
    at: &str,
) -> Result<usize, String> {
    if start.is_empty() {
        return Err("no <start> to compare from".into());
    }
    let touched = crate::git::diff_names(root, start, judged)?;
    if touched.is_empty() {
        return Err("the change touched no file".into());
    }
    for p in &touched {
        if crate::git::blob_at(root, judged, p) != crate::git::blob_at(root, at, p) {
            return Err(format!("{p} differs"));
        }
    }
    Ok(touched.len())
}

/// Whether a review of `reviewed` still holds on `judged`: everything between them came from the
/// main branch or the seal, and none of it touched the files the change touched as reviewed.
pub fn review_carries(
    root: &std::path::Path,
    reviewed: &str,
    judged: &str,
    start: Option<&str>,
    gv: &GitView,
) -> bool {
    use crate::git;
    let Some(start) = start else { return false };
    if !git::is_ancestor(root, reviewed, judged) {
        return false;
    }
    // What came in brought another blueprint: its color and what it asks are read again under
    // it, by a review of the new head.
    let mut plan = vec![crate::blueprint::MARKDOWN, crate::blueprint::CODEOWNERS];
    plan.extend(crate::blueprint::PLAN_FILES);
    if !git::diff_names_in(root, reviewed, judged, &plan.iter().map(|path| format!(":(literal){path}")).collect::<Vec<_>>())
        .is_ok_and(|changed| changed.is_empty())
    {
        return false;
    }
    let mut args = vec![
        "rev-list".to_string(),
        "--no-merges".into(),
        judged.into(),
        format!("^{reviewed}"),
    ];
    if let Some(m) = &gv.main_tip {
        args.push(format!("^{m}"));
    }
    if let Some(s) = &gv.seal_tip {
        args.push(format!("^{s}"));
    }
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let Ok(own) = git::out(root, &a) else {
        return false;
    };
    if !own.trim().is_empty() {
        return false;
    }
    // The difference between the two heads misses a conflict settled for the change's side, so
    // what each commit that came in changed counts too.
    let (Ok(touched), Ok(brought), Ok(came_in)) = (
        git::diff_names(root, start, reviewed),
        git::diff_names(root, reviewed, judged),
        git::changed_since(root, reviewed, judged),
    ) else {
        return false;
    };
    brought
        .iter()
        .chain(&came_in)
        .filter(|p| !is_bookkeeping(p))
        .all(|p| !touched.contains(p))
}

impl GitView {
    /// Look at git for a change. `branch` overrides the usual names of the change's branch.
    pub fn of(
        root: &std::path::Path,
        id: &str,
        branch: Option<&str>,
        head: Option<&str>,
    ) -> GitView {
        if !crate::git::is_repo(root) {
            return GitView::default();
        }
        let seal = format!("gdd-seal/{id}");
        // A setup log ships its seal: what it sets up lives there, and nobody builds on top.
        let branch = branch
            .map(str::to_string)
            .or_else(|| crate::git::change_branch(root, id))
            .or_else(|| {
                (log_kind(id) == LogKind::Setup
                    && crate::git::commit_of(root, &format!("refs/heads/{seal}")).is_some())
                .then_some(seal.clone())
            });
        let head = head
            .and_then(|h| crate::git::commit_of(root, h))
            .or_else(|| branch.as_ref().and_then(|b| crate::git::commit_of(root, b)));
        let main = crate::git::main_branch(root);
        GitView {
            available: true,
            has_remote: crate::git::out(root, &["remote"]).is_ok_and(|r| !r.trim().is_empty()),
            same: vec![],
            approved_same: vec![],
            merge_changes_product: false,
            seal_brought_more: false,
            nature_mismatch: vec![],
            nature_expands: vec![],
            tests_only: false,
            around_judges: false,
            behind_main: vec![],
            checks_on_branch: false,
            gate_plan_changed: false,
            main_after_failed_gates: false,
            seal_tip: crate::git::commit_of(root, &format!("refs/heads/gdd-seal/{id}")),
            main_tip: crate::git::commit_of(root, &crate::git::branch_ref(&main)),
            main,
            branch,
            head,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookkeeping_is_only_what_the_layer_commits() {
        for p in [
            "gdd/backlog.md",
            "gdd/log/empty-cart.jsonl",
            "gdd/log/empty-cart.engine.jsonl",
            "gdd/log/blueprint.engine.jsonl",
        ] {
            assert!(is_bookkeeping(p), "{p}");
        }
        for p in [
            "gdd/log/payload.sh",
            "gdd/log/sub/x.jsonl",
            "gdd/log/Empty-Cart.jsonl",
            "gdd/log/.jsonl",
            "gdd/log/x.jsonl.bak",
            "gdd/log/x y.jsonl",
            "gdd/logs/x.jsonl",
            "gdd/backlog.md.orig",
        ] {
            assert!(!is_bookkeeping(p), "{p}");
        }
    }
}
