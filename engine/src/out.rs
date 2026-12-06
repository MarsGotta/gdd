//! What a command says: short plain lines for the agent, and the same facts for a program.

use serde_json::{Map, Value, json};

/// The result of one command: the lines it prints, the facts of its last line and its exit code.
///
/// Exit codes: 0 fine, 1 refused or a gate failed or a cap spent, 2 called wrong or a file missing.
#[derive(Debug, Clone, Default)]
pub struct Out {
    pub lines: Vec<String>,
    pub facts: Map<String, Value>,
    pub code: i32,
    /// Printed after all messages, including the ship's final bookkeeping.
    pub next: Option<crate::state::Next>,
    /// When the command refused, a short code for why, such as `needs-approval`.
    pub refused: Option<String>,
    /// What the journal records beyond the invocation, such as what a launch saw.
    pub journal: Option<Value>,
    /// The step and project state this call tried. Journaled only on a refusal.
    pub attempt: Option<Value>,
    /// Bookkeeping to commit on the main branch once the call is journaled: the message.
    pub commit_log: Option<String>,
    /// What a program reads in one pass, such as the tables of `metrics`: printed alone on
    /// standard output, with the lines and the last line on standard error (decision 213).
    pub data: Option<String>,
}

impl Out {
    pub fn new(command: &str) -> Out {
        let mut facts = Map::new();
        facts.insert("command".into(), json!(command));
        Out {
            facts,
            ..Out::default()
        }
    }

    pub fn say(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    /// A line that asks whoever runs the layer to do or to tell something. Agents cut the output
    /// with `tail`, `head` or `grep`, and lose what was printed above: it is printed last, right
    /// before the next step, and kept in the final JSON as `to_do`.
    pub fn act(&mut self, line: impl Into<String>) {
        let line = line.into();
        let listed = self.facts.entry("to_do").or_insert_with(|| json!([]));
        if let Some(list) = listed.as_array_mut() {
            list.push(json!(line.trim()));
        }
    }

    pub fn fact(&mut self, key: &str, value: impl Into<Value>) {
        self.facts.insert(key.into(), value.into());
    }

    /// The last line, `gdd {json}`.
    pub fn last_line(&self) -> String {
        let mut facts = self.facts.clone();
        facts.insert("exit".into(), json!(self.code));
        if let Some(r) = &self.refused {
            facts.insert("refused".into(), json!(r));
        }
        format!("gdd {}", Value::Object(facts))
    }

    pub fn render_human(&self) -> String {
        let mut s = String::new();
        for l in &self.lines {
            s.push_str(l);
            s.push('\n');
        }
        for asked in self.facts.get("to_do").and_then(Value::as_array).into_iter().flatten() {
            s.push_str(&format!("to do: {}\n", asked.as_str().unwrap_or_default()));
        }
        if let Some(next) = &self.next {
            s.push_str(&format!("next: {}\n", next.say));
            if !next.command.is_empty() {
                s.push_str(&format!("run: {}\n", next.command));
            }
        }
        s
    }

    pub fn render(&self) -> String {
        let mut s = self.render_human();
        s.push_str(&self.last_line());
        s.push('\n');
        s
    }

    /// Turn a failure into what the command prints, keeping the facts gathered so far.
    pub fn with_fail(mut self, fail: Fail) -> Out {
        self.lines.extend(fail.lines);
        self.code = fail.exit;
        if fail.exit == 1 && !fail.reason.is_empty() {
            self.refused = Some(fail.reason.clone());
        }
        self.fact("reason", fail.reason);
        if let Some(w) = fail.what {
            self.fact("what", w);
        }
        // The same words for a program that reads only the last line (decision 213).
        self.fact("why", &*fail.why);
        if let Some(instead) = fail.instead {
            self.fact("instead", &*instead);
        }
        self
    }
}

/// A command that cannot go on: called wrong, a file missing, or refused by the state.
#[derive(Debug, Clone)]
pub struct Fail {
    pub exit: i32,
    /// A short code: `needs-approval`, `cap-spent`, `not-merged`, `out-of-order`, `usage`, `missing`...
    pub reason: String,
    pub lines: Vec<String>,
    /// What is missing, by name: a file, a ref, a commit, a step.
    pub what: Option<String>,
    /// Why it can't go on, and what to do instead: the words of its lines, in the last line too.
    /// Boxed, so that a `Result` carrying a `Fail` stays small.
    pub why: Box<str>,
    pub instead: Option<Box<str>>,
}

impl Fail {
    /// Called wrong: exit 2.
    pub fn usage(why: impl Into<String>) -> Fail {
        let why = why.into();
        Fail {
            exit: 2,
            reason: "usage".into(),
            lines: vec![why.clone()],
            what: None,
            why: why.into(),
            instead: None,
        }
    }

    /// Something that isn't there, named in `what` (a file, a ref, a commit, a step), and why it
    /// matters: exit 2. The printed line always names it.
    pub fn missing(what: impl Into<String>, why: impl Into<String>) -> Fail {
        let what = what.into();
        let why = why.into();
        let line = if why.contains(&what) {
            why
        } else if why.is_empty() {
            format!("{what} is missing")
        } else {
            format!("{what}: {why}")
        };
        Fail {
            exit: 2,
            reason: "missing".into(),
            lines: vec![line.clone()],
            what: Some(what),
            why: line.into(),
            instead: None,
        }
    }

    /// Refused by the state, with why and what to do instead: exit 1.
    pub fn refuse(reason: &str, why: impl Into<String>, instead: impl Into<String>) -> Fail {
        let (why, instead) = (why.into(), instead.into());
        let mut lines = vec![format!("refused: {why}")];
        if !instead.is_empty() {
            lines.push(format!("instead: {instead}"));
        }
        Fail {
            exit: 1,
            reason: reason.into(),
            lines,
            what: None,
            why: why.into(),
            instead: (!instead.is_empty()).then(|| instead.into()),
        }
    }
}

/// A file this command couldn't read or write, named.
pub fn io(path: &std::path::Path, e: std::io::Error) -> Fail {
    if let Some(fail) = crate::project::write_refusal(&e) {
        return fail;
    }
    Fail::missing(
        path.display().to_string(),
        format!("{}: {e}", path.display()),
    )
}

pub type R<T> = Result<T, Fail>;
