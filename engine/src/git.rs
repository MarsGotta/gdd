//! The few git commands the layer needs, each one a small function. A gate clone fetches refs only from the local project.
//! The layer never pushes or deletes a project branch.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const NO_HOOKS: &str = if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" };

/// Whether a git answers one command once: the hash of the empty blob, on one line. On macOS, the
/// launcher at `/usr/bin/git` and the git inside the full developer tools were seen, from inside a
/// sandbox that keeps them from writing their cache, running each command three times and exiting 0
/// after a fatal error: lists came back tripled and a throwaway index was never written.
fn answers_once(git: &str) -> bool {
    Command::new(git)
        .args(["-c", NO_HOOKS, "hash-object", "-t", "blob", "--stdin"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|o| {
            let out = String::from_utf8_lossy(&o.stdout);
            let mut lines = out.lines();
            o.status.success()
                && lines
                    .next()
                    .is_some_and(|h| h.len() >= 40 && h.chars().all(|c| c.is_ascii_hexdigit()))
                && lines.next().is_none()
        })
}

/// The git to run: `GDD_GIT` when set, else the first of the one on the path and the usual places
/// of a real one that answers a command once. With none, every git command is refused, loudly:
/// a layer that keeps the evidence can't run on a git that repeats itself.
fn program() -> Result<&'static str, String> {
    static GIT: std::sync::OnceLock<Result<String, String>> = std::sync::OnceLock::new();
    GIT.get_or_init(|| {
        if let Ok(g) = std::env::var("GDD_GIT")
            && !g.is_empty()
        {
            return Ok(g);
        }
        let mut tries: Vec<String> = vec![];
        let on_path = std::env::var_os("PATH").and_then(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join("git"))
                .find(|g| g.is_file())
        });
        let launcher = on_path.as_deref() == Some(Path::new("/usr/bin/git"));
        if !launcher {
            tries.push("git".into());
        }
        tries.push("/Library/Developer/CommandLineTools/usr/bin/git".into());
        tries.push("/opt/homebrew/bin/git".into());
        tries.push("/usr/local/bin/git".into());
        if launcher {
            tries.push("git".into());
        }
        for g in &tries {
            if answers_once(g) {
                return Ok(g.clone());
            }
        }
        Err(format!(
            "no git here answers a command once (tried {}): set GDD_GIT to a real git",
            tries.join(", ")
        ))
    })
    .as_ref()
    .map(String::as_str)
    .map_err(Clone::clone)
}

fn base(root: &Path) -> Result<Command, String> {
    let mut c = Command::new(program()?);
    c.arg("-C")
        .arg(root)
        .args(["-c", "core.quotepath=off", "-c", NO_HOOKS])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .stdin(Stdio::null());
    Ok(c)
}

/// With `GDD_TRACE_GIT` set, say on standard error what each git command was given and gave back.
fn trace(args: &[&str], o: &Output) {
    if std::env::var_os("GDD_TRACE_GIT").is_some() {
        eprintln!(
            "gdd-git {:?}: exit {:?}, stdout {:?}, stderr {:?}",
            args,
            o.status.code(),
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

pub fn run(root: &Path, args: &[&str]) -> Result<Output, String> {
    run_env(root, args, &[])
}

pub fn run_env(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<Output, String> {
    let mut c = base(root)?;
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c
        .args(args)
        .output()
        .map_err(|e| format!("git could not run: {e}"))?;
    trace(args, &o);
    Ok(o)
}

/// Run git and return its output, trimmed, or what it said on failure.
pub fn out(root: &Path, args: &[&str]) -> Result<String, String> {
    out_env(root, args, &[])
}

pub fn out_env(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
    let o = run_env(root, args, env)?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&o.stderr).trim()
        ))
    }
}

fn z_list(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect()
}

pub fn is_repo(root: &Path) -> bool {
    run(root, &["rev-parse", "--git-dir"]).is_ok_and(|o| o.status.success())
}

/// What git says where there is a repository and it won't read it, with the folder to mark as
/// safe when its reason is that another user owns it, as with a checkout in a CI container.
/// `None` where git reads the repository, and where there is none: `is_repo` can't tell this from
/// no repository at all, and a command that took it for one would go on without git.
pub fn refuses(root: &Path) -> Option<(String, Option<std::path::PathBuf>)> {
    // git's own words, untranslated: the reason is read from them.
    let o = base(root)
        .ok()?
        .args(["rev-parse", "--git-dir"])
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if o.status.success() {
        return None;
    }
    let here = std::fs::canonicalize(root).ok()?;
    let ceilings = std::env::var_os("GIT_CEILING_DIRECTORIES").unwrap_or_default();
    let top = here
        .ancestors()
        .take_while(|d| *d == here || !std::env::split_paths(&ceilings).any(|c| c == *d))
        .find(|d| d.join(".git").exists())?;
    let said = String::from_utf8_lossy(&o.stderr);
    let first = said
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string();
    let owned = said.contains("dubious ownership");
    Some((first, owned.then(|| top.to_path_buf())))
}

/// The commit a name points to, or `None`. The name goes after `--end-of-options`, so one that
/// starts with `-` is never taken for an option.
pub fn commit_of(root: &Path, rev: &str) -> Option<String> {
    rev_parse(root, &format!("{rev}^{{commit}}"))
}

fn rev_parse(root: &Path, spec: &str) -> Option<String> {
    let args = ["rev-parse", "--verify", "--quiet", "--end-of-options", spec];
    out(root, &args).ok().filter(|s| !s.is_empty())
}

/// The blob of a path at a commit, or `None`.
pub fn blob_at(root: &Path, commit: &str, path: &str) -> Option<String> {
    rev_parse(root, &format!("{commit}:{path}"))
}

/// Whether the given path held this blob on the branch's first-parent history.
pub fn held_blob(root: &Path, branch: &str, path: &str, blob: &str) -> bool {
    out(root, &["rev-list", "--objects", "--first-parent", "--end-of-options", branch, "--", path])
        .is_ok_and(|history| history.lines().any(|line| line.split_once(' ') == Some((blob, path))))
}

/// Every file of a commit with its blob, from one `git ls-tree`: asking `blob_at` for each of
/// thousands of paths is thousands of processes.
pub fn blobs_at(root: &Path, commit: &str) -> Result<BTreeMap<String, String>, String> {
    let args = ["ls-tree", "-r", "-z", "--full-tree", "--end-of-options", commit];
    let o = run(root, &args)?;
    if !o.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(z_list(&o.stdout)
        .into_iter()
        .filter_map(|e| {
            let (meta, path) = e.split_once('\t')?;
            let blob = meta.split(' ').nth(2)?;
            Some((path.to_string(), blob.to_string()))
        })
        .collect())
}

pub(crate) fn tree_paths(
    root: &Path, commit: &str, paths: &std::collections::BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let mut args = vec!["--literal-pathspecs", "ls-tree", "-r", "-z", "--full-tree", "--name-only",
        "--end-of-options", commit, "--"];
    args.extend(paths.iter().map(String::as_str));
    let result = run(root, &args)?;
    if result.status.success() {
        Ok(z_list(&result.stdout))
    } else {
        Err(String::from_utf8_lossy(&result.stderr).trim().to_owned())
    }
}

/// The parents of a commit, the first one first.
pub fn parents(root: &Path, commit: &str) -> Vec<String> {
    out(
        root,
        &[
            "rev-list",
            "--parents",
            "-n",
            "1",
            "--end-of-options",
            commit,
        ],
    )
    .map(|l| l.split_whitespace().skip(1).map(str::to_string).collect())
    .unwrap_or_default()
}

/// The commits of `tip`'s first-parent line that `base` doesn't hold, the oldest first: the
/// commits a branch such as the main one took, one by one, since `base`.
pub fn first_parents(root: &Path, base: &str, tip: &str) -> Result<Vec<String>, String> {
    let not_base = format!("^{base}");
    let listed = out(
        root,
        &[
            "rev-list",
            "--first-parent",
            "--reverse",
            "--end-of-options",
            tip,
            &not_base,
        ],
    )?;
    Ok(listed.lines().map(str::to_string).collect())
}

/// The paths a commit changed against its first parent.
pub fn changed_by(root: &Path, commit: &str) -> Result<Vec<String>, String> {
    diff_names(root, &format!("{commit}^1"), commit)
}

/// The paths changed, each against its parent, by the commits `tip` holds and `base` doesn't,
/// merges apart.
pub fn changed_since(root: &Path, base: &str, tip: &str) -> Result<Vec<String>, String> {
    let not_base = format!("^{base}");
    let o = run(
        root,
        &[
            "log",
            "--no-merges",
            "--no-renames",
            "--name-only",
            "-z",
            "--format=",
            "--end-of-options",
            tip,
            &not_base,
        ],
    )?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(z_list(&o.stdout))
}

/// The text of a path at a commit, or `None`. The commit can come from a log someone wrote by
/// hand: it goes after `--end-of-options`, so one that starts with a dash is never an option.
pub fn show(root: &Path, commit: &str, path: &str) -> Option<String> {
    let spec = format!("{commit}:{path}");
    let o = run(root, &["show", "--end-of-options", &spec]).ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The text of a blob by its hash, or `None` when the repository doesn't hold it.
pub fn blob_text(root: &Path, blob: &str) -> Option<String> {
    let o = run(root, &["cat-file", "blob", "--end-of-options", blob]).ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The bytes of a path at a commit, or `None`.
pub fn blob_bytes(root: &Path, commit: &str, path: &str) -> Option<Vec<u8>> {
    let spec = format!("{commit}:{path}");
    let o = run(root, &["cat-file", "blob", "--end-of-options", &spec]).ok()?;
    o.status.success().then_some(o.stdout)
}

/// The files at a commit that cite a scenario as `gdd:<id>`, as tests name theirs, outside `gdd/`
/// and `features/`: none when nothing does, or when git can't say. The commit comes from a log a
/// role can write, so it goes after `--end-of-options`: an option there would run what it names.
pub fn citing(root: &Path, commit: &str, id: &str) -> Vec<String> {
    let pattern = format!("gdd:{id}([^a-z0-9-]|$)");
    let args = [
        "grep", "-l", "-z", "-E", "-e", &pattern, "--end-of-options", commit, "--", ".",
        ":(exclude)gdd", ":(exclude)features",
    ];
    let Ok(o) = run(root, &args) else {
        return vec![];
    };
    if !o.status.success() {
        return vec![];
    }
    let at = format!("{commit}:");
    z_list(&o.stdout)
        .into_iter()
        .map(|f| f.strip_prefix(&at).map(str::to_string).unwrap_or(f))
        .collect()
}

/// `git hash-object <file>`, the blob hash of a file in the working copy.
pub fn hash_object(root: &Path, path: &str) -> Result<String, String> {
    out(root, &["hash-object", "--", path])
}

pub(crate) fn hash_raw_file(root: &Path, path: &str) -> Result<String, String> {
    out(root, &["hash-object", "--no-filters", "--", path])
}

pub(crate) fn hash_bytes(root: &Path, bytes: &[u8]) -> Result<String, String> {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    file.write_all(bytes).map_err(|e| e.to_string())?;
    let path = file.path().to_str().ok_or("the temporary path is not UTF-8")?;
    hash_raw_file(root, path)
}

pub fn is_ancestor(root: &Path, a: &str, b: &str) -> bool {
    run(
        root,
        &["merge-base", "--is-ancestor", "--end-of-options", a, b],
    )
    .is_ok_and(|o| o.status.success())
}

pub fn merge_base(root: &Path, a: &str, b: &str) -> Option<String> {
    out(root, &["merge-base", "--end-of-options", a, b])
        .ok()
        .filter(|s| !s.is_empty())
}

/// The paths that differ between two commits, `git diff --name-only a b`.
pub fn diff_names(root: &Path, a: &str, b: &str) -> Result<Vec<String>, String> {
    diff_names_in(root, a, b, &[])
}

/// The paths that differ between two commits within some pathspecs.
pub fn diff_names_in(
    root: &Path,
    a: &str,
    b: &str,
    specs: &[String],
) -> Result<Vec<String>, String> {
    let mut args = vec![
        "diff",
        "--name-only",
        "-z",
        "--no-renames",
        "--end-of-options",
        a,
        b,
        "--",
    ];
    args.extend(specs.iter().map(String::as_str));
    let o = run(root, &args)?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(z_list(&o.stdout))
}

/// The paths that differ between two commits or trees, as `diff_names` lists them, in a
/// repository named by the environment, such as `GIT_DIR` and `GIT_WORK_TREE`.
pub fn diff_names_env(root: &Path, a: &str, b: &str, env: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let o = run_env(root, &["diff", "--name-only", "-z", "--no-renames", "--end-of-options", a, b, "--"], env)?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(z_list(&o.stdout))
}

/// Files changed, lines added and lines taken out between two commits, within some pathspecs.
fn numstat(root: &Path, a: &str, b: &str, specs: &[&str]) -> Option<(i64, i64, i64)> {
    // A start or head read from a log is never taken for an option.
    let mut args = vec!["diff", "--numstat", "--no-renames", "--end-of-options", a, b, "--"];
    args.extend(specs);
    let o = out(root, &args).ok()?;
    let (mut files, mut add, mut del) = (0, 0, 0);
    for line in o.lines() {
        let mut parts = line.split('\t');
        let (x, y) = (parts.next()?, parts.next()?);
        files += 1;
        add += x.parse::<i64>().unwrap_or(0);
        del += y.parse::<i64>().unwrap_or(0);
    }
    Some((files, add, del))
}

/// Files changed, lines added and lines taken out between two commits.
pub fn shortstat(root: &Path, a: &str, b: &str) -> Option<(i64, i64, i64)> {
    numstat(root, a, b, &[])
}

/// The lines added and taken out between two commits, without the orchestrator's bookkeeping
/// (the `.jsonl` files directly in `gdd/log/` and the backlog), as `git diff --shortstat` counts
/// them: anything else a builder puts under `gdd/log/` counts.
pub fn changed_lines(root: &Path, a: &str, b: &str) -> Option<i64> {
    let ours = [
        ".",
        ":(exclude,glob)gdd/log/*.jsonl",
        ":(exclude)gdd/backlog.md",
    ];
    numstat(root, a, b, &ours).map(|(_, add, del)| add + del)
}

/// The tracked files of the index that match some pathspecs, `git ls-files -- <pathspec>...`.
pub fn ls_files(root: &Path, specs: &[String]) -> Result<Vec<String>, String> {
    let mut args = vec!["ls-files", "-z", "--"];
    args.extend(specs.iter().map(String::as_str));
    let o = run(root, &args)?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(z_list(&o.stdout))
}

/// Which of some paths, existing or not, git's own pathspec matching puts under some pathspecs.
/// It builds a throwaway index that holds just those paths and asks `git ls-files` about it, so the
/// answer is git's, `:(glob)` and every other magic included, and the real index is never touched.
pub fn match_paths(root: &Path, paths: &[String], specs: &[String]) -> Result<Vec<String>, String> {
    if paths.is_empty() || specs.is_empty() {
        return Ok(vec![]);
    }
    // The index holds a path once, however often a caller lists it.
    let paths: std::collections::BTreeSet<&String> = paths.iter().collect();
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let index = dir.path().join("index");
    let index = index.to_string_lossy().to_string();
    let empty = out(root, &["hash-object", "-t", "blob", "--stdin"])
        .ok()
        .filter(|h| h.len() >= 40 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .unwrap_or_else(|| "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391".into());
    let mut input = String::new();
    for p in &paths {
        input.push_str(&format!("100644 {empty}\t{p}\0"));
    }
    let mut c = base(root)?;
    c.env("GIT_INDEX_FILE", &index)
        .args(["update-index", "--add", "-z", "--index-info"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().ok_or("no stdin for git")?;
        stdin
            .write_all(input.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    trace(&["update-index", "--index-info", &input], &o);
    if !o.status.success() {
        return Err(format!(
            "git update-index: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    // A wrong answer here is silent: paths that never reached the throwaway index look like paths
    // no zone covers. So look before asking.
    let held = run_env(root, &["ls-files", "-z"], &[("GIT_INDEX_FILE", &index)])?;
    if !held.status.success() || z_list(&held.stdout).len() != paths.len() {
        return Err(format!(
            "git did not take {} paths into a throwaway index (it holds {}): {}",
            paths.len(),
            z_list(&held.stdout).len(),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    let mut args = vec!["ls-files", "-z", "--"];
    args.extend(specs.iter().map(String::as_str));
    let o = run_env(root, &args, &[("GIT_INDEX_FILE", &index)])?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(z_list(&o.stdout))
}

/// Whether git can write a ref here: it creates a throwaway ref, `refs/gdd-probe/<random>`, and
/// deletes it. A repository whose `.git` can't be written passes every read and fails here, before
/// anything is sealed or built.
pub fn can_write_ref(root: &Path) -> Result<(), String> {
    let commit = commit_of(root, "HEAD")
        .or_else(|| commit_of(root, &branch_ref(&main_branch(root))))
        .ok_or("the repository has no commit yet")?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let name = format!("refs/gdd-probe/{}-{nanos}", std::process::id());
    out(root, &["update-ref", &name, &commit])?;
    out(root, &["update-ref", "-d", &name, &commit])?;
    Ok(())
}

/// A commit's hash cut to what a person reads.
pub fn short(h: &str) -> &str {
    &h[..h.len().min(12)]
}

/// Whether git has a name and an email to write a commit with here, by its own verdict. A machine
/// nobody set up, such as a CI runner or a fresh container, has none, and there a seal, the
/// bookkeeping and a merge all fail at their commit. Where the host has a full name, git makes one
/// up from the user and the host, and that passes: only git's refusal counts.
pub fn identity(root: &Path) -> Result<(), String> {
    out(root, &["var", "GIT_AUTHOR_IDENT"])?;
    out(root, &["var", "GIT_COMMITTER_IDENT"])?;
    Ok(())
}

/// A branch as a full ref, `refs/heads/<name>`, so that a tag or another ref of the same name
/// can't stand in for it. A name that is already a full ref stays as it is.
pub fn branch_ref(name: &str) -> String {
    if name.starts_with("refs/") {
        name.to_string()
    } else {
        format!("refs/heads/{name}")
    }
}

/// The main branch: `GDD_MAIN` when set (a branch's name, or a full ref such as
/// `refs/remotes/origin/main`), else the one the repository shows.
pub fn main_branch(root: &Path) -> String {
    named_main().unwrap_or_else(|| shown_main(root))
}

fn named_main() -> Option<String> {
    std::env::var("GDD_MAIN").ok().filter(|m| !m.is_empty())
}

/// The main branch as the repository shows it: `main`, else `master`.
fn shown_main(root: &Path) -> String {
    let there = |name: &&str| commit_of(root, &format!("refs/heads/{name}")).is_some();
    ["main", "master"].into_iter().find(there).unwrap_or("main").to_string()
}

/// The branch `GDD_MAIN` has the layer take for the main one, when it isn't the one the
/// repository shows, as in CI or where the trunk has another name. Whoever runs the layer can say
/// so, and the log keeps it: `gdd verify` tells when it reads the log somewhere else.
pub fn main_taken(root: &Path) -> Option<String> {
    named_main().filter(|named| branch_ref(named) != branch_ref(&shown_main(root)))
}

/// The commit of the main branch that undid another one, and when.
#[derive(Debug, Clone, PartialEq)]
pub struct Undone {
    pub by: String,
    pub at: i64,
}

/// The line `git revert` writes, and so does whatever reverts through it.
const REVERTS: &str = "This reverts commit ";

/// What the main branch says was undone, read once for the whole project: the commit each revert
/// names, and the merge that brought each branch in, because a revert names the merge and a log
/// names the branch's tip. A revert counts even when it was reverted in turn: the change did go
/// out once. An undoing written by hand leaves no such line, and isn't seen.
#[derive(Debug, Default)]
pub struct Reverts {
    /// The commit each revert names, whole or shortened, and the first revert that named it.
    by: BTreeMap<String, Undone>,
    merges: BTreeMap<String, String>,
}

impl Reverts {
    /// `None` when git doesn't answer: no repository, or no main branch here.
    pub fn read(root: &Path) -> Option<Reverts> {
        let main = main_branch(root);
        // NUL can't be in a commit message, so nothing a commit says starts another record.
        let format = "--format=%x00%H %ct%n%B";
        let grep = ["log", "--fixed-strings", "--grep", REVERTS, format];
        let log = out(root, &[&grep[..], &[&main, "--"]].concat()).ok()?;
        let merges = ["rev-list", "--first-parent", "--merges", "--parents"];
        let merges = out(root, &[&merges[..], &[&main, "--"]].concat()).ok()?;
        Some(Reverts::parse(&log, &merges))
    }

    fn parse(log: &str, merges: &str) -> Reverts {
        let mut r = Reverts::default();
        // Newest first, so the revert kept for a commit is its first one.
        for commit in log.split('\0').skip(1) {
            let (head, body) = commit.split_once('\n').unwrap_or((commit, ""));
            let Some((by, at)) = head.split_once(' ') else {
                continue;
            };
            let Ok(at) = at.trim().parse::<i64>() else {
                continue;
            };
            for line in body.lines() {
                let Some(named) = line.trim().strip_prefix(REVERTS) else {
                    continue;
                };
                let sha: String = named.chars().take_while(char::is_ascii_hexdigit).collect();
                // `git revert --reference` shortens it, never below seven.
                if sha.len() >= 7 {
                    r.by.insert(sha, Undone { by: by.into(), at });
                }
            }
        }
        for line in merges.lines() {
            let mut shas = line.split(' ');
            let (Some(merge), Some(_onto)) = (shas.next(), shas.next()) else {
                continue;
            };
            for side in shas {
                r.merges.insert(side.into(), merge.into());
            }
        }
        r
    }

    /// The revert of one of these commits, or of the merge that brought it in.
    pub fn of(&self, commits: &[String]) -> Option<&Undone> {
        commits
            .iter()
            .flat_map(|c| [Some(c), self.merges.get(c)])
            .flatten()
            .find_map(|c| {
                self.by
                    .iter()
                    .find(|(named, _)| c.starts_with(named.as_str()))
            })
            .map(|(_, undone)| undone)
    }
}

/// Whether a working copy is at a commit with nothing changed and nothing untracked.
pub fn clean_at(dir: &Path, commit: &str) -> Result<(), String> {
    let head = commit_of(dir, "HEAD").ok_or("it is not a git checkout")?;
    if head != commit {
        return Err(format!("it is at {head}, not at {commit}"));
    }
    let status = out(dir, &["status", "--porcelain", "--untracked-files=all"])?;
    if !status.is_empty() {
        return Err(format!(
            "its tree isn't clean: {}",
            status.lines().take(3).collect::<Vec<_>>().join("; ")
        ));
    }
    Ok(())
}

pub fn worktree_add(root: &Path, dir: &Path, commit: &str) -> Result<(), String> {
    let d = dir.to_string_lossy().to_string();
    out(
        root,
        &["worktree", "add", "--detach", "--quiet", &d, commit],
    )
    .map(|_| ())
}

pub fn clone_at(root: &Path, dir: &Path, commit: &str) -> Result<(), String> {
    let path = dir.to_string_lossy();
    out(root, &["clone", "--no-checkout", ".", &path])?;
    out(dir, &["checkout", "--detach", "--quiet", commit])?;
    let source = out(dir, &["remote", "get-url", "origin"])?;
    out(dir, &["remote", "remove", "origin"])?;
    out(
        dir,
        &[
            "fetch",
            "--quiet",
            source.trim(),
            "+refs/heads/*:refs/heads/*",
            "+refs/remotes/*:refs/remotes/*",
        ],
    )
    .map(|_| ())
}

pub fn worktree_remove(root: &Path, dir: &Path) -> Result<(), String> {
    let d = dir.to_string_lossy().to_string();
    let r = out(root, &["worktree", "remove", "--force", &d]).map(|_| ());
    let _ = out(root, &["worktree", "prune"]);
    r
}

/// Also disable the file monitor when Git checks or moves a role's worktree.
pub fn guarded<'a>(args: &[&'a str]) -> Vec<&'a str> {
    ["-c", "core.fsmonitor=false"].into_iter().chain(args.iter().copied()).collect()
}

/// Move a branch by fast-forward, including its worktree when clean. Some callers also
/// require the worktree to have no untracked files.
pub fn fast_forward(root: &Path, branch: &str, old: &str, new: &str, require_clean: bool) -> Result<(), String> {
    let reference = branch_ref(branch);
    if let Some(dir) = rebasing_in(root, &reference)? {
        return Err(format!("{} is rebasing {branch}; finish or abort the rebase before retrying", dir.display()));
    }
    let Some(dir) = checked_out_in(root, branch)? else {
        return out(root, &guarded(&["update-ref", &reference, new, old])).map(|_| ());
    };
    let common = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    if out(&dir, &common).ok().as_deref() != Some(out(root, &common)?.as_str()) {
        return Err(format!("{} is no longer a worktree of this repository", dir.display()));
    }
    if out(&dir, &["symbolic-ref", "-q", "HEAD"]).ok().as_deref() != Some(&reference)
        || commit_of(&dir, "HEAD").as_deref() != Some(old)
    {
        return Err(format!("{branch} moved or is no longer checked out in {}", dir.display()));
    }
    let untracked = if require_clean { "--untracked-files=normal" } else { "--untracked-files=no" };
    if !out(&dir, &guarded(&["status", "--porcelain", untracked, "--ignore-submodules=none"]))?.is_empty() {
        let changes = if require_clean { "uncommitted changes" } else { "changes of its own" };
        return Err(format!("{} has {changes} on {branch}; save them before retrying", dir.display()));
    }
    out(&dir, &guarded(&["merge", "--ff-only", "--no-squash", "--quiet", "--no-autostash", "--no-overwrite-ignore", new]))
        .map(|_| ()).map_err(|why| format!("{}: {why}", dir.display()))
}

/// The worktree in the middle of a rebase of a branch, if one is: Git lists it as detached, and
/// moving the branch under it would break the rebase.
fn rebasing_in(root: &Path, reference: &str) -> Result<Option<PathBuf>, String> {
    let list = out(root, &["worktree", "list", "--porcelain", "-z"])?;
    for dir in list.split('\0').filter_map(|line| line.strip_prefix("worktree ")) {
        let Ok(git_dir) = out(Path::new(dir), &["rev-parse", "--absolute-git-dir"]) else { continue };
        let rebasing = ["rebase-merge/head-name", "rebase-apply/head-name"].iter().any(|name| {
            std::fs::read_to_string(Path::new(&git_dir).join(name)).is_ok_and(|head| head.trim() == reference)
        });
        if rebasing {
            return Ok(Some(PathBuf::from(dir)));
        }
    }
    Ok(None)
}

/// The worktree that has a branch checked out, the project's own checkout included, if one has.
/// Read with `-z`, so that a worktree path with line breaks can't forge a block.
pub fn checked_out_in(root: &Path, branch: &str) -> Result<Option<PathBuf>, String> {
    let line = format!("branch {}", branch_ref(branch));
    let list = out(root, &["worktree", "list", "--porcelain", "-z"])?;
    let mut dirs = list
        .split("\0\0")
        .filter(|block| block.split('\0').any(|l| l == line))
        .filter_map(|block| block.split('\0').find_map(|l| l.strip_prefix("worktree ")));
    let dir = dirs.next();
    if let Some((first, second)) = dir.zip(dirs.next()) {
        return Err(format!("{branch} is checked out in both {first} and {second}; leave it checked out in only one before retrying"));
    }
    Ok(dir.map(PathBuf::from))
}

/// The first branch of a change that exists: `work/<id>`, `gdd-build/<id>` or `build/<id>`.
pub fn change_branch(root: &Path, id: &str) -> Option<String> {
    ["work", "gdd-build", "build"]
        .iter()
        .map(|p| format!("{p}/{id}"))
        .find(|b| commit_of(root, &format!("refs/heads/{b}")).is_some())
}

#[cfg(test)]
mod matching {
    use super::*;

    #[test]
    fn a_path_listed_twice_is_matched_once() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(run(root, &["init", "-q"]).unwrap().status.success());
        let paths: Vec<String> = ["gdd/checks/README.md", "gdd/checks/a.test.ts", "gdd/checks/README.md", "src/x.ts"]
            .map(String::from)
            .to_vec();
        let matched = match_paths(root, &paths, &["gdd/checks".to_string()]).unwrap();
        assert_eq!(matched, ["gdd/checks/README.md", "gdd/checks/a.test.ts"]);
    }
}

#[cfg(test)]
mod reverts {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const M: &str = "cccccccccccccccccccccccccccccccccccccccc";

    fn log(records: &[(&str, i64, &str)]) -> String {
        let record = |(by, at, body): &(&str, i64, &str)| format!("\0{by} {at}\n{body}\n");
        records.iter().map(record).collect()
    }

    #[test]
    fn a_revert_names_the_commit_or_the_merge_that_brought_it_in() {
        let merges = format!("{M} {B} {A}");
        let by_merge = log(&[("r1", 5, &format!("Revert it\n\n{REVERTS}{M}, reversing"))]);
        let r = Reverts::parse(&by_merge, &merges);
        assert_eq!(r.of(&[A.into()]).map(|u| u.at), Some(5));
        assert_eq!(r.of(&[B.into()]), None);
        // The first revert is the one kept, and a later one of the same commit changes nothing.
        let twice = log(&[
            ("r2", 9, &format!("{REVERTS}{A}.")),
            ("r1", 5, &format!("{REVERTS}{A}.")),
        ]);
        let first = Reverts::parse(&twice, "");
        assert_eq!(first.of(&[A.into()]).map(|u| u.by.as_str()), Some("r1"));
    }

    #[test]
    fn a_shortened_or_quoted_line_counts_and_a_message_starts_no_record() {
        let short = log(&[(
            "r1",
            5,
            &format!("  > {REVERTS}aaaaaaa (the page, 2026-11-20)"),
        )]);
        assert_eq!(Reverts::parse(&short, "").of(&[A.into()]), None);
        let short = log(&[(
            "r1",
            5,
            &format!("  {REVERTS}aaaaaaa (the page, 2026-11-20)"),
        )]);
        assert!(Reverts::parse(&short, "").of(&[A.into()]).is_some());
        // Two reverts in one commit, and a body that tries to look like another record.
        let body = format!("{REVERTS}{A}.\n\x01zz 7\n{REVERTS}{B}.");
        let two = Reverts::parse(&log(&[("r1", 5, &body)]), "");
        for sha in [A, B] {
            assert_eq!(two.of(&[sha.into()]).map(|u| u.by.as_str()), Some("r1"));
        }
        assert_eq!(Reverts::parse("", "").of(&[A.into()]), None);
    }
}
