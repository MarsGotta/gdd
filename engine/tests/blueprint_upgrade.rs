mod common;
use common::*;
use serde_json::{Value, json};

#[test]
fn mixed_blueprint_keys_refuse_color_and_verify() {
    for (contract, gates, flag, wrong_color_key, wrong_flag) in [
        ("gdd/2", "gates", "checks", "checks", "cases"),
        ("gdd/1", "checks", "cases", "gates", "checks"),
    ] {
        let valid = format!(
            "---\ncontract: {contract}\n{gates}: [{{id: seal, {flag}: each change}}, {{id: tests}}]\ncolors: {{green: {{{gates}: [seal, tests]}}, red: {{{gates}: [seal]}}}}\n---\n"
        );
        let r = Repo::with(&valid);
        for (contents, wrong_key) in [
            (
                valid.replace(
                    &format!("green: {{{gates}:"),
                    &format!("green: {{{wrong_color_key}:"),
                ),
                format!("colors.green.{wrong_color_key}"),
            ),
            (
                valid.replace(&format!("id: seal, {flag}:"), &format!("id: seal, {wrong_flag}:")),
                format!("gate seal has {wrong_flag}:"),
            ),
        ] {
            let problems = gdd::blueprint::Blueprint::parse(&contents).unwrap().problems();
            assert!(problems.iter().any(|why| why.contains(&wrong_key)), "{problems:?}");
            r.write("gdd/blueprint.md", &contents);
            for args in [&["color", "--paths", "src/a.rs"][..], &["verify"], &["next"]] {
                let run = r.gdd(args);
                assert_eq!(run.code, 1, "{contents}\n{}", run.out);
                let why = run.facts["why"].as_str().unwrap_or_default();
                assert!(why.contains(contract) && why.contains(&wrong_key), "{}", run.out);
                assert!(run.facts["instead"].as_str().unwrap_or_default().contains("gdd upgrade-blueprint"), "{}", run.out);
            }
            let upgrade = r.gdd(&["upgrade-blueprint"]);
            assert_eq!(upgrade.code, 1, "{}", upgrade.out);
            assert_eq!(r.read("gdd/blueprint.md"), contents);
        }
    }
}

#[test]
fn mixed_committed_blueprint_refuses_a_change_even_with_a_repaired_copy() {
    let mixed = BLUEPRINT.replace("contract: gdd/1", "contract: gdd/2")
        .replacen("checks:\n", "gates:\n", 1);
    let r = Repo::with(&mixed);
    r.write("gdd/blueprint.md", BLUEPRINT);
    let run = r.gdd(&["color", "page", "--paths", "src/ui/page.txt"]);
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(run.facts["why"].as_str().unwrap_or_default().contains("gdd/2"), "{}", run.out);
    assert!(run.has("gdd upgrade-blueprint"), "{}", run.out);
}

#[test]
fn upgrades_only_the_blueprint_and_keeps_the_same_gate_plan() {
    let old = BLUEPRINT.replacen(
        "checks:\n",
        "# Before the old stops.\ngates: # old stops\n  # The fast stop.\n  - id: each-round\n    spec: gdd/gates/each-round.feature # Its original spec.\n    checks: [tests, lint]\n  - id: before-review\n    spec: gdd/gates/before-review.feature\n    checks: [slow] # Run it last.\n# Keep this note.\nchecks:\n",
        1,
    );
    let old = format!("{old}\nKeep this prose and its `checks:` example.\n");
    let r = Repo::with(&old);
    r.write("gdd/gates/each-round.feature", "Feature: Old stop\n");
    let before = r.gdd(&["color", "--paths", "src/ui/page.txt", "--no-journal"]);
    assert_eq!(before.code, 0, "{}", before.out);
    std::fs::remove_dir(r.path("gdd/log")).unwrap();

    let run = r.gdd(&["upgrade-blueprint"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.has("-contract: gdd/1") && run.has("+contract: gdd/2"), "{}", run.out);
    let journal = gdd::journal::read(&r.path("gdd/log/blueprint.engine.jsonl"));
    assert_eq!(journal.len(), 1);
    assert_eq!(journal[0]["command"], "upgrade-blueprint");
    let new = r.read("gdd/blueprint.md");
    assert!(new.contains("# Keep this note.\ngates:\n"), "{new}");
    for comment in [
        "# Before the old stops.",
        "# old stops",
        "# The fast stop.",
        "# Its original spec.",
        "# Run it last.",
        "# gdd/1 stop each-round: gdd/gates/each-round.feature (tests, lint), kept as documentation",
        "# gdd/1 stop before-review: gdd/gates/before-review.feature (slow), kept as documentation",
    ] {
        assert!(new.contains(comment), "{new}");
    }
    assert!(new.contains("    checks: each change\n"), "{new}");
    assert!(!new.contains("    spec:"));
    assert!(new.ends_with("Keep this prose and its `checks:` example.\n"));
    assert_eq!(r.read("gdd/gates/each-round.feature"), "Feature: Old stop\n");
    let after = r.gdd(&["color", "--paths", "src/ui/page.txt"]);
    assert_eq!(after.code, 0, "{}", after.out);
    assert_eq!(after.facts["gates"], before.facts["gates"]);
    assert_eq!(after.facts["other_gates"], before.facts["other_gates"]);
    assert_eq!(r.gdd(&["upgrade-blueprint"]).code, 0);
    assert_eq!(r.read("gdd/blueprint.md"), new);
}

#[test]
fn upgrades_flow_yaml_without_changing_comments_or_unrelated_keys() {
    let old = "---\r\n{contract: 'gdd/1', gates: [ # Written in flow style.\r\n  {id: old}], checks: [{id: tests, cases: each change}], colors: {green: {checks: [tests]}}, other: {checks: café}} # Keep\r\n---\r\nText.\r\n";
    let r = Repo::with(old);
    let run = r.gdd(&["upgrade-blueprint"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert_eq!(r.read("gdd/blueprint.md"), "---\r\n# Written in flow style.\r\n# gdd/1 stop old, kept as documentation\r\n{contract: gdd/2, gates: [{id: tests, checks: each change}], colors: {green: {gates: [tests]}}, other: {checks: café}} # Keep\r\n---\r\nText.\r\n");
}

#[test]
fn journals_the_upgrade_and_leaves_the_persons_approval_in_place() {
    let r = Repo::new();
    r.proposed();
    let approved = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Person", "--where", "conversation", "gdd/blueprint.md"]);
    assert_eq!(approved.code, 0, "{}", approved.out);
    let approval_log = r.read("gdd/log/blueprint.jsonl");
    let path = r.path("gdd/log/blueprint.engine.jsonl");
    let before = gdd::journal::read(&path);

    let run = r.gdd(&["upgrade-blueprint"]);
    assert_eq!(run.code, 0, "{}", run.out);
    let journal = gdd::journal::read(&path);
    assert_eq!(journal.len(), before.len() + 1);
    assert_eq!(&journal[..before.len()], &before);
    let call = journal.last().unwrap();
    assert_eq!(call["command"], "upgrade-blueprint");
    assert_eq!(call["brief"], "blueprint");
    assert_eq!(call["exit"], 0);
    assert!(call["wrote"].is_null());
    assert_eq!(r.read("gdd/log/blueprint.jsonl"), approval_log);
    assert!(run.has("the person's approval") && run.has("gdd approve blueprint"), "{}", run.out);

    let unjournaled = r.gdd(&["upgrade-blueprint", "--no-journal"]);
    assert_eq!(unjournaled.code, 0, "{}", unjournaled.out);
    assert_eq!(gdd::journal::read(&path), journal);
}

#[test]
fn old_and_new_gate_records_can_share_one_project() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["upgrade-blueprint"]).code, 0);
    r.commit("Upgrade the blueprint");
    assert_eq!(r.gdd(&["brief", "page", "--nature", "tidy", "--paths", "src/ui/page.txt"]).code, 0);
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

#[test]
fn conversion_shows_every_colors_machine_gates_and_leaves_trust_to_the_person() {
    let old = BLUEPRINT.replace("  - id: review\n", "  - id: lint\n    type: machine\n    command: 'true'\n    runs: before review\n  - id: review\n")
        .replace("checks: [seal, tests, slow, review]", "checks: [seal, tests]")
        .replace("checks: [brief-approval, seal, tests, slow, review]", "checks: [seal, tests, lint, review]")
        .replace("checks: [brief-approval, seal, tests, review, person-review]", "checks: [seal, tests, slow, lint, person-review]");
    for flags in [&["upgrade-blueprint"][..], &["upgrade-blueprint", "--split"]] {
        let r = Repo::with(&old);
        let run = r.gdd(flags);
        assert_eq!(run.code, 0, "{}", run.out);
        for line in [
            "green: [seal, tests] -> [seal, tests, slow, lint]",
            "yellow: [seal, tests, lint] -> [seal, tests, slow, lint]",
            "red: [seal, tests, slow, lint] -> [seal, tests, slow, lint]",
        ] {
            assert!(run.has(line), "{}", run.out);
        }
        if flags.len() == 2 {
            let trust = r.read("gdd/trust.feature");
            assert!(trust.contains("painted green by hand in the gdd/1 blueprint; no gate facts yet"), "{trust}");
            assert!(trust.contains("src/ui/**"), "{trust}");
            assert!(run.has("provisional"), "{}", run.out);
            let color = r.gdd(&["color", "--paths", "src/ui/page.txt"]);
            assert_eq!(color.facts["color"], "yellow", "{}", color.out);
        }
    }
}

#[test]
fn split_keeps_all_of_a_multiline_green_zone_title_in_the_comment() {
    let old = BLUEPRINT.replace("  - id: ui\n", "  - id: |-\n      ui\n      Layout and copy\n");
    let r = Repo::with(&old);
    let run = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(run.code, 0, "{}", run.out);
    let trust = r.read("gdd/trust.feature");
    assert!(trust.contains("# Rule: ui Layout and copy"), "{trust}");
    assert!(trust.lines().skip(1).all(|line| line.trim().is_empty() || line.trim_start().starts_with('#')), "{trust}");
}

#[test]
fn splitting_prints_migrations_and_counts_recent_main_colors() {
    let old = BLUEPRINT.replace("  - id: review\n", "  - id: mutation\n    type: machine\n    command: 'mutation run'\n  - id: review\n");
    let r = Repo::with(&old);
    r.write("src/pay/pay.txt", "changed\n");
    r.commit("Change a protected file");
    r.write("src/ui/page.txt", "changed\n");
    r.commit("Change a provisional file");
    let run = r.gdd(&["upgrade-blueprint", "--split"]);
    assert_eq!(run.code, 0, "{}", run.out);
    let config = r.read("gdd/gates.yaml");
    assert!(config.contains("mutates: touched-tests"), "{config}");
    assert!(run.has("expensive") && run.has("touched-tests") && run.has("Removed"), "{}", run.out);
    assert!(run.facts["recent_colors"]["red"].as_u64().unwrap() >= 1, "{}", run.out);
    assert!(run.facts["recent_colors"]["yellow"].as_u64().unwrap() >= 1, "{}", run.out);
    let preview = r.gdd(&["color", "--paths", "src/ui/page.txt"]);
    assert!(preview.facts["skipped"].as_array().unwrap().iter().any(|gate| gate["gate"] == "mutation"), "{}", preview.out);
}
