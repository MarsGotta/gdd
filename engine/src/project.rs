//! A project's files, where the contract puts them.

use crate::blueprint::{Blueprint, CODEOWNERS, MARKDOWN, PLAN_CONFLICT, PLAN_FILES};
use crate::log::{self, Entry};
use crate::out::{Fail, R};
use crate::state::{Left, Progress};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Debug)]
struct UnsafeWrite(String);

impl std::fmt::Display for UnsafeWrite {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for UnsafeWrite {}

fn unsafe_write(path: &Path, why: &str) -> io::Error {
    io::Error::other(UnsafeWrite(format!("cannot write through {}: {why}", path.display())))
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

pub(crate) fn write_refusal(error: &io::Error) -> Option<Fail> {
    let why = error.get_ref()?.downcast_ref::<UnsafeWrite>()?;
    let why = why.0.replace(['\r', '\n'], " ");
    Some(Fail::refuse("unsafe-path", why,
        "use regular files and directories inside the project, then retry the command"))
}

/// Check the destination from the canonical project root before creating any missing parents.
pub(crate) fn write_path(root: &Path, path: &Path, create_parents: bool) -> io::Result<PathBuf> {
    checked_destination(root, path, create_parents, false)
}

pub(crate) fn write_dir(root: &Path, path: &Path, create: bool) -> io::Result<PathBuf> {
    checked_destination(root, path, create, true)
}

fn checked_destination(root: &Path, path: &Path, create: bool, directory: bool) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(root)?;
    let root = absolute.canonicalize()?;
    let path = std::path::absolute(path)?;
    let relative = path.strip_prefix(&absolute).or_else(|_| path.strip_prefix(&root))
        .map_err(|_| unsafe_write(&path, "the destination is outside the project"))?;
    let mut parts = relative.components().peekable();
    if (!directory && parts.peek().is_none()) || relative.components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(unsafe_write(&path, "the destination must be a file below the project root"));
    }

    let mut current = root.clone();
    while let Some(part) = parts.next() {
        current.push(part);
        let is_dir = directory || parts.peek().is_some();
        let metadata = match fs::symlink_metadata(&current) {
            Err(error) if error.kind() == io::ErrorKind::NotFound && is_dir && create => {
                match fs::create_dir(&current) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
                fs::symlink_metadata(&current)?
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            result => result?,
        };
        if is_link(&metadata) {
            return Err(unsafe_write(&current, "it is a symbolic link"));
        }
        let regular = if is_dir { metadata.is_dir() } else { metadata.is_file() };
        if !regular {
            return Err(unsafe_write(&current, "expected a regular file or directory"));
        }
        if !current.canonicalize()?.starts_with(&root) {
            return Err(unsafe_write(&current, "the destination resolves outside the project"));
        }
    }
    Ok(current)
}

/// An explicit output may be outside the project. Find the project root as spelled by
/// the path, including aliases of the root itself.
pub(crate) fn output_project(root: &Path, path: &Path) -> io::Result<Option<PathBuf>> {
    let root = std::path::absolute(root)?;
    let path = std::path::absolute(path)?;
    if path.starts_with(&root) {
        return Ok(Some(root));
    }
    let root = root.canonicalize()?;
    if path.starts_with(&root) {
        return Ok(Some(root));
    }
    Ok(path.ancestors().find(|ancestor| ancestor.canonicalize().is_ok_and(|at| at == root))
        .map(Path::to_path_buf))
}

pub(crate) fn open_write(
    root: &Path, path: &Path, options: &mut OpenOptions, create_parents: bool,
) -> io::Result<File> {
    let path = write_path(root, path, create_parents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x00200000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(&path).map_err(|error| {
        #[cfg(unix)]
        if error.raw_os_error() == Some(libc::ELOOP) {
            return unsafe_write(&path, "it is a symbolic link");
        }
        error
    })?;
    let metadata = file.metadata()?;
    if is_link(&metadata) || !metadata.is_file() {
        return Err(unsafe_write(&path, "expected a regular file"));
    }
    Ok(file)
}

#[derive(Debug, PartialEq)]
pub(crate) enum WaiverApproval<'a> {
    Confirmed(&'a str),
    Unconfirmed,
    UnconfirmedPosition,
    Unresolved(&'static str),
}

fn is_blueprint_approval(entry: &Entry) -> bool {
    entry.event().is_some_and(|v| log::kind(v) == "approval" && log::str_of(v, "of") == "blueprint")
}

type PlanFiles = BTreeMap<&'static str, String>;
const APPROVAL_FILES: [&str; 2] = ["gdd/constitution.md", "gdd/debt.md"];

pub(crate) fn approved_file<'a>(files: &'a Map<String, Value>, path: &str) -> Option<&'a str> {
    files.iter().find(|(file, _)| file.trim_start_matches("./") == path)?.1.as_str()
}

/// Name the same protection source the plan reader uses. Missing optional files are represented
/// by their absence from the ordered manifest, so adding one changes the identity too.
fn plan_files(split: bool, mut hash: impl FnMut(&'static str) -> R<Option<String>>) -> R<PlanFiles> {
    let [gates, protected, trust] = PLAN_FILES;
    let mut files = if split {
        let (path, owner_hash) = match hash(protected)? {
            Some(value) => (protected, Some(value)),
            None => (CODEOWNERS, hash(CODEOWNERS)?),
        };
        [(gates, hash(gates)?), (path, owner_hash), (trust, hash(trust)?)]
            .into_iter().filter_map(|(path, hash)| Some((path, hash?))).collect::<PlanFiles>()
    } else {
        hash(MARKDOWN)?.into_iter().map(|blob| (MARKDOWN, blob)).collect()
    };
    for path in APPROVAL_FILES {
        if let Some(blob) = hash(path)? {
            files.insert(path, blob);
        }
    }
    Ok(files)
}

#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
}

impl Project {
    pub fn open(root: &Path) -> Project {
        Project {
            root: root.to_path_buf(),
        }
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn has_blueprint(&self) -> bool {
        self.path(MARKDOWN).is_file() || self.path(PLAN_FILES[0]).is_file()
    }

    pub fn blueprint(&self) -> R<Blueprint> {
        let bp = Blueprint::from_files(|rel| {
            match std::fs::read_to_string(self.path(rel)) {
                Ok(text) => Ok(Some(text)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(format!("{rel}: {e}")),
            }
        }).map_err(Self::plan_error)?.ok_or_else(|| {
            Fail::missing(MARKDOWN, "gdd/blueprint.md and gdd/gates.yaml are missing: the next moment is Prepare")
        })?;
        let source = bp.config_path();
        let bp = Self::checked_blueprint(bp, source)?;
        self.check_gate_coverage(&bp, || crate::git::ls_files(&self.root, &[]))?;
        Ok(self.with_current_trust(bp))
    }

    fn plan_error(why: String) -> Fail {
        if why == PLAN_CONFLICT {
            return Fail::refuse(
                "plan-conflict", why,
                "keep one plan format: remove gdd/blueprint.md to use the split plan, or remove gdd/gates.yaml to use the Markdown blueprint",
            );
        }
        if ["gdd/gates.yaml", "gdd/protected", "gdd/trust.feature", ".github/CODEOWNERS"]
            .iter().any(|path| why.starts_with(path))
        {
            return Fail::refuse("bad-split-plan", why, "fix the named plan file and run the command again");
        }
        Fail {
            exit: 2,
            reason: "unreadable".into(),
            lines: vec![format!("the blueprint can't be read: {why}")],
            what: Some(MARKDOWN.into()),
            why: why.into(),
            instead: Some("correct the blueprint file named above, then try again".into()),
        }
    }

    /// The blueprint as a commit holds it, when it holds one that can be read.
    pub fn blueprint_at(&self, commit: &str) -> Option<Blueprint> {
        self.checked_blueprint_at(commit).ok().flatten()
    }

    fn plan_commit(&self, at: &str) -> Option<String> {
        if log::is_hash(at) { Some(at.into()) } else { crate::git::commit_of(&self.root, at) }
    }

    /// Read all plan files at the selected commit and refuse an unsafe contract.
    pub(crate) fn checked_blueprint_at(&self, commit: &str) -> R<Option<Blueprint>> {
        let Some(at) = self.plan_commit(commit) else { return Ok(None) };
        let bp = match Blueprint::from_files(|path| Ok(crate::git::show(&self.root, &at, path)))
            .map_err(Self::plan_error)
        {
            Err(e) if e.reason == "unreadable" => return Ok(None),
            result => result?,
        };
        let Some(bp) = bp else { return Ok(None) };
        let source = format!("{} at {commit}", bp.config_path());
        let bp = Self::checked_blueprint(self.with_current_trust(bp), &source)?;
        self.check_gate_coverage(&bp, || crate::git::blobs_at(&self.root, &at).map(|files| files.into_keys().collect()))?;
        Ok(Some(bp))
    }

    pub(crate) fn check_gate_coverage(
        &self, bp: &Blueprint, files: impl FnOnce() -> Result<Vec<String>, String>,
    ) -> R<()> {
        let problem = bp.irreversible_gate_problem(&self.root, files).map_err(|why| Fail::refuse(
            "bad-blueprint",
            format!("could not check irreversible paths in {}: {why}", bp.config_path()),
            "check the protection patterns and gate pathspecs, then read the plan again",
        ))?;
        if let Some(why) = problem {
            return Err(Fail::refuse("bad-blueprint", why, "add a touch gate or a person for that path and have the person approve the plan"));
        }
        Ok(())
    }

    fn with_current_trust(&self, mut bp: Blueprint) -> Blueprint {
        if bp.split_zones.as_ref().is_some_and(|zones| zones.iter().any(|zone| zone.trusted_on.is_some())) {
            let losses: Vec<Value> = self.log_ids().iter().filter(|id| crate::state::product_id(id))
                .flat_map(|id| self.read_log(id))
                .filter_map(|entry| {
                    let event = entry.event()?;
                    (log::is_step(event, "brief") && (event["fixes"].is_string() || event["undoes"].is_string()))
                        .then(|| event["trust_lost"].as_array().cloned()).flatten()
                })
                .flatten().collect();
            crate::color::remove_lost_trust(&mut bp, losses.iter());
        }
        bp
    }

    /// Recover the approved plan for a historical waiver or payment. Split identities refer to
    /// the manifest in the approval, whose individual blobs remain reachable from the project.
    pub fn blueprint_blob(&self, blob: &str) -> Option<Blueprint> {
        let bp = if let Some(files) = self.approved_plan_files(blob) {
            Blueprint::from_files(|path| {
                files.get(path).map(|hash| crate::git::blob_text(&self.root, hash)
                    .ok_or_else(|| format!("{path}: approved blob {hash} is unavailable"))).transpose()
            }).ok().flatten()?
        } else {
            Blueprint::parse(&crate::git::blob_text(&self.root, blob)?).ok()?
        };
        let source = bp.config_path();
        Self::checked_blueprint(bp, source).ok()
    }

    fn approved_plan_files(&self, identity: &str) -> Option<PlanFiles> {
        self.read_log("blueprint").iter()
            .filter(|entry| is_blueprint_approval(entry) && entry.event().is_some_and(|v| v["plan"] == identity))
            .find_map(|entry| self.read_approved_plan(entry))
    }

    fn read_approved_plan(&self, entry: &Entry) -> Option<PlanFiles> {
        let event = entry.event()?;
        if event["brief_approval"].is_object()
            && !crate::journal::read(&self.journal_path("blueprint")).iter().any(|call|
                call["command"] == "ship" && call["plan_approval"] == *event
                    && crate::journal::wrote(call, entry.line, event))
        {
            return None;
        }
        let identity = event["plan"].as_str()?;
        let files = event["files"].as_object()?;
        let split = approved_file(files, PLAN_FILES[0]).is_some();
        let selected = plan_files(split, |path| Ok(approved_file(files, path).map(str::to_string))).ok()?;
        (self.plan_identity(&selected).ok()?.as_str() == identity).then_some(selected)
    }

    fn approved_identity(&self, entry: &Entry) -> Option<String> {
        let event = entry.event()?;
        let files = event["files"].as_object()?;
        if event["plan"].is_string() || approved_file(files, PLAN_FILES[0]).is_some() {
            self.read_approved_plan(entry)?;
            return event["plan"].as_str().map(str::to_string);
        }
        approved_file(files, MARKDOWN).filter(|hash| log::is_hash(hash)).map(str::to_string)
    }

    fn plan_identity(&self, files: &PlanFiles) -> R<String> {
        if !(files.contains_key(PLAN_FILES[0]) || files.contains_key(MARKDOWN))
            || !files.values().all(|hash| log::is_hash(hash))
        {
            return Err(Fail::usage("the plan needs hashes of all its files"));
        }
        if let Some(blob) = files.get(MARKDOWN).filter(|_| files.len() == 1) {
            return Ok(blob.clone());
        }
        let manifest = if files.contains_key(MARKDOWN) {
            serde_json::json!({"plan": 1, "files": files})
        } else {
            serde_json::json!({"split_plan": 1, "files": files})
        };
        crate::git::hash_bytes(&self.root, manifest.to_string().as_bytes()).map_err(Fail::usage)
    }

    fn plan_files_in_copy(&self, split: bool) -> R<PlanFiles> {
        plan_files(split, |path| match std::fs::symlink_metadata(self.path(path)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(crate::out::io(&self.path(path), e)),
            Ok(_) => if path == MARKDOWN { crate::git::hash_object(&self.root, path) }
                else { crate::git::hash_raw_file(&self.root, path) }.map(Some)
                .map_err(|why| Fail::missing(path, why)),
        })
    }

    pub(crate) fn last_approved_blueprint(&self) -> Option<Blueprint> {
        let entries = self.read_log("blueprint");
        let journal = crate::journal::read(&self.journal_path("blueprint"));
        let written = crate::journal::lines_written(&journal, &entries);
        let voided = log::voided(&entries);
        let approval = entries.iter().rfind(|entry| is_blueprint_approval(entry)
            && written.contains(&entry.line) && !voided.contains(&entry.line))?;
        self.blueprint_blob(&self.approved_identity(approval)?)
    }

    pub(crate) fn approve_plan(&self, bp: &Blueprint, shown: &[String]) -> R<Option<(String, PlanFiles)>> {
        let files = self.plan_files_in_copy(bp.split())?;
        if !bp.split() && files.len() == 1 {
            return Ok(None);
        }
        if files.keys().any(|path| !shown.iter().any(|file| file.trim_start_matches("./") == *path)) {
            let paths = files.keys().copied().collect::<Vec<_>>().join(" ");
            return Err(Fail::refuse(
                "incomplete-plan", format!("the person approves the plan together, including {paths}"),
                format!("show them these files and record their yes: gdd approve blueprint --of blueprint --who <person> --where <where> {paths}"),
            ));
        }
        Ok(Some((self.plan_identity(&files)?, files)))
    }

    pub(crate) fn config_blob_in_copy(&self, bp: &Blueprint) -> R<String> {
        self.plan_identity(&self.plan_files_in_copy(bp.split())?)
    }

    fn plan_files_at(&self, at: &str) -> Option<PlanFiles> {
        let at = self.plan_commit(at)?;
        let markdown = crate::git::blob_at(&self.root, &at, MARKDOWN);
        let gates = crate::git::blob_at(&self.root, &at, PLAN_FILES[0]);
        if markdown.is_some() == gates.is_some() {
            return None;
        }
        plan_files(gates.is_some(), |path| Ok(crate::git::blob_at(&self.root, &at, path))).ok()
    }

    pub(crate) fn config_blob_at(&self, at: &str) -> Option<String> {
        self.plan_identity(&self.plan_files_at(at)?).ok()
    }

    /// The plan at a commit, only when it is exactly one the person approved: an approval the
    /// layer wrote and nobody voided (decision 418).
    pub(crate) fn approved_blueprint_at(&self, at: &str) -> Option<Blueprint> {
        let identity = self.config_blob_at(at)?;
        let entries = self.read_log("blueprint");
        let journal = crate::journal::read(&self.journal_path("blueprint"));
        let written = crate::journal::lines_written(&journal, &entries);
        let voided = log::voided(&entries);
        entries.iter()
            .filter(|entry| is_blueprint_approval(entry) && written.contains(&entry.line) && !voided.contains(&entry.line))
            .any(|entry| self.approved_identity(entry).as_deref() == Some(identity.as_str()))
            .then(|| self.blueprint_at(at))
            .flatten()
    }

    /// The landed plan must differ from the last approved plan only in the file
    /// that the person saw with the brief.
    pub(crate) fn shipped_gate_plan(
        &self, entries: &[Entry], file: &str, base: &str, hash: &str, landed: &str,
    ) -> Option<(String, PlanFiles, Value)> {
        let previous = entries.iter().rfind(|entry| is_blueprint_approval(entry))?;
        let event = previous.event()?;
        let journal = crate::journal::read(&self.journal_path("blueprint"));
        if log::voided(entries).contains(&previous.line)
            || !journal.iter().any(|call| crate::journal::wrote(call, previous.line, event))
        {
            return None;
        }
        let files = self.plan_with_gate(previous, file, base, hash)?;
        (files == self.plan_files_at(landed)?).then_some(())?;
        let identity = self.plan_identity(&files).ok()?;
        Some((identity, files, event["approved_zones"].clone()))
    }

    fn plan_with_gate(&self, approval: &Entry, file: &str, base: &str, hash: &str) -> Option<PlanFiles> {
        let mut files = self.read_approved_plan(approval).or_else(|| {
            let hash = self.approved_identity(approval)?;
            (file == MARKDOWN).then(|| BTreeMap::from([(MARKDOWN, hash)]))
        })?;
        let old = files.get_mut(file)?;
        if old != base || old == hash {
            return None;
        }
        *old = hash.into();
        Some(files)
    }

    pub(crate) fn gate_approval<'a>(&self, id: &str, p: &Progress, entries: &'a [Entry]) -> Option<(usize, &'a Value)> {
        let (file, hash) = p.gate_plan()?;
        if !p.gate_plan_approved() {
            return None;
        }
        let calls = crate::journal::read(&self.journal_path(id));
        p.gate_signatures(file, hash).find_map(|line| {
            let event = entries.iter().find(|entry| entry.line == line)?.event()?;
            let owns = p.answerers.is_empty() || p.approved_by.get(&line)
                .is_some_and(|who| p.answerers.iter().any(|owners| owners.contains(who)));
            (owns && event["seat"].is_null() && calls.iter().any(|call|
                call["command"] == "approve" && crate::journal::wrote(call, line, event)
                    && call.get("brief_approval").is_none_or(|recorded| recorded == event)))
                .then_some((line, event))
        })
    }

    /// The difference must be the exact gate file from this open change's recorded checks seal.
    fn sealed_gate_plan(&self, approval: &Entry, id: &str, p: &Progress) -> Option<String> {
        if p.shipped.is_some() || p.brief_stopped.is_some() {
            return None;
        }
        let (file, hash) = p.gate_plan()?;
        let line = p.gate_plan_line?;
        let start = p.start.as_deref()?;
        if crate::git::commit_of(&self.root, &crate::seal::seal_ref(id)).as_deref() != Some(start) {
            return None;
        }
        let entries = self.read_log(id);
        let event = entries.iter().find(|entry| entry.line == line)?.event()?;
        let sealed = event["seal"]["commit"].as_str()?;
        if event["seal"]["checks"][file] != hash
            || crate::git::blob_at(&self.root, sealed, file).as_deref() != Some(hash)
            || !crate::git::is_ancestor(&self.root, sealed, start)
            || !crate::journal::read(&self.journal_path(id)).iter().any(|call|
                matches!(call["command"].as_str(), Some("launch" | "report")) && crate::journal::wrote(call, line, event))
        {
            return None;
        }
        let base = crate::git::blob_at(&self.root, p.base.as_deref()?, file)?;
        let files = self.plan_with_gate(approval, file, &base, hash)?;
        (self.plan_files_at(start)? == files).then_some(())?;
        self.plan_identity(&files).ok()
    }

    pub(crate) fn held_config_blob(&self, branch: &str, identity: &str) -> bool {
        if self.approved_plan_files(identity).is_none() {
            return crate::git::held_blob(&self.root, branch, MARKDOWN, identity);
        }
        let mut args = vec!["log", "--first-parent", "--format=%H", "--end-of-options", branch, "--", MARKDOWN, CODEOWNERS];
        args.extend(PLAN_FILES);
        args.extend(APPROVAL_FILES);
        crate::git::out(&self.root, &args).is_ok_and(|commits| commits.lines().any(|at| {
            self.config_blob_at(at).as_deref() == Some(identity)
        }))
    }

    pub(crate) fn approval_command(&self) -> String {
        let present = self.plan_files_in_copy(self.path(PLAN_FILES[0]).is_file()).unwrap_or_default();
        let paths = present.keys().copied().collect::<Vec<_>>().join(" ");
        format!("gdd approve blueprint --of blueprint --who <person> --where <where> {paths}")
    }

    pub(crate) fn has_plan_approval(&self) -> bool {
        self.read_log("blueprint").iter().any(is_blueprint_approval)
    }

    pub(crate) fn require_current_approval(&self) -> R<()> {
        self.require_plan_approval(None, None)
    }

    pub(crate) fn require_change_approval(&self, id: &str, progress: &Progress) -> R<()> {
        self.require_change_approval_at(id, progress, None)
    }

    pub(crate) fn require_change_approval_at(&self, id: &str, progress: &Progress, main: Option<&str>) -> R<()> {
        self.require_plan_approval(Some((id, progress)), main)
    }

    /// Work needs the person's approval of the plan it reads. Sealed work also checks the copy
    /// and can carry the gate the person approved with its brief.
    fn require_plan_approval(&self, change: Option<(&str, &Progress)>, main_at: Option<&str>) -> R<()> {
        let entries = self.read_log("blueprint");
        let journal = crate::journal::read(&self.journal_path("blueprint"));
        let written = crate::journal::lines_written(&journal, &entries);
        let Some((last, approved)) = entries.iter()
            .rfind(|entry| is_blueprint_approval(entry) && written.contains(&entry.line))
            .and_then(|entry| Some((entry, self.approved_identity(entry)?)))
        else {
            return Err(Fail::refuse(
                "needs-approval", "the plan has no readable approval recorded by the layer",
                format!("show the person the current plan files and record their approval: {}", self.approval_command()),
            ));
        };
        let on_main = change.is_some_and(|(_, p)| p.checks_on_branch() && p.color_now() != Some("red"));
        let main = crate::git::main_branch(&self.root);
        let tip = main_at.filter(|_| on_main).map(str::to_owned)
            .or_else(|| crate::git::commit_of(&self.root, &crate::git::branch_ref(&main)));
        let split = if on_main {
            tip.as_deref().is_some_and(|at| crate::git::blob_at(&self.root, at, PLAN_FILES[0]).is_some())
        } else {
            self.path(PLAN_FILES[0]).is_file()
        };
        let covers_split = last.event().and_then(|v| v["files"].as_object())
            .and_then(|files| approved_file(files, PLAN_FILES[0])).is_some();
        if split && !covers_split {
            return Err(Fail::refuse(
                "needs-approval", "the last approval does not cover the split plan files",
                format!("show the person the current plan files and record their approval: {}", self.approval_command()),
            ));
        }
        if log::voided(&entries).contains(&last.line) {
            return Err(Fail::refuse(
                "needs-approval", "the person voided the last approval of the plan",
                format!("show the person the current plan files and record their approval: {}", self.approval_command()),
            ));
        }
        let copy = (!on_main).then(|| self.plan_files_in_copy(split).and_then(|files| self.plan_identity(&files)).ok()).flatten();
        let main_plan = tip.as_deref().and_then(|at| self.config_blob_at(at));
        let copy_differs = !on_main && copy.as_ref() != Some(&approved);
        let main_differs = if on_main { main_plan.as_ref() != Some(&approved) }
            else { tip.is_some() && main_plan.as_ref() != Some(&approved) };
        let sealed = if copy_differs || main_differs {
            change.and_then(|(id, p)| self.sealed_gate_plan(last, id, p))
        } else {
            None
        };
        if copy_differs && sealed.as_ref().is_none_or(|sealed| copy.as_ref() != Some(sealed)) {
            return Err(Fail::refuse(
                "needs-approval", "the blueprint changed after its last approval in this copy",
                format!("show the person the current plan files and record their approval: {}", self.approval_command()),
            ));
        }
        // An external merge can land the gate before ship --done records its plan approval.
        let landed_gate = sealed.as_ref().is_some_and(|sealed| main_plan.as_ref() == Some(sealed))
            && change.is_some_and(|(id, p)| self.gate_approval(id, p, &self.read_log(id)).is_some());
        if main_differs && !landed_gate {
            return Err(Fail::refuse(
                "needs-approval", format!("the blueprint in {main} differs from what the person approved"),
                format!("bring the approved files to {main}, or show the person what changed and record their approval: {}", self.approval_command()),
            ));
        }
        Ok(())
    }

    fn checked_blueprint(bp: Blueprint, source: &str) -> R<Blueprint> {
        let problems = bp.mixed_gate_keys();
        if !problems.is_empty() {
            return Err(Fail::refuse(
                "bad-blueprint",
                format!("{source} mixes contract keys. {}", problems.join(". ")),
                "make the keys agree with the declared contract. To migrate a gdd/1 blueprint, restore its gdd/1 keys and run gdd upgrade-blueprint",
            ));
        }
        if let Some((why, instead)) = bp.gate_problem() {
            return Err(Fail::refuse(
                "bad-blueprint",
                format!("{source}: {why}"),
                format!("{instead} in {} and have the person approve it", bp.config_path()),
            ));
        }
        Ok(bp)
    }

    pub fn log_rel(id: &str) -> String {
        format!("gdd/log/{id}.jsonl")
    }

    pub fn log_path(&self, id: &str) -> PathBuf {
        self.path(&Self::log_rel(id))
    }

    pub fn has_log(&self, id: &str) -> bool {
        self.log_path(id).is_file()
    }

    /// The latest approval, even when it names no blob. Voiding it never reinstates its predecessor.
    pub(crate) fn last_blueprint_approval(&self) -> Option<(usize, Option<String>)> {
        let entries = self.read_log("blueprint");
        let last = entries.iter().rfind(|e| is_blueprint_approval(e))?;
        (!log::voided(&entries).contains(&last.line)).then(|| (last.line, self.approved_identity(last)))
    }

    /// A waiver pins its blueprint only if its approval and its place in the change log agree.
    pub(crate) fn waiver_approval<'a>(
        &self, waiver: &'a Left, progress: &Progress, change: &[Entry], journal: &[Value],
    ) -> WaiverApproval<'a> {
        use WaiverApproval::*;
        let (Some(ts), Some(blob)) = (waiver.ts, waiver.blueprint.as_deref()) else { return Unconfirmed };
        let entries = self.read_log("blueprint");
        let voided = log::voided(&entries);
        let mut before = None;
        let mut same_second = Vec::new();
        for e in entries.iter().filter(|e| is_blueprint_approval(e)) {
            let at = e.event().and_then(log::ts);
            if at.is_some_and(|t| t < ts) {
                before = Some(e);
                same_second.clear();
            } else if at == Some(ts) {
                same_second.push(e);
            }
        }
        let candidates: Vec<_> = before.into_iter().chain(same_second).collect();
        let identifies = |e: &Entry| self.approved_identity(e).as_deref() == Some(blob);
        let matches = |e: &Entry| !voided.contains(&e.line) && identifies(e);
        if let Some(line) = waiver.blueprint_approval {
            let Some(approval) = candidates.iter().find(|e| e.line == line && !voided.contains(&line)) else {
                return Unresolved("its recorded blueprint approval is missing, voided or does not apply at the time of the waiver");
            };
            if !identifies(approval) {
                return Unconfirmed;
            }
        } else {
            if !candidates.iter().any(|e| matches(e)) {
                return Unconfirmed;
            }
            // Without a recorded line, the judged commit can corroborate a same-second tie.
            if !candidates.iter().all(|e| matches(e)) {
                let judged = progress.last_gates.as_ref().and_then(|g| g.head.as_deref());
                if judged.and_then(|head| self.config_blob_at(head)).as_deref() != Some(blob) {
                    return Unresolved("different approvals coincide with this older waiver and its judged commit does not confirm which blueprint it names");
                }
            }
        }
        if crate::journal::lines_written(journal, change).contains(&waiver.line) {
            return Confirmed(blob);
        }
        // Without a receipt, the surrounding entries must place the waiver under one blueprint
        // all the way through shipping, even if an intervening approval was later undone.
        let Some((ship, _)) = progress.shipped.as_ref() else { return UnconfirmedPosition };
        let ship_time = change.iter().find(|e| e.line == *ship).and_then(Entry::event).and_then(log::ts);
        let ordered = waiver.line < *ship && change.iter().take_while(|e| e.line <= *ship).all(|e| {
            e.event().and_then(log::ts).is_some_and(|at| if e.line < waiver.line { at <= ts } else { ts <= at })
        });
        let uninterrupted = ship_time.is_some_and(|end| entries.iter().filter(|e| is_blueprint_approval(e)).all(|e| {
            identifies(e) || e.event().and_then(log::ts).is_some_and(|at| at < ts || at > end)
        }));
        if ordered && uninterrupted { Confirmed(blob) } else { UnconfirmedPosition }
    }

    /// The entries of a change's log, or none when it has no log yet.
    pub fn read_log(&self, id: &str) -> Vec<Entry> {
        let mut entries = std::fs::read_to_string(self.log_path(id))
            .map(|t| crate::log::parse(&t))
            .unwrap_or_default();
        if entries.iter().any(|entry| entry.event().is_some_and(crate::limits::is_cap_waiver)) {
            let journal = crate::journal::read(&self.journal_path(id));
            let legacy_export = journal.is_empty() && !crate::git::is_repo(&self.root);
            for entry in &mut entries {
                let unconfirmed = entry.event().is_some_and(|event| {
                    crate::limits::is_cap_waiver(event)
                        && !(legacy_export && event["contract"] == crate::OLD_CONTRACT)
                        && !journal.iter().any(|call| {
                            (call["command"] == "waiver"
                                || crate::journal::seat_answer_receipt(call, event))
                                && call["brief"] == id && call["exit"] == 0
                                && crate::journal::wrote(call, entry.line, event)
                                && call.get("cap_waiver").map_or_else(
                                    || crate::journal::cap_waiver_args_match(call, event),
                                    |written| written == event,
                                )
                        })
                });
                entry.unconfirmed_cap = unconfirmed;
            }
        }
        entries
    }

    pub fn journal_rel(id: &str) -> String {
        format!("gdd/log/{id}.engine.jsonl")
    }

    pub fn journal_path(&self, id: &str) -> PathBuf {
        self.path(&Self::journal_rel(id))
    }

    /// The names of the files directly in `gdd/log/`, sorted.
    fn log_files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.path("gdd/log"))
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// Every log of the project, without the layer's journals, by id.
    pub fn log_ids(&self) -> Vec<String> {
        self.log_files()
            .iter()
            .filter(|n| !n.ends_with(".engine.jsonl"))
            .filter_map(|n| n.strip_suffix(".jsonl").map(str::to_string))
            .collect()
    }

    /// Every journal of the layer, `gdd/log/<id>.engine.jsonl`, by id.
    pub fn journal_ids(&self) -> Vec<String> {
        self.log_files()
            .iter()
            .filter_map(|n| n.strip_suffix(".engine.jsonl").map(str::to_string))
            .collect()
    }

    /// The front matter of a change's brief in the working copy, and its body.
    pub fn brief(&self, id: &str) -> Option<(Value, String)> {
        let text = std::fs::read_to_string(self.path(&format!("gdd/briefs/{id}.md"))).ok()?;
        let (front, body) = crate::blueprint::split_front_matter(&text)?;
        Some((crate::blueprint::read_yaml(front).ok()?, body.to_string()))
    }
}

/// Whether a line opens or closes a fenced block.
fn fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// A Markdown section's text, from its `## <title>` to the next heading of the same level or above.
/// A heading inside a fenced block is text of the section that quotes it, and no section.
pub fn section(body: &str, title: &str) -> Option<String> {
    let mut out = vec![];
    let mut inside = false;
    let mut fenced = false;
    for line in body.lines() {
        fenced ^= fence(line);
        if fenced || fence(line) {
            if inside {
                out.push(line);
            }
            continue;
        }
        if let Some(t) = line.strip_prefix("## ") {
            if inside {
                break;
            }
            inside = t.trim().eq_ignore_ascii_case(title);
            continue;
        }
        if line.starts_with("# ") && inside {
            break;
        }
        if inside {
            out.push(line);
        }
    }
    Some(out.join("\n").trim().to_string()).filter(|t| !t.is_empty())
}

/// How many words of prose a section's text holds: what is left without its fenced blocks, its
/// comments, its headings and its `<placeholders>`. A section with `TBD`, a dash or the template's
/// phrase says nothing.
pub fn prose_words(text: &str) -> usize {
    let mut fenced = false;
    let unfenced = text.lines().filter(|line| {
        let mark = fence(line);
        fenced ^= mark;
        !fenced && !mark && !line.trim_start().starts_with('#')
    });
    let mut prose = unfenced.collect::<Vec<_>>().join("\n");
    for (open, close) in [("<!--", "-->"), ("<", ">")] {
        while let Some(from) = prose.find(open) {
            let Some(len) = prose[from..].find(close) else { break };
            prose.replace_range(from..from + len + close.len(), " ");
        }
    }
    prose.split_whitespace().filter(|word| word.chars().any(char::is_alphanumeric)).count()
}

/// Whether a section's text says only that there is nothing: `None`, `Nothing else.`, `N/A`.
pub fn says_nothing(text: &str) -> bool {
    let w = text.trim().trim_end_matches('.').to_lowercase();
    ["nothing", "none", "nothing else", "nothing yet", "n/a"].contains(&w.as_str())
}

/// What a section lists, an item a line: each list item with the lines that continue it, or each
/// paragraph where it has no list, without its fenced blocks, comments, headings and template
/// placeholders. An item that says only that there is nothing is none.
pub fn items(text: &str) -> Vec<String> {
    let mut text = text.to_string();
    while let Some(from) = text.find("<!--") {
        let end = text[from..].find("-->").map_or(text.len(), |n| from + n + 3);
        text.replace_range(from..end, " ");
    }
    let mut items: Vec<String> = vec![];
    let mut open = false;
    let mut fenced = false;
    for line in text.lines() {
        let mark = fence(line);
        fenced ^= mark;
        let line = line.trim();
        if fenced || mark || line.is_empty() || line.starts_with('#') {
            open = false;
            continue;
        }
        let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let listed = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m)).or_else(|| {
            (digits.len() < line.len()).then(|| digits.strip_prefix(". ").or(digits.strip_prefix(") "))).flatten()
        });
        match (listed, items.last_mut()) {
            (None, Some(item)) if open => item.push_str(&format!(" {line}")),
            (said, _) => items.push(said.unwrap_or(line).trim().to_string()),
        }
        open = true;
    }
    items.retain(|item| prose_words(item) > 0 && crate::gates::unfilled(item).is_none() && !says_nothing(item));
    items
}

/// What to add to a red brief that doesn't say how it is undone.
pub const UNDOING_FORM: &str = "## Undoing it\n\nUndo: <how it is undone if it goes wrong, and what its gates can't see>\n\nor, when it can't be undone, the single line:\n\nNo way back: <what can't be taken back, and why>";

/// What a red brief's `## Undoing it` says, in one of two lines the layer reads: how it is undone,
/// or why there is no way back, each with text that is no placeholder. Free text says either, and
/// "it can't be undone" read as a way back. A line inside a fenced block doesn't count.
pub fn read_undoing(body: &str) -> Result<serde_json::Value, String> {
    let section = section(body, "Undoing it").ok_or("it has no `## Undoing it` section, or the section is empty")?;
    let mut fenced = false;
    let lines: Vec<&str> = section.lines().filter(|line| {
        let mark = fence(line);
        fenced ^= mark;
        !fenced && !mark
    }).collect();
    let value = |label: &str| {
        // A list mark in front and any case are the same line: `- undo: ...`.
        let after = |line: &str| -> Option<String> {
            let line = line.trim().trim_start_matches(['-', '*', '+']).trim_start();
            let head = line.get(..label.len())?;
            head.eq_ignore_ascii_case(label).then(|| line[label.len()..].trim().to_string())
        };
        let said = lines.iter().find_map(|line| after(line));
        said.filter(|said| prose_words(said) >= 1 && crate::gates::unfilled(said).is_none())
    };
    match (value("Undo:"), value("No way back:")) {
        (Some(how), None) => Ok(serde_json::json!({"undo": how})),
        (None, Some(why)) => Ok(serde_json::json!({"no_way_back": why})),
        (Some(_), Some(_)) => Err("it gives both `Undo:` and `No way back:`: keep one of them".into()),
        (None, None) => Err("on red its `## Undoing it` needs one of two lines, filled in: `Undo: <how>`, or `No way back: <why>`".into()),
    }
}

/// The first `# ` heading of a Markdown body.
pub fn title(body: &str) -> Option<String> {
    body.lines()
        .find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_that_says_nothing_has_no_prose() {
        // What the second review shipped red with, each as a way to undo it.
        for nothing in ["TBD", "-", "- <how it is undone>", "<how it is undone>.", "### Steps", "<!-- how it is undone, in a line -->", "```\nRevert the merge commit.\n```", "N/A."] {
            assert!(prose_words(nothing) < 3, "{nothing:?}");
        }
        for says in ["Revert the merge.", "- Revert its merge commit\n- Run the migration down", "Turn the flag off: <the flag>, then revert."] {
            assert!(prose_words(says) >= 3, "{says:?}");
        }
    }

    #[test]
    fn the_items_of_a_section_are_what_it_lists_a_line_each() {
        let text = "<The technical decisions you took.>\n- Wrap at 80 characters.\n- Keep the case,\n  as typed.\n\n<!-- a comment,\nover two lines -->\n1. Round half up.\n2) Show cents.\n\nA paragraph of\ntwo lines.\n\n```text\n- quoted\n```\n### Notes\n- None.\n";
        assert_eq!(
            items(text),
            ["Wrap at 80 characters.", "Keep the case, as typed.", "Round half up.", "Show cents.", "A paragraph of two lines."]
        );
        for nothing in ["None.", "<Up to three things the person might expect.>", "- Nothing else.", "<!-- none -->"] {
            assert!(items(nothing).is_empty(), "{nothing:?}");
        }
    }

    #[test]
    fn sections() {
        let body = "\n# A title\n\n## Request\n\n\"Do it.\"\n\n## Undoing it\n\nRevert.\n";
        assert_eq!(title(body).as_deref(), Some("A title"));
        assert_eq!(section(body, "request").as_deref(), Some("\"Do it.\""));
        assert_eq!(section(body, "Undoing it").as_deref(), Some("Revert."));
        assert_eq!(section(body, "Color"), None);
        // A section quoted inside a fenced block is text of the one that quotes it.
        let quoted = "## What changes\n\n```\n## Undoing it\n\nRevert the merge.\n```\n\n## Closing it\n\nNothing to close: x\n";
        assert_eq!(section(quoted, "Undoing it"), None);
        assert!(section(quoted, "What changes").unwrap().contains("Revert the merge."));
        assert_eq!(section(quoted, "Closing it").as_deref(), Some("Nothing to close: x"));
    }
}
