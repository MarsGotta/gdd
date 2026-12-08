//! A proof of the checks role, written by the layer from the run itself: in Vivarium the role
//! copied each command, exit and output by hand, and the report was refused four times for what
//! it copied wrong, with the checks already sealed and right. A run already made is read, never
//! made again: one run that fails every scenario test proves each of them.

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
    /// The command, as one word for `sh -c` or as its words.
    pub command: &'a [String],
    /// A run already made: what it printed, in a file, and its exit. It isn't run again.
    pub ran: Option<(&'a Path, i32)>,
}

/// Add a proof of a check to a list, its command, its exit and what it printed taken from the run,
/// never from the role: the layer runs the command in the project's root, the copy it proves, or
/// reads a run already made, such as one an earlier proof saved, so that no check runs twice for
/// its proofs. A run that says otherwise than the proof records nothing. It writes no log and no
/// journal, so a role's worktree stays clean.
pub fn prove(ctx: &Ctx, id: &str, a: &Proving) -> Out {
    run("prove", |out| {
        check_id(id)?;
        let command = match a.command {
            [one] => one.clone(),
            words => gates::quote_words(words),
        };
        let on = match a.on {
            Some(commit) if commit != "wrong" => Some(
                git::out(&ctx.root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{commit}^{{commit}}")])
                    .map_err(|_| Fail::usage(format!("--on takes wrong or a commit git knows here, and {commit:?} is neither")))?,
            ),
            on => on.map(str::to_owned),
        };
        let mut proofs = if a.to.exists() { super::reports::json_file(&a.to.to_string_lossy())? } else { vec![] };
        let read = |file: &Path| std::fs::read(file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let (output, exit, shown) = match a.ran {
            Some((file, exit)) => {
                let text = read(file).map_err(|e| crate::out::io(file, e))?;
                (file.to_path_buf(), Some(exit), gates::tail(&text, 10))
            }
            None => {
                let output = runs_dir(&ctx.root, id, "prove", out)?.join("output.txt");
                let ran = gates::run_check(&ctx.root, a.gate, &command, &output, 10, crate::blueprint::CHECK_TIMEOUT, "an hour, the most a proof runs");
                (output, ran.exit, ran.tail)
            }
        };
        let text = read(&output).unwrap_or_default();
        let not_proved = |why: String| {
            let mut fail = Fail::refuse(
                "not-proved",
                why,
                format!("nothing was recorded: correct the check or the command and prove it again. Its whole output is in {}", output.display()),
            );
            fail.lines.insert(1, format!("it printed, at the end:\n{shown}"));
            fail
        };
        match (a.check, exit) {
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
        proof.insert("command".into(), json!(command));
        proof.insert("exit".into(), json!(exit));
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
            "its whole output is in {}: another proof from this same run takes --output {} --exit {} instead of running it again",
            output.display(), gates::quote(&output.to_string_lossy()), proof["exit"]
        ));
        out.say(format!("name the list in your gdd-report block: proofs: {}", file.display()));
        out.fact("proof", proof);
        out.fact("proofs", file.display().to_string());
        out.fact("output", output.display().to_string());
        Ok(())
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
