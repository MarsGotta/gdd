//! The private folder where a run keeps what it leaves for later: the gates' outputs, a role's
//! prompt and output, the files a merge sets aside.
//!
//! It is one user's, never shared. On a machine whose temporary folder other users write to as
//! well, someone else could create the folder first, or plant links in it, and the layer would
//! write where they chose. So every level of it must be a real directory of this user's that no
//! one else can write, and every file in it is created new: a link planted at its path is never
//! followed, and nothing already there is truncated.

use std::io;
use std::path::{Path, PathBuf};

/// The folder of one run, `<base>/<project>-<hash>/<id>/<what>-<stamp>-<random>`, created now.
/// `<base>` is `GDD_RUNS_DIR` when it is set, else `gdd-runs-<uid>` in the temporary folder. When
/// `<base>` or a level under it fails the checks, the run goes to a fresh private folder instead,
/// and the second value says where and why.
pub fn for_run(
    root: &Path,
    id: &str,
    what: &str,
    stamp: &str,
) -> io::Result<(PathBuf, Option<String>)> {
    let base = base();
    let project = base.join(project_folder(root));
    let change = project.join(id);
    if let Some(project_root) = crate::project::output_project(root, &base)? {
        crate::project::write_dir(&project_root, &change, false)?;
    }
    let mut note = None;
    let parent = match private(&base)
        .and_then(|_| private(&project))
        .and_then(|_| private(&change))
    {
        Ok(()) => change,
        Err(why) => {
            let fresh = private_folder("gdd-runs-").tempdir()?.keep();
            note = Some(format!(
                "{why}: the outputs go to a fresh private folder instead, {}",
                fresh.display()
            ));
            fresh
        }
    };
    let leaf = private_folder(&format!("{what}-{stamp}-"))
        .tempdir_in(&parent)?
        .keep();
    Ok((leaf, note))
}

/// `GDD_RUNS_DIR` when it is set, else `gdd-runs-<uid>` in the temporary folder.
fn base() -> PathBuf {
    match std::env::var("GDD_RUNS_DIR") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => std::env::temp_dir().join(format!("gdd-runs-{}", user())),
    }
}

/// The folder of one change, `<base>/<project>-<hash>/<id>`, checked level by level as a run's
/// is, for what lasts from one run to the next, such as the copy gdd prove keeps. It has no
/// fresh folder to fall back on: one that others could write is refused.
pub fn change_folder(root: &Path, id: &str) -> io::Result<PathBuf> {
    let base = base();
    let project = base.join(project_folder(root));
    let change = project.join(id);
    if let Some(project_root) = crate::project::output_project(root, &base)? {
        crate::project::write_dir(&project_root, &change, false)?;
    }
    private(&base).and_then(|_| private(&project)).and_then(|_| private(&change)).map_err(io::Error::other)?;
    Ok(change)
}

/// A new folder with a random name that no one had, readable by this user only: `tempfile` makes
/// folders with the default mode unless told.
fn private_folder(prefix: &str) -> tempfile::Builder<'_, 'static> {
    let mut b = tempfile::Builder::new();
    b.prefix(prefix);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        b.permissions(std::fs::Permissions::from_mode(0o700));
    }
    b
}

/// The folder of a project under the base: its name and a hash of its path, so two projects
/// with the same name never share one.
fn project_folder(root: &Path) -> String {
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".into());
    let mut h: u64 = 1469598103934665603;
    for b in root.to_string_lossy().bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    format!("{name}-{:08x}", h as u32)
}

/// Keep the guard independent of the child's output and temporary-directory settings. It lives in
/// the repository's own Git folder, one per user: worktrees share it, and any box the layer can
/// work in lets it write there, since its seals and merges go there too. An agent's box may close
/// `/tmp`. A folder outside Git keeps it in `/tmp`, whatever `TMPDIR` says.
fn automation_project(root: &Path) -> PathBuf {
    let common = crate::git::out(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .ok()
        .and_then(|path| PathBuf::from(path).canonicalize().ok());
    if let Some(git) = common {
        return git.join(format!("gdd-runs-{}", user())).join("automation");
    }
    let project = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    #[cfg(unix)]
    let temp = PathBuf::from("/tmp");
    #[cfg(not(unix))]
    let temp = std::env::temp_dir();
    temp.join(format!("gdd-runs-{}", user())).join(project_folder(&project))
}

pub struct AutomationLock {
    // Keep the advisory lock on a stable file. The PID file can then be removed without racing
    // a process that already opened the lock file.
    _lock: std::fs::File,
    pid: PathBuf,
}

impl Drop for AutomationLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.pid);
    }
}

fn automation_file(change: &Path, create: bool) -> io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(create);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    options.open(change.join("automation.lock"))
}

pub(crate) fn lock_automation(root: &Path, id: &str) -> io::Result<AutomationLock> {
    let project = automation_project(root);
    let change = project.join(id);
    for dir in [project.parent().expect("runs folder has a base"), &project, &change] {
        private(dir).map_err(io::Error::other)?;
    }
    let lock = automation_file(&change, true)?;
    lock.try_lock().map_err(io::Error::from)?;
    // An exited process releases its advisory lock. Replace any PID file it left behind.
    let pid_path = change.join("automation.pid");
    match std::fs::remove_file(&pid_path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    write_new(&pid_path, format!("{}\n", std::process::id()).as_bytes())?;
    Ok(AutomationLock { _lock: lock, pid: pid_path })
}

pub(crate) fn automation_active(root: &Path, id: Option<&str>) -> io::Result<Option<String>> {
    let project = automation_project(root);
    let active = |change: &Path| {
        match std::fs::symlink_metadata(change.join("automation.pid")) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        }
        let file = automation_file(change, false)?;
        match file.try_lock() {
            Ok(()) => Ok(false),
            Err(std::fs::TryLockError::WouldBlock) => Ok(true),
            Err(std::fs::TryLockError::Error(e)) => Err(e),
        }
    };
    if let Some(id) = id {
        return Ok(active(&project.join(id))?.then(|| id.to_owned()));
    }
    let changes = match std::fs::read_dir(project) {
        Ok(changes) => changes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    for change in changes {
        let change = change?;
        if let Some(id) = change.file_name().to_str().filter(|id| crate::valid_id(id))
            && active(&change.path())?
        {
            return Ok(Some(id.to_owned()));
        }
    }
    Ok(None)
}

/// Whether a process other than this one holds the automated run of `id`: a `gdd run`, a role
/// launched with `--run` or a judgment, still working on the change.
pub(crate) fn automation_elsewhere(root: &Path, id: &str) -> io::Result<bool> {
    if automation_active(root, Some(id))?.is_none() {
        return Ok(false);
    }
    match std::fs::read_to_string(automation_project(root).join(id).join("automation.pid")) {
        Ok(pid) => Ok(pid.trim() != std::process::id().to_string()),
        // The holder went between the two looks, and its lock with it.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// The folder of the automated run of `id`: its lock and the pid of the process that holds it.
pub(crate) fn automation_dir(root: &Path, id: &str) -> PathBuf {
    automation_project(root).join(id)
}

/// The process that holds the automated run of `id`, by the pid its lock records, and how many
/// seconds it has run: only a live process of the layer counts, and when that can't be told, none
/// does.
pub(crate) fn automation_holder(root: &Path, id: &str) -> Option<(String, u64)> {
    use std::io::Read;
    automation_active(root, Some(id)).ok()??;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut pid = String::new();
    options.open(automation_dir(root, id).join("automation.pid")).ok()?.read_to_string(&mut pid).ok()?;
    let pid = pid.trim();
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let ps = std::process::Command::new("ps").args(["-o", "etime=", "-o", "comm=", "-p", pid]).output().ok()?;
    let shown = String::from_utf8_lossy(&ps.stdout);
    let (age, program) = shown.trim().split_once(char::is_whitespace)?;
    let layer = ps.status.success() && Path::new(program.trim()).file_name().is_some_and(|name| name == "gdd");
    layer.then(|| Some((pid.to_owned(), seconds(age)?))).flatten()
}

/// How long a process has run, as `ps` writes it, `[[dd-]hh:]mm:ss`, in seconds.
fn seconds(etime: &str) -> Option<u64> {
    let (days, clock) = match etime.split_once('-') {
        Some((days, clock)) => (days.parse::<u64>().ok()?, clock),
        None => (0, etime),
    };
    let clock = clock.split(':').try_fold(0u64, |total, part| Some(total * 60 + part.parse::<u64>().ok()?))?;
    Some(days * 86_400 + clock)
}

/// Create a file that must not exist yet, readable by this user only.
pub fn create_new(path: &Path) -> io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
}

/// Write a file that must not exist yet.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    create_new(path)?.write_all(bytes)
}

/// Copy a file to a path that must not exist yet.
pub fn copy_new(from: &Path, to: &Path) -> io::Result<u64> {
    let mut src = std::fs::File::open(from)?;
    let mut dst = create_new(to)?;
    io::copy(&mut src, &mut dst)
}

/// Create the folders down to `dir` inside a run's folder, readable by this user only.
pub fn create_dirs(dir: &Path) -> io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(dir)
}

#[cfg(unix)]
fn user() -> u32 {
    // SAFETY: geteuid takes nothing, can't fail and touches no memory of ours.
    unsafe { libc::geteuid() }
}

#[cfg(not(unix))]
fn user() -> String {
    std::env::var("USERNAME").unwrap_or_else(|_| "user".into())
}

/// Make sure `dir` is a folder only this user can write: create it with mode 0700 when it isn't
/// there; when it is, it must be a real directory, not a link, owned by this user, and not
/// writable by the group or by others. Else, why not, in words.
fn private(dir: &Path) -> Result<(), String> {
    let shown = dir.display();
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if let Err(e) = create_dirs(dir)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(format!("{shown} can't be created: {e}"));
            }
        }
        Err(e) => return Err(format!("{shown} can't be read: {e}")),
        Ok(_) => {}
    }
    let m = std::fs::symlink_metadata(dir).map_err(|e| format!("{shown} can't be read: {e}"))?;
    if m.file_type().is_symlink() {
        return Err(format!("{shown} is a link, not a folder of its own"));
    }
    if !m.is_dir() {
        return Err(format!("{shown} is not a folder"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.uid() != user() {
            return Err(format!(
                "{shown} belongs to another user (uid {}, not {})",
                m.uid(),
                user()
            ));
        }
        if m.mode() & 0o022 != 0 {
            return Err(format!(
                "others can write in {shown} (mode {:o})",
                m.mode() & 0o777
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_automation_lock_removes_its_pid_and_allows_a_stale_pid_to_be_replaced() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path();
        let lock = lock_automation(root, "search").unwrap();
        let pid = lock.pid.clone();
        assert_eq!(std::fs::read_to_string(&pid).unwrap().trim(), std::process::id().to_string());
        assert_eq!(automation_active(root, Some("search")).unwrap().as_deref(), Some("search"));
        assert!(!automation_elsewhere(root, "search").unwrap(), "this process holds it");
        assert!(lock_automation(root, "search").is_err());
        drop(lock);
        assert!(!pid.exists());
        // A killed process leaves its PID file behind and the OS releases its lock.
        write_new(&pid, b"12345\n").unwrap();
        assert!(automation_active(root, Some("search")).unwrap().is_none());
        assert!(!automation_elsewhere(root, "search").unwrap(), "nobody holds it");
        let next = lock_automation(root, "search").unwrap();
        assert_eq!(std::fs::read_to_string(&pid).unwrap().trim(), std::process::id().to_string());
        drop(next);
        assert!(!pid.exists());
    }

    #[test]
    fn a_file_is_created_new_and_never_through_a_link() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("out.txt");
        write_new(&p, b"one").unwrap();
        // Nothing that is already there is truncated.
        assert!(write_new(&p, b"two").is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"one");
        // A planted link is never followed, even one that points nowhere yet.
        #[cfg(unix)]
        {
            let target = d.path().join("victim.txt");
            let link = d.path().join("planted.txt");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            assert!(write_new(&link, b"x").is_err());
            assert!(!target.exists());
            std::fs::write(&target, "kept").unwrap();
            assert!(copy_new(&p, &link).is_err());
            assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_is_a_link_or_open_to_others_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let mine = d.path().join("mine");
        private(&mine).unwrap();
        let mode = std::fs::metadata(&mine).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&mine, &link).unwrap();
        assert!(private(&link).unwrap_err().contains("is a link"));
        let open = d.path().join("open");
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(private(&open).unwrap_err().contains("others can write"));
        let file = d.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(private(&file).unwrap_err().contains("not a folder"));
    }
}
