mod common;
use common::*;
use serde_json::{Value, json};

const REQUEST: &str = "Show the search field.";

fn events(run: &Run) -> Vec<Value> {
    run.out
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn brief(r: &Repo, id: &str) {
    let b = r.gdd(&[
        "brief",
        id,
        "--paths",
        "src/ui/page.txt",
        "--request",
        REQUEST,
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
}

fn judgment_repo(read_only: bool) -> Repo {
    let r = Repo::new();
    let script = r.path(".gdd/judge");
    let launch = format!("sh '{}' <model> <prompt file>", script.display());
    let blueprint = if read_only {
        BLUEPRINT.replace(
            "    light: model-a",
            &format!("    read_only: {launch}\n    light: model-a"),
        )
    } else {
        BLUEPRINT.replace("the Agent tool, with its model field", &launch)
    };
    r.write("gdd/blueprint.md", &blueprint);
    r.commit("Configure a fake model");
    r
}

fn question(r: &Repo, id: &str, role: &str, what: &str, result: &str) -> usize {
    let commit = r.git(&["rev-parse", "main"]);
    let proof = serde_json::json!({"what": "accessibility label", "commit": commit, "result": result,
        "command": "sh tests/run.sh", "output": r.measurement_output()});
    let q = r.report(
        id,
        role,
        &format!("```gdd-report\nskill: gdd-{role}\nquestion: {what}\nproof: {proof}\n```"),
        &[],
    );
    assert_eq!(q.code, 0, "{}", q.out);
    q.facts["line"].as_u64().unwrap() as usize
}

fn refused(run: &Run, reason: &str) {
    assert_eq!(run.facts["refused"], reason, "{}", run.out);
    assert!(run.facts["why"].is_string(), "{}", run.out);
    assert!(run.facts["instead"].is_string(), "{}", run.out);
}

#[test]
#[cfg(unix)]
fn the_run_lock_guards_person_commands_without_the_environment_marker() {
    let r = judgment_repo(true);
    brief(&r, "search");
    question(
        &r,
        "search",
        "build",
        "What is the label?",
        "On v1 there were two names. Repeat with the accessibility check.",
    );
    let before = r.gdd(&["limits", "search"]);
    let denied = r.dir.path().join("denied");
    r.write(".gdd/judge", &format!(r#"
for cmd in waiver approve lower correct upgrade-blueprint brief; do
    case "$cmd" in
        waiver) set -- search --who Person --gate rounds_per_change --why test --backlog extra --limit rounds_per_change --to 99 ;;
        approve) set -- search --of brief --who Person --where here ;;
        lower) set -- search --to green --who Person --why test ;;
        correct) set -- search --line 1 --void --who Person --why test ;;
        brief) set -- search --paths src/ui/page.txt --request '{REQUEST}' ;;
        *) set -- ;;
    esac
    env -u GDD_AUTOMATION -u GDD_RUNS_DIR -u TMPDIR '{BIN}' --root '{root}' "$cmd" "$@" >> '{denied}' 2>&1
done
printf '%s\n' '{{"decision":"answer","text":"Search."}}'
"#, root = r.root.display(), denied = denied.display()));
    let output = r.gdd(&["run", "search", "--max-steps", "1"]);
    assert!(
        events(&output).iter().any(|e| e["event"] == "done"),
        "{}",
        output.err
    );
    let output = std::fs::read_to_string(denied).unwrap();
    let refusals: Vec<Value> = output
        .lines()
        .filter_map(|line| serde_json::from_str(line.strip_prefix("gdd ")?).ok())
        .collect();
    assert_eq!(refusals.len(), 6, "{output}");
    for refusal in refusals {
        assert_eq!(refusal["refused"], "automation-guard", "{output}");
        assert!(
            refusal["why"].is_string() && refusal["instead"].is_string(),
            "{output}"
        );
    }
    assert_eq!(
        r.gdd(&["limits", "search"]).facts["caps"],
        before.facts["caps"]
    );
    let waiver = r.gdd(&[
        "waiver",
        "search",
        "--who",
        "Person",
        "--gate",
        "rounds_per_change",
        "--why",
        "test",
        "--backlog",
        "extra",
        "--limit",
        "rounds_per_change",
        "--to",
        "99",
    ]);
    assert_eq!(waiver.code, 0, "{}", waiver.out);
}

fn role_repo() -> Repo {
    Repo::with(&BLUEPRINT.replace(
        "the Agent tool, with its model field",
        "sh .gdd/fake-launch <model> <prompt>",
    ))
}

#[test]
#[cfg(unix)]
fn a_standalone_role_has_a_marker_and_cannot_brief_another_change() {
    let r = role_repo();
    brief(&r, "envcheck");
    let b = r.gdd(&["brief", "other", "--nature", "text", "--paths", "src/ui/page.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    let other = r.log_lines("other");
    let observed = r.dir.path().join("role-env");
    let responses = r.dir.path().join("role-responses");
    r.write(".gdd/fake-launch", &format!(r#"
printf '%s\n' "${{GDD_AUTOMATION-unset}}" > '{observed}'
exec > '{responses}'
printf 'started\n' >&2
'{BIN}' --root '{root}' brief envcheck --paths src/ui/page.txt --request '{REQUEST}'
env -u GDD_AUTOMATION '{BIN}' --root '{root}' brief envcheck --paths src/ui/page.txt --request '{REQUEST}'
env -u GDD_AUTOMATION '{BIN}' --root '{root}' brief other --paths src/ui/page.txt --request '{REQUEST}'
"#, root = r.root.display(), observed = observed.display(), responses = responses.display()));
    let n = r.gdd(&["next", "envcheck"]);
    let cmd = n.facts["state"]["next"]["command"].as_str().unwrap();
    assert_eq!(cmd, "gdd launch envcheck build --run");
    r.gdd(&cmd.split_whitespace().skip(1).collect::<Vec<_>>());
    assert_eq!(std::fs::read_to_string(observed).unwrap().trim(), "role");
    let stdout = std::fs::read_to_string(responses).unwrap();
    assert_eq!(
        stdout.matches("\"refused\":\"automation-guard\"").count(),
        3,
        "{stdout}"
    );
    assert_eq!(r.log_lines("other"), other, "{stdout}");
}

#[test]
fn a_judgment_requires_a_read_only_launch() {
    for read_only in [true, false] {
        let r = judgment_repo(read_only);
        brief(&r, "search");
        r.write(
            ".gdd/judge",
            "printf '%s\n' '{\"decision\":\"nature\",\"nature\":\"text\",\"text\":\"Words only.\"}'\n",
        );
        let before = r.log_lines("search");
        let result = r.gdd(&["judge", "search", "nature"]);
        if !read_only {
            refused(&result, "judgment-read-only");
            let instead = result.facts["instead"].as_str().unwrap();
            assert!(instead.contains("levels.fake") && instead.contains("read_only") && instead.contains("approve"), "{instead}");
            assert_eq!(r.log_lines("search"), before);
            continue;
        }
        assert_eq!(result.code, 0, "{}", result.out);
        let after = r.log_lines("search");
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(after.last().unwrap()["judgment"]["nature"], "text");
    }
}


/// A judgment that fails says how it ended: its exit code, and the last line it wrote to its
/// errors, where "exit Some(126)" said nothing of why.
#[test]
fn a_failed_judgment_says_how_it_ended() {
    let r = judgment_repo(true);
    brief(&r, "search");
    r.write(".gdd/judge", "echo 'some noise' >&2\necho 'env: node: Argument list too long' >&2\nexit 126\n");
    let result = r.gdd(&["judge", "search", "nature"]);
    assert!(result.has("launch stopped"), "{}", result.out);
    let why = result.facts["why"].as_str().unwrap();
    assert!(why.contains("exited with code 126"), "{why}");
    assert!(why.contains("env: node: Argument list too long") && !why.contains("noise"), "{why}");
}

/// A judgment's prompt too long for an argument goes on its standard input, and a path after it
/// in the launch still resolves from the project's root.
#[test]
fn a_judgment_prompt_too_long_for_an_argument_goes_on_standard_input() {
    let r = Repo::new();
    let seen = r.dir.path().join("stdin.txt");
    r.write(
        "gdd/blueprint.md",
        &BLUEPRINT.replace("    light: model-a", "    read_only: sh .gdd/judge <model> <prompt> .gdd/marker\n    light: model-a"),
    );
    r.write(
        "gdd/decisions.md",
        &format!("# Decisions\n\n## Delegated decisions\n\n- \"Decide it yourself.\" Scope: {}\n", "how it looks, ".repeat(10_000)),
    );
    r.commit("A long delegation");
    r.write(".gdd/marker", "");
    r.write(
        ".gdd/judge",
        &format!("test $# -eq 2 && test -f \"$2\" || exit 7\ncat > '{}'\nprintf '%s\\n' '{{\"decision\":\"nature\",\"nature\":\"text\",\"text\":\"Words only.\"}}'\n", seen.display()),
    );
    brief(&r, "search");
    let result = r.gdd(&["judge", "search", "nature"]);
    assert_eq!(result.code, 0, "{}", result.out);
    assert!(result.has("it goes on standard input"), "{}", result.out);
    let seen = std::fs::read_to_string(seen).unwrap();
    assert!(seen.starts_with("One GDD judgment (nature)") && seen.contains("how it looks, how"), "{}", &seen[..200]);
}

#[test]
fn automation_cannot_record_a_briefs_request() {
    let r = Repo::new();
    brief(&r, "search");
    let before = r.log_lines("search");
    let result = run_gdd(
        &r.root,
        &[
            "brief",
            "search",
            "--paths",
            "src/ui/page.txt",
            "--request",
            "Remove the search field.",
        ],
        &[("GDD_AUTOMATION", "run")],
    );
    refused(&result, "automation-guard");
    assert_eq!(r.log_lines("search"), before);
}

#[test]
fn the_request_stays_word_for_word_after_brief_approval() {
    let r = Repo::new();
    let [brief, feature] = sealed_brief(&r, "fonts");
    let args = [
        "brief",
        "fonts",
        brief.as_str(),
        feature.as_str(),
        "--paths",
        "src/core/app.txt",
    ];
    let recorded = r.gdd(&[args.as_slice(), &["--request", REQUEST]].concat());
    assert_eq!(recorded.code, 0, "{}", recorded.out);
    let approved = r.gdd(&[
        "approve",
        "fonts",
        "--of",
        "brief",
        "--who",
        "Pat",
        "--where",
        "conversation",
        &feature,
    ]);
    assert_eq!(approved.code, 0, "{}", approved.out);
    let before = r.log_lines("fonts");
    let old_next = r.gdd(&["next", "fonts"]).facts["state"]["next"].clone();
    r.write("other-request.txt", "Remove the search field.\n");
    let file = r.path("other-request.txt");
    for extra in [
        ["--request", "Remove the search field."],
        ["--request-file", file.to_str().unwrap()],
    ] {
        let changed = r.gdd(&[args.as_slice(), &extra].concat());
        refused(&changed, "request-recorded");
        assert!(
            changed.facts["instead"]
                .as_str()
                .unwrap()
                .contains("gdd goal")
        );
        assert_eq!(r.log_lines("fonts"), before);
        assert_eq!(r.gdd(&["next", "fonts"]).facts["state"]["next"], old_next);
    }
    let same = r.gdd(&[args.as_slice(), &["--request", REQUEST]].concat());
    assert_eq!(same.code, 0, "{}", same.out);
}

#[test]
fn the_request_in_an_older_sealed_brief_also_stays_fixed() {
    let r = Repo::new();
    yellow_brief(&r, "fonts", "src/core/app.txt");
    let approved = r.gdd(&[
        "approve",
        "fonts",
        "--of",
        "brief",
        "--who",
        "Pat",
        "--where",
        "conversation",
        "features/fonts.feature",
    ]);
    assert_eq!(approved.code, 0, "{}", approved.out);
    let before = r.log_lines("fonts");
    let changed = r.gdd(&[
        "brief",
        "fonts",
        "gdd/briefs/fonts.md",
        "features/fonts.feature",
        "--paths",
        "src/core/app.txt",
        "--request",
        "Remove the search field.",
    ]);
    refused(&changed, "request-recorded");
    assert_eq!(r.log_lines("fonts"), before);
}

#[test]
fn a_coordinator_or_participant_cannot_approve_lower_or_void() {
    let r = Repo::new();
    let [brief, feature] = sealed_brief(&r, "fonts");
    let b = r.gdd(&[
        "brief",
        "fonts",
        &brief,
        &feature,
        "--paths",
        "src/ui/page.txt",
        "--color",
        "yellow",
        "--why",
        "Broader behavior needs a review.",
        "--orchestrator",
        "Orc",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
    let approve = |who| {
        r.gdd(&[
            "approve",
            "fonts",
            "--of",
            "brief",
            "--who",
            who,
            "--where",
            "conversation",
            &feature,
        ])
    };
    refused(&approve("orc"), "own-decision");
    let approved = approve("Person");
    assert_eq!(approved.code, 0, "{}", approved.out);
    let stop = report_text(
        "gdd-checks",
        "stopped",
        "CANNOT: src/lib/fonts.ts:20 needs a fixture.",
    )
    .replace("result: stopped", "result: stopped\nagent: Reviewer");
    let written = r.report("fonts", "checks", &stop, &[]);
    assert_eq!(written.code, 0, "{}", written.out);
    let line = written.facts["line"].as_u64().unwrap().to_string();
    for who in ["Orc", "Reviewer"] {
        refused(&approve(who), "own-decision");
        refused(
            &r.gdd(&[
                "lower",
                "fonts",
                "--to",
                "green",
                "--who",
                who,
                "--why",
                "looked at the paths",
            ]),
            "own-decision",
        );
        refused(
            &r.gdd(&[
                "correct",
                "fonts",
                "--line",
                &line,
                "--void",
                "--who",
                who,
                "--why",
                "false stop",
            ]),
            "own-decision",
        );
    }
    let corrected = r.gdd(&[
        "correct",
        "fonts",
        "--line",
        &line,
        "--void",
        "--who",
        "Person",
        "--why",
        "false stop",
    ]);
    assert_eq!(corrected.code, 0, "{}", corrected.out);
}

#[test]
fn a_citation_of_a_sealed_scenario_can_be_clarified_within_the_goal() {
    let r = judgment_repo(true);
    r.write(
        ".gdd/judge",
        "printf '%s\n' '{\"decision\":\"answer\",\"text\":\"Search.\"}'\n",
    );
    for (id, what, proof) in [
        (
            "label",
            "Can `@id:label-1` say Find?",
            "I tested on v1 and saw Search.",
        ),
        (
            "help",
            "Can we change the text?",
            "features/help.feature:4:2",
        ),
    ] {
        let [brief, feature] = sealed_brief(&r, id);
        let b = r.gdd(&[
            "brief",
            id,
            &brief,
            &feature,
            "--paths",
            "src/ui/page.txt",
            "--request",
            REQUEST,
        ]);
        assert_eq!(b.code, 0, "{}", b.out);
        let line = question(&r, id, "checks", what, proof);
        assert_eq!(r.log_lines(id)[line - 1]["person_required"], false);
        let before = r.git(&["rev-parse", &format!("gdd-seal/{id}")]);
        let answer = r.gdd(&["judge", id, "answer"]);
        assert_eq!(answer.code, 0, "{}", answer.out);
        assert!(answer.facts["answer_line"].is_number(), "{}", answer.out);
        assert_eq!(r.git(&["rev-parse", &format!("gdd-seal/{id}")]), before);
    }
}

#[test]
fn waiting_names_each_change_it_cannot_read() {
    let r = Repo::new();
    for id in ["broken-one", "broken-two"] {
        r.write(&format!("gdd/log/{id}.jsonl"), "{}\n");
    }
    r.write("gdd/blueprint.md", "---\nlevels: [\n---\n");
    r.commit("Break the blueprint");
    let output = r.gdd(&["waiting"]);
    assert!(
        output.has("broken-one") && output.has("broken-two"),
        "{}",
        output.out
    );
    assert!(
        !output.has("nothing waits for the person"),
        "{}",
        output.out
    );
    assert_eq!(
        output.facts["errors"].as_array().unwrap().len(),
        2,
        "{}",
        output.out
    );
}

#[test]
fn a_plain_roles_stdout_is_a_report_attempt_even_if_it_mentions_a_limit() {
    let r = role_repo();
    r.write(".gdd/fake-launch", "printf '%s\n' 'usage limit reached'\n");
    brief(&r, "search");
    let launch = r.gdd(&["launch", "search", "build", "--run"]);
    assert_ne!(
        launch.facts["refused"], "tool-unavailable",
        "{}",
        launch.out
    );
    let journal: Vec<Value> = r
        .read("gdd/log/search.engine.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(journal.last().unwrap()["attempt"]["step"], "build");
}

#[test]
fn the_third_straight_tool_outage_for_a_role_goes_to_the_person() {
    let r = role_repo();
    r.write(
        ".gdd/fake-launch",
        "printf '%s\n' 'usage limit reached' >&2\nexit 1\n",
    );
    brief(&r, "search");
    let before = r.log_lines("search");
    for _ in 0..2 {
        let failed = r.gdd(&["launch", "search", "build", "--run"]);
        assert!(failed.has("launch stopped"), "{}", failed.out);
        assert!(failed.facts["waiting"].is_null(), "{}", failed.out);
        assert_eq!(r.log_lines("search"), before);
    }
    let third = r.gdd(&["run", "search"]);
    let stream = events(&third);
    let waiting = stream.last().unwrap();
    assert_eq!(waiting["event"], "waiting", "{}", third.err);
    assert_eq!(waiting["for"], "person");
    assert!(waiting["what"].as_str().unwrap().contains("build"));
    assert_eq!(r.log_lines("search"), before);
    let mut pending = waiting.clone();
    pending["id"] = json!("search");
    assert_eq!(r.gdd(&["waiting"]).facts["pending"][0], pending);
    let recorded = r.gdd(&[
        "ask",
        "search",
        "--of",
        "decision",
        waiting["what"].as_str().unwrap(),
    ]);
    assert_eq!(recorded.code, 0, "{}", recorded.out);
    let answer = r.gdd(&["answer", "search", "Retry after the quota resets."]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    let retry = r.gdd(&["launch", "search", "build", "--run"]);
    assert!(retry.has("launch stopped"), "{}", retry.out);
    assert!(retry.facts["waiting"].is_null(), "{}", retry.out);
}
