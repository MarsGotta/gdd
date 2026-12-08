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
    /// `wrong`, or a commit.
    pub on: Option<&'a str>,
    /// A piece of the line that failed, as the run printed it.
    pub failed: Option<&'a str>,
    /// The copy it runs in: a checkout of the change's seal.
    pub copy: &'a Path,
    /// The command, as one word for `sh -c` or as its words.
    pub command: &'a [String],
    /// The output of an earlier run of `gdd prove` for this change, read instead of running again.
    pub again: Option<&'a Path>,
}

/// One run of a check, as the journal keeps it.
struct Ran {
    command: String,
    exit: Option<i32>,
    output: PathBuf,
    /// The copy held the seal as it is; otherwise it was a copy made wrong.
    clean: bool,
}

/// Add a proof of a check to a list, its command, its exit and what it printed taken from a run
/// the layer made and journaled, never from the role. It runs in a copy of the change's seal: as
/// it is, or made wrong outside what the seal brought, with `--on wrong`. A run that says
/// otherwise than the proof records nothing.
pub fn prove(ctx: &Ctx, id: &str, a: &Proving) -> Out {
    run("prove", |out| {
        let l = load(ctx, id)?;
        let wrong = a.on == Some("wrong");
        let on = match a.on {
            Some(commit) if !wrong => Some(
                git::out(&ctx.root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{commit}^{{commit}}")])
                    .map_err(|_| Fail::usage(format!("--on takes wrong or a commit git knows here, and {commit:?} is neither")))?,
            ),
            on => on.map(str::to_owned),
        };
        // The list is the role's: never a file under gdd/, which only the layer writes.
        let folder = a.to.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let own = ctx.root.join("gdd").canonicalize().ok();
        if folder.canonicalize().is_ok_and(|f| own.is_some_and(|own| f.starts_with(own))) {
            return Err(Fail::usage(format!("{} is under gdd/, which only the layer writes: keep the proofs in the folder your prompt names", a.to.display())));
        }
        let mut proofs = if a.to.exists() { super::reports::json_file(&a.to.to_string_lossy())? } else { vec![] };
        let seal = l.state.git.seal_tip.clone().ok_or_else(|| Fail::refuse(
            "not-sealed",
            format!("gdd-seal/{id} doesn't exist: a proof runs the checks sealed there"),
            format!("seal the checks on gdd-seal/{id}, then prove them in a copy of it"),
        ))?;
        let ran = match a.again {
            Some(path) => journaled(ctx, id, &seal, path)?,
            None => run_on_seal(ctx, &l, id, &seal, a, out)?,
        };
        // A rejection, or a run on a commit, is the seal's as it is, unless it says it ran on a
        // copy made wrong; a pass may run on a version built right.
        if wrong && ran.clean || !wrong && !ran.clean && (a.check == "rejects" || on.is_some()) {
            return Err(Fail::refuse(
                "not-proved",
                if wrong { "--on wrong is a run on a copy made wrong, and this one ran on the seal as it is" } else { "this run was on a copy that changes the seal: a rejection there says --on wrong" },
                "give --on wrong for a run on a copy made wrong, and leave it out for a run on the seal",
            ));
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
        if let Some(on) = on {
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
        std::fs::write(a.to, list + "\n").map_err(|e| crate::out::io(a.to, e))?;
        let file = a.to.canonicalize().map_err(|e| crate::out::io(a.to, e))?;
        let test = proof["test"].as_str().map(|test| format!(", {test}")).unwrap_or_default();
        out.say(format!("proved: {} under {}{test}, exit {}", a.check, a.gate, proof["exit"]));
        out.say(format!("{} proofs in {}", proofs.len(), file.display()));
        out.say(format!(
            "its whole output is in {}: another proof from this same run takes --again {} instead of running it again",
            ran.output.display(), gates::quote(&ran.output.to_string_lossy())
        ));
        out.say(format!("name the list in your gdd-report block: proofs: {}", file.display()));
        out.fact("proof", proof);
        out.fact("proofs", file.display().to_string());
        out.fact("output", ran.output.display().to_string());
        Ok(())
    })
}

/// Run the command in a copy at the tip of the change's seal, and journal what ran. Without
/// `--on wrong` the copy changes no file git tracks; with it, it changes some, and none the seal
/// brought: the checks run as they were sealed.
fn run_on_seal(ctx: &Ctx, l: &Loaded, id: &str, seal: &str, a: &Proving, out: &mut Out) -> R<Ran> {
    let copy = a.copy.canonicalize().map_err(|e| crate::out::io(a.copy, e))?;
    let away = |why: String| Fail::refuse(
        "not-on-seal",
        why,
        format!("prove in a checkout of gdd-seal/{id} at {}: git switch --detach gdd-seal/{id} there", git::short(seal)),
    );
    let head = git::out(&copy, &["rev-parse", "HEAD"]).map_err(|_| away(format!("{} is no git checkout", copy.display())))?;
    if head != seal {
        return Err(away(format!("{} is at {}, not at the tip of gdd-seal/{id}, {}: a proof runs the sealed checks", copy.display(), git::short(&head), git::short(seal))));
    }
    let changed = git::out(&copy, &["diff", "--name-only", "HEAD", "--"]).map_err(away)?;
    let changed: Vec<&str> = changed.lines().collect();
    let main = git::branch_ref(&git::main_branch(&ctx.root));
    if let Some(from) = l.state.progress.base.clone().or_else(|| git::merge_base(&ctx.root, seal, &main)) {
        let sealed = changes(ctx, &from, seal)?;
        if let Some(file) = changed.iter().find(|file| sealed.iter().any(|s| s == *file)) {
            return Err(away(format!("{} changes {file}, which the seal brought: a copy made wrong changes the product, never the checks", copy.display())));
        }
    }
    let command = match a.command {
        [] => return Err(Fail::usage("give the command after --, or --again with the output of an earlier run")),
        [one] => one.clone(),
        words => gates::quote_words(words),
    };
    let output = runs_dir(&ctx.root, id, "prove", out)?.join("output.txt");
    let ran = gates::run_check(&copy, a.gate, &command, &output, 1, crate::blueprint::CHECK_TIMEOUT, "an hour, the most a proof runs");
    let output = output.canonicalize().unwrap_or(output);
    let clean = changed.is_empty();
    let blob = git::out(&ctx.root, &["hash-object", "--end-of-options", &output.to_string_lossy()]).ok();
    out.journal = Some(json!({"prove": {
        "gate": a.gate, "in": copy, "head": head, "clean": clean, "command": command,
        "exit": ran.exit, "output": output, "output_blob": blob,
    }}));
    Ok(Ran { command, exit: ran.exit, output, clean })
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
        clean: run["clean"] == true,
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
