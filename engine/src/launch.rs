//! Launching a role: the command and the prompt it gets, running it with its standard input closed,
//! seeing that it started, and reading its last message and the tokens its environment reports.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Split a command line as `sh` would split plain words and quotes, without running a shell.
/// A launch without its redirection of standard input from `/dev/null`, which 0.10.1 told people
/// to write: the layer closes standard input itself, and a shell redirection is no argument.
pub fn without_stdin(launch: &str) -> String {
    let mut s = launch.to_string();
    for pat in ["0< /dev/null", "0</dev/null", "< /dev/null", "</dev/null"] {
        while let Some(i) = s.find(pat) {
            s.replace_range(i..i + pat.len(), " ");
        }
    }
    s
}

pub fn split(line: &str) -> Result<Vec<String>, String> {
    split_words(&without_stdin(line), false)
}

/// Read literal words in a gate command, including across shell operators.
pub(crate) fn shell_words(line: &str) -> Result<Vec<String>, String> {
    split_words(line, true)
}

fn split_words(line: &str, shell: bool) -> Result<Vec<String>, String> {
    let mut words = vec![];
    let mut cur = String::new();
    let mut has = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                has = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(x) => cur.push(x),
                        None => return Err("an unclosed single quote".into()),
                    }
                }
            }
            '"' => {
                has = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(x) if "\"\\$`".contains(x) => cur.push(x),
                            Some(x) => {
                                cur.push('\\');
                                cur.push(x)
                            }
                            None => return Err("a backslash at the end".into()),
                        },
                        Some(x) => cur.push(x),
                        None => return Err("an unclosed double quote".into()),
                    }
                }
            }
            '\\' => match chars.next() {
                Some(x) => {
                    has = true;
                    cur.push(x)
                }
                None => return Err("a backslash at the end".into()),
            },
            '#' if shell && !has => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() || shell && ";&|<>()".contains(c) => {
                if has {
                    words.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            ';' | '|' | '&' | '>' | '<' if !has || cur.is_empty() => {
                // `<model>` and `<prompt>` are placeholders, not redirections.
                if c == '<' {
                    if chars.peek().is_some_and(|x| x.is_whitespace()) {
                        return Err(
                            "a `<` redirection needs a shell: a launch is one command".into()
                        );
                    }
                    let mut ph = String::from("<");
                    for x in chars.by_ref() {
                        ph.push(x);
                        if x == '>' {
                            break;
                        }
                    }
                    cur.push_str(&ph);
                    has = true;
                } else {
                    return Err(format!("{c:?} needs a shell: a launch is one command"));
                }
            }
            c => {
                has = true;
                cur.push(c)
            }
        }
    }
    if has {
        words.push(cur);
    }
    Ok(words)
}

/// Whether a `launch` of the blueprint is a command the layer can run: one command whose words
/// name the model with `<model>`. Prose such as "the Agent tool, with its model field" is not.
pub fn is_command(launch: &str) -> bool {
    launch.contains("<model>") && split(launch).is_ok_and(|w| !w.is_empty() && !w[0].contains(' '))
}

/// The longest prompt the layer passes as an argument: Linux takes no argument over 128 KiB, and
/// macOS takes 1 MiB for all of them and the environment together.
pub const LONGEST_ARGUMENT: usize = 100_000;

/// The words of a launch, with `<model>`, `<prompt>` and `<prompt file>` put in, and whether the
/// prompt goes on standard input. Without a `<prompt>` or `<prompt file>`, the prompt goes last.
/// One longer than an argument can be goes on standard input instead, from its file, where
/// `claude -p`, `codex exec` and `opencode run` take a prompt they get no argument for: the word
/// that would have held it is left out, which it can't be from inside a longer word.
pub fn argv(
    template: &str,
    model: &str,
    prompt: &str,
    prompt_file: &str,
) -> Result<(Vec<String>, bool), String> {
    let words = split(template)?;
    if words.is_empty() {
        return Err("the launch is empty".into());
    }
    let long = prompt.len() > LONGEST_ARGUMENT;
    let mut out = vec![];
    let mut placed = false;
    let mut stdin = false;
    for w in words {
        if w.contains("<prompt>") || w.contains("<prompt file>") {
            placed = true;
        }
        if long && w.contains("<prompt>") {
            if w != "<prompt>" {
                return Err(format!(
                    "the prompt is {} bytes, longer than a command line takes, and the launch puts it inside the word {w:?}: write <prompt> as a word of its own, and the layer gives the prompt on standard input, or use <prompt file>",
                    prompt.len()
                ));
            }
            stdin = true;
            continue;
        }
        out.push(
            w.replace("<model>", model)
                .replace("<prompt file>", prompt_file)
                .replace("<prompt>", prompt),
        );
    }
    if !placed && !long {
        out.push(prompt.to_string());
    }
    Ok((out, stdin || !placed && long))
}

/// Prepare writes the settings into the plan. Look for its switches on direct launches and
/// warn about older commands without changing their arguments (decision 379).
pub(crate) fn config_warning(argv: &[String]) -> Option<String> {
    let (program, args) = argv.get(through_env(argv).1..)?.split_first()?;
    let adapter = Adapter::of_program(program);
    let args = &args[..args.iter().position(|word| word == "--").unwrap_or(args.len())];
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let values = |flags: &'static [&str]| {
        args.iter().enumerate().filter_map(move |(i, arg)| {
            let (name, value) = arg.split_once('=')
                .map_or((arg.as_str(), None), |(name, value)| (name, Some(value)));
            flags.contains(&name).then_some(())?;
            value.or_else(|| args.get(i + 1).map(String::as_str))
        })
    };
    let mut missing = vec![];
    match adapter {
        Adapter::Claude => {
            if values(&["--setting-sources"]).next_back() != Some("") {
                missing.push("--setting-sources=");
            }
            if !has("--strict-mcp-config") {
                missing.push("--strict-mcp-config");
            }
            if !values(&["--plugin-dir"]).any(|path| !path.is_empty() && !path.starts_with("--")) {
                missing.push("--plugin-dir <GDD plugin directory>");
            }
        }
        Adapter::Codex => {
            if !has("--ignore-user-config") {
                missing.push("--ignore-user-config");
            }
            let config = |key: &str| {
                values(&["-c", "--config"]).filter_map(|arg| {
                    let (name, value) = arg.split_once('=')?;
                    (name.trim() == key).then_some(value.trim())
                }).next_back()
            };
            for (feature, switch) in [
                ("hooks", "--disable hooks"),
                ("apps", "--disable apps"),
                ("remote_plugin", "--disable remote_plugin"),
            ] {
                let name = format!("features.{feature}");
                let setting = config(&name);
                if values(&["--enable"]).any(|v| v == feature)
                    || !(values(&["--disable"]).any(|v| v == feature) || setting == Some("false"))
                {
                    missing.push(switch);
                }
            }
            // Codex splits dotted override paths literally. The quoted plugin ID belongs in
            // the TOML value, where it is parsed as a key.
            if !config("plugins").is_some_and(|table| {
                table.replace([' ', '\t'], "").contains(r#""gdd@gdd"={enabled=true}"#)
            }) {
                missing.push(r#"-c 'plugins={"gdd@gdd"={enabled=true}}'"#);
            }
        }
        _ => return None,
    }
    (!missing.is_empty()).then(|| {
        format!(
            "this {} launch may load personal configuration or miss GDD's skills. Check {} in the plan with gdd-prepare's references/levels.md",
            adapter.name(), missing.join(", ")
        )
    })
}

/// How many seconds until a tool's usage limit lifts, from the line it reported, with a margin:
/// an epoch after `|`, as Claude writes it; a span, "try again in 2h 13m"; or a clock time, "try
/// again at 17:00", "resets 3:30pm", the next one in local time, `offset` seconds east of UTC.
/// None when the line names no time (decision 375).
pub fn limit_lifts_in(line: &str, now: i64, offset: i64) -> Option<i64> {
    let lower = line.to_ascii_lowercase();
    let after = |marks: &[&str]| marks.iter().find_map(|m| lower.split_once(m).map(|(_, rest)| rest.trim().to_owned()));
    if let Some(epoch) = lower.rsplit_once('|').and_then(|(_, t)| t.trim().parse::<i64>().ok()).filter(|t| *t > 1_000_000_000) {
        return Some((epoch - now).max(0) + 30);
    }
    if let Some(span) = after(&["try again in ", "retry in ", "resets in ", "available in "]) {
        // Pairs of a number and its unit, "2h 13m", "1h30m" or "45 minutes", up to the first word
        // that is neither; milliseconds count as nothing.
        let (mut seconds, mut number, mut unit) = (0i64, None::<i64>, String::new());
        let mut add = |number: &mut Option<i64>, unit: &mut String| -> bool {
            let scale = match unit.as_str() {
                "" => return true,
                u if u.starts_with("ms") || u.starts_with("milli") => 0,
                u if u.starts_with('h') => 3600,
                u if u.starts_with('m') => 60,
                u if u.starts_with('s') => 1,
                _ => return false,
            };
            seconds = seconds.saturating_add(number.take().unwrap_or(0).saturating_mul(scale));
            unit.clear();
            true
        };
        for c in span.chars().chain([' ']) {
            if c.is_ascii_digit() {
                if !unit.is_empty() && !add(&mut number, &mut unit) {
                    break;
                }
                number = Some(number.unwrap_or(0).saturating_mul(10).saturating_add(i64::from(c as u8 - b'0')));
            } else if c.is_ascii_alphabetic() {
                if number.is_none() {
                    break;
                }
                unit.push(c);
            } else if !unit.is_empty() && !add(&mut number, &mut unit) {
                break;
            }
        }
        return (seconds > 0).then_some(seconds + 5);
    }
    let clock = after(&["try again at ", "resets at ", "reset at ", "resets ", "available at "])?;
    let word: String = clock.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == ':').collect();
    let rest = clock[word.len()..].trim_start();
    let (time, meridiem) = match word.strip_suffix("am").or_else(|| word.strip_suffix("pm")) {
        Some(time) => (time.to_owned(), Some(word.ends_with("pm"))),
        None if rest.starts_with("am") || rest.starts_with("pm") => (word.clone(), Some(rest.starts_with("pm"))),
        None => (word.clone(), None),
    };
    let (h, m) = time.split_once(':').map_or((time.as_str(), "0"), |(h, m)| (h, m));
    let (mut h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    if let Some(pm) = meridiem {
        h = h % 12 + if pm { 12 } else { 0 };
    }
    if !(0..24).contains(&h) || !(0..60).contains(&m) {
        return None;
    }
    let local = now + offset;
    let today = local - local.rem_euclid(86_400) + h * 3600 + m * 60;
    let at = if today > local { today } else { today + 86_400 };
    Some(at - local + 60)
}

/// The local time's offset east of UTC, in seconds, as `date` gives it; 0 where it can't.
pub fn local_offset() -> i64 {
    let out = std::process::Command::new("date").arg("+%z").output().ok();
    let z = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    let (sign, digits) = match z.as_bytes().first() {
        Some(b'-') => (-1, &z[1..]),
        Some(b'+') => (1, &z[1..]),
        _ => return 0,
    };
    match (digits.get(..2).and_then(|h| h.parse::<i64>().ok()), digits.get(2..4).and_then(|m| m.parse::<i64>().ok())) {
        (Some(h), Some(m)) => sign * (h * 3600 + m * 60),
        _ => 0,
    }
}

/// The program a command runs: the first word, or past `env`, its options and its `NAME=value`
/// settings, the word after them.
pub fn program(words: &[String]) -> &str {
    words.get(through_env(words).1).map_or("", String::as_str)
}

/// For a command run through `env`: the `NAME=value` settings it gives the program, and where the
/// program's words start. An option that takes a value skips it; `-S` hides the program inside a
/// string, so the command reads as no program the layer knows.
fn through_env(words: &[String]) -> (Vec<(&str, &str)>, usize) {
    if !words.first().is_some_and(|first| Path::new(first).file_name().is_some_and(|name| name == "env")) {
        return (vec![], 0);
    }
    let (mut settings, mut at) = (vec![], 1);
    while let Some(word) = words.get(at).map(String::as_str) {
        match word {
            "--" => return (settings, at + 1),
            _ if word.starts_with("-S") || word.starts_with("--split-string") => return (settings, words.len()),
            "-u" | "-C" | "-P" | "--unset" | "--chdir" => at += 2,
            _ if word.starts_with('-') => at += 1,
            _ => match word.split_once('=') {
                Some(pair) => {
                    settings.push(pair);
                    at += 1;
                }
                None => break,
            },
        }
    }
    (settings, at)
}

/// The sandbox a Codex command runs its role in: `danger-full-access` for no sandbox, also for a
/// profile, which the layer can't read and trusts; the mode it names; or with none, the user's Codex
/// configuration's (decision 372).
pub fn codex_sandbox(words: &[String]) -> Option<String> {
    // Codex reads the environment `env` gives it: its settings, and the layer's own unless cleared.
    let (settings, at) = through_env(words);
    let cleared = words[..at.min(words.len())].iter().any(|word| matches!(word.as_str(), "-i" | "--ignore-environment" | "-"));
    let var = |name: &str| settings.iter().rev().find(|(key, _)| *key == name).map(|(_, value)| std::ffi::OsString::from(value))
        .or_else(|| (!cleared).then(|| std::env::var_os(name)).flatten());
    let words = &words[at.min(words.len())..];
    let mode = |setting: &str| {
        let setting = setting.split('#').next().unwrap_or_default().replace([' ', '\t'], "");
        setting.strip_prefix("sandbox_mode=").map(|v| v.trim_matches(['"', '\'']).to_owned())
    };
    let (mut said, mut own_config) = (None, true);
    let mut words = words.iter().map(String::as_str);
    while let Some(word) = words.next() {
        match word {
            "--dangerously-bypass-approvals-and-sandbox" => return Some("danger-full-access".into()),
            "--ignore-user-config" => own_config = false,
            // A profile can set the sandbox, and the layer doesn't read profiles: trust it.
            "-p" | "--profile" => return Some("danger-full-access".into()),
            "--full-auto" => said = Some("workspace-write".to_owned()),
            "-s" | "--sandbox" => said = words.next().map(str::to_owned),
            "-c" | "--config" => said = words.next().and_then(mode).or(said),
            _ => {
                said = word.strip_prefix("--sandbox=").map(str::to_owned)
                    .or_else(|| word.strip_prefix("--config=").and_then(mode))
                    .or(said);
            }
        }
    }
    let configured = || {
        let home = var("CODEX_HOME").map(std::path::PathBuf::from)
            .or_else(|| var("HOME").map(|h| std::path::Path::new(&h).join(".codex")))?;
        let text = std::fs::read_to_string(home.join("config.toml")).ok()?;
        text.lines().take_while(|line| !line.trim_start().starts_with('['))
            .find_map(mode)
    };
    said.or_else(|| own_config.then(configured).flatten())
}

/// The words that resume a session instead of starting one: the launch as it is, its model, sandbox
/// and every other setting kept, with Codex's `resume <id>`, Claude's `--resume=<id>` or opencode's
/// `--session <id>` just before the prompt. Another program has no resume the layer knows (decision 208).
pub fn resumed(adapter: Adapter, mut words: Vec<String>, prompt: &str, session: &str) -> Option<Vec<String>> {
    let resume = match adapter {
        Adapter::Codex => vec!["resume".to_string(), session.to_string()],
        Adapter::Claude => vec![format!("--resume={session}")],
        Adapter::Opencode => vec!["--session".to_string(), session.to_string()],
        Adapter::Plain => return None,
    };
    let at = words.iter().rposition(|w| w == prompt)?;
    words.splice(at..at, resume);
    Some(words)
}

/// How a launched program reports its last message and its tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Adapter {
    /// `claude -p --output-format stream-json` (or `json`): a `result` event with `modelUsage`.
    Claude,
    /// `codex exec --json`: `item.completed` agent messages and `turn.completed` usage.
    Codex,
    /// `opencode run --format json`: `text` parts by message and `step_finish` tokens for each step.
    Opencode,
    /// Anything else: its whole output is its last message, and it reports no tokens.
    Plain,
}

impl Adapter {
    /// The tool a command runs, past `env` and its settings: Vivarium's plan launched
    /// `env OPENCODE_CONFIG_DIR=... opencode run ...`, and reading `env` as the program left
    /// opencode's output unread (decision 390).
    pub fn of_command(words: &[String]) -> Adapter {
        Adapter::of_program(program(words))
    }

    pub fn of_program(program: &str) -> Adapter {
        let base = Path::new(program)
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();
        match base.as_str() {
            "claude" => Adapter::Claude,
            "codex" => Adapter::Codex,
            "opencode" => Adapter::Opencode,
            _ => Adapter::Plain,
        }
    }

    pub fn by_name(name: &str) -> Option<Adapter> {
        match name {
            "claude" => Some(Adapter::Claude),
            "codex" => Some(Adapter::Codex),
            "opencode" => Some(Adapter::Opencode),
            "plain" => Some(Adapter::Plain),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Adapter::Claude => "claude",
            Adapter::Codex => "codex",
            Adapter::Opencode => "opencode",
            Adapter::Plain => "plain",
        }
    }
}

/// Tokens of one model, as an environment reported them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Usage {
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
}

impl Usage {
    /// What the layer writes as a step's `tokens`: fresh input, cache writes and output, without the
    /// cache reads, which a long session repeats on every turn.
    pub fn counted(&self) -> i64 {
        self.input + self.cache_write + self.output
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Said {
    /// The role's last message, or its whole output when the environment frames none.
    pub text: String,
    /// Tokens by model; empty when the environment reported none.
    pub usage: BTreeMap<String, Usage>,
    /// All measured input, including cached input. A missing count is distinct from zero.
    pub tokens_read: Option<u64>,
    pub error: Option<String>,
    /// The session named by the environment, for returning work to this role.
    pub session_id: Option<String>,
    /// The cumulative reading to save for the next round in this thread.
    pub codex_thread: Option<Value>,
}

impl Said {
    pub fn tokens(&self) -> Option<i64> {
        (!self.usage.is_empty()).then(|| self.usage.values().map(Usage::counted).sum())
    }

    pub fn usage_json(&self) -> Value {
        let mut usage = json!({});
        for (model, u) in &self.usage {
            usage[model] = json!({
                "input": u.input, "output": u.output, "cache_read": u.cache_read, "cache_write": u.cache_write
            });
        }
        usage
    }
}

fn int(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

/// Only an identifier can go into a resume command: a letter or digit first, then letters, digits,
/// `-` and `_`, 128 at most, so that it never reads as a flag. A session read back from the log or
/// the journal, which anyone who commits can write, is held to it too (decision 208).
pub fn valid_session(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn session_id(value: &Value) -> Option<String> {
    value.as_str().filter(|id| valid_session(id)).map(str::to_owned)
}

/// Read a launched role's output with the adapter of its program.
pub fn read_output(adapter: Adapter, raw: &str, model: &str) -> Said {
    read_round(adapter, raw, model, std::iter::empty())
}

/// Read diagnostics from the tool's two streams. In a JSON stream the messages and command
/// output of a working role are separate from the tool's errors.
fn diagnostic_lines<'a>(stdout: &'a str, stderr: &'a str) -> impl Iterator<Item = String> + 'a {
    stderr.lines().chain(stdout.lines()).flat_map(|line| {
        let Ok(ev) = serde_json::from_str::<Value>(line) else {
            return vec![line.to_string()];
        };
        let error = &ev["error"];
        match ev["type"].as_str() {
            Some("turn.failed" | "error") | None if !error.is_null() || ev["message"].is_string() => [
                ev["message"].as_str(),
                error["message"].as_str(),
                error.pointer("/data/message").and_then(Value::as_str),
                error.as_str(),
                error["code"].as_str(),
            ]
            .into_iter()
            .flatten()
            .map(str::to_owned)
            .collect(),
            Some("result") if ev["is_error"] == true
                || ev["subtype"].as_str().is_some_and(|s| s.starts_with("error")) => ev["result"]
                .as_str()
                .into_iter()
                .chain(ev["errors"].as_array().into_iter().flatten().filter_map(Value::as_str))
                .map(str::to_owned)
                .collect(),
            Some("assistant") if error.is_string() => [
                ev.pointer("/message/content/0/text").and_then(Value::as_str),
                error.as_str(),
            ]
            .into_iter()
            .flatten()
            .map(str::to_owned)
            .collect(),
            _ => vec![],
        }
    })
}

pub(crate) fn limit_line(stdout: &str, stderr: &str) -> Option<String> {
    diagnostic_lines(stdout, stderr).find_map(|message| {
        message.lines().map(str::trim).find(|line| {
            let line = line.to_ascii_lowercase().replace(['_', '-'], " ");
            let limit = ["usage limit", "rate limit", "quota"]
                .iter()
                .any(|word| line.contains(word));
            matches!(line.as_str(), "rate limit" | "usage limit")
                || line.contains("you've hit your limit")
                || line.contains("429 too many requests")
                || (limit && ["hit", "reach", "exceed", "insufficient", "exhaust", "too many", "limit error"]
                    .iter()
                    .any(|word| line.contains(word)))
        }).map(str::to_owned)
    })
}

pub(crate) fn resume_error(stdout: &str, stderr: &str) -> Option<String> {
    diagnostic_lines(stdout, stderr).find_map(|message| {
        message.lines().map(str::trim).find(|line| {
            let line = line.to_ascii_lowercase();
            ["session", "thread", "conversation", "rollout", "resume"]
                .iter()
                .any(|word| line.contains(word))
                && ["not found", "no session", "no saved session", "no thread", "no conversation", "no rollout", "failed to", "cannot", "could not", "unable to", "invalid", "unknown", "does not exist", "unexpected argument", "no such"]
                    .iter()
                    .any(|word| line.contains(word))
        }).map(str::to_owned)
    })
}

/// A returned role has a previous step, even when it has no recorded Codex counters.
pub(crate) fn read_round<'a>(
    adapter: Adapter,
    raw: &str,
    model: &str,
    mut previous: impl Iterator<Item = &'a Value>,
) -> Said {
    let mut said = Said::default();
    let events: Vec<Value> = raw
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .filter(|v| v.is_object())
        .collect();
    match adapter {
        Adapter::Claude => {
            let mut text: Option<String> = None;
            let mut last_assistant = None;
            for ev in &events {
                // Every event of the stream names its session: a role stopped before its result
                // can still be resumed (decision 369).
                if said.session_id.is_none() {
                    said.session_id = session_id(&ev["session_id"]);
                }
                match ev.get("type").and_then(Value::as_str) {
                    Some("assistant")
                        if ev.get("parent_tool_use_id").is_none_or(Value::is_null) =>
                    {
                        if let Some(Value::Array(blocks)) = ev.pointer("/message/content") {
                            for b in blocks {
                                if b.get("type").and_then(Value::as_str) == Some("text")
                                    && let Some(t) = b.get("text").and_then(Value::as_str)
                                    && !t.trim().is_empty()
                                {
                                    last_assistant = Some(t.to_string());
                                }
                            }
                        }
                    }
                    Some("result") => {
                        said.session_id = session_id(&ev["session_id"]);
                        text = ev.get("result").and_then(Value::as_str).map(str::to_string);
                        said.usage.clear();
                        let mut total = Some(0u64);
                        for (m, u) in ev["modelUsage"].as_object().into_iter().flatten() {
                            let fresh = u["inputTokens"].as_u64();
                            let read = int(u, "cacheReadInputTokens");
                            let written = int(u, "cacheCreationInputTokens");
                            total = total.and_then(|n| {
                                n.checked_add(fresh?)?
                                    .checked_add(read as u64)?
                                    .checked_add(written as u64)
                            });
                            said.usage.insert(
                                m.clone(),
                                Usage {
                                    input: fresh.and_then(|n| n.try_into().ok()).unwrap_or(0),
                                    output: int(u, "outputTokens"),
                                    cache_read: read,
                                    cache_write: written,
                                },
                            );
                        }
                        said.tokens_read = total.filter(|_| !said.usage.is_empty()).or_else(|| {
                            let u = &ev["usage"];
                            u["input_tokens"]
                                .as_u64()?
                                .checked_add(u["cache_read_input_tokens"].as_u64().unwrap_or(0))?
                                .checked_add(u["cache_creation_input_tokens"].as_u64().unwrap_or(0))
                        });
                        if ev.get("is_error") == Some(&Value::Bool(true)) {
                            said.error = Some(text.clone().unwrap_or_else(|| "error".into()));
                        }
                    }
                    _ => {}
                }
            }
            said.text = text.or(last_assistant).unwrap_or_else(|| raw.to_string());
        }
        Adapter::Codex => {
            let mut text = None;
            let mut usage = &Value::Null;
            for ev in &events {
                match ev.get("type").and_then(Value::as_str) {
                    Some("thread.started") => said.session_id = session_id(&ev["thread_id"]),
                    Some("turn.completed") => usage = &ev["usage"],
                    Some("turn.failed") => {
                        said.error =
                            Some(ev.get("error").map(|e| e.to_string()).unwrap_or_default())
                    }
                    Some("item.completed") if ev["item"]["type"] == "agent_message" => {
                        text = ev["item"]["text"].as_str().or(text);
                    }
                    _ => {}
                }
            }
            // Codex's last turn reports the totals for the whole thread, including cached input.
            let thread = json!({
                "id": said.session_id,
                "input": usage["input_tokens"].as_u64(),
                "cached": usage["cached_input_tokens"].as_u64(),
                "output": usage["output_tokens"].as_u64(),
            });
            // An unmeasured role step could have used this thread. Stop there rather than
            // charging its tokens again. A thread with no earlier step starts at zero.
            let baseline = previous.find(|p| {
                said.session_id.is_none() || !p["id"].is_string() || p["id"] == thread["id"]
            });
            let delta = |key: &str| {
                let now = thread[key].as_u64()?;
                let before = match baseline {
                    None => 0,
                    Some(p) if said.session_id.is_some() && p["id"] == thread["id"] => {
                        p[key].as_u64()?
                    }
                    _ => return None,
                };
                i64::try_from(now.checked_sub(before)?).ok()
            };
            let input = delta("input");
            said.tokens_read = input.map(|n| n as u64);
            if let (Some(input), Some(cache_read), Some(output)) =
                (input, delta("cached"), delta("output"))
                && input >= cache_read
            {
                said.usage.insert(
                    model.to_owned(),
                    Usage {
                        input: input - cache_read,
                        output,
                        cache_read,
                        cache_write: 0,
                    },
                );
            }
            said.codex_thread = said.session_id.as_ref().map(|_| thread);
            said.text = text.unwrap_or(raw).to_owned();
        }
        Adapter::Opencode => {
            // Each step reports its own tokens, so they add up. The last message is the text of the
            // last message that has any.
            let mut texts: Vec<(String, String)> = vec![];
            for ev in &events {
                let part = &ev["part"];
                said.session_id = session_id(&ev["sessionID"]).or(said.session_id.take());
                match ev.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        let message = part["messageID"].as_str().unwrap_or_default().to_owned();
                        let text = part["text"].as_str().unwrap_or_default();
                        match texts.last_mut() {
                            Some((id, all)) if *id == message => all.push_str(text),
                            _ => texts.push((message, text.to_owned())),
                        }
                    }
                    Some("step_finish") => {
                        let t = &part["tokens"];
                        let u = said.usage.entry(model.to_owned()).or_default();
                        u.input += int(t, "input");
                        u.output += int(t, "output") + int(t, "reasoning");
                        u.cache_read += t.pointer("/cache/read").and_then(Value::as_i64).unwrap_or(0);
                        u.cache_write += t.pointer("/cache/write").and_then(Value::as_i64).unwrap_or(0);
                    }
                    Some("error") => said.error = Some(ev["error"].to_string()),
                    _ => {}
                }
            }
            said.tokens_read = said
                .usage
                .values()
                .map(|u| (u.input + u.cache_read + u.cache_write) as u64)
                .reduce(|a, b| a + b);
            said.text = texts
                .into_iter()
                .rev()
                .find(|(_, t)| !t.trim().is_empty())
                .map_or_else(|| raw.to_string(), |(_, t)| t);
        }
        Adapter::Plain => said.text = raw.to_string(),
    }
    said
}

/// What the layer saw of a launched process.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Seen {
    /// Whether it wrote anything, to either stream.
    pub started: bool,
    pub first_output: Option<f64>,
    pub seconds: f64,
    pub timed_out: bool,
    pub exit: Option<i32>,
}

impl Seen {
    /// How a launch that gave no answer ended, in words: its timeout or its exit, whether it wrote
    /// anything, and the last line of its errors, where "exit None, timed out false" said nothing.
    pub fn ending(&self, errors: &str) -> String {
        let mut why = match (self.timed_out, self.exit) {
            (true, _) => format!("it ran past its timeout and was stopped after {} s", self.seconds),
            (false, Some(code)) => format!("it exited with code {code}"),
            (false, None) => "it was ended by a signal".to_string(),
        };
        if !self.started {
            why.push_str(" and wrote nothing");
        }
        if let Some(last) = errors.lines().map(str::trim).rfind(|line| !line.is_empty()) {
            let last: String = last.chars().take(300).collect();
            why.push_str(&format!("; the last line of its errors: {last}"));
        }
        why
    }
}

/// Stop a process started in a group of its own, and everything it started: first asked to
/// end, then killed.
pub(crate) fn kill_group(pid: u32) {
    let sent = Command::new("kill")
        .args(["-TERM", "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !sent.is_ok_and(|status| status.success()) {
        return;
    }
    std::thread::sleep(Duration::from_millis(300));
    let _ = Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Run a role's command in `cwd`, standard input closed or reading `stdin`, its standard output to
/// `out` and its standard error to `err`: what a role answers is what it writes to its output, and
/// an environment that frames no events puts its progress in the other. It runs in a session of
/// its own, with no terminal, so it can't sit waiting for a keyboard, and it is stopped only past
/// `timeout`: one that writes only at its end is as alive as one that writes as it goes.
pub fn run(
    argv: &[String],
    cwd: &Path,
    out: &Path,
    err: &Path,
    stdin: Option<&Path>,
    timeout: Duration,
) -> Result<Seen, String> {
    run_in(argv, cwd, out, err, stdin, timeout, (Some("role"), &[]))
}

/// Use the same launch transport with each subprocess's process guard.
pub(crate) fn run_in(
    argv: &[String],
    cwd: &Path,
    out: &Path,
    err: &Path,
    stdin: Option<&Path>,
    timeout: Duration,
    (automation, env): (Option<&str>, &[(String, String)]),
) -> Result<Seen, String> {
    if argv.is_empty() {
        return Err("an empty command".into());
    }
    let new = |p: &Path| crate::runs::create_new(p).map_err(|e| format!("{}: {e}", p.display()));
    let file = new(out)?;
    let errors = new(err)?;
    let input = match stdin {
        Some(p) => std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?.into(),
        None => Stdio::null(),
    };
    let mut c = Command::new(&argv[0]);
    // The plan's env reaches the roles and judgments it launches too, as it reaches the gates
    // (decisions 363 and 378): a shared build folder, a pinned toolchain.
    c.envs(env.iter().map(|(name, value)| (name, value)));
    c.args(&argv[1..])
        .current_dir(cwd)
        .stdin(input)
        .stdout(file)
        .stderr(errors);
    if let Some(mode) = automation {
        c.env(crate::commands::AUTOMATION, mode)
            .env(crate::journal::ROLE_ORIGIN, mode);
    }
    // A session of its own is a group of its own too, which `kill_group` stops whole, and it has no
    // terminal: a program that asks for a keyboard fails at once instead of waiting (decision 52).
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
        unsafe {
            c.pre_exec(|| match libc::setsid() {
                -1 => Err(std::io::Error::last_os_error()),
                _ => Ok(()),
            });
        }
    }
    let started_at = std::time::Instant::now();
    let mut child = c.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::ArgumentListTooLong => format!(
            "{} could not start: its command line and environment are longer than the system takes ({e})",
            argv[0]
        ),
        _ => format!("{} could not start: {e}", argv[0]),
    })?;
    let pid = child.id();
    let mut seen = Seen::default();
    let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let wrote = || size(out) + size(err) > 0;
    // A role is stopped when the layer is told to stop, as a check is: a tool that ends `gdd`
    // leaves no role behind. The signal is held while the role runs, and taken once it is gone.
    crate::gates::stop::hold();
    loop {
        let elapsed = started_at.elapsed();
        if crate::gates::stop::told() {
            kill_group(pid);
            let _ = child.wait();
            break;
        }
        if seen.first_output.is_none() && wrote() {
            seen.first_output = Some(elapsed.as_secs_f64());
            seen.started = true;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                // The command can exit while one of its children still has work scheduled.
                // Keep the automation lock until its process group is gone.
                kill_group(pid);
                if seen.first_output.is_none() && wrote() {
                    seen.first_output = Some(elapsed.as_secs_f64());
                    seen.started = true;
                }
                seen.exit = status.code();
                break;
            }
            Ok(None) => {}
            Err(e) => {
                kill_group(pid);
                let _ = child.wait();
                crate::gates::stop::release();
                return Err(e.to_string());
            }
        }
        if elapsed >= timeout {
            seen.timed_out = true;
            kill_group(pid);
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    crate::gates::stop::release();
    seen.seconds = (started_at.elapsed().as_secs_f64() * 100.0).round() / 100.0;
    if let Some(f) = seen.first_output {
        seen.first_output = Some((f * 100.0).round() / 100.0);
    }
    Ok(seen)
}

/// The skill of a role, named both ways: as the environment has it installed, and as a plugin
/// gives it.
pub fn skill_ref(role: &str) -> String {
    let skill = if role == "reading" {
        "gdd-review".to_string()
    } else {
        format!("gdd-{role}")
    };
    format!("the `{skill}` skill (`gdd:{skill}` when it comes from a plugin)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_a_shell() {
        assert_eq!(
            split("codex exec -m <model> -c 'a b' \"c \\\"d\\\"\" <prompt>").unwrap(),
            vec![
                "codex", "exec", "-m", "<model>", "-c", "a b", "c \"d\"", "<prompt>"
            ]
        );
        assert!(split("a | b").is_err());
        assert_eq!(
            split("codex exec -m <model> <prompt> < /dev/null").unwrap(),
            vec!["codex", "exec", "-m", "<model>", "<prompt>"]
        );
        assert_eq!(
            split("run -m <model> </dev/null").unwrap(),
            vec!["run", "-m", "<model>"]
        );
        assert!(is_command("run -m <model> < /dev/null"));
        assert!(split("run < input.txt").is_err());
        assert!(is_command("claude -p --model <model>"));
        assert!(!is_command("the Agent tool, with its model field"));
        assert_eq!(
            argv("sh run.sh --model <model>", "m1", "do it", "/tmp/p").unwrap().0,
            vec!["sh", "run.sh", "--model", "m1", "do it"]
        );
        assert_eq!(
            argv("tool --file <prompt file> -m <model>", "m1", "x", "/tmp/p").unwrap().0,
            vec!["tool", "--file", "/tmp/p", "-m", "m1"]
        );
    }

    #[test]
    fn reads_a_claude_stream() {
        let raw = r#"{"type":"system","subtype":"init"}
{"type":"assistant","message":{"content":[{"type":"text","text":"working"}]}}
{"type":"result","result":"pass\nCOLOR: green\n```gdd-report\nskill: gdd-review 0.10.1\nresult: pass\ncaught: none\n```","session_id":"s1","modelUsage":{"model-a":{"inputTokens":10,"outputTokens":5,"cacheReadInputTokens":1000,"cacheCreationInputTokens":20}}}
"#;
        let s = read_output(Adapter::Claude, raw, "model-a");
        assert!(s.text.starts_with("pass"));
        assert_eq!(s.session_id.as_deref(), Some("s1"));
        assert_eq!(s.tokens(), Some(35));
        assert_eq!(s.usage["model-a"].cache_read, 1000);
    }

    /// A command run through `env` is read as the program after it (decision 390).
    #[test]
    fn a_command_through_env_is_read_as_its_program() {
        let words = |command: &str| command.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(Adapter::of_command(&words("env OPENCODE_CONFIG_DIR=/x A=1 opencode run --format json -m m")), Adapter::Opencode);
        assert_eq!(Adapter::of_command(&words("/usr/bin/env -i CODEX_HOME=/y codex exec -m m")), Adapter::Codex);
        assert_eq!(Adapter::of_command(&words("claude -p --model m")), Adapter::Claude);
        assert_eq!(Adapter::of_command(&words("sh role.sh")), Adapter::Plain);
        assert_eq!(Adapter::of_command(&words("env -u OPENAI_BASE_URL -C /tmp codex exec -s read-only")), Adapter::Codex);
        assert_eq!(Adapter::of_command(&words("env --unset=X -- claude -p")), Adapter::Claude);
        assert_eq!(Adapter::of_command(&words("env -S 'codex exec'")), Adapter::Plain);
        assert_eq!(program(&words("env")), "");
    }

    /// Codex launched through `env` reads the configuration `env` points it to (decision 390).
    #[test]
    fn a_codex_home_given_through_env_is_the_configuration_read() {
        let theirs = tempfile::tempdir().unwrap();
        std::fs::write(theirs.path().join("config.toml"), "sandbox_mode = \"workspace-write\"\n").unwrap();
        let words: Vec<String> = format!("env CODEX_HOME={} codex exec --json -m m <prompt>", theirs.path().display())
            .split_whitespace().map(str::to_owned).collect();
        assert_eq!(codex_sandbox(&words).as_deref(), Some("workspace-write"));
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir(home.path().join(".codex")).unwrap();
        std::fs::write(home.path().join(".codex/config.toml"), "sandbox_mode = \"read-only\"\n").unwrap();
        let words: Vec<String> = format!("env -i HOME={} codex exec -m m <prompt>", home.path().display())
            .split_whitespace().map(str::to_owned).collect();
        assert_eq!(codex_sandbox(&words).as_deref(), Some("read-only"));
    }

    /// The sandbox a Codex command asks for, as the layer reads it (decision 372).
    #[test]
    fn a_codex_command_says_its_sandbox() {
        let mode = |command: &str| codex_sandbox(&command.split_whitespace().map(str::to_owned).collect::<Vec<_>>());
        for (command, said) in [
            ("codex exec --ignore-user-config --sandbox danger-full-access --json -m m", Some("danger-full-access")),
            ("codex exec --ignore-user-config -s workspace-write -m m", Some("workspace-write")),
            ("codex exec --ignore-user-config --sandbox=read-only -m m", Some("read-only")),
            ("codex exec --ignore-user-config -c sandbox_mode=\"danger-full-access\" -m m", Some("danger-full-access")),
            ("codex exec --ignore-user-config --full-auto -m m", Some("workspace-write")),
            ("codex exec --dangerously-bypass-approvals-and-sandbox -m m", Some("danger-full-access")),
            ("codex exec -p work -m m", Some("danger-full-access")),
            ("codex exec --ignore-user-config -c model_reasoning_effort=xhigh -m m", None),
        ] {
            assert_eq!(mode(command).as_deref(), said, "{command}");
        }
        // One word in the shell, with its spaces: -c 'sandbox_mode = "workspace-write"'.
        let spaced = ["codex", "exec", "--ignore-user-config", "-c", "sandbox_mode = \"workspace-write\""];
        assert_eq!(codex_sandbox(&spaced.map(str::to_owned)).as_deref(), Some("workspace-write"));
    }

    /// When a usage limit lifts, from the line the tool wrote (decision 375).
    #[test]
    fn a_usage_limit_says_when_it_lifts() {
        // 2026-12-09 10:00 UTC, an hour east of it.
        let (now, offset) = (1_796_810_400, 3600);
        let lifts = |line: &str| limit_lifts_in(line, now, offset);
        assert_eq!(lifts("Claude AI usage limit reached|1796814000"), Some(3600 + 30));
        assert_eq!(lifts("You've hit your usage limit. Try again in 2h 13m."), Some(2 * 3600 + 13 * 60 + 5));
        assert_eq!(lifts("rate limited, retry in 45 minutes"), Some(45 * 60 + 5));
        // 11:00 local now: 17:00 is six hours on, 3:30pm four and a half, 9am tomorrow.
        assert_eq!(lifts("You've hit your usage limit. Try again at 17:00."), Some(6 * 3600 + 60));
        assert_eq!(lifts("5-hour limit reached - resets 3:30pm (Europe/Madrid)"), Some(4 * 3600 + 30 * 60 + 60));
        assert_eq!(lifts("usage limit, try again at 9 AM"), Some(22 * 3600 + 60));
        assert_eq!(lifts("try again in 1h30m"), Some(5400 + 5));
        assert_eq!(lifts("retry in 2 hours, 5 minutes"), Some(7500 + 5));
        assert_eq!(lifts("You've hit your usage limit."), None);
    }

    /// A role stopped before its result still named its session in its first event (decision 369).
    #[test]
    fn a_claude_stream_cut_before_its_result_keeps_its_session() {
        let raw = r#"{"type":"system","subtype":"init","session_id":"s-cut"}
{"type":"assistant","message":{"content":[{"type":"text","text":"working"}]},"session_id":"s-cut"}
"#;
        assert_eq!(read_output(Adapter::Claude, raw, "model-a").session_id.as_deref(), Some("s-cut"));
    }

    #[test]
    fn reads_a_codex_stream() {
        let raw = r#"{"type":"thread.started","thread_id":"t1"}
{"type":"item.completed","item":{"type":"agent_message","text":"first"}}
{"type":"item.completed","item":{"type":"command_execution","command":"ls"}}
{"type":"item.completed","item":{"type":"agent_message","text":"last\n```gdd-report\nskill: gdd-build 0.10.1\nresult: done\ncaught: none\n```"}}
{"type":"turn.completed","usage":{"input_tokens":1200,"cached_input_tokens":1000,"output_tokens":50}}
"#;
        let s = read_output(Adapter::Codex, raw, "model-b");
        assert!(s.text.starts_with("last"));
        assert_eq!(s.usage["model-b"].input, 200);
        assert_eq!(s.tokens(), Some(250));
    }

    #[test]
    fn reads_an_opencode_stream() {
        let raw = r#"{"type":"step_start","sessionID":"ses_a1","part":{"messageID":"m1"}}
{"type":"text","sessionID":"ses_a1","part":{"messageID":"m1","text":"I'll look."}}
{"type":"step_finish","sessionID":"ses_a1","part":{"messageID":"m1","tokens":{"input":22,"output":35,"reasoning":5,"cache":{"read":17800,"write":0}}}}
{"type":"text","sessionID":"ses_a1","part":{"messageID":"m2","text":"Done: "}}
{"type":"text","sessionID":"ses_a1","part":{"messageID":"m2","text":"report below."}}
{"type":"step_finish","sessionID":"ses_a1","part":{"messageID":"m2","tokens":{"input":39,"output":3,"reasoning":0,"cache":{"read":17856,"write":10}}}}"#;
        let s = read_output(Adapter::Opencode, raw, "minimax/M4");
        assert_eq!(s.text, "Done: report below.");
        assert_eq!(s.session_id.as_deref(), Some("ses_a1"));
        assert_eq!(s.usage["minimax/M4"], Usage { input: 61, output: 43, cache_read: 35656, cache_write: 10 });
        assert_eq!(s.tokens_read, Some(35727));
        assert_eq!(Adapter::of_program("/usr/local/bin/opencode"), Adapter::Opencode);
        let words = |l: &str| split(l).unwrap();
        assert_eq!(
            resumed(Adapter::Opencode, words("opencode run --format json -m <model> do"), "do", "ses_a1").unwrap(),
            words("opencode run --format json -m <model> --session ses_a1 do")
        );
    }

    #[test]
    fn plain_output_reports_no_tokens() {
        let s = read_output(Adapter::Plain, "hello", "m");
        assert_eq!(s.tokens(), None);
        assert_eq!(
            Adapter::of_program("/usr/local/bin/claude"),
            Adapter::Claude
        );
        assert_eq!(Adapter::of_program("sh"), Adapter::Plain);
    }

    /// A prompt longer than an argument can be goes on standard input, and the word that would have
    /// held it is left out. Inside a longer word it can't be left out, and the launch says so.
    #[test]
    fn a_prompt_too_long_for_an_argument_is_left_out_of_the_words() {
        let long = "x".repeat(LONGEST_ARGUMENT + 1);
        let words = |t: &str| argv(t, "m1", &long, "/tmp/p");
        assert_eq!(words("claude -p --model <model> <prompt> --verbose").unwrap(), (split("claude -p --model m1 --verbose").unwrap(), true));
        assert_eq!(words("codex exec -m <model>").unwrap(), (split("codex exec -m m1").unwrap(), true));
        assert_eq!(words("tool --file <prompt file> -m <model>").unwrap(), (split("tool --file /tmp/p -m m1").unwrap(), false));
        assert!(words("tool --prompt=<prompt> -m <model>").unwrap_err().contains("--prompt=<prompt>"));
        assert_eq!(argv("tool -m <model>", "m1", "short", "/tmp/p").unwrap(), (split("tool -m m1 short").unwrap(), false));
    }

    #[test]
    fn a_command_line_too_long_to_start_says_so() {
        let d = tempfile::tempdir().unwrap();
        let argv = ["sh".to_string(), "-c".into(), "true".into(), "x".repeat(3 << 20)];
        let (out, err) = (d.path().join("out"), d.path().join("err"));
        let error = run_in(&argv, d.path(), &out, &err, None, Duration::from_secs(5), (None, &[])).unwrap_err();
        assert!(error.contains("longer than the system takes"), "{error}");
    }

    /// A resume keeps every setting of the launch and only adds its own words (decision 208).
    #[test]
    fn a_resume_keeps_the_launch_and_adds_its_words_before_the_prompt() {
        let words = |t: &str| argv(t, "m1", "do it", "p.txt").unwrap().0;
        let codex = words("codex exec --sandbox danger-full-access -m <model> --json");
        assert_eq!(
            resumed(Adapter::Codex, codex, "do it", "s1").unwrap(),
            ["codex", "exec", "--sandbox", "danger-full-access", "-m", "m1", "--json", "resume", "s1", "do it"]
        );
        let claude = words("claude -p --model <model> <prompt> --output-format stream-json");
        assert_eq!(
            resumed(Adapter::Claude, claude, "do it", "s2").unwrap(),
            ["claude", "-p", "--model", "m1", "--resume=s2", "do it", "--output-format", "stream-json"]
        );
        assert!(resumed(Adapter::Plain, words("sh role.sh <model>"), "do it", "s3").is_none());
        assert!(resumed(Adapter::Codex, words("codex exec --prompt=<prompt>"), "do it", "s4").is_none());
    }
}
