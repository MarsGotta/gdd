mod common;
use common::*;
use serde_json::{Value, json};

const ID: &str = "ordered";
const PAGE: &str = "src/ui/page.txt";
const LOG: &str = "gdd/log/ordered.jsonl";

fn blueprint() -> String {
    let checks = [
        ("lint", "each round", "true"),
        ("unmeasured-z", "each round", "true"),
        ("unmeasured-a", "each round", "true"),
        ("navegador", "before review", "true"),
        ("design-lite", "before review", "true"),
        ("diseno", "before review", "exit 1"),
    ]
    .map(|(id, tier, command)| {
        format!("  - id: {id}\n    type: machine\n    command: '{command}'\n    runs: {tier}\n")
    })
    .concat();
    BLUEPRINT.replace("  - id: review\n", &format!("{checks}  - id: review\n"))
        .replace(
            "checks: [seal, tests, slow, review]",
            "checks: [seal, lint, unmeasured-z, tests, unmeasured-a, navegador, design-lite, diseno, review]",
        )
        .replacen("rounds_per_change: 1", "rounds_per_change: 8", 1)
        .replacen("runs_before_review: 1", "runs_before_review: 8", 1)
        .replacen("fix_rounds_per_gate: 1", "fix_rounds_per_gate: 8", 1)
}

fn report_build(r: &Repo, files: &[(&str, &str)], from: Option<&str>) -> String {
    let head = r.commit_on("work/ordered", from, files, "Change the page");
    let build = r.report(ID, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    head
}

fn log_pass(r: &Repo, head: &str, checks: &[Value]) {
    let mut log = r.read(LOG);
    let pass = json!({
        "contract": "gdd/1", "brief": ID, "ts": r.log_lines(ID).last().unwrap()["ts"],
        "event": "step", "step": "gates", "start": r.git(&["rev-parse", "main"]),
        "head": head, "gates": checks,
    });
    log.push_str(&format!("{pass}\n"));
    r.write(LOG, &log);
}

fn check(id: &str, seconds: impl Into<Value>, result: &str) -> Value {
    json!({"check": id, "seconds": seconds.into(), "result": result})
}

#[test]
fn failed_last_then_median_time_then_blueprint_order_within_each_tier() {
    let r = Repo::with(&blueprint());
    let brief = r.gdd(&["brief", ID, "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let head = report_build(&r, &[(PAGE, "first try\n")], Some("main"));
    for (tests, lint) in [(10.0, 40), (33.25678, 35), (100.0, 15)] {
        log_pass(&r, &head, &[
            check("seal", 1, "pass"),
            check("tests", tests, "pass"),
            check("lint", lint, "pass"),
            check("navegador", 317, "pass"),
            check("design-lite", 5, "pass"),
            check("diseno", 68, "fail"),
        ]);
    }
    report_build(&r, &[(PAGE, "second try\n")], None);

    let pass = r.gdd(&["gates", ID]);
    assert_eq!(pass.code, 1, "{}", pass.out);
    let order = "seal (always first), tests 33.3 s, lint 35.0 s, unmeasured-z (blueprint order), unmeasured-a (blueprint order), diseno (failed last), design-lite 5.0 s, navegador 317.0 s";
    assert_eq!(pass.facts["order"], order, "{}", pass.out);
    assert!(pass.out.lines().any(|line| line == format!("order: {order}")), "{}", pass.out);
    assert!(!pass.err.lines().any(|line| line.starts_with("order:")), "{}", pass.err);
    let ran: Vec<_> = pass.facts["gates"].as_array().unwrap().iter().map(|c| &c["gate"]).collect();
    assert_eq!(ran, ["seal", "tests", "lint", "unmeasured-z", "unmeasured-a", "diseno"]);
    assert_eq!(pass.facts["skipped"], json!([
        {"gate": "design-lite", "why": "diseno failed first"},
        {"gate": "navegador", "why": "diseno failed first"},
    ]));
}

#[test]
fn a_full_pass_reports_all_each_round_failures_and_waits_to_run_before_review() {
    let r = Repo::with(&blueprint().replace("command: 'true'\n    runs: each round", "command: 'exit 1'\n    runs: each round"));
    let brief = r.gdd(&["brief", ID, "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    report_build(&r, &[(PAGE, "first try\n")], Some("main"));
    let pass = r.gdd(&["gates", ID]);
    assert_eq!(pass.code, 1, "{}", pass.out);
    let failures: Vec<_> = pass.facts["gates"].as_array().unwrap().iter()
        .filter(|c| c["result"] == "fail").map(|c| &c["gate"]).collect();
    assert_eq!(failures, ["lint", "unmeasured-z", "unmeasured-a"]);
    assert_eq!(pass.facts["skipped"].as_array().unwrap().len(), 3);
}

#[test]
fn next_prices_the_last_full_pass_and_offers_the_failed_check() {
    let r = Repo::with(&blueprint());
    let brief = r.gdd(&["brief", ID, "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let head = report_build(&r, &[(PAGE, "first try\n")], Some("main"));
    let initial = r.gdd(&["next", ID]);
    assert_eq!(initial.facts["state"]["next"]["command"], "gdd gates ordered");
    assert!(!initial.has("last full gates pass") && !initial.has("--only"), "{}", initial.out);

    log_pass(&r, &head, &[
        check("seal", 1, "pass"),
        check("tests", 10, "pass"),
        check("navegador", 317, "pass"),
        check("diseno", 68, "fail"),
    ]);
    report_build(&r, &[(PAGE, "second try\n")], None);
    let probe = r.gdd(&["gates", ID, "--only", "tests"]);
    assert_eq!(probe.code, 0, "{}", probe.out);

    let next = r.gdd(&["next", ID]);
    assert_eq!(next.facts["state"]["next"]["command"], "gdd gates ordered");
    assert!(next.has("The last full gates pass took 396 s. diseno failed."), "{}", next.out);
    assert!(next.has("gdd gates ordered --only diseno (68 s last time, spends no pass)"), "{}", next.out);

    r.write(LOG, &r.read(LOG).replace("\"check\":\"diseno\"", "\"check\":\"hidden\""));
    let next = r.gdd(&["next", ID]);
    assert!(next.has("Hidden examples failed and run again at judgment."), "{}", next.out);
    assert!(!next.has("--only hidden"), "{}", next.out);
}

#[test]
fn next_keeps_quiet_about_an_untimed_legacy_pass() {
    let r = Repo::with(&blueprint());
    let brief = r.gdd(&["brief", ID, "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let head = report_build(&r, &[(PAGE, "first try\n")], Some("main"));
    log_pass(&r, &head, &[
        json!({"check": "seal", "result": "pass"}),
        json!({"check": "diseno", "result": "fail"}),
    ]);
    report_build(&r, &[(PAGE, "second try\n")], None);
    let next = r.gdd(&["next", ID]);
    assert_eq!(next.facts["state"]["next"]["command"], "gdd gates ordered");
    assert!(!next.has("last full gates pass") && !next.has("--only"), "{}", next.out);
}

#[test]
fn the_previous_failure_waits_for_its_dependency_even_when_the_dependency_costs_more() {
    let bp = BLUEPRINT
        .replace("  - id: tests\n", "  - id: tests\n    after: [slow]\n")
        .replace("runs_before_review: 1", "runs_before_review: 2")
        .replace("command: sh tests/run.sh", "command: test -f prepared")
        .replace("command: sh -c 'echo the slow check ran'", "command: touch prepared");
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", ID, "--paths", PAGE]).code, 0);
    let head = report_build(&r, &[(PAGE, "first try\n")], Some("main"));
    log_pass(&r, &head, &[check("tests", 1, "fail"), check("slow", 100, "pass")]);
    report_build(&r, &[(PAGE, "second try\n")], None);
    let pass = r.gdd(&["gates", ID]);
    assert_eq!(pass.code, 0, "{}", pass.out);
    let ran: Vec<_> = pass.facts["gates"].as_array().unwrap().iter().map(|gate| &gate["gate"]).collect();
    assert_eq!(ran, ["seal", "slow", "tests"], "{}", pass.out);
}

#[test]
fn unknown_dependencies_and_cycles_are_refused_when_the_plan_is_read() {
    for (extra, why) in [("", "unknown gate"), ("    after: [tests]\n", "cycle")] {
        let predecessor = if extra.is_empty() { "typo" } else { "slow" };
        let bp = BLUEPRINT
            .replace("  - id: tests\n", &format!("  - id: tests\n    after: [{predecessor}]\n"))
            .replace("  - id: slow\n", &format!("  - id: slow\n{extra}"));
        let r = Repo::with(&bp);
        let run = r.gdd(&["color", "--paths", PAGE]);
        assert_eq!(run.code, 1, "{}", run.out);
        assert!(run.facts["why"].as_str().unwrap().contains(why), "{}", run.out);
        assert!(run.facts["instead"].as_str().unwrap().contains("after"), "{}", run.out);
    }
}

#[test]
fn an_irreversible_path_with_only_after_ship_coverage_needs_an_earlier_gate() {
    let bp = BLUEPRINT
        .replace("  - id: pay\n", "  - id: pay\n    irreversible: true\n")
        .replace("  - id: tests\n", "  - id: tests\n    on: after-ship\n    looks_at: [':(glob)src/pay/**']\n")
        .replace("[brief-approval, seal, tests, review, person-review]", "[seal, tests]");
    let r = Repo::with(&bp);
    let run = r.gdd(&["color", "--paths", "src/pay/pay.txt"]);
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.facts["why"].as_str().unwrap().contains("cannot be undone"), "{}", run.out);
    assert!(run.facts["instead"].as_str().unwrap().contains("touch gate or a person"), "{}", run.out);
    for fix in [
        bp.replace("on: after-ship", "on: [touch, after-ship]"),
        bp.replace("[seal, tests]", "[seal, tests, person-review]"),
    ] {
        r.write("gdd/blueprint.md", &fix);
        let run = r.gdd(&["color", "--paths", "src/pay/pay.txt"]);
        assert_eq!(run.code, 0, "{}", run.out);
    }
}

#[test]
fn modern_gates_run_all_cheap_failures_and_skip_a_measured_expensive_gate() {
    let bp = "---\ncontract: gdd/2\ncheap_seconds: 5\ngates:\n  - {id: first, type: machine, command: 'exit 1'}\n  - {id: second, type: machine, command: 'exit 1'}\n  - {id: expensive, type: machine, command: 'true'}\n---\n";
    let r = Repo::with(bp);
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let head = report_build(&r, &[(PAGE, "first try\n")], Some("main"));
    log_pass(&r, &head, &[check("first", 1, "pass"), check("expensive", 6, "fail")]);
    report_build(&r, &[(PAGE, "second try\n")], None);
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.code, 1, "{}", run.out);
    let ran: Vec<_> = run.facts["gates"].as_array().unwrap().iter().map(|gate| &gate["gate"]).collect();
    assert_eq!(ran, ["seal", "first", "second"], "{}", run.out);
}

#[test]
fn a_reporting_gate_blocks_a_red_gdd2_change() {
    let bp = "---\ncontract: gdd/2\ngates:\n  - {id: reporting, type: machine, command: 'exit 1', state: reports}\nzones:\n  - {id: sensitive, color: red, paths: [src/ui]}\n---\n";
    let r = Repo::with(bp);
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    report_build(&r, &[(PAGE, "a red edit\n")], Some("main"));
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.facts["gates"][1]["result"], "fail", "{}", run.out);
    assert_eq!(run.code, 1, "{}", run.out);
}

#[test]
fn the_highest_scope_orders_a_gate_and_lower_failures_hold_the_rungs_above() {
    let bp = "---\ncontract: gdd/2\ncheap_seconds: 5\ngates:\n  - {id: startup, type: machine, command: 'true', scope: [piece, whole], why: floor}\n  - {id: boundaries, type: machine, command: 'exit 1', scope: form, why: floor}\n---\n";
    let r = Repo::with(bp);
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let head = report_build(&r, &[(PAGE, "first try\n")], Some("main"));
    log_pass(&r, &head, &[check("boundaries", 12, "pass"), check("startup", 1, "pass")]);
    report_build(&r, &[(PAGE, "second try\n")], None);
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.facts["order"], "seal (always first), boundaries 12.0 s, startup 1.0 s", "{}", run.out);
    let ran: Vec<_> = run.facts["gates"].as_array().unwrap().iter().map(|gate| &gate["gate"]).collect();
    assert_eq!(ran, ["seal", "boundaries"], "{}", run.out);
    assert_eq!(run.facts["skipped"], json!([{"gate": "startup", "why": "boundaries failed first"}]));
}

#[test]
fn a_reporting_form_failure_leaves_the_blocking_whole_gate_to_run() {
    let bp = "---\ncontract: gdd/2\ngates:\n  - {id: boundaries, type: machine, command: 'exit 1', scope: form, why: floor, state: reports}\n  - {id: startup, type: machine, command: 'exit 1', scope: whole, why: floor}\n---\n";
    let r = Repo::with(bp);
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    report_build(&r, &[(PAGE, "new page\n")], Some("main"));
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.code, 1, "{}", run.out);
    assert_eq!(run.facts["passed"], false, "{}", run.out);
    assert_eq!(run.facts["gates"][1]["result"], "reported", "{}", run.out);
    assert_eq!(run.facts["gates"][2]["gate"], "startup", "{}", run.out);
    assert_eq!(run.facts["gates"][2]["result"], "fail", "{}", run.out);
    assert_eq!(run.facts["skipped"], json!([]), "{}", run.out);
}

#[test]
fn a_missing_command_cannot_leave_an_applicable_blocking_gate_unjudged() {
    let bp = "---\ncontract: gdd/2\ngates:\n  - {id: startup, type: machine, scope: whole, why: floor}\n---\n";
    let r = Repo::with(bp);
    let brief = r.gdd(&["brief", ID, "--nature", "tidy", "--paths", PAGE]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    report_build(&r, &[(PAGE, "new page\n")], Some("main"));
    let run = r.gdd(&["gates", ID]);
    assert_eq!(run.facts["refused"], "gates-incomplete", "{}", run.out);
    assert_eq!(run.facts["passed"], false, "{}", run.out);
    assert!(r.log_lines(ID).iter().all(|entry| entry["step"] != "gates"));
}
