//! A proof of the checks role, written by the layer from the run itself: in Vivarium the role
//! copied each command, exit and output by hand, and the report was refused four times for what
//! it copied wrong, with the checks already sealed and right. A run the layer journaled is read
//! again, never made again: one run that fails every scenario test proves each of them.

use super::*;

/// The lines of its output a proof keeps.
const PROOF_LINES: usize = 40;

/// What `gdd prove` was called with.
pub struct Proving<'a> {
    pub gate: &'a str,
    /// `rejects` or `passes`.
    pub check: &'a str,
    /// The JSON list of proofs it goes in.
    pub to: &'a Path,
    /// `scenario`, `example`, `variation`, `test` and `wrong`, as the role names them.
    pub named: Vec<(&'static str, Option<&'a str>)>,
    /// A commit the run stands for: the seal holds the base's product.
    pub on: Option<&'a str>,
    /// A piece of the line that failed, as the run printed it.
    pub failed: Option<&'a str>,
    /// A patch of the product the layer applies to its copy of the seal: a rejection there is
    /// a run on a copy made wrong.
    pub deviation: Option<&'a Path>,
    /// The command, as one word for `sh -c` or as its words.
    pub command: &'a [String],
    /// The output of an earlier run of `gdd prove` for this change, read instead of running again.
    pub again: Option<&'a Path>,
    /// Run on the build the gates judged, as the reviewer plants a fault, instead of the seal.
    pub build: bool,
}

/// One run of a check, as the journal keeps it.
struct Ran {
    command: String,
    exit: Option<i32>,
    output: PathBuf,
    /// Its copy took a deviation.
    deviated: bool,
}

/// Add a proof of a check to a list, its command, its exit and what it printed taken from a run
/// the layer made in its own copy of the change's seal and journaled, never from the role. A run
/// that says otherwise than the proof records nothing.
pub fn prove(ctx: &Ctx, id: &str, a: &Proving) -> Out {
    run("prove", |out| {
        let l = load(ctx, id)?;
        if a.on == Some("wrong") {
            return Err(Fail::usage("a run on a copy made wrong gives what makes it wrong as a patch: --deviation <file>"));
        }
        if a.on.is_some() && a.deviation.is_some() {
            return Err(Fail::usage("--on names the commit the seal stands for, and a copy with a deviation is not it"));
        }
        let on = a.on.map(|commit| {
            git::out(&ctx.root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{commit}^{{commit}}")])
                .map_err(|_| Fail::usage(format!("--on takes a commit git knows here, and {commit:?} isn't one")))
        }).transpose()?;
        let to = list_path(ctx, a.to)?;
        let mut proofs = if to.exists() { super::reports::json_file(&to.to_string_lossy())? } else { vec![] };
        let branch = super::sealing::checks_branch(&l, id);
        let seal = if l.state.progress.checks_on_branch() && !branch.starts_with("gdd-seal/") {
            if a.build { l.state.progress.start.clone() } else { git::commit_of(&ctx.root, &git::branch_ref(&branch)) }
        } else {
            l.state.git.seal_tip.clone()
        }.ok_or_else(|| Fail::refuse(
            "not-sealed",
            format!("{branch} doesn't exist: a proof runs the committed checks"),
            format!("commit the checks on {branch}, then prove them"),
        ))?;
        // The reviewer plants its faults in the build the gates judged, which holds the sealed
        // checks as they were sealed: the checks role proves them on the seal.
        let (head, copy_of) = if a.build {
            let judged = l.state.progress.last_gates.as_ref().and_then(|gates| gates.head.clone()).ok_or_else(|| Fail::refuse(
                "not-judged",
                format!("the gates judged no build of {id} yet: --build runs on the one they judged"),
                format!("gdd gates {id}"),
            ))?;
            (judged, "the build the gates judged".to_string())
        } else {
            (seal.clone(), branch)
        };
        let ran = match a.again {
            Some(path) => journaled(ctx, id, &head, path)?,
            None => run_in_copy(ctx, &l, id, (&seal, &head), a, out)?,
        };
        if ran.deviated && on.is_some() {
            return Err(Fail::usage("that run took a deviation: it stands for no commit"));
        }
        let text = std::fs::read(&ran.output).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|e| crate::out::io(&ran.output, e))?;
        let not_proved = |why: String| {
            let mut fail = Fail::refuse(
                "not-proved",
                why,
                format!("nothing was recorded: correct the check or the command and prove it again. Its whole output is in {}", ran.output.display()),
            );
            fail.lines.insert(1, format!("it printed, at the end:\n{}", gates::tail(&text, 10)));
            fail
        };
        match (a.check, ran.exit) {
            ("rejects", Some(n)) if n != 0 => {}
            ("passes", Some(0)) => {}
            ("rejects", Some(0)) => return Err(not_proved("it passed (exit 0): a rejecting proof is a run that fails".into())),
            (_, Some(n)) => return Err(not_proved(format!("it failed (exit {n}): a passing proof is a run that exits 0"))),
            (_, None) => return Err(not_proved("it never finished: a proof is a run that ends".into())),
        }
        let failed = a.failed.map(str::trim).filter(|failed| !failed.is_empty());
        let tail = match failed {
            Some(failed) => from_line(&text, failed).ok_or_else(|| not_proved(format!(
                "{failed:?} isn't in what it printed: give in --failed a piece of the line that failed, as the run prints it"
            )))?,
            None => gates::tail(&text, PROOF_LINES),
        };
        let mut proof = Map::new();
        proof.insert("gate".into(), json!(a.gate));
        proof.insert("check".into(), json!(a.check));
        for (key, value) in &a.named {
            if let Some(value) = value {
                proof.insert((*key).into(), json!(value));
            }
        }
        // A rejection with a deviation is a run on a copy made wrong; a pass with one, on a
        // version built right, says nothing more.
        if let Some(on) = on.or_else(|| (ran.deviated && a.check == "rejects").then(|| "wrong".into())) {
            proof.insert("on".into(), json!(on));
        }
        if let Some(failed) = failed {
            proof.insert("failed".into(), json!(failed));
        }
        proof.insert("command".into(), json!(ran.command));
        proof.insert("exit".into(), json!(ran.exit));
        proof.insert("tail".into(), json!(tail));
        let proof = Value::Object(proof);
        // Proved again, a check takes the place of its earlier run.
        let same = |other: &Value| ["gate", "check", "scenario", "test", "on"].iter().all(|key| other[key] == proof[key]);
        proofs.retain(|other| !same(other));
        proofs.push(proof.clone());
        let list = serde_json::to_string_pretty(&proofs).expect("a list of proofs is JSON");
        write_list(&to, &(list + "\n")).map_err(|e| crate::out::io(&to, e))?;
        let test = proof["test"].as_str().map(|test| format!(", {test}")).unwrap_or_default();
        out.say(format!("proved: {} under {}{test}, exit {}, on {copy_of} at {}", a.check, a.gate, proof["exit"], git::short(&head)));
        out.say(format!("{} proofs in {}", proofs.len(), to.display()));
        out.say(format!(
            "its whole output is in {}: another proof from this same run takes --again {} instead of the command",
            ran.output.display(), gates::quote(&ran.output.to_string_lossy())
        ));
        out.say(format!("name the list in your gdd-report block: proofs: {}", to.display()));
        out.fact("proof", proof);
        out.fact("proofs", to.display().to_string());
        out.fact("output", ran.output.display().to_string());
        Ok(())
    })
}

/// Where the list goes, resolved: a file of its own, not a link and with no other name, never
/// under the project's `gdd/` or its git folder, which only the layer and git write.
fn list_path(ctx: &Ctx, to: &Path) -> R<PathBuf> {
    let refuse = |why: &str| Fail::usage(format!("{}: {why}: keep the proofs in the folder your prompt names", to.display()));
    let resolved = match std::fs::symlink_metadata(to) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() || names(&meta) > 1 => {
            return Err(refuse("it is a link, or no file of its own"));
        }
        Ok(_) => to.canonicalize().map_err(|e| crate::out::io(to, e))?,
        Err(_) => {
            let folder = to.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            let name = to.file_name().ok_or_else(|| refuse("it names no file"))?;
            folder.canonicalize().map_err(|e| crate::out::io(folder, e))?.join(name)
        }
    };
    let git_dir = git::out(&ctx.root, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok();
    let layers = [ctx.root.join("gdd").canonicalize().ok(), git_dir.and_then(|g| Path::new(&g).canonicalize().ok())];
    if layers.iter().flatten().any(|own| resolved.starts_with(own)) {
        return Err(refuse("it is under gdd/ or the git folder, which only the layer and git write"));
    }
    Ok(resolved)
}

/// How many names a file has: a hard link gives it more than one.
fn names(meta: &std::fs::Metadata) -> u64 {
    #[cfg(unix)]
    return std::os::unix::fs::MetadataExt::nlink(meta);
    #[cfg(not(unix))]
    return 1;
}

/// Write the list without following a link put at its name since it was resolved, nor writing
/// through another name a hard link gave it meanwhile.
fn write_list(path: &Path, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NOFOLLOW);
    let mut file = options.open(path)?;
    if names(&file.metadata()?) > 1 {
        return Err(std::io::Error::other("it has another name, a hard link"));
    }
    file.set_len(0)?;
    std::io::Write::write_all(&mut file, text.as_bytes())
}

/// Run the command in the prepared copy of `head`, the seal or the build the gates judged, with
/// the deviation applied when there is one, and journal what ran. A deviation changes the
/// product, never a file the seal brought: the checks run as they were sealed.
fn run_in_copy(ctx: &Ctx, l: &Loaded, id: &str, (seal, head): (&str, &str), a: &Proving, out: &mut Out) -> R<Ran> {
    let command = match a.command {
        [] => return Err(Fail::usage("give the command after --, or --again with the output of an earlier run")),
        [one] => one.clone(),
        words => gates::quote_words(words),
    };
    let outputs = runs_dir(&ctx.root, id, "prove", out)?;
    let copy = prepared(ctx, l, id, head, &outputs)?;
    out.fact("copy", copy.dir.display().to_string());
    let away = |why: String| Fail::refuse("not-on-seal", why, "give in --deviation a patch of the product alone, as git diff writes it");
    let mut deviation = None;
    if let Some(patch) = a.deviation {
        let patch = patch.canonicalize().map_err(|e| crate::out::io(patch, e))?;
        let patch = patch.to_string_lossy();
        // Every path it changes, read from the patch as git's raw list before anything is
        // applied, so a refused one leaves nothing in the copy, and judged against the copy as it
        // stands at `head`: what the seal brought, a name that isn't text, a rule of what git
        // ignores, or a path git ignores, which the copy keeps from one proof to the next.
        let listed = git::run_env(&copy.dir, &["apply", "--check", "--numstat", "-z", "--end-of-options", &patch], &copy.env())
            .map_err(away)?;
        if !listed.status.success() {
            return Err(away(format!("the deviation doesn't apply to {}: {}", git::short(head), String::from_utf8_lossy(&listed.stderr).trim())));
        }
        let changed = patch_paths(&String::from_utf8_lossy(&listed.stdout));
        if let Some(file) = changed.iter().find(|file| file.contains(char::REPLACEMENT_CHARACTER)) {
            return Err(away(format!("the deviation changes {file}, a path whose name isn't text the layer can compare")));
        }
        // In any case: a filesystem that ignores case takes `.GitIgnore` for `.gitignore`.
        let git_reads = |file: &&String| file.split('/').any(|part| [".git", ".gitignore", ".gitattributes"].iter().any(|name| part.eq_ignore_ascii_case(name)));
        if let Some(file) = changed.iter().find(git_reads) {
            return Err(away(format!("the deviation changes {file}, which tells git what to ignore or how to read the tree")));
        }
        let main = git::branch_ref(&git::main_branch(&ctx.root));
        let from = l.state.progress.base.clone().or_else(|| git::merge_base(&ctx.root, seal, &main))
            .ok_or_else(|| away(format!("no base of gdd-seal/{id} says what the seal brought")))?;
        let sealed = changes(ctx, &from, seal)?;
        if let Some(file) = changed.iter().find(|file| sealed.iter().any(|s| s == *file)) {
            return Err(away(format!("the deviation changes {file}, which the seal brought: a copy made wrong changes the product, never the checks")));
        }
        if changed.is_empty() {
            return Err(away("the deviation changes nothing".into()));
        }
        let mut ask = vec!["check-ignore", "--no-index", "--"];
        ask.extend(changed.iter().map(String::as_str));
        let ignored = git::run_env(&copy.dir, &ask, &copy.env()).map_err(away)?;
        match ignored.status.code() {
            Some(1) => {}
            Some(0) => return Err(away(format!(
                "the deviation changes {}, which git ignores and the copy keeps from one proof to the next",
                String::from_utf8_lossy(&ignored.stdout).lines().next().unwrap_or_default()
            ))),
            _ => return Err(away(format!("git can't say whether the deviation writes where it ignores: {}", String::from_utf8_lossy(&ignored.stderr).trim()))),
        }
        copy.git(&["apply", "--index", "--end-of-options", &patch])
            .map_err(|e| away(format!("the deviation doesn't apply to {}: {e}", git::short(head))))?;
        deviation = Some(changed);
    }
    let env = l.project.checked_blueprint_at(head)?.as_ref().unwrap_or(&l.bp).env();
    let output = outputs.join("output.txt");
    let ran = gates::run_check((&copy.dir, &env), a.gate, &command, &output, 1, crate::blueprint::CHECK_TIMEOUT, "an hour, the most a proof runs");
    let output = output.canonicalize().unwrap_or(output);
    let blob = git::out(&ctx.root, &["hash-object", "--end-of-options", &output.to_string_lossy()]).ok();
    out.journal = Some(json!({"prove": {
        "gate": a.gate, "head": head, "clean": deviation.is_none(), "deviation": deviation, "command": command,
        "exit": ran.exit, "output": output, "output_blob": blob,
    }}));
    Ok(Ran { command, exit: ran.exit, output, deviated: deviation.is_some() })
}

/// The paths of `git apply --numstat -z`: one after the counts, or, for a rename or a copy, the
/// two that follow them.
fn patch_paths(listed: &str) -> Vec<String> {
    let mut parts = listed.split('\0');
    let mut paths = vec![];
    while let Some(entry) = parts.next() {
        match entry.splitn(3, '\t').nth(2) {
            Some("") => paths.extend(parts.next().into_iter().chain(parts.next()).map(str::to_owned)),
            Some(path) => paths.push(path.to_owned()),
            None => {}
        }
    }
    paths
}

/// The files an install reads to know what to fetch, wherever the tree holds them: a copy installs
/// again when one of them, or the install itself, is not what it was when it last installed.
const MANIFESTS: [&str; 20] = [
    "package.json", "package-lock.json", "npm-shrinkwrap.json", "yarn.lock", "pnpm-lock.yaml", "bun.lockb",
    "bun.lock", "Cargo.toml", "Cargo.lock", "go.mod", "go.sum", "pyproject.toml", "poetry.lock", "uv.lock",
    "requirements.txt", "Pipfile.lock", "Gemfile.lock", "composer.lock", "pubspec.lock", "mix.lock",
];

/// The copy of the change the layer proves in, held for one run: the lock is let go with it.
struct Copy {
    dir: PathBuf,
    /// Its folder in the project's git directory, which git named for it.
    admin: PathBuf,
    _lock: std::fs::File,
}

impl Copy {
    /// Git on the copy alone, named outright: no `.git` file in it chooses the repository.
    fn git(&self, args: &[&str]) -> Result<String, String> {
        git::out_env(&self.dir, args, &self.env())
    }

    fn env(&self) -> [(&str, &str); 2] {
        [("GIT_DIR", self.admin.to_str().unwrap_or_default()), ("GIT_WORK_TREE", self.dir.to_str().unwrap_or_default())]
    }
}

/// The copy of the change the layer proves in, prepared once and kept in the change's own folder
/// of the layer's runs, outside the project: a fresh worktree and an install for each run made a
/// red change's install happen about twice for each test. Before each run, under a lock, it is
/// checked to be a worktree this repository registered, made again where it isn't, and brought
/// back to `head`, the seal or the build the gates judged, from an index of its own, so nothing
/// a run, a deviation or a hand left in what git tracks carries over. What git ignores, such as
/// what the install left, stays; it installs again when the install, the plan's `env` it runs
/// with or a file it reads changed.
fn prepared(ctx: &Ctx, l: &Loaded, id: &str, head: &str, outputs: &Path) -> R<Copy> {
    let root = ctx.root.canonicalize().map_err(|e| crate::out::io(&ctx.root, e))?;
    let missing = |e: String| Fail::missing(format!("a copy of {} to prove in", git::short(head)), e);
    let folder = crate::runs::change_folder(&root, id).map_err(|e| missing(e.to_string()))?;
    let lock_file = folder.join("prove.lock");
    let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(&lock_file)
        .and_then(|file| file.lock().map(|()| file)).map_err(|e| crate::out::io(&lock_file, e))?;
    let dir = folder.join("prove");
    let common = git::out(&root, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).map_err(missing)?;
    let common = Path::new(&common).canonicalize().map_err(|e| missing(e.to_string()))?;
    let admin = match registered(&common, &dir) {
        Some(admin) => admin,
        None => {
            if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
                std::fs::remove_dir_all(&dir).map_err(|e| crate::out::io(&dir, e))?;
            } else {
                let _ = std::fs::remove_file(&dir);
            }
            let _ = git::out(&root, &["worktree", "prune"]);
            git::worktree_add(&root, &dir, head).map_err(missing)?;
            registered(&common, &dir).ok_or_else(|| missing("git doesn't hold the copy it made as its own".into()))?
        }
    };
    let copy = Copy { dir, admin, _lock: lock };
    let _ = std::fs::remove_file(copy.admin.join("index"));
    copy.git(&["-c", "core.sparseCheckout=false", "reset", "-q", "--hard", head]).map_err(missing)?;
    copy.git(&["clean", "-fdq"]).map_err(missing)?;
    let plan = l.project.checked_blueprint_at(head)?;
    let plan = plan.as_ref().unwrap_or(&l.bp);
    let (install, env) = (plan.install(), plan.env());
    let tree = git::out(&root, &["ls-tree", "-r", "-z", "--full-tree", "--end-of-options", head]).map_err(missing)?;
    let read: Vec<&str> = tree.split('\0')
        .filter(|line| line.rsplit_once('\t').is_some_and(|(_, path)| MANIFESTS.contains(&path.rsplit('/').next().unwrap_or(path))))
        .collect();
    let env_said: Vec<String> = env.iter().map(|(name, value)| format!("{name}={value}")).collect();
    let key = format!("{}\n{}\n{}", install.as_deref().unwrap_or(""), env_said.join("\n"), read.join("\n"));
    let marker = copy.admin.join("gdd-prepared");
    if std::fs::read_to_string(&marker).ok().as_deref() != Some(key.as_str()) {
        let _ = std::fs::remove_file(&marker);
        if let Some(install) = install {
            let log = outputs.join("install.out");
            let r = gates::run_check((&copy.dir, &env), "install", &install, &log, 5, crate::blueprint::CHECK_TIMEOUT, gates::PAST_AN_INSTALL);
            if !r.passed {
                return Err(Fail::refuse(
                    "environment",
                    format!("the plan's install, `{install}`, failed in the copy of {}: {}", git::short(head), r.tail.lines().last().unwrap_or("")),
                    format!("nothing ran: if it is the environment, try once more. Its output is in {}", log.display()),
                ));
            }
        }
        std::fs::write(&marker, &key).map_err(|e| crate::out::io(&marker, e))?;
    }
    Ok(copy)
}

/// The folder git keeps for `dir` in `common`, the repository's own git directory, when `dir` is a
/// worktree that repository registered: its `.git` file names a folder under `common/worktrees`,
/// and that folder's `gitdir` names `dir` back. Anything else is no copy of this repository's.
fn registered(common: &Path, dir: &Path) -> Option<PathBuf> {
    let dot_git = dir.join(".git");
    if !std::fs::symlink_metadata(dir).ok()?.is_dir() || !std::fs::symlink_metadata(&dot_git).ok()?.is_file() {
        return None;
    }
    let named = std::fs::read_to_string(&dot_git).ok()?;
    let admin = Path::new(named.trim().strip_prefix("gitdir:")?.trim()).canonicalize().ok()?;
    let back = std::fs::read_to_string(admin.join("gitdir")).ok()?;
    let back = Path::new(back.trim()).canonicalize().ok()?;
    (admin.parent()? == common.join("worktrees") && back == dot_git.canonicalize().ok()?).then_some(admin)
}

/// Take away the copy gdd prove kept for the change, once it shipped.
pub(super) fn remove_prepared(ctx: &Ctx, id: &str) {
    let Ok(root) = ctx.root.canonicalize() else { return };
    let Ok(folder) = crate::runs::change_folder(&root, id) else { return };
    let dir = folder.join("prove");
    if dir.is_dir() {
        let _ = git::worktree_remove(&root, &dir);
    }
}

/// A run of `gdd prove` on the seal as it stands that this change's journal keeps, read again from
/// its output as it was.
fn journaled(ctx: &Ctx, id: &str, seal: &str, path: &Path) -> R<Ran> {
    let unknown = |why: String| Fail::refuse(
        "not-proved",
        why,
        "give --again the output a run of gdd prove for this change printed, or run the check with gdd prove",
    );
    let output = path.canonicalize().map_err(|e| unknown(format!("{}: {e}", path.display())))?;
    let journal = crate::journal::read(&Project::open(&ctx.root).journal_path(id));
    let run = journal.iter().rev().map(|call| &call["prove"])
        .find(|run| run["output"].as_str().is_some_and(|o| Path::new(o) == output) && run["head"] == seal)
        .ok_or_else(|| unknown(format!("{} is no output of a run of gdd prove on gdd-seal/{id} as it stands", output.display())))?;
    let blob = git::out(&ctx.root, &["hash-object", "--end-of-options", &output.to_string_lossy()]).ok();
    if run["output_blob"].as_str() != blob.as_deref() {
        return Err(unknown(format!("{} isn't what that run printed any more", output.display())));
    }
    Ok(Ran {
        command: str_of(run, "command").to_owned(),
        exit: run["exit"].as_i64().map(|exit| exit as i32),
        output,
        // Only a run that says it took no deviation was on the seal as it is.
        deviated: run["clean"] != true,
    })
}

/// The output from the line where `failed` starts to the end, its middle left out past what a
/// proof keeps: a runner such as Playwright prints the expectation that failed well above its
/// summary, and a tail of the last lines held only the summary.
fn from_line(text: &str, failed: &str) -> Option<String> {
    let at = text.find(failed)?;
    let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let lines: Vec<&str> = text[start..].trim_end().lines().collect();
    if lines.len() <= PROOF_LINES {
        return Some(lines.join("\n"));
    }
    let half = PROOF_LINES / 2;
    Some(format!(
        "{}\n[{} lines left out]\n{}",
        lines[..half].join("\n"),
        lines.len() - 2 * half,
        lines[lines.len() - half..].join("\n")
    ))
}
