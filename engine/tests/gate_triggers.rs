mod common;
use common::*;

const ID: &str = "gate-triggers";
const PAGE: &str = "src/ui/page.txt";

fn gates_blueprint() -> String {
    BLUEPRINT
        .replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "")
}

fn build_page(r: &Repo) {
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on(
        &format!("work/{ID}"),
        Some("main"),
        &[(PAGE, "new page\n")],
        "Change the page",
    );
    let built = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
}

#[test]
fn a_gate_receives_its_start_and_only_the_touched_paths_it_looks_at() {
    let bp = BLUEPRINT.replace(
        "    command: sh -c 'echo the slow check ran'\n    runs: before review\n    when: [':(glob)src/ui/**']",
        "    command: \"printf '%s\\\\n' <since> <touched>\"\n    runs: before review\n    when: [src/core]\n    looks_at: [':(glob)src/ui/**']",
    );
    let r = Repo::with(&bp);
    let start = r.git(&["rev-parse", "main"]);
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let extra = "src/ui/it's <since> & safe.txt";
    r.commit_on(
        &format!("work/{ID}"),
        Some("main"),
        &[
            (PAGE, "new page\n"),
            (extra, "new file\n"),
            ("other.txt", "outside the gate\n"),
        ],
        "Change the page",
    );
    let built = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let pass = r.gdd(&["gates", ID]);
    assert_eq!(pass.code, 0, "{}", pass.out);
    let entries = r.log_lines(ID);
    let gates = entries.last().unwrap()["gates"].as_array().unwrap();
    let slow = gates.iter().find(|gate| gate["gate"] == "slow").unwrap();
    assert_eq!(slow["tail"], format!("{start}\n{extra}\n{PAGE}"));
}

#[test]
fn the_same_paths_get_the_same_machine_gates_in_green_and_red() {
    let bp = gates_blueprint()
        .replace("gates: [seal, tests, slow, review]", "gates: []")
        .replace(
            "gates: [brief-approval, seal, tests, review, person-review]",
            "gates: [review, person-review]",
        );
    for color in ["green", "red"] {
        let r = Repo::with(&bp);
        let files = sealed_brief(&r, ID);
        let brief = r.gdd(&[
            "brief",
            ID,
            &files[0],
            &files[1],
            "--paths",
            PAGE,
            "--color",
            color,
            "--why",
            "fixture risk",
        ]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        assert_eq!(brief.facts["color"], color);
        if color == "red" {
            let approval = r.gdd(&["approve", ID, "--of", "brief", "--who", "Owner", "--where", "conversation", &files[0], &files[1]]);
            assert_eq!(approval.code, 0, "{}", approval.out);
        }
        r.commit_on(
            &format!("gdd-seal/{ID}"),
            None,
            &[("tests/new.sh", "grep -qx 'new page' src/ui/page.txt || { echo 'expected new page'; exit 1; }\n")],
            "Seal a test",
        );
        let proofs = serde_json::json!([
            {"gate":"tests", "check":"rejects", "command":"sh tests/new.sh", "exit":1,
                "test":"page", "wrong":"leave the old page", "on":"wrong", "tail":"expected new page",
                "failed":"expected new page", "scenario":format!("{ID}-1"), "example":"tests/new.sh:1"},
            {"gate":"tests", "check":"passes", "command":"sh tests/new.sh", "exit":0, "tail":""},
        ]);
        r.write("proofs.json", &proofs.to_string());
        let checks = r.report(ID, "checks", &report_block("gdd-checks", "sealed"),
            &["--proofs", r.path("proofs.json").to_str().unwrap()]);
        assert_eq!(checks.code, 0, "{}", checks.out);
        r.commit_on(
            &format!("work/{ID}"),
            Some(&format!("gdd-seal/{ID}")),
            &[(PAGE, "new page\n")],
            "Change the page",
        );
        let built = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
        assert_eq!(built.code, 0, "{}", built.out);
        let run = r.gdd(&["gates", ID]);
        assert_eq!(run.code, 0, "{}", run.out);
        let ids: Vec<_> = run.facts["gates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|gate| &gate["gate"])
            .collect();
        assert_eq!(ids, ["seal", "tests", "slow"], "{}", run.out);
    }
}

#[test]
fn a_change_only_runs_touch_gates() {
    let bp = gates_blueprint().replace("  - id: slow\n", "  - id: slow\n    on: schedule\n");
    let r = Repo::with(&bp);
    build_page(&r);
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.code, 0, "{}", run.out);
    let ids: Vec<_> = run.facts["gates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gate| &gate["gate"])
        .collect();
    assert_eq!(ids, ["seal", "tests"], "{}", run.out);
}

#[test]
fn a_whole_pass_on_main_opens_one_item_per_failed_gate() {
    let bp = gates_blueprint()
        .replace("    command: sh tests/run.sh", "    command: 'exit 9'\n    run_whole: 'cat src/ui/page.txt; exit 1'")
        .replace(
            "    command: sh -c 'echo the slow check ran'",
            "    on: schedule\n    command: |\n      set -- <touched>\n      test \"$#\" -eq 0 || exit 7\n      git diff --name-only <since> HEAD -- src/ui\n      echo scheduled failure\n      exit 2",
        );
    let r = Repo::with(&bp);
    let head = r.git(&["rev-parse", "main"]);
    r.write(PAGE, "dirty working copy\n");
    let run = r.gdd(&["gates", "--whole"]);
    assert_eq!(run.code, 1, "{}", run.out);
    let entries: Vec<_> = r.log_lines("blueprint").into_iter().filter(|v| v["step"] == "gates").collect();
    assert_eq!(entries.len(), 1, "{}", run.out);
    assert_eq!(entries[0]["head"], head);
    assert_eq!(entries[0]["trigger"], "whole");
    let gates = entries[0]["gates"].as_array().unwrap();
    assert_eq!(gates[0]["gate"], "seal");
    assert_eq!(gates[1]["exit"], 1);
    assert_eq!(gates[1]["tail"], "a page");
    assert_eq!(gates[2]["exit"], 2);
    assert_eq!(gates[2]["tail"], format!("{PAGE}\nscheduled failure"));
    let board = r.read("gdd/backlog.md");
    assert_eq!(board.lines().filter(|line| line.contains(&head)).count(), 2, "{board}");
    assert!(
        board
            .lines()
            .any(|l| l.contains("tests") && l.contains("a page")),
        "{board}"
    );
    assert!(
        board
            .lines()
            .any(|l| l.contains("slow") && l.contains("scheduled failure")),
        "{board}"
    );
    let verify = r.gdd(&["verify", "blueprint"]);
    assert_eq!(verify.code, 0, "{}", verify.out);
}

#[test]
fn project_triggers_only_run_their_own_gates() {
    let bp = gates_blueprint()
        .replace("  - id: tests\n", "  - id: tests\n    on: after-ship\n")
        .replace(
            "    command: sh tests/run.sh",
            "    command: 'echo after shipping; exit 3'\n    run_whole: 'true'",
        )
        .replace("  - id: slow\n", "  - id: slow\n    on: schedule\n");
    let r = Repo::with(&bp);
    for (flag, gate, code) in [("--schedule", "slow", 0), ("--after-ship", "tests", 1)] {
        let run = r.gdd(&["gates", flag]);
        assert_eq!(run.code, code, "{}", run.out);
        let gates = run.facts["gates"].as_array().unwrap();
        assert_eq!(gates.len(), 1, "{}", run.out);
        assert_eq!(gates[0]["gate"], gate);
    }
    assert!(r.read("gdd/backlog.md").contains("after shipping"));
}

#[test]
fn the_ci_list_and_the_judgment_use_the_same_plan_and_commands() {
    let bp = gates_blueprint()
        .replace("    command: sh -c 'echo the slow check ran'", "    command: 'test -f <touched>'")
        .replace("  - id: review\n", "  - id: nightly\n    type: machine\n    on: schedule\n    command: 'exit 9'\n  - id: review\n");
    let r = Repo::with(&bp);
    build_page(&r);
    let log = format!("gdd/log/{ID}.jsonl");
    let journal = format!("gdd/log/{ID}.engine.jsonl");
    let before = (r.read(&log), r.read(&journal));
    let list = r.gdd(&["gates", ID, "--list"]);
    assert_eq!(list.code, 0, "{}{}", list.out, list.err);
    assert_eq!(list.out.lines().count(), 1, "{}", list.out);
    let listed: serde_json::Value = serde_json::from_str(&list.out).unwrap();
    assert_eq!(
        listed[2],
        serde_json::json!({"id": "slow", "command": format!("test -f {PAGE}")})
    );
    assert_eq!((r.read(&log), r.read(&journal)), before);
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.code, 0, "{}", run.out);
    let entries = r.log_lines(ID);
    let gates = entries.last().unwrap()["gates"].as_array().unwrap();
    let judged: Vec<_> = gates
        .iter()
        .map(|g| serde_json::json!({"id": g["gate"], "command": g["command"]}))
        .collect();
    assert_eq!(listed, serde_json::json!(judged));
}

#[test]
fn touched_paths_that_start_with_a_dash_reach_the_tool_as_paths() {
    let bp = gates_blueprint().replace(
        "  - id: review\n",
        "  - id: lint\n    type: machine\n    looks_at: [':(literal)--version']\n    command: |-\n      sh -c 'test \"$1\" = ./--version && test -f \"$1\"' sh <touched>\n  - id: review\n",
    );
    let r = Repo::with(&bp);
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on(&format!("work/{ID}"), Some("main"), &[(PAGE, "new page\n"), ("--version", "a file\n")], "Change the page");
    let built = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let list = r.gdd(&["gates", ID, "--list"]);
    assert_eq!(list.code, 0, "{}{}", list.out, list.err);
    let probe = r.gdd(&["gates", ID, "--only", "lint"]);
    assert_eq!(probe.code, 0, "{}{}", probe.out, probe.err);
    let listed: serde_json::Value = serde_json::from_str(&list.out).unwrap();
    let lint = listed.as_array().unwrap().iter().find(|gate| gate["id"] == "lint").unwrap();
    assert_eq!(lint["command"], "sh -c 'test \"$1\" = ./--version && test -f \"$1\"' sh ./--version");
}

#[test]
fn sealed_paths_with_leading_dashes_stay_paths() {
    use gdd::gates::{Fill, fill, seal_command};
    let bp = gdd::blueprint::Blueprint::parse(BLUEPRINT).unwrap();
    let paths = ["-x".into(), "-two words".into(), ":(exclude,literal)tests/example".into()];
    let filled = fill("tool <sealed paths>", &Fill {
        start: "", since: "", base: None, sealed: &paths, touched: &[],
    }).unwrap();
    assert_eq!(filled, "tool ./-x './-two words' ':(exclude,literal)tests/example'");
    assert!(seal_command(&bp, "abc", &paths).contains(" ./-x './-two words' "));
}

#[test]
fn one_gate_runs_on_touch_and_on_schedule_with_its_whole_command() {
    let bp = gates_blueprint().replace(
        "    command: sh tests/run.sh",
        "    on: [touch, schedule]\n    command: sh tests/run.sh\n    run_whole: 'echo whole suite; exit 4'",
    );
    let r = Repo::with(&bp);
    build_page(&r);
    let touch = r.gdd(&["gates", ID]);
    assert_eq!(touch.code, 0, "{}", touch.out);
    assert_eq!(touch.facts["gates"][1]["gate"], "tests");
    for flag in ["--schedule", "--whole", "--schedule"] {
        let run = r.gdd(&["gates", flag]);
        assert_eq!(run.code, 1, "{}", run.out);
        assert!(run.has("whole suite"), "{}", run.out);
    }
    assert_eq!(r.read("gdd/backlog.md").matches("Gate tests failed on").count(), 1);
}

#[test]
fn invalid_triggers_are_refused_when_the_plan_is_read() {
    for value in ["[touch, deploy]", "[touch, 7]", "[]"] {
        let bp = gates_blueprint().replace("  - id: tests\n", &format!("  - id: tests\n    on: {value}\n"));
        let r = Repo::with(&bp);
        let run = r.gdd(&["color", "--paths", PAGE]);
        assert_eq!(run.code, 1, "{}", run.out);
        assert!(run.facts["why"].as_str().unwrap().contains("tests"), "{}", run.out);
        assert!(run.facts["instead"].as_str().unwrap().contains("after-ship"), "{}", run.out);
    }
}

#[test]
fn empty_project_passes_report_that_no_gate_ran() {
    for (bp, flag) in [
        (gates_blueprint(), "--schedule"),
        ("---\ncontract: gdd/2\ngates: []\n---\n".into(), "--whole"),
    ] {
        let r = Repo::with(&bp);
        let run = r.gdd(&["gates", flag]);
        assert_eq!(run.code, 1, "{}", run.out);
        assert_eq!(run.facts["passed"], false);
        assert_eq!(run.facts["gates"], serde_json::json!([]));
        assert!(run.has("no gate ran"), "{}", run.out);
    }
}

#[test]
fn an_after_ship_failure_names_the_changes_since_the_previous_pass() {
    let bp = gates_blueprint().replace("  - id: review\n",
        "  - id: deployed\n    type: machine\n    on: after-ship\n    command: test ! -e trigger-failure\n  - id: review\n");
    let r = Repo::with(&bp);
    let initial = r.gdd(&["gates", "--after-ship"]);
    assert_eq!(initial.code, 0, "{}", initial.out);
    build_page(&r);
    let gated = r.gdd(&["gates", ID]);
    assert_eq!(gated.code, 0, "{}", gated.out);
    let launch = r.gdd(&["launch", ID, "review"]);
    assert_eq!(launch.code, 0, "{}", launch.out);
    if launch.facts["by"] != "layer" {
        let review = r.report(ID, "review", &launch.with_reviewed(&review_text("pass", "green", "")), &[]);
        assert_eq!(review.code, 0, "{}", review.out);
    }
    let ship = r.gdd(&["ship", ID, "--merge"]);
    assert_eq!(ship.code, 0, "{}", ship.out);
    r.write("trigger-failure", "A later commit\n");
    r.commit("Keep a note");
    let failed = r.gdd(&["gates", "--after-ship"]);
    assert_eq!(failed.code, 1, "{}", failed.out);
    let board = r.read("gdd/backlog.md");
    assert!(board.contains(&format!("shipped changes: {ID}")), "{board}");
}

#[test]
fn waiting_checks_surface_only_at_their_trigger_and_do_not_block() {
    let r = Repo::with(&gates_blueprint().replace("context: []", "closing:\n  from: release\ncontext: []"));
    for (id, when) in [("before-use", "release"), ("on-page", "touch::(glob)src/ui/**"), ("on-pay", "touch:src/pay")] {
        let added = r.gdd(&["backlog", "add", id, "--what", "Run the deferred check", "--when", when]);
        assert_eq!(added.code, 0, "{}", added.out);
    }
    let before = r.gdd(&["next"]);
    assert!(before.facts["checks_due"].is_null(), "{}", before.out);
    build_page(&r);
    let next = r.gdd(&["next", ID]);
    assert!(next.has("on-page") && !next.has("on-pay"), "{}", next.out);
    let gates = r.gdd(&["gates", ID]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(gates.has("on-page"), "{}", gates.out);
    assert!(r.gdd(&["next"]).has("on-page"));
    let review = r.report(ID, "review", &r.review_pass(ID, "green", ""), &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    let ship = r.gdd(&["ship", ID, "--merge"]);
    assert_eq!(ship.code, 0, "{}", ship.out);
    let due = |run: &Run| run.facts["checks_due"].as_array().is_some_and(|items|
        items.iter().any(|item| item["id"] == "before-use"));
    assert!(due(&r.gdd(&["next"])));
    let release = r.gdd(&["release"]);
    assert_eq!(release.code, 0, "{}", release.out);
    assert!(due(&release) && !release.has("on-pay"), "{}", release.out);
    assert!(due(&r.gdd(&["next"])));
    assert!(due(&r.gdd(&["release"])));
    let done = r.gdd(&["backlog", "done", "before-use", "--who", "Person", "--why", "Checked during the release"]);
    assert_eq!(done.code, 0, "{}", done.out);
    assert!(!due(&r.gdd(&["next"])));

    let second = "another-page";
    let brief = r.gdd(&["brief", second, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on("work/another-page", Some("main"), &[(PAGE, "Another version\n")], "Edit the page again");
    let built = r.report(second, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    assert!(!built.has("on-page"), "{}", built.out);
}

#[test]
fn the_dependency_map_shares_the_prepared_copy_and_selects_dependent_paths() {
    for (command, used) in [
        ("test -f installed && printf '%s\\\\n' src/pay/pay.txt bogus/file", true),
        ("printf '%s\\\\n' bogus/file", false),
        ("exit 1", false),
    ] {
        let bp = format!(r#"---
contract: gdd/2
install: touch installed
affected: "{command}; : <touched>"
gates:
  - id: pay
    type: machine
    scope: piece
    looks_at: [src/pay]
    command: "test -f installed && printf '%s\\n' <touched>"
  - id: pay-form
    type: machine
    scope: form
    looks_at: [src/pay]
    command: test -f installed
  - id: product-form
    type: machine
    scope: form
    looks_at: [src]
    command: "test -f installed && printf '%s\\n' <touched>"
  - id: affected
    type: machine
    looks_at: [other]
    command: test -f installed
---
"#);
        let r = Repo::with(&bp);
        build_page(&r);
        let run = r.gdd(&["gates", ID]);
        assert_eq!(run.code, 0, "{}", run.out);
        let entry = r.log_lines(ID).into_iter().find(|line| line["step"] == "gates").unwrap();
        let checks = entry["gates"].as_array().unwrap();
        let pay = checks.iter().find(|gate| gate["gate"] == "pay").unwrap();
        assert_eq!(pay["affected_used"], used);
        assert_eq!(pay["selected_by"], if used { serde_json::json!(["src/pay/pay.txt"]) } else { serde_json::json!([]) });
        assert_eq!(checks.iter().any(|gate| gate["gate"] == "affected"), !used);
        assert_eq!(checks.iter().any(|gate| gate["gate"] == "pay-form"), !used);
        let form = checks.iter().find(|gate| gate["gate"] == "product-form").unwrap();
        assert_eq!(form["tail"], PAGE);
        assert_eq!(form["selected_by"], serde_json::json!([PAGE]));
        assert_eq!(form["affected_used"], false);
        if used {
            assert_eq!(pay["tail"], "src/pay/pay.txt");
        }
        if !used {
            assert!(run.has("all touch gates"), "{}", run.out);
            assert!(entry["affected"]["why"].is_string());
        }
    }
}

#[test]
fn a_marker_in_backlog_text_cannot_turn_an_item_into_a_waiting_check() {
    let marker = r#"Investigate a report <!-- gdd:when "release" -->"#;
    for board in [
        "| Id | What | Color | Phase | Brief | State |\n|---|---|---|---|---|---|\n| first | Finish later | yellow | 2 | | todo |\n",
        "- `first`: Finish later (yellow, phase 2, todo)\n",
    ] {
        let r = Repo::new();
        r.write("gdd/backlog.md", board);
        let added = r.gdd(&["backlog", "add", "follow-up", "--what", marker, "--color", "yellow", "--phase", "1"]);
        assert_eq!(added.code, 0, "{}", added.out);
        let listed = r.gdd(&["backlog", "list"]);
        assert!(listed.has("next: follow-up"), "{}", listed.out);
        let board = r.read("gdd/backlog.md");
        assert!(board.contains("&lt;!-- gdd:when") && board.contains("--&gt;"), "{board}");
        assert!(!board.contains("<!-- gdd:when"), "{board}");
    }

    let r = Repo::new();
    r.write("gdd/backlog.md", &format!(r#"
| Id | What | State |
|---|---|---|
| gate-failure-example | {marker} | todo |
| bad-trigger | A note <!-- gdd:when "invalid" --> | todo |
| bad-pathspec | A note <!-- gdd:when "touch::(unknown)src" --> | todo |
"#));
    let listed = r.gdd(&["backlog", "list"]);
    assert_eq!(listed.code, 0, "{}", listed.out);
    assert!(listed.has("next: gate-failure-example"), "{}", listed.out);
    assert!(listed.facts["items"].as_array().unwrap().iter().all(|item| item["when"].is_null()), "{}", listed.out);
}

#[test]
fn gates_can_install_in_the_supplied_checkout() {
    for map in ["", "affected: \"test -f installed && printf '%s\\\\n' <touched>\"\n"] {
        let bp = format!(r#"---
contract: gdd/2
install: echo installed >> installed
{map}gates:
  - id: ready
    type: machine
    command: test "$(wc -l < installed)" -eq 1
---
"#);
        let r = Repo::with(&bp);
        build_page(&r);
        let checkout = r.dir.path().join("ci");
        let checkout = checkout.to_str().unwrap();
        r.git(&["worktree", "add", "--detach", checkout, &format!("work/{ID}")]);
        let without = r.gdd(&["gates", ID, "--only", "ready", "--at", checkout]);
        assert_eq!(without.code, 1, "{}", without.out);
        assert!(!std::path::Path::new(checkout).join("installed").exists());

        let run = r.gdd(&["gates", ID, "--at", checkout, "--install"]);
        assert_eq!(run.code, 0, "{}", run.out);
        assert_eq!(std::fs::read_to_string(std::path::Path::new(checkout).join("installed")).unwrap(),
            "installed\n");
        if !map.is_empty() {
            assert_eq!(run.facts["affected"]["used"], true, "{}", run.out);
        }
    }
}

/// The plan's `env` reaches the install and every gate, so they run with the toolchain the project
/// pins rather than whatever the layer's own PATH holds: a folder put first on PATH, and a variable
/// that takes the layer's own `$HOME`.
#[test]
fn the_plans_env_reaches_the_install_and_every_gate() {
    let tools = tempfile::tempdir().unwrap();
    let tool = tools.path().join("pinned-node");
    std::fs::write(&tool, "#!/bin/sh\necho 26.14.0\n").unwrap();
    assert!(std::process::Command::new("chmod").arg("+x").arg(&tool).status().unwrap().success());
    let bp = format!(r#"---
contract: gdd/2
env:
  PATH: {}:$PATH
  PINNED: ${{HOME}}/pinned
install: pinned-node > installed
affected: "test \"$(pinned-node)\" = 26.14.0 && printf '%s\\n' <touched>"
gates:
  - id: ready
    type: machine
    command: test "$(cat installed)" = 26.14.0 && test "$(pinned-node)" = 26.14.0 && test "$PINNED" = "$HOME/pinned"
---
"#, tools.path().display());
    let r = Repo::with(&bp);
    build_page(&r);
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.facts["gates"].as_array().unwrap().iter().any(|g| g["gate"] == "ready" && g["result"] == "pass"), "{}", run.out);
    assert_eq!(run.facts["affected"]["used"], true, "{}", run.out);
}
