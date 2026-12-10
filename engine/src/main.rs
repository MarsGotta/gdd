//! `gdd`: parses the arguments, runs a command of the library, prints what it says and journals it.

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use gdd::commands::{self as c, Ctx};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "gdd",
    version,
    about = "The deterministic layer of Gate-Driven Development. It keeps the order, accounting and evidence of each change and reads gdd/1 and gdd/2 blueprints."
)]
struct Cli {
    /// The project's root (default: the current directory).
    #[arg(long, global = true, default_value = ".")]
    root: PathBuf,
    /// The agents' environment of the blueprint's levels to launch in.
    #[arg(long, global = true)]
    env: Option<String>,
    /// The change's branch, when it isn't work/<id>, gdd-build/<id> or build/<id>.
    #[arg(long, global = true)]
    branch: Option<String>,
    /// The commit to judge, instead of the tip of the change's branch.
    #[arg(long, global = true)]
    head: Option<String>,
    /// Write nothing to the layer's journal (gdd/log/<id>.engine.jsonl).
    #[arg(long, global = true)]
    no_journal: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// The single next step of a change, with the command that runs it; without an id, the project's.
    Next { id: Option<String> },
    /// Run the next steps until a decision, refusal or step limit. Streams JSON on stdout.
    Run {
        id: String,
        #[arg(long, default_value_t = 20)]
        max_steps: usize,
    },
    /// Ask for one judgment with fresh context and record its result.
    Judge {
        id: String,
        /// split, nature, scenarios, answer, clash or goals.
        kind: String,
        /// The other open change to compare for a clash.
        #[arg(long)]
        with: Option<String>,
        /// A text file of stories or a tracker export for the blueprint's goals.
        #[arg(long, value_name = "FILE")]
        stories: Option<String>,
    },
    /// Upgrade gdd/blueprint.md from gdd/1 to gdd/2 and show the diff and gate changes by color.
    UpgradeBlueprint {
        /// Move the blueprint into gdd/gates.yaml, gdd/protected and gdd/trust.feature.
        #[arg(long)]
        split: bool,
    },
    /// Confirm an observed scenario for a change.
    Confirm {
        id: String,
        scenario: String,
        /// The person who confirmed the scenario.
        #[arg(long)]
        who: String,
    },
    /// Show gate and zone numbers, adjustment proposals and goals awaiting a verdict.
    Sitting,
    /// Record the assistant's measured use for a window without recording conversation text.
    Usage {
        #[arg(long)]
        environment: String,
        #[arg(long)]
        session: String,
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        input: Option<u64>,
        #[arg(long)]
        output: Option<u64>,
        #[arg(long)]
        cache_read: Option<u64>,
        #[arg(long)]
        cache_write: Option<u64>,
        #[arg(long)]
        seconds: Option<f64>,
    },
    /// Measure candidate gates on the current commit and print proposed YAML.
    Inventory {
        #[arg(long = "command", value_name = "ID=CMD")]
        commands: Vec<String>,
    },
    /// Writes nothing: it refuses an event an agent composed and names the command that writes it.
    Log { id: String, event: String },
    /// Start waiting for the person: written at the moment the question goes out.
    Ask {
        id: String,
        /// brief, change, blueprint, gates, debt, waiver, decision, levels, context, before-checks,
        /// goals, parts, stop or close. parts: the parts you propose for a change's request, before its first brief.
        #[arg(long)]
        of: String,
        what: String,
        /// The whole message the question goes in, as a file: the layer counts its words. The
        /// first approval of the blueprint needs it.
        #[arg(long)]
        message: Option<String>,
    },
    /// Record the person's answer or answer a question from a role.
    Answer {
        id: String,
        words: String,
        /// The person explicitly accepted the proposed behavior before checks.
        #[arg(long, conflicts_with_all = ["parts", "question"])]
        yes: bool,
        /// For an agreed split, repeat once for each agreed change id. Omit to keep it whole.
        #[arg(long = "part")]
        parts: Vec<String>,
        /// The log line of the role's question.
        #[arg(long, conflicts_with = "parts")]
        question: Option<usize>,
        /// Who answered a role's question: orchestrator or person.
        #[arg(long, requires = "question")]
        by: Option<String>,
        /// This answer changes the goal and needs the person.
        #[arg(long, requires = "question")]
        changes_goal: bool,
    },
    /// The person's approval, with each file's blob hash as they saw it.
    Approve {
        id: String,
        #[arg(long)]
        of: String,
        #[arg(long, default_value_t = 1)]
        version: i64,
        #[arg(long)]
        who: String,
        #[arg(long = "where")]
        place: String,
        /// For an approval of the change: the line of the question it answers, as gdd ask printed it.
        #[arg(long)]
        ask: Option<usize>,
        /// A measurement supporting a zone move in the plan. Optional for trust.
        #[arg(long)]
        proof: Option<String>,
        /// The person's reason for changing trust or adding protection.
        #[arg(long)]
        why: Option<String>,
        files: Vec<String>,
    },
    /// Record the person's delegation to an independent agent for this change.
    Seat {
        id: String,
        #[arg(long)]
        agent: String,
        #[arg(long)]
        who: String,
        #[arg(long)]
        why: String,
    },
    /// A limit the person raised or a gate they left for afterwards, with who and why.
    Waiver {
        id: String,
        #[arg(long)]
        who: String,
        #[arg(long = "gate", alias = "check", value_name = "GATE")]
        check: String,
        #[arg(long)]
        why: String,
        #[arg(long)]
        backlog: Option<String>,
        #[arg(long)]
        limit: Option<String>,
        #[arg(long)]
        to: Option<i64>,
        /// Where the person gave it, as an approval says: a pull request, a commit or conversation.
        #[arg(long = "where")]
        place: Option<String>,
        /// With --gate unjudged: the commit of the main branch whose unjudged content it keeps.
        #[arg(long)]
        at: Option<String>,
    },
    /// A person lowers the color of a change, with who and why; never under what the zones give.
    Lower {
        id: String,
        /// The lower color: green or yellow.
        #[arg(long)]
        to: String,
        #[arg(long)]
        who: String,
        /// Why, in their words.
        #[arg(long)]
        why: String,
    },
    /// Gather a goal’s evidence or record the person’s verdict. Also reads legacy change ids.
    Close {
        id: String,
        /// yes, not-yet or no.
        #[arg(long)]
        verdict: Option<String>,
        #[arg(long)]
        who: Option<String>,
        #[arg(long = "where")]
        place: Option<String>,
        /// What they saw: their words, or what you showed them when they only answered.
        #[arg(long)]
        saw: Option<String>,
        /// Which gate was missing, or none. Required for not-yet and no.
        #[arg(long, requires = "verdict")]
        missing_gate: Option<String>,
        /// What comes next, when they already said it: a backlog item, adjust or none.
        #[arg(long)]
        then: Option<String>,
    },
    /// What the main branch holds at its head is in use: a release step in the blueprint's log.
    Release {
        /// Where it is in use, in a line.
        #[arg(long = "where")]
        place: Option<String>,
        /// The commit or ref that is out, when it is older than the main branch's head.
        #[arg(long)]
        at: Option<String>,
    },
    /// Correct a line of a log. Voiding it needs the name and words of whoever decided.
    Correct {
        id: String,
        #[arg(long)]
        line: usize,
        /// Record how to undo a red change whose brief has no file.
        #[arg(long, conflicts_with_all = ["void", "what"])]
        undo: Option<String>,
        #[arg(long)]
        void: bool,
        #[arg(long, requires = "void")]
        who: Option<String>,
        #[arg(long, requires = "void")]
        why: Option<String>,
        #[arg(required_unless_present_any = ["void", "undo"])]
        what: Option<String>,
    },
    /// Record what a goal is for and how someone will judge it in use.
    Goal {
        id: String,
        what: String,
        #[arg(long)]
        know: String,
        #[arg(long = "where")]
        place: String,
    },
    /// Record a change before work starts, including its goal, nature and any sealed files.
    Brief(Box<BriefCommand>),
    /// Write a launched role's step from the report its last message ends with.
    Report {
        id: String,
        /// checks, build, review or reading.
        step: String,
        /// The role's last message: a file, or - for standard input.
        file: String,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        level: Option<String>,
        #[arg(long)]
        seconds: Option<f64>,
        #[arg(long)]
        tokens: Option<i64>,
        /// Input tokens for this role's round, including cached input, when measured.
        #[arg(long)]
        tokens_read: Option<u64>,
        /// A JSON list of the checks role's proofs.
        #[arg(long)]
        proofs: Option<String>,
        /// A JSON list of the builder's claims.
        #[arg(long)]
        claims: Option<String>,
        /// Findings a review closes, as f1=fixed.
        #[arg(long, value_delimiter = ',')]
        closed: Vec<String>,
        /// Where each finding of a reading went, as f1=brief.
        #[arg(long, value_delimiter = ',')]
        went: Vec<String>,
        /// The clone a role launched by hand worked in, to bring its branch back from.
        #[arg(long)]
        from: Option<String>,
        /// Read the report as it would be written and say every problem of its proofs, writing
        /// nothing: no step, no round, no journal. A launched role may run it before it finishes.
        #[arg(long)]
        check: bool,
    },
    /// Run a check in a fresh copy of the change's seal and add its proof to a JSON list, from what it printed.
    Prove {
        id: String,
        /// The machine gate the check runs under.
        gate: String,
        /// rejects or passes.
        #[arg(value_parser = ["rejects", "passes"])]
        check: String,
        /// The JSON list of proofs, created if missing; the report names it in a `proofs:` line.
        #[arg(long)]
        to: PathBuf,
        /// The scenario id a rejecting run proves.
        #[arg(long)]
        scenario: Option<String>,
        /// The sealed test's file:line exercising the scenario's literal example.
        #[arg(long)]
        example: Option<String>,
        /// For @property, another line exercising other inputs.
        #[arg(long)]
        variation: Option<String>,
        /// The test's name.
        #[arg(long)]
        test: Option<String>,
        /// The wrong solution the test rejects.
        #[arg(long)]
        wrong: Option<String>,
        /// The commit the run stands for, such as the base, whose product the seal holds; kept in full.
        #[arg(long)]
        on: Option<String>,
        /// A piece of the line that failed, as the run prints it: the proof keeps the output from there on.
        #[arg(long)]
        failed: Option<String>,
        /// A patch of the product, as git diff writes it, that the layer applies to its copy of
        /// the seal: a rejection there is a run on a copy made wrong. It may change nothing the seal brought.
        #[arg(long)]
        deviation: Option<PathBuf>,
        /// The output an earlier run of gdd prove printed, for another proof from that run: it
        /// isn't run again.
        #[arg(long, conflicts_with = "command")]
        again: Option<PathBuf>,
        /// Run on the build the gates judged instead of the seal, as the reviewer plants a fault there.
        #[arg(long)]
        build: bool,
        /// The command, after --: one quoted word for sh -c, or its words.
        #[arg(last = true, required_unless_present = "again")]
        command: Vec<String>,
    },
    /// What the plan's limits still allow a change.
    Limits { id: String },
    /// Integrity of the logs, for CI: exit 1 on an error.
    Verify {
        ids: Vec<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        no_git: bool,
    },
    /// Preview the color and gates for planned paths, or show the color of what a change touched.
    Color {
        id: Option<String>,
        #[arg(long, num_args = 1..)]
        paths: Vec<String>,
        /// With the change's id and --paths: the front matter of its brief and the rows of its
        /// Gates table, as the layer computes them, to paste. It writes nothing.
        #[arg(long)]
        draft: bool,
    },
    /// Find empty zones, uncovered tracked files and gates whose path filters miss a zone.
    Zones,
    /// Commit files of the working copy on gdd-seal/<id>, without touching the checkout or its index.
    Seal {
        id: String,
        files: Vec<String>,
        /// Merge main into the seal and bring the change branch up to date if it merges cleanly.
        #[arg(long)]
        merge_main: bool,
    },
    /// Judge a change with its touch gates, run what an emergency left, or run gates on main.
    #[command(group(clap::ArgGroup::new("project_pass").args(["whole", "schedule", "after_ship"]).conflicts_with_all(["id", "only", "list"])))]
    Gates {
        #[arg(required_unless_present_any = ["whole", "schedule", "after_ship"])]
        id: Option<String>,
        /// A directory already at that commit with a clean tree, such as a CI checkout.
        #[arg(long)]
        at: Option<PathBuf>,
        /// Run the plan's install command in the supplied directory before the gates.
        #[arg(long, requires = "at", conflicts_with_all = ["list", "whole", "schedule", "after_ship"])]
        install: bool,
        /// Probe the applicable row, or name one gate. Uses no pass. Hidden examples are judgment only.
        #[arg(long, value_name = "GATE", num_args = 0..=1, default_missing_value = "")]
        only: Option<String>,
        /// Print the applicable gates available to probe and their commands as a JSON array.
        #[arg(long, conflicts_with = "only")]
        list: bool,
        /// Run machine gates whole on main, except hidden examples, and open work for failures.
        #[arg(long)]
        whole: bool,
        /// Run the scheduled gates whole on main.
        #[arg(long)]
        schedule: bool,
        /// Run the after-ship gates on main.
        #[arg(long)]
        after_ship: bool,
    },
    /// The exact command and prompt of a role; with --run, launch it and write its step.
    Launch {
        id: String,
        /// checks, build, review, reading or seat.
        role: String,
        #[arg(long)]
        run: bool,
        /// A launch command with <model> and <prompt> (or <prompt file>), instead of the blueprint's.
        #[arg(long)]
        command: Option<String>,
        /// Start with a clean session.
        #[arg(long, requires = "why")]
        fresh: bool,
        /// The reason for a clean start.
        #[arg(long, requires = "fresh")]
        why: Option<String>,
        #[arg(long)]
        level: Option<String>,
        /// Seconds after which a launch that has written nothing is said to be quiet; it runs on to its timeout.
        #[arg(long, default_value_t = 60)]
        start_wait: u64,
        /// Seconds it may run; by default, the minutes the change has left.
        #[arg(long)]
        timeout: Option<u64>,
        /// How to read its output: claude, codex or plain (default: by its program).
        #[arg(long)]
        adapter: Option<String>,
        /// The part of a split reading: understood, breaks or spare (default: the next one unread).
        #[arg(long)]
        part: Option<String>,
    },
    /// Describe the merge request from the log, or record the ship once it is in the main branch.
    Ship {
        id: String,
        #[arg(long)]
        describe: bool,
        /// Record the ship once git shows the change's head in the main branch.
        #[arg(long = "done", num_args = 0..=1, default_missing_value = "main")]
        done: Option<String>,
        /// Commit the logs, the change's journal and the backlog on top of the change's branch.
        #[arg(long)]
        bookkeeping: bool,
        /// Ship by a local merge into the main branch, which the checkout is on.
        #[arg(long)]
        merge: bool,
    },
    /// The orchestrator's own steps in the blueprint's log: research, prepare, adjust, exam or explore.
    Step {
        /// blueprint
        id: String,
        /// research, prepare, adjust, exam or explore.
        step: String,
        #[command(flatten)]
        args: Box<c::StepArgs>,
    },
    /// The backlog: list, add, done, briefed, drop.
    Backlog {
        #[command(subcommand)]
        action: BacklogCmd,
    },
    /// Every open question to the person, oldest first.
    Waiting,
    /// Tables of metrics from the logs, the journals, the blueprint and git.
    Metrics {
        ids: Vec<String>,
        #[arg(long)]
        all: bool,
        #[arg(long, default_value = "json")]
        format: String,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        summary: bool,
        /// External environment totals, active human minutes and setup cost, in JSON.
        #[arg(long)]
        observations: Option<PathBuf>,
    },
}

#[derive(clap::Args)]
struct BriefCommand {
    id: String,
    /// An optional estimate of what the change may touch.
    #[arg(long, num_args = 1..)]
    paths: Vec<String>,
    /// The name of the agent coordinating this change.
    #[arg(long)]
    orchestrator: Option<String>,
    /// The goal this change serves.
    #[arg(long, conflicts_with = "stop")]
    goal: Option<String>,
    /// The kind of work this change does. Defaults to new.
    #[arg(long, conflicts_with = "stop", value_parser = ["new", "fix", "tidy", "text", "around", "checks", "undo", "debt"])]
    nature: Option<String>,
    /// The change retires something that used to be true. Give its description with --retirement.
    #[arg(long, conflicts_with = "stop")]
    retires: bool,
    /// What stops being true for users of the old behavior.
    #[arg(long, conflicts_with = "stop")]
    retirement: Option<String>,
    /// Drop the change, saying why: a brief step whose result is stopped.
    #[arg(long)]
    stop: Option<String>,
    /// With --stop, the whole message to the person, as a file: no question in it, and 150
    /// words at most. Required when the change's caps are spent and the person left it to you.
    #[arg(long, requires = "stop")]
    message: Option<String>,
    /// A color judgment raises it to; it never lowers the floor.
    #[arg(long)]
    color: Option<String>,
    #[arg(long, default_value = "")]
    why: String,
    #[arg(long)]
    level: Option<String>,
    #[arg(long)]
    skill_version: Option<String>,
    /// The person's request, word for word, kept in the brief step.
    #[arg(long)]
    request: Option<String>,
    /// The same, read from a file: a shell eats no quote of it.
    #[arg(long, conflicts_with = "request")]
    request_file: Option<String>,
    /// The shipped change this one fixes. An adjustment record must name that change.
    #[arg(long)]
    fixes: Option<String>,
    /// The shipped change this undo reverts.
    #[arg(long, conflicts_with = "stop")]
    undoes: Option<String>,
    /// The backlog item whose gate setup this change awaits in a gdd/1 blueprint.
    #[arg(long)]
    waits_for: Option<String>,
    /// For a change with no brief file that promises something: what changes for whoever
    /// uses the product. With --signal and --where, all three or none.
    #[arg(long)]
    expected: Option<String>,
    /// What will show it, from where the builder can't write.
    #[arg(long)]
    signal: Option<String>,
    /// Where it will be looked at.
    #[arg(long = "where")]
    place: Option<String>,
    /// At a change's first brief, why its request is one thing. Give one line with at least
    /// three words and no placeholders. A first yellow or red brief of nature new or debt
    /// needs this, --part-of or a recorded answer about parts, unless it retires an outcome
    /// or fixes a shipped change.
    #[arg(long, conflicts_with = "part_of")]
    one_thing: Option<String>,
    /// At a change's first brief, the change whose log holds the person's answer to the
    /// question of parts this one is part of.
    #[arg(long)]
    part_of: Option<String>,
    /// The brief and its scenarios, as sealed.
    files: Vec<String>,
}

#[derive(Subcommand)]
enum BacklogCmd {
    List,
    Add {
        id: String,
        /// Add an item for setting up gates, with a reserved setup id.
        #[arg(long)]
        setup: bool,
        #[arg(long)]
        what: String,
        #[arg(long, required_unless_present = "when")]
        color: Option<String>,
        /// Surface a waiting check at the next release or on touch:<pathspec>.
        #[arg(long, conflicts_with = "setup")]
        when: Option<String>,
        #[arg(long, default_value = "")]
        phase: String,
    },
    Done {
        id: String,
        /// The person confirming the item was delivered outside GDD.
        #[arg(long, requires = "why")]
        who: Option<String>,
        /// Why it is done, in their words.
        #[arg(long, requires = "who")]
        why: Option<String>,
    },
    Briefed {
        id: String,
        #[arg(long)]
        brief: String,
    },
    /// A person decided not to build it: the item is dropped, with why.
    Drop {
        id: String,
        /// The person who dropped it.
        #[arg(long)]
        who: String,
        /// Why, in their words.
        #[arg(long)]
        why: String,
        /// What it was, for an item the backlog doesn't hold, or to say it again.
        #[arg(long)]
        what: Option<String>,
    },
}

fn pairs(v: &[String]) -> Vec<(String, String)> {
    v.iter()
        .map(|x| {
            let (a, b) = x.split_once('=').unwrap_or((x, ""));
            (a.to_string(), b.to_string())
        })
        .collect()
}

/// A call clap can't parse ends as every other failure does, with its usage as the way on; help
/// and the version print as clap prints them (decision 223).
fn refused_by_clap(e: clap::Error, raw: &[String]) -> ! {
    use clap::error::ErrorKind::{DisplayHelp, DisplayHelpOnMissingArgumentOrSubcommand, DisplayVersion};
    if matches!(e.kind(), DisplayHelp | DisplayHelpOnMissingArgumentOrSubcommand | DisplayVersion) {
        e.exit()
    }
    let said = e.render().to_string();
    let why = said.lines().next().unwrap_or_default().trim_start_matches("error: ");
    let command = raw.iter().find(|a| Cli::command().find_subcommand(a.as_str()).is_some());
    let usage = said.lines().find_map(|l| l.strip_prefix("Usage: ")).map(str::to_string);
    let usage = usage.unwrap_or_else(|| format!("gdd {}--help", command.map_or(String::new(), |c| format!("{c} "))));
    let mut fail = gdd::Fail::usage(why);
    fail.lines.push(format!("instead: {usage}"));
    fail.instead = Some(usage.into());
    let out = gdd::Out::new(command.map_or("gdd", String::as_str)).with_fail(fail);
    if command.is_some_and(|c| c == "run") {
        run_failure(out);
    }
    print!("{}", out.render());
    std::process::exit(out.code)
}

impl Cmd {
    fn guarded(&self, mode: &str) -> bool {
        if mode == "judge" {
            return !matches!(self, Self::Next { .. } | Self::Waiting | Self::Limits { .. } | Self::Usage { .. });
        }
        self.person_decision().is_some()
            || matches!(self, Self::Run { .. } | Self::Judge { .. })
            || mode == "role"
                && matches!(
                    self,
                    Self::Launch { .. } | Self::Seal { .. } | Self::Brief(_)
                    | Self::Report { check: false, .. } | Self::Ship { .. } | Self::Close { .. }
                    | Self::Ask { .. } | Self::Correct { .. } | Self::Inventory { .. }
                    | Self::Gates { only: None, list: false, .. }
                    | Self::Backlog { action: BacklogCmd::Add { .. } | BacklogCmd::Done { .. }
                        | BacklogCmd::Briefed { .. } | BacklogCmd::Drop { .. } }
                )
    }

    // The inner None means the decision belongs to the project or a goal shared by changes.
    fn person_decision(&self) -> Option<Option<&str>> {
        match self {
            Self::Approve { id, .. } | Self::Waiver { id, .. } | Self::Seat { id, .. }
            | Self::Lower { id, .. } | Self::Confirm { id, .. } | Self::Correct { id, void: true, .. }
            | Self::Correct { id, undo: Some(_), .. }
            | Self::Answer { id, .. } | Self::Step { id, .. } | Self::Ship { id, describe: false, .. }
            | Self::Backlog { action: BacklogCmd::Drop { id, .. } | BacklogCmd::Done { id, who: Some(_), .. } }
                => Some(Some(id)),
            Self::Brief(_) | Self::Backlog { action: BacklogCmd::Add { .. } } => Some(None),
            Self::UpgradeBlueprint { .. } | Self::Goal { .. } | Self::Release { .. }
            | Self::Close { verdict: Some(_), .. } => Some(None),
            _ => None,
        }
    }
}

fn run_failure(out: gdd::Out) -> ! {
    println!("{}", c::stopped_from(&out, "", ""));
    eprint!("{}", out.render_human());
    std::process::exit(out.code)
}

fn automation_failure(name: &str, fail: gdd::Fail) -> ! {
    let out = gdd::Out::new(name).with_fail(fail);
    if name == "run" {
        run_failure(out);
    }
    print!("{}", out.render());
    std::process::exit(out.code)
}

fn main() {
    let started = std::time::Instant::now();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let matches = Cli::command().try_get_matches().unwrap_or_else(|e| refused_by_clap(e, &raw));
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| refused_by_clap(e, &raw));
    let name = matches.subcommand_name().unwrap_or("gdd");
    let mode = std::env::var(c::AUTOMATION).ok();
    if let Some(mode) = mode.as_deref()
        && cli.command.guarded(mode)
    {
        automation_failure(name, c::automation_refusal(name));
    }
    if cli.no_journal || mode.as_deref() == Some("judge") {
        // SAFETY: set before any thread starts; the journal reads it once at the end.
        unsafe { std::env::set_var("GDD_NO_JOURNAL", "1") };
    }
    let ctx = Ctx {
        root: cli.root.clone(),
        env: cli.env.clone(),
        branch: cli.branch.clone(),
        head: cli.head.clone(),
    };
    if let Some(id) = cli.command.person_decision()
        && let Err(fail) = c::automation_guard(&ctx, id, name)
    {
        automation_failure(name, fail);
    }
    // Usage hooks and a verify that asked for no git can work without consulting git.
    let without_git = matches!(&cli.command, Cmd::Verify { no_git: true, .. } | Cmd::Usage { .. });
    if !without_git && let Some(fail) = c::git_reads(&ctx) {
        let out = gdd::out::Out::new(matches.subcommand_name().unwrap_or("gdd")).with_fail(fail);
        if matches!(cli.command, Cmd::Run { .. }) {
            run_failure(out);
        }
        print!("{}", out.render());
        std::process::exit(out.code);
    }
    let automation = match &cli.command {
        Cmd::Run { id, .. } | Cmd::Launch { id, run: true, .. } | Cmd::Judge { id, .. } => {
            Some(c::begin_automation(&ctx, id).unwrap_or_else(|fail| automation_failure(name, fail)))
        }
        _ => None,
    };
    if let Cmd::Run { id, max_steps } = &cli.command {
        if let Err(fail) = gdd::journal::check_path(&ctx.root, Some(id)) {
            drop(automation);
            run_failure(gdd::Out::new("run").with_fail(fail));
        }
        // SAFETY: this binary has not started any threads. Child commands inherit the guard.
        unsafe { std::env::set_var(c::AUTOMATION, "run") };
        let mut out = gdd::Out::new("run");
        let code = c::run_cmd(&ctx, id, *max_steps, std::io::stdout().lock(), &mut out).unwrap_or_else(|e| {
            eprintln!("the event stream could not be written: {e}");
            1
        });
        out.code = code;
        if let Err(fail) = gdd::journal::record(&ctx.root, Some(id), "run", &gdd::journal::sanitize(&raw, &[]), started.elapsed().as_millis(), &out) {
            drop(automation);
            run_failure(out.with_fail(fail));
        }
        eprint!("{}", c::finish_run_ship(&ctx, &mut out));
        drop(automation);
        std::process::exit(code);
    }
    let (name, id, mut out) = match &cli.command {
        Cmd::Run { .. } => unreachable!("run streams its own output"),
        Cmd::Judge { id, kind, with, stories } => (
            "judge", Some(id.clone()), c::judge_cmd(&ctx, id, kind, with.as_deref(), stories.as_deref()),
        ),
        Cmd::Next { id } => ("next", id.clone(), c::next(&ctx, id.as_deref())),
        Cmd::UpgradeBlueprint { split } => ("upgrade-blueprint", None, c::upgrade_blueprint(&ctx, *split)),
        Cmd::Log { id, event } => ("log", Some(id.clone()), c::log_event(&ctx, id, event)),
        Cmd::Ask { id, of, what, message } => ("ask", Some(id.clone()), c::ask(&ctx, id, of, what, message.as_deref())),
        Cmd::Answer { id, words, yes, parts, question, by, changes_goal } => (
            "answer", Some(id.clone()), match question {
                Some(line) => c::answer_role(&ctx, id, *line, words, by.as_deref(), *changes_goal),
                None => c::answer(&ctx, id, words, parts, *yes),
            }
        ),
        Cmd::Close {
            id,
            verdict,
            who,
            place,
            saw,
            missing_gate,
            then,
        } => (
            "close",
            Some(id.clone()),
            c::close(
                &ctx,
                id,
                &c::CloseArgs {
                    verdict: verdict.as_deref(),
                    who: who.as_deref(),
                    place: place.as_deref(),
                    saw: saw.as_deref(),
                    missing_gate: missing_gate.as_deref(),
                    then: then.as_deref(),
                },
            ),
        ),
        Cmd::Release { place, at } => (
            "release",
            Some("blueprint".to_string()),
            c::release(&ctx, place.as_deref(), at.as_deref()),
        ),
        Cmd::Approve {
            id,
            of,
            version,
            who,
            place,
            ask,
            proof,
            why,
            files,
        } => (
            "approve",
            Some(id.clone()),
            c::approve(
                &ctx,
                id,
                &c::Approval {
                    of,
                    version: *version,
                    who,
                    place,
                    ask: *ask,
                    files,
                    proof: proof.as_deref(),
                    why: why.as_deref(),
                },
            ),
        ),
        Cmd::Waiver {
            id,
            who,
            check,
            why,
            backlog,
            limit,
            to,
            place,
            at,
        } => (
            "waiver",
            Some(id.clone()),
            c::waiver(
                &ctx,
                id,
                &c::Waiver {
                    who,
                    check,
                    why,
                    backlog: backlog.as_deref(),
                    limit: limit.as_deref(),
                    to: *to,
                    place: place.as_deref(),
                    at: at.as_deref(),
                },
            ),
        ),
        Cmd::Seat { id, agent, who, why } => (
            "seat", Some(id.clone()), c::seat(&ctx, id, agent, who, why),
        ),
        Cmd::Lower { id, to, who, why } => {
            ("lower", Some(id.clone()), c::lower(&ctx, id, to, who, why))
        }
        Cmd::Correct {
            id,
            line,
            undo,
            void,
            who,
            why,
            what,
        } => (
            "correct",
            Some(id.clone()),
            c::correct(&ctx, id, *line, what.as_deref(), *void, who.as_deref(), why.as_deref(), undo.as_deref()),
        ),
        Cmd::Goal { id, what, know, place } => (
            "goal",
            Some("blueprint".into()),
            c::goal(&ctx, id, what, know, place),
        ),
        Cmd::Brief(args) => (
            "brief",
            Some(args.id.clone()),
            c::brief(
                &ctx,
                &args.id,
                &c::BriefArgs {
                    paths: &args.paths,
                    orchestrator: args.orchestrator.as_deref(),
                    goal: args.goal.as_deref(),
                    nature: args.nature.as_deref(),
                    retires: args.retires,
                    retirement: args.retirement.as_deref(),
                    color: args.color.as_deref(),
                    why: &args.why,
                    files: &args.files,
                    level: args.level.as_deref(),
                    skill_version: args.skill_version.as_deref(),
                    request: args.request.as_deref(),
                    request_file: args.request_file.as_deref(),
                    stop: args.stop.as_deref(),
                    fixes: args.fixes.as_deref(),
                    undoes: args.undoes.as_deref(),
                    waits_for: args.waits_for.as_deref(),
                    promise: [args.expected.as_deref(), args.signal.as_deref(), args.place.as_deref()],
                    one_thing: args.one_thing.as_deref(),
                    part_of: args.part_of.as_deref(),
                    message: args.message.as_deref(),
                },
            ),
        ),
        Cmd::Report {
            id,
            step,
            file,
            model,
            level,
            seconds,
            tokens,
            tokens_read,
            proofs,
            claims,
            closed,
            went,
            from,
            check,
        } => {
            let text = if file == "-" {
                let mut s = String::new();
                let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut s);
                Ok(s)
            } else {
                // As bytes: a last message with a stray byte is read, with a mark for it.
                std::fs::read(file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            };
            // The file the layer named for the role's last message, when the role wrote none.
            let named = std::path::Path::new(file).file_name().is_some_and(|name| name == "last-message.md");
            let none_written = named && text.as_ref().map_or(true, |t| t.trim().is_empty());
            let text = match none_written {
                true => Err(std::io::Error::other("the role wrote no last message there")),
                false => text,
            };
            let out = match text {
                Ok(t) => c::report(
                    &ctx,
                    id,
                    step,
                    &t,
                    &c::ReportArgs {
                        model: model.clone(),
                        level: level.clone(),
                        seconds: *seconds,
                        tokens: *tokens,
                        tokens_read: *tokens_read,
                        proofs: proofs.clone(),
                        claims: claims.clone(),
                        closed: (!closed.is_empty()).then(|| closed.join(",")),
                        went: pairs(went),
                        codex_thread: None,
                        session: None,
                        launch_reviewed: None,
                        launch_part: None,
                        launched: false,
                        from: from.clone(),
                        check: *check,
                        report_file: (file != "-").then(|| file.clone()),
                    },
                ),
                Err(e) if named => gdd::Out::new("report").with_fail(gdd::Fail::missing(
                    file.clone(),
                    format!("{file}: {e}. Report its last message from a file of your own, whole and as it came: gdd report {id} {step} <a file or ->"),
                )),
                Err(e) => gdd::Out::new("report").with_fail(gdd::Fail::missing(
                    file.clone(),
                    format!("{file}: the role's last message can't be read: {e}"),
                )),
            };
            ("report", Some(id.clone()), out)
        }
        Cmd::Prove { id, gate, check, to, scenario, example, variation, test, wrong, on, failed, deviation, again, build, command } => (
            "prove",
            Some(id.clone()),
            c::prove(&ctx, id, &c::Proving {
                gate,
                check,
                to,
                named: vec![
                    ("scenario", scenario.as_deref()),
                    ("example", example.as_deref()),
                    ("variation", variation.as_deref()),
                    ("test", test.as_deref()),
                    ("wrong", wrong.as_deref()),
                ],
                on: on.as_deref(),
                failed: failed.as_deref(),
                deviation: deviation.as_deref(),
                command,
                again: again.as_deref(),
                build: *build,
            }),
        ),
        Cmd::Limits { id } => ("limits", Some(id.clone()), c::limits_cmd(&ctx, id)),
        Cmd::Verify { ids, all, no_git } => (
            "verify",
            if ids.len() == 1 {
                Some(ids[0].clone())
            } else {
                None
            },
            c::verify_cmd(&ctx, ids, *all, *no_git),
        ),
        Cmd::Color { id, paths, draft } => (
            "color",
            id.clone(),
            c::color_cmd(&ctx, id.as_deref(), paths, *draft),
        ),
        Cmd::Zones => ("zones", None, c::zones_cmd(&ctx)),
        Cmd::Seal {
            id,
            files,
            merge_main,
        } => (
            "seal",
            Some(id.clone()),
            c::seal_cmd(&ctx, id, files, *merge_main),
        ),
        Cmd::Gates { id, at, install, only, list, whole, schedule, after_ship: _ } => {
            let (id, out) = match id {
                Some(id) => (id.as_str(), c::gates_cmd(&ctx, id, at.as_deref(), only.as_deref(), *list, *install)),
                None => {
                    let trigger = if *whole { "whole" } else if *schedule { "schedule" } else { "after-ship" };
                    ("blueprint", c::project_gates_cmd(&ctx, trigger, at.as_deref()))
                }
            };
            ("gates", Some(id.into()), out)
        }
        Cmd::Launch {
            id,
            role,
            run,
            command,
            fresh: _,
            why,
            level,
            start_wait,
            timeout,
            adapter,
            part,
        } => (
            "launch",
            Some(id.clone()),
            c::launch_cmd(
                &ctx,
                id,
                role,
                &c::LaunchArgs {
                    run: *run,
                    command: command.clone(),
                    fresh: why.clone(),
                    level: level.clone(),
                    start_wait: Duration::from_secs(*start_wait),
                    timeout: timeout.map(Duration::from_secs),
                    adapter: adapter.clone(),
                    part: part.clone(),
                    limit_wait: Duration::from_secs(5 * 60),
                },
            ),
        ),
        Cmd::Ship {
            id,
            describe,
            done,
            bookkeeping,
            merge,
        } => {
            let out = match (describe, done, bookkeeping, merge) {
                (true, None, false, false) => c::ship_describe(&ctx, id),
                (false, Some(w), false, false) => c::ship_done(&ctx, id, w),
                (false, None, true, false) => c::ship_bookkeeping(&ctx, id),
                (false, None, false, true) => c::ship_merge(&ctx, id),
                _ => gdd::Out::new("ship").with_fail(gdd::Fail::usage(
                    "one of: gdd ship <id> --describe, --bookkeeping, --merge, or --done <where>",
                )),
            };
            ("ship", Some(id.clone()), out)
        }
        Cmd::Step { id, step, args } => {
            ("step", Some(id.clone()), c::step_cmd(&ctx, id, step, args))
        }
        Cmd::Backlog { action } => match action {
            BacklogCmd::List => ("backlog", None, c::backlog_list(&ctx)),
            BacklogCmd::Add {
                id,
                setup,
                what,
                color,
                phase,
                when,
            } => (
                "backlog",
                None,
                c::backlog_add(&ctx, id, what, color.as_deref().unwrap_or("yellow"), phase, *setup, when.as_deref()),
            ),
            BacklogCmd::Done { id, who, why } => (
                "backlog",
                None,
                c::backlog_set(&ctx, id, "done", None, who.as_deref().zip(why.as_deref())),
            ),
            BacklogCmd::Briefed { id, brief } => (
                "backlog",
                None,
                c::backlog_set(&ctx, id, "briefed", Some(brief), None),
            ),
            BacklogCmd::Drop { id, who, why, what } => (
                "backlog",
                None,
                c::backlog_drop(&ctx, id, who, why, what.as_deref()),
            ),
        },
        Cmd::Confirm { id, scenario, who } => ("confirm", Some(id.clone()), c::confirm(&ctx, id, scenario, who)),
        Cmd::Sitting => ("sitting", None, c::sitting(&ctx)),
        Cmd::Usage { environment, session, from, to, model, input, output, cache_read, cache_write, seconds } => (
            "usage", None, c::usage(&ctx, &c::UsageArgs {
                environment, session, from, to, model: model.as_deref(), input: *input, output: *output,
                cache_read: *cache_read, cache_write: *cache_write, seconds: *seconds,
            }),
        ),
        Cmd::Inventory { commands } => ("inventory", None, c::inventory(&ctx, commands)),
        Cmd::Waiting => ("waiting", None, c::waiting(&ctx)),
        Cmd::Metrics {
            ids,
            all,
            format,
            out,
            summary,
            observations,
        } => {
            let ids = if *all { vec![] } else { ids.clone() };
            (
                "metrics",
                None,
                c::metrics_cmd(
                    &ctx,
                    &c::MetricsArgs {
                        ids: &ids,
                        format,
                        out: out.as_deref(),
                        summary: *summary,
                        observations: observations.as_deref(),
                    },
                ),
            )
        }
    };
    let args = gdd::journal::sanitize(
        &raw,
        &[
            "--what",
            "--who",
            "--why",
            "--where",
            "--command",
            "--done",
            "--request",
            "--retirement",
            "--undo",
            "--expected",
            "--signal",
            "--stop",
            "--one-thing",
            "--caught",
            "--crack",
            "--catches",
            "--cost",
            "--caught-by",
            "--expected-gate",
            "--expected-check",
            "--scenario",
            "--proposal",
            "--probe",
            "--levels",
            "--from",
        ],
    );
    // A check of a report writes nothing, a role's own look before it hands the report in.
    if !matches!(cli.command, Cmd::Gates { list: true, .. } | Cmd::Usage { .. } | Cmd::Report { check: true, .. })
        && let Err(fail) = gdd::journal::record(
            &ctx.root,
            if out.facts.get("goal_id").is_some_and(serde_json::Value::is_string) && name == "close" { None } else { id.as_deref() },
            name,
            &args,
            started.elapsed().as_millis(),
            &out,
        )
        && out.refused.as_deref() != Some("unsafe-path")
    {
        out = out.with_fail(fail);
    }
    // What waits for the journal, such as the commit of a ship's bookkeeping, then the output.
    gdd::commands::finish(&ctx, &mut out);
    match out.data.take() {
        Some(data) => {
            print!("{data}");
            eprint!("{}", out.render());
        }
        None => print!("{}", out.render()),
    }
    drop(automation);
    std::process::exit(out.code);
}
