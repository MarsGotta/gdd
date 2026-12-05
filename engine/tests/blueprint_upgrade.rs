mod common;
use common::*;
use serde_json::{Value, json};

#[test]
fn upgrades_only_the_blueprint_and_keeps_the_same_gate_plan() {
    let old = BLUEPRINT.replacen(
        "checks:\n",
        "gates: # old stops\n  - id: each-round\n    spec: gdd/gates/each-round.feature\n    checks: [lint]\n# Keep this note.\nchecks:\n",
        1,
    );
    let old = format!("{old}\nKeep this prose and its `checks:` example.\n");
    let r = Repo::with(&old);
    r.write("gdd/gates/each-round.feature", "Feature: Old stop\n");
    let before = r.gdd(&["color", "--paths", "src/ui/page.txt", "--no-journal"]);
    assert_eq!(before.code, 0, "{}", before.out);

    let run = r.gdd(&["upgrade-blueprint"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.has("-contract: gdd/1") && run.has("+contract: gdd/2"), "{}", run.out);
    let new = r.read("gdd/blueprint.md");
    assert!(new.contains("# Keep this note.\ngates:\n"), "{new}");
    assert!(new.contains("    checks: each change\n"), "{new}");
    assert!(!new.contains("    spec:"));
    assert!(new.ends_with("Keep this prose and its `checks:` example.\n"));
    assert_eq!(r.read("gdd/gates/each-round.feature"), "Feature: Old stop\n");
    assert!(!r.root.join("gdd/log/blueprint.engine.jsonl").exists());
    let after = r.gdd(&["color", "--paths", "src/ui/page.txt"]);
    assert_eq!(after.code, 0, "{}", after.out);
    assert_eq!(after.facts["gates"], before.facts["gates"]);
    assert_eq!(after.facts["other_gates"], before.facts["other_gates"]);
    assert_eq!(r.gdd(&["upgrade-blueprint"]).code, 0);
    assert_eq!(r.read("gdd/blueprint.md"), new);
}

#[test]
fn upgrades_flow_yaml_without_changing_comments_or_unrelated_keys() {
    let old = "---\r\n{contract: 'gdd/1', gates: [{id: old}], checks: [{id: tests, cases: each change}], colors: {green: {checks: [tests]}}, other: {checks: café}} # Keep\r\n---\r\nText.\r\n";
    let r = Repo::with(old);
    let run = r.gdd(&["upgrade-blueprint"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert_eq!(r.read("gdd/blueprint.md"), "---\r\n{contract: gdd/2, gates: [{id: tests, checks: each change}], colors: {green: {gates: [tests]}}, other: {checks: café}} # Keep\r\n---\r\nText.\r\n");
}

#[test]
fn old_and_new_gate_records_can_share_one_project() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["upgrade-blueprint"]).code, 0);
    r.commit("Upgrade the blueprint");
    assert_eq!(r.gdd(&["brief", "page", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/page", Some("main"), &[("src/ui/page.txt", "a new page\n")], "Edit page");
    assert_eq!(r.report("page", "build", &report_block("gdd-build", "done"), &[]).code, 0);

    let run = r.gdd(&["gates", "page"]);
    assert_eq!(run.code, 0, "{}", run.out);
    let mut lines = r.log_lines("page");
    let gates = lines.last_mut().unwrap();
    assert_eq!(gates["contract"], "gdd/2");
    assert_eq!(gates["gates"][0]["gate"], "seal");
    assert!(gates["gates"][0].get("check").is_none());
    gates["contract"] = json!("gdd/1");
    let seal = gates["gates"][0].as_object_mut().unwrap();
    let old = seal.shift_remove("gate").unwrap();
    seal.insert("check".into(), old);
    let mixed = lines.iter().map(|line| format!("{line}\n")).collect::<String>();
    r.write_as_it_is("gdd/log/page.jsonl", &mixed);
    let next = r.gdd(&["next", "page"]);
    assert_eq!(next.facts["state"]["next"]["step"], "review", "{}", next.out);
    let verified = r.gdd(&["verify", "page"]);
    assert_eq!(verified.code, 0, "{}", verified.out);
    assert_eq!(r.read("gdd/log/page.jsonl"), mixed);

    let journal = r.read("gdd/log/page.engine.jsonl");
    let old_probe = json!({"command": "gates", "probe": "tests", "checks": [{"check": "tests", "result": "pass"}]});
    r.write_as_it_is("gdd/log/page.engine.jsonl", &format!("{journal}{old_probe}\n"));
    let metrics = r.gdd(&["metrics", "page", "--format", "json"]);
    assert_eq!(metrics.code, 0, "{}", metrics.err);
    let metrics: Value = serde_json::from_str(&metrics.out).unwrap();
    let gates = metrics["tables"]["gates"].as_array().unwrap();
    assert!(gates.iter().any(|gate| gate["gate"] == "seal"));
    assert!(gates.iter().any(|gate| gate["gate"] == "tests"));
    let calls = gdd::journal::read(&r.root.join("gdd/log/page.engine.jsonl"));
    let probe = calls.iter().find(|call| call["probe"] == "tests").unwrap();
    assert_eq!(probe["gates"][0]["gate"], "tests");
    assert!(probe.get("checks").is_none());
}
