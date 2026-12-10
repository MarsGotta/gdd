//! Sealing: committing what judges a change on `gdd-seal/<id>`, without touching the checkout or
//! its index. It writes git objects through a throwaway index and moves only the seal's ref.

use crate::git;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Sealed {
    pub parent: String,
    pub commit: String,
    /// Each file with its blob hash, as sealed.
    pub files: Vec<(String, String)>,
    /// Nothing changed: the seal already held these files as they are.
    pub unchanged: bool,
}

pub fn seal_ref(id: &str) -> String {
    format!("refs/heads/gdd-seal/{id}")
}

/// Commit some files of the working copy on the seal of a change, on top of `parent` (the seal's
/// tip, or the base when there is no seal yet), and check each sealed blob is the working copy's.
pub fn seal(
    root: &Path,
    id: &str,
    parent: &str,
    files: &[String],
    message: &str,
) -> Result<Sealed, String> {
    if files.is_empty() {
        return Err("name the files to seal: the brief and its scenarios".into());
    }
    commit_on(root, &seal_ref(id), parent, files, message)
}

/// Commit some files of the working copy on a branch, on top of `parent`, through a throwaway
/// index: neither the checkout nor its index is touched, and only that branch's ref moves.
pub fn commit_on(
    root: &Path,
    reference: &str,
    parent: &str,
    files: &[String],
    message: &str,
) -> Result<Sealed, String> {
    let old = git::commit_of(root, reference);
    if let Some(old) = &old && old != parent {
        return Err(format!("{reference} is at {old}, not at {parent}: commit on top of its tip"));
    }
    let committed = commit_files(root, parent, files, message)?;
    if !committed.unchanged {
        let expected = old.unwrap_or_else(|| "0".repeat(parent.len()));
        git::out(root, &["update-ref", reference, &committed.commit, &expected])?;
    }
    Ok(committed)
}

/// Write the commit without moving a ref, so an ordinary change branch can advance with its
/// checkout intact.
pub(crate) fn commit_files(root: &Path, parent: &str, files: &[String], message: &str) -> Result<Sealed, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let index = dir.path().join("index").to_string_lossy().to_string();
    let env = [("GIT_INDEX_FILE", index.as_str())];
    git::out_env(root, &["read-tree", parent], &env)?;
    let mut sealed = vec![];
    for f in files {
        let path = root.join(f);
        if !path.is_file() {
            return Err(format!("{f} is not a file of the working copy"));
        }
        let hash = git::out(root, &["hash-object", "-w", "--", f])?;
        let mode = mode_of(&path);
        git::out_env(
            root,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("{mode},{hash},{f}"),
            ],
            &env,
        )?;
        sealed.push((f.clone(), hash));
    }
    let tree = git::out_env(root, &["write-tree"], &env)?;
    let parent_tree = git::out(root, &["rev-parse", &format!("{parent}^{{tree}}")])?;
    if tree == parent_tree {
        return Ok(Sealed {
            parent: parent.into(),
            commit: parent.into(),
            files: sealed,
            unchanged: true,
        });
    }
    let commit = git::out(root, &["commit-tree", &tree, "-p", parent, "-m", message])?;
    for (f, h) in &sealed {
        let at = git::blob_at(root, &commit, f);
        if at.as_deref() != Some(h.as_str()) {
            return Err(format!("{f} at {commit} is not the working copy's {h}"));
        }
    }
    Ok(Sealed {
        parent: parent.into(),
        commit,
        files: sealed,
        unchanged: false,
    })
}

/// Replace one recorded file on the seal using bytes supplied by the layer.
pub(crate) fn replace_file(root: &Path, id: &str, parent: &str, path: &str, text: &str) -> Result<(String, String), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let draft = dir.path().join("scenario");
    std::fs::write(&draft, text).map_err(|e| e.to_string())?;
    let index = dir.path().join("index");
    let env = [("GIT_INDEX_FILE", index.to_str().ok_or("invalid temporary index path")?)];
    let blob = git::out(root, &["hash-object", "-w", "--no-filters", "--", draft.to_str().ok_or("invalid draft path")?])?;
    let entry = git::out(root, &["--literal-pathspecs", "ls-tree", parent, "--", path])?;
    let mode = entry.split_whitespace().next().filter(|mode| matches!(*mode, "100644" | "100755"))
        .ok_or("the scenario must be a regular file on the seal")?;
    git::out_env(root, &["read-tree", parent], &env)?;
    git::out_env(root, &["update-index", "--cacheinfo", &format!("{mode},{blob},{path}")], &env)?;
    let tree = git::out_env(root, &["write-tree"], &env)?;
    let commit = git::out(root, &["commit-tree", &tree, "-p", parent, "-m", &format!("Correct a scenario of {id}")])?;
    git::out(root, &["update-ref", &seal_ref(id), &commit, parent])?;
    Ok((commit, blob))
}

#[cfg(unix)]
fn mode_of(path: &Path) -> &'static str {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(m) if m.permissions().mode() & 0o111 != 0 => "100755",
        _ => "100644",
    }
}

#[cfg(not(unix))]
fn mode_of(_: &Path) -> &'static str {
    "100644"
}

/// The tree a merge of `theirs` into `ours` gives, through `git merge-tree`, without a checkout.
/// A conflict comes back as the paths it is in.
pub(crate) fn merged_tree(root: &Path, ours: &str, theirs: &str) -> Result<String, String> {
    let o = git::run(
        root,
        &["merge-tree", "--write-tree", "--name-only", ours, theirs],
    )?;
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    if o.status.code() == Some(1) {
        let conflicts: Vec<&str> = text.lines().skip(1).filter(|l| !l.is_empty()).collect();
        return Err(format!("conflicts in {}", conflicts.join(", ")));
    }
    if !o.status.success() {
        return Err(format!("git merge-tree: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(text.lines().next().unwrap_or("").trim().to_string())
}

/// A commit that merges `theirs` into `ours`, without a checkout.
fn merge_commit(root: &Path, ours: &str, theirs: &str, msg: &str) -> Result<String, String> {
    let tree = merged_tree(root, ours, theirs)?;
    git::out(
        root,
        &["commit-tree", &tree, "-p", ours, "-p", theirs, "-m", msg],
    )
}

/// Whether `head` holds exactly what `was` held with the seal's tip merged in: a branch that only
/// took the seal in. A merge that conflicts was settled by hand, which is work on the change.
pub fn only_took_in(root: &Path, was: &str, tip: &str, head: &str) -> bool {
    let tree = |commit: &str| git::out(root, &["rev-parse", &format!("{commit}^{{tree}}")]).ok();
    merged_tree(root, was, tip).ok() == tree(head)
}

/// Merge the main branch into the seal, through `git merge-tree`, without a checkout. Returns the
/// new tip, or the old one when the main branch is already in it.
pub fn merge_main(root: &Path, id: &str, main: &str) -> Result<String, String> {
    merge_main_from(root, id, main, None)
}

pub(crate) fn merge_main_from(root: &Path, id: &str, main: &str, start: Option<&str>) -> Result<String, String> {
    let reference = seal_ref(id);
    let old = git::commit_of(root, &reference);
    let tip = old.as_deref().or(start).ok_or(format!("{reference} doesn't exist and no brief names a start"))?;
    let main_tip =
        git::commit_of(root, &git::branch_ref(main)).ok_or(format!("{main} doesn't exist"))?;
    if old.is_some() && git::is_ancestor(root, &main_tip, tip) {
        return Ok(tip.into());
    }
    let msg = format!("Merge {main} into the seal of {id}");
    let tree = merged_tree(root, tip, &main_tip).map_err(|e| {
        format!("merging {main} into the seal {e}: whoever wrote what conflicts settles it")
    })?;
    // Old main branches can already hold an active change's accounting. Keep it out of the
    // merged tree while retaining main's actual commit as a parent.
    let paths = [format!("gdd/log/{id}.jsonl"), format!("gdd/log/{id}.engine.jsonl"),
        format!("gdd/briefs/{id}")];
    let entries = git::out(root, &["ls-tree", "-r", "--name-only", &tree, "--",
        &paths[0], &paths[1], &paths[2]])?;
    let tree = if entries.is_empty() {
        tree
    } else {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let index = dir.path().join("index");
        let env = [("GIT_INDEX_FILE", index.to_str().ok_or("invalid temporary index path")?)];
        git::out_env(root, &["read-tree", &tree], &env)?;
        let mut remove = vec!["rm", "-rf", "--cached", "--ignore-unmatch", "--"];
        remove.extend(paths.iter().map(String::as_str));
        git::out_env(root, &remove, &env)?;
        git::out_env(root, &["write-tree"], &env)?
    };
    let mut args = vec!["commit-tree", &tree, "-p", tip, "-m", &msg];
    if tip != main_tip {
        args.extend(["-p", &main_tip]);
    }
    let commit = git::out(root, &args)?;
    let expect = old.unwrap_or_else(|| "0".repeat(main_tip.len()));
    git::out(root, &["update-ref", &reference, &commit, &expect])?;
    Ok(commit)
}

/// The commit that merges the seal's tip into a change's branch, made without a checkout and
/// without moving the branch: its head, when it already holds the tip (decision 153).
pub fn seal_merged_into(root: &Path, id: &str, head: &str, tip: &str) -> Result<String, String> {
    if git::is_ancestor(root, tip, head) {
        return Ok(head.to_string());
    }
    merge_commit(root, head, tip, &format!("Merge the corrected seal of {id}"))
}
