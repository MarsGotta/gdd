//! Helpers for the integration tests: throwaway git repositories and the built binary.
#![allow(dead_code)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const BIN: &str = env!("CARGO_BIN_EXE_gdd");

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

pub struct Run {
    pub code: i32,
    pub out: String,
    /// What it said on standard error, such as the gates' progress while they run.
    pub err: String,
    pub facts: Value,
}

impl Run {
    pub fn has(&self, s: &str) -> bool {
        self.out.contains(s)
    }

    pub fn reviewed(&self) -> &str {
        self.facts["prompt"]
            .as_str()
            .expect(&self.out)
            .lines()
            .find_map(|s| s.strip_prefix("Copy this line into your gdd-report block: reviewed: "))
            .expect(&self.out)
    }

    pub fn with_reviewed(&self, text: &str) -> String {
        text.replace(
            "caught: none",
            &format!("caught: none\nreviewed: {}", self.reviewed()),
        )
    }
}

/// Keep a command's git to the repository's own configuration: no test passes or fails because
/// of what the machine it runs on has set for its user, starting with a name and an email.
pub fn own_config(c: &mut Command) -> &mut Command {
    c.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
}

pub fn run_gdd(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Run {
    let mut c = Command::new(BIN);
    c.arg("--root").arg(root).args(args).stdin(Stdio::null());
    own_config(&mut c);
    c.env_remove("GDD_NOW")
        .env_remove("GDD_ENV")
        .env_remove("GDD_MAIN")
        .env_remove("CI");
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().expect("gdd runs");
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    // A command that gives a program its data alone, as metrics does, ends on standard error.
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    let facts = [&out, &err]
        .iter()
        .find_map(|s| {
            let last = s.lines().last()?;
            serde_json::from_str(last.strip_prefix("gdd ")?).ok()
        })
        .unwrap_or(Value::Null);
    Run {
        code: o.status.code().unwrap_or(-1),
        out,
        err,
        facts,
    }
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let mut c = Command::new("git");
    c.arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .stdin(Stdio::null());
    let o = own_config(&mut c).output().unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// Take away (`a-w`) or give back (`u+w`) the right to write under a folder. Says whether taking
/// it away holds: for a user that writes whatever the permissions say, such as root in a container,
/// it doesn't, and a test of what happens where git can't write has nothing to try there.
pub fn lock(dir: &Path, mode: &str) -> bool {
    assert!(
        Command::new("chmod")
            .args(["-R", mode])
            .arg(dir)
            .status()
            .unwrap()
            .success()
    );
    let probe = dir.join("gdd-test-probe");
    if mode == "a-w" && std::fs::write(&probe, "").is_ok() {
        let _ = std::fs::remove_file(&probe);
        eprintln!("skipped: this user writes whatever the permissions say");
        return false;
    }
    true
}

pub fn git_ok(dir: &Path, args: &[&str]) -> bool {
    let mut c = Command::new("git");
    c.arg("-C").arg(dir).args(args).stdin(Stdio::null());
    own_config(&mut c).output().unwrap().status.success()
}

pub const BLUEPRINT: &str = r#"---
contract: gdd/1
guarantee: rule
levels:
  fake:
    launch: the Agent tool, with its model field
    light: model-a
    standard: model-b
    deep: model-c
limits:
  lines_per_change: 400
  seconds_each_round: 120
  seconds_before_review: 600
checks:
  - id: seal
    type: machine
    command: "git diff --exit-code <start> HEAD -- gdd features AGENTS.md <sealed paths> ':(exclude)gdd/log' ':(exclude)gdd/backlog.md'"
    runs: each round
  - id: tests
    cases: each change
    type: machine
    command: sh tests/run.sh
    runs: each round
  - id: slow
    type: machine
    command: sh -c 'echo the slow check ran'
    runs: before review
    when: [':(glob)src/ui/**']
  - id: review
    type: reviewer
  - id: brief-approval
    type: person
  - id: person-review
    type: person
colors:
  green:
    checks: [seal, tests, slow, review]
    level: light
    limits:
      minutes_per_change: 600
      rounds_per_change: 1
      fix_rounds_per_gate: 1
      runs_before_review: 1
  yellow:
    checks: [brief-approval, seal, tests, slow, review]
    level: standard
    limits:
      minutes_per_change: 600
      rounds_per_change: 3
      fix_rounds_per_gate: 2
      runs_before_review: 2
  red:
    checks: [brief-approval, seal, tests, review, person-review]
    level: standard
    limits:
      minutes_per_change: 600
      rounds_per_change: 3
      fix_rounds_per_gate: 2
      runs_before_review: 2
zones:
  - id: ui
    color: green
    paths:
      - ':(glob)src/ui/**'
  - id: core
    color: yellow
    paths:
      - ':(glob)src/core/**'
      - ':(glob)tests/**'
  - id: pay
    color: red
    paths:
      - ':(glob)src/pay/**'
  - id: judges
    color: red
    paths:
      - ':(glob)gdd/**'
      - 'AGENTS.md'
context: []
---

# Blueprint

A test project.
"#;

/// Why a request is one thing, which `Repo::gdd` gives every first brief: above green, a first
/// brief says it, or names the person's answer to a question of parts (decision 178).
pub const ONE_THING: &str = "the test asks for one thing";

pub const BACKLOG: &str ="# Backlog\n\n| Id | What | Color | Phase | Brief | State |\n|---|---|---|---|---|---|\n| standing-checks | Set up the checks | red | 0 | | done |\n| g1 | A green change | green | 1 | | todo |\n| y1 | A yellow change | yellow | 1 | | todo |\n| r1 | A red change | red | 1 | | todo |\n";

pub struct Repo {
    pub dir: tempfile::TempDir,
    pub root: PathBuf,
    pub runs: tempfile::TempDir,
}

impl Repo {
    pub fn new() -> Repo {
        Repo::with(BLUEPRINT)
    }

    pub fn with(blueprint: &str) -> Repo {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir_all(&root).unwrap();
        let r = Repo {
            dir,
            root,
            runs: tempfile::tempdir().unwrap(),
        };
        git(&r.root, &["init", "-q", "-b", "main", "."]);
        // The name and the email of a project somebody set up, in the repository itself.
        git(&r.root, &["config", "user.name", "Test"]);
        git(&r.root, &["config", "user.email", "test@example.com"]);
        r.write("gdd/blueprint.md", blueprint);
        r.write("gdd/backlog.md", BACKLOG);
        r.write("AGENTS.md", "# A project\n");
        r.write("src/ui/page.txt", "a page\n");
        r.write("src/core/app.txt", "ok\n");
        r.write("src/pay/pay.txt", "pay\n");
        r.write("tests/run.sh", "grep -q ok src/core/app.txt\n");
        r.write(".gitignore", "gdd/log/\n");
        r.commit("The project");
        std::fs::create_dir_all(r.root.join("gdd/log")).unwrap();
        r
    }

    /// A local stand-in for codex exec --json. Each call supplies the next turn's output.
    pub fn fake_codex(&self, session: &str, message: &str, usage: Value) -> String {
        let reply = serde_json::json!({"type": "item.completed", "item": {"type": "agent_message", "text": message}});
        let started = serde_json::json!({"type": "thread.started", "thread_id": session});
        let turn = serde_json::json!({"type": "turn.completed", "usage": usage});
        let path = self.dir.path().join("codex");
        std::fs::write(
            &path,
            format!("#!/bin/sh\ncat <<'END'\n{started}\n{reply}\n{turn}\nEND\n"),
        )
        .unwrap();
        assert!(
            Command::new("chmod")
                .arg("+x")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        path.display().to_string()
    }

    pub fn measurement_output(&self) -> PathBuf {
        let path = self.dir.path().join("measurement.out");
        std::fs::write(&path, "Recorded output for the fixture\n").unwrap();
        path
    }

    pub fn legacy_flow(&self, id: &str) {
        let path = format!("gdd/log/{id}.jsonl");
        let log = self.read(&path);
        let (first, rest) = log.split_once('\n').unwrap();
        let mut event = serde_json::from_str::<Value>(first).unwrap();
        event.as_object_mut().unwrap().remove("flow");
        self.write_as_it_is(&path, &format!("{event}\n{rest}"));
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// A brief written here promises nothing to whoever uses the product, unless it says how it
    /// closes: the layer refuses one that says neither. And it says how it is undone, which a red
    /// change needs before it ships.
    pub fn write(&self, rel: &str, text: &str) {
        let mut text = text.to_string();
        let sections = [
            ("## Undoing it", "Undo: Revert the merge commit."),
            ("## Closing it", "Nothing to close: it promises nothing to whoever uses it"),
        ];
        for (heading, body) in sections {
            if rel.starts_with("gdd/briefs/") && !text.contains(heading) {
                text.push_str(&format!("\n{heading}\n\n{body}\n"));
            }
        }
        self.write_as_it_is(rel, &text)
    }

    pub fn write_as_it_is(&self, rel: &str, text: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap_or_default()
    }

    pub fn git(&self, args: &[&str]) -> String {
        git(&self.root, args)
    }

    pub fn commit(&self, msg: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", msg]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// A first brief here says that its request is one thing, unless it names how its parts
    /// were decided itself or drops the change, and a question of a brief's approval comes with
    /// its message, unless it names one. The fixture supplies a goal for older tests that
    /// exercise other parts of the workflow. `gdd_as_is` keeps the supplied flags.
    /// Use `run_gdd` to exercise a repository before its plan is approved.
    pub fn gdd(&self, args: &[&str]) -> Run {
        let given = self.as_tests_give(args);
        let run = self.gdd_as_is(&given.iter().map(String::as_str).collect::<Vec<_>>());
        self.whole_on_the_persons_word(args, &given, run, &[])
    }

    /// On red, the project's first change goes whole only on the person's word (decision 368): the
    /// fixture person says so, and the brief goes again without the test's own reason.
    fn whole_on_the_persons_word(&self, args: &[&str], given: &[String], run: Run, env: &[(&str, &str)]) -> Run {
        let refused = run.facts["refused"] == "parts-undecided" && run.out.contains("is the person's to say");
        let ["brief", id, ..] = args else { return run };
        if !refused || args.contains(&"--one-thing") {
            return run;
        }
        for asked in [
            self.gdd_as_is(&["ask", *id, "--of", "parts", "Red, its scenarios in one change: one change, or parts?"]),
            self.gdd_as_is(&["answer", *id, "One change"]),
        ] {
            assert_eq!(asked.code, 0, "{}", asked.out);
        }
        let mut again: Vec<&str> = given.iter().map(String::as_str).collect();
        if let Some(at) = again.iter().position(|a| *a == "--one-thing") {
            again.drain(at..at + 2);
        }
        let runs = self.runs.path().to_string_lossy().to_string();
        let mut e = vec![("GDD_RUNS_DIR", runs.as_str())];
        e.extend_from_slice(env);
        run_gdd(&self.root, &again, &e)
    }

    pub fn gdd_as_is(&self, args: &[&str]) -> Run {
        self.prepare_for_work(args);
        let runs = self.runs.path().to_string_lossy().to_string();
        run_gdd(&self.root, args, &[("GDD_RUNS_DIR", &runs)])
    }

    fn prepare_for_work(&self, args: &[&str]) {
        let [command, id, ..] = args else { return };
        let project_pass = *command == "gates" && matches!(*id, "--whole" | "--schedule" | "--after-ship");
        if *id == "blueprint" || id.starts_with('-') && !project_pass || !matches!(*command,
            "brief" | "build" | "gates" | "judge" | "launch" | "next" | "report" | "run" | "ship"
        ) {
            return;
        }
        let entries = self.log_lines("blueprint");
        if !entries.iter().any(|e| e["event"] == "approval" && e["of"] == "blueprint")
            && gdd::project::Project::open(&self.root).blueprint().is_ok()
        {
            self.approve_fixture_plan();
        }
    }

    pub fn approve_fixture_plan(&self) {
        let entries = self.log_lines("blueprint");
        if !entries.iter().any(|e| e["event"] == "ask" && e["of"] == "context") {
            self.context_answered();
        }
        let mut args = vec!["approve", "blueprint", "--of", "blueprint", "--who", "Fixture owner",
            "--where", "fixture"];
        let proof = serde_json::json!({"what": "fixture coverage", "commit": self.git(&["rev-parse", "main"]).trim(),
            "result": "checked", "command": "sh tests/run.sh", "output": self.measurement_output()}).to_string();
        if self.path("gdd/gates.yaml").is_file() {
            args.extend(["--why", "I trust the existing coverage", "--proof", &proof]);
        }
        args.extend(["gdd/blueprint.md", "gdd/gates.yaml", "gdd/trust.feature", "gdd/protected",
            ".github/CODEOWNERS", "gdd/constitution.md", "gdd/debt.md"].into_iter()
            .filter(|file| self.path(file).is_file()));
        let approved = self.gdd_as_is(&args);
        assert_eq!(approved.code, 0, "{}", approved.out);
    }

    fn as_tests_give(&self, args: &[&str]) -> Vec<String> {
        let mut given: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let first = match args {
            ["brief", id, ..] => !self.read(&format!("gdd/log/{id}.jsonl")).contains("\"step\":\"brief\""),
            _ => false,
        };
        let decided = |a: &&str| matches!(*a, "--stop" | "--one-thing" | "--part-of");
        if first && !args.iter().any(decided) {
            given.extend(["--one-thing".into(), ONE_THING.into()]);
        }
        if first && !args.iter().any(|a| matches!(*a, "--goal" | "--nature" | "--expected" | "--stop")) {
            given.extend(["--goal".into(), self.fixture_goal().into()]);
        }
        if matches!(args, ["ask", _, "--of", "brief", ..]) && !args.contains(&"--message") {
            let file = self.dir.path().join("approval-message.txt");
            std::fs::write(&file, "Do you approve these rules?").unwrap();
            given.extend(["--message".into(), file.display().to_string()]);
        }
        given
    }

    pub fn fixture_goal(&self) -> &'static str {
        let id = "fixture-goal";
        if !self.read("gdd/log/blueprint.jsonl").contains("\"fixture-goal\"") {
            let goal = self.gdd_as_is(&[
                "goal", id, "Deliver the test change",
                "--know", "The requested behavior works", "--where", "The fixture",
            ]);
            assert_eq!(goal.code, 0, "{}", goal.out);
        }
        id
    }

    /// Follow a command printed by the layer after the caller filled its placeholders.
    pub fn named(&self, command: &str) -> Run {
        let args = gdd::launch::split(command).unwrap();
        assert_eq!(args.first().map(String::as_str), Some("gdd"), "{command}");
        self.gdd(&args[1..].iter().map(String::as_str).collect::<Vec<_>>())
    }

    pub fn gdd_env(&self, args: &[&str], env: &[(&str, &str)]) -> Run {
        self.prepare_for_work(args);
        let runs = self.runs.path().to_string_lossy().to_string();
        let mut e = vec![("GDD_RUNS_DIR", runs.as_str())];
        e.extend_from_slice(env);
        let given = self.as_tests_give(args);
        let run = run_gdd(&self.root, &given.iter().map(String::as_str).collect::<Vec<_>>(), &e);
        self.whole_on_the_persons_word(args, &given, run, env)
    }

    /// Commit files on a branch through a worktree outside the project, as a role would.
    pub fn commit_on(
        &self,
        branch: &str,
        from: Option<&str>,
        files: &[(&str, &str)],
        msg: &str,
    ) -> String {
        let wt = self
            .dir
            .path()
            .join(format!("wt-{}", branch.replace('/', "-")));
        if wt.exists() {
            git(
                &self.root,
                &["worktree", "remove", "--force", &wt.to_string_lossy()],
            );
        }
        let w = wt.to_string_lossy().to_string();
        match from {
            Some(f) => git(&self.root, &["worktree", "add", "-q", "-b", branch, &w, f]),
            None => git(&self.root, &["worktree", "add", "-q", &w, branch]),
        };
        for (p, t) in files {
            let path = wt.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, t).unwrap();
        }
        git(&wt, &["add", "-A"]);
        git(&wt, &["commit", "-q", "-m", msg]);
        let head = git(&wt, &["rev-parse", "HEAD"]);
        git(&self.root, &["worktree", "remove", "--force", &w]);
        head
    }

    /// Merge into a branch through a worktree outside the project, as the orchestrator brings a
    /// change up to date: `merge` is what `git merge` takes, the branch to bring in last.
    pub fn merge_into(&self, branch: &str, merge: &[&str]) -> String {
        let wt = self
            .dir
            .path()
            .join(format!("wt-merge-{}", branch.replace('/', "-")));
        let w = wt.to_string_lossy().to_string();
        git(&self.root, &["worktree", "add", "-q", &w, branch]);
        git(&wt, &[&["merge", "-q", "--no-edit"], merge].concat());
        let head = git(&wt, &["rev-parse", "HEAD"]);
        git(&self.root, &["worktree", "remove", "--force", &w]);
        head
    }

    /// Write a role's last message to a file and report it.
    pub fn report(&self, id: &str, step: &str, text: &str, extra: &[&str]) -> Run {
        let f = self.dir.path().join(format!("report-{id}-{step}.txt"));
        std::fs::write(&f, text).unwrap();
        let fs = f.to_string_lossy().to_string();
        let mut args = vec!["report", id, step, fs.as_str()];
        args.extend_from_slice(extra);
        self.gdd(&args)
    }

    /// The person was asked what the gates should read, and answered, and the log says that
    /// nothing was looked up, as proposing the blueprint needs.
    /// The message that asks for the first approval of the blueprint, as a file the layer counts.
    pub fn approval_message(&self, words: usize) -> String {
        let text = vec!["word"; words].join(" ");
        self.write_as_it_is(".gdd/approval.txt", &text);
        self.path(".gdd/approval.txt").display().to_string()
    }

    pub fn context_answered(&self) {
        let asked = self.gdd(&["ask", "blueprint", "--of", "context", "Is there a design or a document the gates should read?"]);
        assert_eq!(asked.code, 0, "{}", asked.out);
        let answered = self.gdd(&["answer", "blueprint", "Nothing yet"]);
        assert_eq!(answered.code, 0, "{}", answered.out);
        let researched = self.gdd(&["step", "blueprint", "research", "--none", "the test project needs nothing looked up"]);
        assert_eq!(researched.code, 0, "{}", researched.out);
    }

    /// Everything the question of the blueprint's first approval waits for, its proposal included.
    pub fn proposed(&self) {
        self.context_answered();
        let step = self.gdd(&["step", "blueprint", "prepare", "--result", "proposed", "--file", "gdd/blueprint.md"]);
        assert_eq!(step.code, 0, "{}", step.out);
    }

    pub fn log_lines(&self, id: &str) -> Vec<Value> {
        self.read(&format!("gdd/log/{id}.jsonl"))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// Fixture for a change that was already briefed when reading moved into checks.
    pub fn keep_separate_reading(&self, id: &str) {
        let log = self.log_lines(id).into_iter().map(|mut event| {
            event.as_object_mut().unwrap().remove("checks_read_brief");
            format!("{event}\n")
        }).collect::<String>();
        self.write_as_it_is(&format!("gdd/log/{id}.jsonl"), &log);
    }

    pub fn review_pass(&self, id: &str, color: &str, extra: &str) -> String {
        let launch = self.gdd(&["launch", id, "review"]);
        launch.with_reviewed(&review_text("pass", color, extra))
    }
}

/// A role's last message: what it says, then its report.
pub fn report_text(skill: &str, result: &str, body: &str) -> String {
    format!("{body}\n{}", report_block(skill, result))
}

/// A reviewer's last message: its verdict first, the color it found, and its report.
pub fn review_text(verdict: &str, color: &str, extra: &str) -> String {
    format!(
        "{verdict}\nCOLOR: {color}\nI read the change.\n{extra}\n{}",
        report_block("gdd-review", verdict)
    )
}

pub fn report_block(skill: &str, result: &str) -> String {
    format!("```gdd-report\nskill: {skill} 0.10.1\nresult: {result}\ncaught: none\n```\n")
}

/// A completed checks role in the fixtures. Each named check rejected a bad case, on a correct
/// version made wrong as red asks, and passed without it.
pub fn sealed_report(checks: &[&str]) -> String {
    fixture_proofs(checks, None)
}

/// Most product fixtures have one scenario and one sealed shell test.
pub fn sealed_case(id: &str) -> String {
    fixture_proofs(
        &["tests"],
        Some((&format!("{id}-1"), &format!("tests/{id}.sh:1"))),
    )
}

pub fn fixture_proofs(checks: &[&str], case: Option<(&str, &str)>) -> String {
    let mut proofs = Vec::new();
    for check in checks {
        let mut rejecting = serde_json::json!({"check":check,"test":"expected output","wrong":"returns nothing",
            "case":"rejects","on":"wrong","failed":"wrong output","command":check,"exit":1,"tail":"wrong output"});
        if let Some((id, at)) = case {
            rejecting["scenario"] = serde_json::json!(id);
            rejecting["example"] = serde_json::json!(at);
        }
        proofs.push(rejecting);
        proofs.push(
            serde_json::json!({"check":check,"case":"passes","command":check,"exit":0,"tail":"ok"}),
        );
    }
    report_text(
        "gdd-checks",
        "sealed",
        &format!("```json\n{}\n```", serde_json::json!(proofs)),
    )
}

/// The brief of a change that says nothing but that it has nothing to close.
pub fn brief_md(r: &Repo, id: &str) -> String {
    let path = format!("gdd/briefs/{id}.md");
    if !r.path(&path).is_file() {
        r.write(&path, &format!("# {id}\n"));
    }
    path
}

/// The brief of a change and its scenario, written and sealed and not briefed yet.
pub fn sealed_brief(r: &Repo, id: &str) -> [String; 2] {
    let files = [brief_md(r, id), format!("features/{id}.feature")];
    r.write(&files[1], &ok_feature(id));
    let s = r.gdd(&["seal", id, &files[0], &files[1]]);
    assert_eq!(s.code, 0, "{}", s.out);
    files
}

/// A question of parts in a change's log, and the person's answer to it.
pub fn parts_answered(r: &Repo, id: &str, words: &str) -> Run {
    let asked = r.gdd(&["ask", id, "--of", "parts", "First the search by name, then the filters, then the sort?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    let answered = r.gdd(&["answer", id, words]);
    assert_eq!(answered.code, 0, "{}", answered.out);
    asked
}

pub fn ok_feature(id: &str) -> String {
    format!(
        "Feature: Ok\n  Rule: The app reports its status\n    @brief:{id} @id:{id}-1\n    Scenario: It says ok\n      Given the app\n      When I read its status\n      Then it says ok\n"
    )
}

/// A yellow change with its brief and its scenario, sealed and logged: it waits for the person's yes.
pub fn yellow_brief(r: &Repo, id: &str, path: &str) {
    r.write(&format!("gdd/briefs/{id}.md"), &format!("---\ncontract: gdd/1\nid: {id}\nversion: 1\ncolor: yellow\nzones: [core]\ntouches:\n  - '{path}'\nscenarios: [{id}-1]\nbacklog: {id}\n---\n\n# A yellow change\n\n## Request\n\n\"Make it ok.\"\n\n## What changes\n\nThe app says ok.\n\n## What it won't do yet\n\nNothing else.\n\n## Undoing it\n\nUndo: Revert the merge commit.\n"));
    r.write(&format!("features/{id}.feature"), &ok_feature(id));
    let s = r.gdd(&[
        "seal",
        id,
        &format!("gdd/briefs/{id}.md"),
        &format!("features/{id}.feature"),
    ]);
    assert_eq!(s.code, 0, "{}", s.out);
    let b = r.gdd(&[
        "brief",
        id,
        &format!("gdd/briefs/{id}.md"),
        &format!("features/{id}.feature"),
        "--paths",
        path,
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
}

/// A change of two stock scenarios, briefed, read on red and approved, whose checks role sealed
/// `tests/stock.sh` on its seal: its checks step is next.
pub fn stock_checks_ready(r: &Repo, id: &str, color: &str, path: &str, tags: &str) {
    let brief = format!("gdd/briefs/{id}.md");
    let feature = format!("features/{id}.feature");
    r.write(
        &brief,
        &format!(
            "---\nid: {id}\nversion: 1\ncolor: {color}\nscenarios: [last-unit, cancelled]\n---\n"
        ),
    );
    // The older cancellation case is linked by its id in the brief instead of a @brief tag.
    r.write(&feature, &format!("Feature: Stock\n  Rule: The count reflects available units\n    @brief:{id} @id:last-unit {tags}\n    Scenario: Sell the last unit\n      When I sell the last unit\n      Then none remain\n\n    @id:cancelled\n    Scenario: Cancel a reservation\n      When I cancel the reservation\n      Then the unit is available again\n"));
    for args in [
        vec!["seal", id, &brief, &feature],
        vec!["brief", id, &brief, &feature, "--paths", path],
    ] {
        let step = r.gdd(&args);
        assert_eq!(step.code, 0, "{}", step.out);
    }
    if color == "red" {
        let reading = r.report(id, "reading", &review_text("pass", "red", ""), &[]);
        assert_eq!(reading.code, 0, "{}", reading.out);
    }
    let approval = r.gdd(&[
        "approve",
        id,
        "--of",
        "brief",
        "--who",
        "Owner",
        "--where",
        "conversation",
        &feature,
    ]);
    assert_eq!(approval.code, 0, "{}", approval.out);
    r.commit_on(
        &format!("gdd-seal/{id}"),
        None,
        &[(
            "tests/stock.sh",
            "# gdd:last-unit\ntrue\n# gdd:cancelled\ntrue\n",
        )],
        "Seal",
    );
}

/// The faults a review's pass plants in the judged build on red, and after new gates: a rejecting
/// run made wrong for each scenario test the last checks step proved and each gate it added, in
/// a file to give with `--proofs`.
pub fn planted_faults(r: &Repo, id: &str) -> String {
    use serde_json::json;
    let fault = |gate: &Value, test: &Value, wrong: &Value| json!({"gate": gate, "check": "rejects", "test": test,
        "wrong": wrong, "on": "wrong", "failed": "planted fault", "command": "sh tests/run.sh", "exit": 1, "tail": "planted fault"});
    let mut faults = vec![];
    if let Some(checks) = r.log_lines(id).into_iter().rfind(|e| e["step"] == "checks") {
        for proof in checks["seal"]["proofs"].as_array().into_iter().flatten() {
            if (proof["check"] == "rejects" || proof["case"] == "rejects") && proof["scenario"].is_string() {
                let gate = if proof["gate"].is_string() { &proof["gate"] } else { &proof["check"] };
                faults.push(fault(gate, &proof["test"], &proof["wrong"]));
            }
        }
        for gate in checks["setup_gates"].as_array().into_iter().flatten() {
            faults.push(fault(gate, &json!("its test"), &json!("a planted fault")));
        }
    }
    let file = r.dir.path().join(format!("planted-{id}.json"));
    std::fs::write(&file, json!(faults).to_string()).unwrap();
    file.to_string_lossy().to_string()
}
