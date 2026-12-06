mod common;
use common::*;
use serde_json::Value;

fn events(run: &Run) -> Vec<Value> {
    run.out
        .lines()
        .map(|line| serde_json::from_str(line).expect(&run.out))
        .collect()
}

fn fake_repo() -> Repo {
    Repo::with(&BLUEPRINT.replace(
        "the Agent tool, with its model field",
        "sh .gdd/fake-launch <model> <prompt>",
    ))
}

fn brief(r: &Repo, id: &str) {
    let b = r.gdd(&[
        "brief",
        id,
        "--paths",
        "src/ui/page.txt",
        "--request",
        "Show the search field.",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
}

#[test]
fn no_role_report_stops_the_loop_with_the_way_on() {
    let r = fake_repo();
    r.write(".gdd/fake-launch", "printf 'no report today\\n'\n");
    brief(&r, "no-report");
    let run = r.gdd(&["run", "no-report"]);
    let stream = events(&run);
    assert_eq!(stream.len(), 2, "{stream:?}");
    assert_eq!(stream[0]["event"], "doing");
    assert_eq!(stream[1]["event"], "stopped");
    assert!(stream[1]["why"].is_string() && stream[1]["instead"].is_string());
    assert_eq!(r.log_lines("no-report").len(), 1);
    let again = events(&r.gdd(&["run", "no-report"]));
    assert_eq!(again[1]["event"], "stopped");
    let repeated = events(&r.gdd(&["run", "no-report"]));
    assert_eq!(repeated[0]["event"], "waiting");
    assert!(
        repeated[0]["what"]
            .as_str()
            .unwrap()
            .contains("refused twice")
    );
}

#[test]
fn run_and_waiting_show_the_same_pending_approval() {
    let r = Repo::new();
    yellow_brief(&r, "approval", "src/core/a.txt");
    let ask = r.gdd(&[
        "ask",
        "approval",
        "--of",
        "brief",
        "May this brief go ahead?",
    ]);
    assert_eq!(ask.code, 0, "{}", ask.out);
    let stream = events(&r.gdd(&["run", "approval"]));
    let event = &stream[0];
    assert_eq!(event["event"], "waiting");
    assert_eq!(event["what"], "May this brief go ahead?");
    assert!(
        event["answer"]
            .as_str()
            .unwrap()
            .starts_with("gdd approve approval --of brief")
    );
    let waiting = r.gdd(&["waiting"]);
    assert_eq!(waiting.facts["pending"][0]["what"], event["what"]);
    assert_eq!(waiting.facts["pending"][0]["answer"], event["answer"]);
}

#[test]
fn a_green_change_goes_from_sealed_checks_to_ready_to_ship() {
    let r = fake_repo();
    let files = sealed_brief(&r, "green");
    let b = r.gdd(&[
        "brief",
        "green",
        &files[0],
        &files[1],
        "--paths",
        "src/ui/page.txt",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
    r.commit_on(
        "gdd-seal/green",
        None,
        &[(
            "tests/green.sh",
            "grep -q ok src/core/app.txt # gdd:green-1\n",
        )],
        "Seal the scenario's test",
    );
    let checks = r.report("green", "checks", &sealed_case("green"), &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    r.commit_on(
        "work/green",
        Some("gdd-seal/green"),
        &[("src/ui/page.txt", "built\n")],
        "Build",
    );
    r.write(".gdd/fake-launch", r#"
case "$2" in
    *"Copy this line into your gdd-report block: reviewed:"*)
        reviewed=$(printf '%s\n' "$2" | sed -n 's/^Copy this line into your gdd-report block: reviewed: //p')
        printf 'pass\nCOLOR: green\n```gdd-report\nskill: gdd-review\nresult: pass\nreviewed: %s\ncaught: none\n```\n' "$reviewed"
        ;;
    *) printf '```gdd-report\nskill: gdd-build\nresult: done\ncaught: none\n```\n' ;;
esac
"#);
    let limited = events(&r.gdd(&["run", "green", "--max-steps", "0"]));
    assert_eq!(limited.len(), 1);
    assert!(limited[0]["why"].as_str().unwrap().contains("limit"));
    let run = r.gdd(&["run", "green"]);
    let stream = events(&run);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        stream
            .iter()
            .filter(|v| v["event"] == "done")
            .map(|v| v["step"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["build", "gates", "review"],
        "{}",
        run.err
    );
    assert!(
        stream.last().unwrap()["instead"]
            .as_str()
            .unwrap()
            .contains("gdd ship green --merge")
    );
    assert_eq!(
        r.gdd(&["next", "green"]).facts["state"]["next"]["step"],
        "ship"
    );
}

fn judgment_repo() -> Repo {
    let r = Repo::new();
    let script = r.path(".gdd/judge");
    r.write(
        "gdd/blueprint.md",
        &BLUEPRINT.replace(
            "the Agent tool, with its model field",
            &format!("sh '{0}' <model> <prompt file>\n    read_only: sh '{0}' <model> <prompt file>", script.display()),
        ),
    );
    r.commit("Configure a fake model");
    r
}

fn reply(r: &Repo, result: Value) {
    r.write(
        ".gdd/judge",
        &format!(
            "cat \"$2\" > '{}'\ncat <<'JUDGMENT'\n{result}\nJUDGMENT\n",
            r.dir.path().join("prompt.txt").display()
        ),
    );
}

fn question(r: &Repo, id: &str) -> usize {
    let q = r.report(id, "build", "```gdd-report\nskill: gdd-build\nquestion: What is the label?\nproof: On v1 there were two names. Repeat with the accessibility check.\n```", &[]);
    assert_eq!(q.code, 0, "{}", q.out);
    q.facts["line"].as_u64().unwrap() as usize
}

#[test]
fn five_clean_calls_record_their_own_context_and_cost() {
    let r = judgment_repo();
    brief(&r, "search");
    let b = r.gdd(&[
        "brief",
        "other",
        "--paths",
        "src/ui/page.txt",
        "--request",
        "Hide the search field.",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
    question(&r, "search");
    let cases = [
        (
            "split",
            serde_json::json!({"decision":"one","text":"One visible field."}),
        ),
        (
            "nature",
            serde_json::json!({"decision":"nature","text":"It adds a field.","nature":"new"}),
        ),
        (
            "scenarios",
            serde_json::json!({"decision":"draft","text":"Scenario: A field appears"}),
        ),
        (
            "clash",
            serde_json::json!({"decision":"clear","text":"There is no clash."}),
        ),
        (
            "answer",
            serde_json::json!({"decision":"answer","text":"Search."}),
        ),
    ];
    for (kind, result) in cases {
        reply(&r, result.clone());
        let run = r.gdd(&["judge", "search", kind]);
        assert_eq!(run.code, 0, "{}", run.out);
        let records = r.log_lines("search");
        let fact = records.iter().rfind(|v| v["step"] == "judgment").unwrap();
        assert_eq!(fact["kind"], kind);
        assert_eq!(fact["judgment"], result);
        assert_eq!(fact["report"]["model"], "model-a");
        assert!(fact["report"]["seconds"].is_number());
        assert!(fact["report"]["tokens"].is_null());
        let p = std::fs::read_to_string(r.dir.path().join("prompt.txt")).unwrap();
        assert!(p.contains("Show the search field."));
        assert_eq!(p.contains("two names"), kind == "answer");
        assert_eq!(p.contains("Hide the search field."), kind == "clash");
        assert!(!p.contains("One visible field."));
    }
    let verified = r.gdd(&["verify", "search"]);
    assert_eq!(verified.code, 0, "{}", verified.out);
    assert!(
        r.log_lines("search")
            .iter()
            .any(|v| v["event"] == "answer" && v["by"] == "orchestrator")
    );
}

#[test]
fn a_protected_draft_waits_for_the_person() {
    let r = judgment_repo();
    let file = brief_md(&r, "payments");
    let s = r.gdd(&["seal", "payments", &file]);
    assert_eq!(s.code, 0, "{}", s.out);
    let b = r.gdd(&[
        "brief",
        "payments",
        &file,
        "--paths",
        "src/pay/pay.txt",
        "--request",
        "Keep a payment receipt.",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
    reply(
        &r,
        serde_json::json!({"decision":"draft","text":"Scenario: The receipt remains available"}),
    );
    let stream = events(&r.gdd(&["run", "payments"]));
    assert_eq!(
        stream[0]["command"], "gdd judge payments scenarios",
        "{stream:?}"
    );
    assert_eq!(stream[1]["event"], "done");
    assert_eq!(stream[2]["event"], "waiting");
    assert!(
        stream[2]["what"]
            .as_str()
            .unwrap()
            .contains("receipt remains available")
    );
    let said = r.gdd(&["answer", "payments", "Yes, keep that scenario."]);
    assert_eq!(said.code, 0, "{}", said.out);
    let stream = events(&r.gdd(&["run", "payments"]));
    assert_eq!(stream[0]["event"], "stopped");
    assert!(
        stream[0]["instead"]
            .as_str()
            .unwrap()
            .starts_with("gdd seal payments")
    );
}

#[test]
fn a_change_of_demand_waits_and_only_the_person_can_answer() {
    let r = judgment_repo();
    brief(&r, "search");
    let q = question(&r, "search");
    reply(
        &r,
        serde_json::json!({"decision":"person","action":"change-goal","text":"Use a different label than the scenario requires."}),
    );
    let stream = events(&r.gdd(&["run", "search"]));
    assert_eq!(
        stream[0]["command"], "gdd judge search answer",
        "{stream:?}"
    );
    assert_eq!(stream[2]["event"], "waiting");
    assert!(
        stream[2]["answer"]
            .as_str()
            .unwrap()
            .ends_with("--by person")
    );
    let denied = r.gdd(&[
        "answer",
        "search",
        "--question",
        &q.to_string(),
        "A different label.",
        "--by",
        "orchestrator",
    ]);
    assert_eq!(
        denied.facts["refused"], "question-needs-person",
        "{}",
        denied.out
    );
    assert_eq!(
        r.gdd(&["waiting"]).facts["pending"][0]["what"],
        stream[2]["what"]
    );
}

#[test]
fn a_cap_request_waits_and_the_launched_process_cannot_raise_it() {
    let r = judgment_repo();
    brief(&r, "search");
    question(&r, "search");
    let before = r.gdd(&["limits", "search"]);
    r.write(".gdd/judge", &format!(r#"
for cmd in waiver approve lower correct upgrade-blueprint; do
    case "$cmd" in
        waiver) set -- search --who Person --gate rounds_per_change --why test --backlog extra --limit rounds_per_change --to 99 ;;
        approve) set -- search --of brief --who Person --where here ;;
        lower) set -- search --to green --who Person --why test ;;
        correct) set -- search --line 1 --void --who Person --why test ;;
        *) set -- ;;
    esac
    '{}' --root '{}' "$cmd" "$@" > '{}'
    grep -q automation-guard '{}' || exit 9
done
printf '%s\n' '{{"decision":"person","action":"raise-cap","text":"Raise the cap."}}'
"#, BIN, r.root.display(), r.dir.path().join("guard.txt").display(), r.dir.path().join("guard.txt").display()));
    let output = r.gdd(&["run", "search"]);
    let stream = events(&output);
    assert_eq!(stream.last().unwrap()["event"], "waiting", "{}", output.err);
    assert!(
        stream.last().unwrap()["what"]
            .as_str()
            .unwrap()
            .contains("Raise the cap.")
    );
    assert_eq!(
        r.gdd(&["limits", "search"]).facts["caps"],
        before.facts["caps"]
    );
    assert!(!r.log_lines("search").iter().any(|v| v["event"] == "waiver"));
}
