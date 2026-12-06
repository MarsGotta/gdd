mod common;
use common::*;

#[test]
fn a_build_can_touch_a_path_that_was_not_planned() {
    let r = Repo::new();
    let brief = r.gdd(&["brief", "a1", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on(
        "work/a1",
        Some("main"),
        &[("src/ui/extra.txt", "built\n")],
        "Build the change",
    );
    let build = r.report("a1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let next = r.gdd(&["next", "a1"]);
    assert_eq!(next.facts["state"]["next"]["step"], "gates", "{}", next.out);
}

#[test]
fn two_briefs_can_plan_the_same_file_within_the_parallel_cap() {
    let bp = BLUEPRINT.replace("contract: gdd/1", "contract: gdd/1\nparallel: 2");
    let r = Repo::with(&bp);
    for id in ["a1", "a2"] {
        let brief = r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]);
        assert_eq!(brief.code, 0, "{}", brief.out);
    }
    let full = r.gdd(&["brief", "a3", "--paths", "src/ui/extra.txt"]);
    assert_eq!(full.facts["refused"], "parallel-full", "{}", full.out);
}

#[test]
fn two_changes_can_list_the_same_goal_without_planned_paths() {
    let r = Repo::new();
    let goal = r.gdd_as_is(&[
        "goal",
        "fewer-requests",
        "Let shoppers use their coupons",
        "--know",
        "Fewer coupon questions",
        "--where",
        "Support inbox",
    ]);
    assert_eq!(goal.code, 0, "{}", goal.out);
    for id in ["a1", "a2"] {
        let brief = r.gdd_as_is(&["brief", id, "--goal", "fewer-requests"]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        let next = r.gdd_as_is(&["next", id]);
        assert_eq!(next.facts["goal"]["id"], "fewer-requests", "{}", next.out);
        assert!(next.has("Fewer coupon questions"), "{}", next.out);
    }
}

#[test]
fn a_new_change_without_a_goal_is_refused() {
    let r = Repo::new();
    for args in [
        vec!["brief", "a1"],
        vec!["brief", "a1", "--paths", "src/ui/page.txt"],
    ] {
        let brief = r.gdd_as_is(&args);
        assert_eq!(brief.facts["refused"], "goal-required", "{}", brief.out);
        assert!(brief.has("gdd goal"), "{}", brief.out);
    }
}

fn sealed_brief(r: &Repo, id: &str) -> [String; 2] {
    let docs = brief_md(r, id);
    let feature = format!("features/{id}.feature");
    r.write(&feature, &ok_feature(id));
    let seal = r.gdd(&["seal", id, &docs, &feature]);
    assert_eq!(seal.code, 0, "{}", seal.out);
    [docs, feature]
}

#[test]
fn tidy_goes_straight_to_build_even_with_a_sealed_brief() {
    let r = Repo::new();
    let files = sealed_brief(&r, "a1");
    let brief = r.gdd_as_is(&["brief", "a1", &files[0], &files[1], "--nature", "tidy"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    assert_eq!(brief.facts["next"], "build", "{}", brief.out);
}

#[test]
fn text_touching_rust_code_needs_a_different_brief() {
    let r = Repo::new();
    let brief = r.gdd_as_is(&["brief", "a1", "--nature", "text"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    r.commit_on(
        "work/a1",
        Some("main"),
        &[("src/ui/widget.rs", "fn widget() {}\n")],
        "Add code",
    );
    let next = r.gdd_as_is(&["next", "a1"]);
    assert_eq!(
        next.facts["state"]["next"]["blocked"], "nature-mismatch",
        "{}",
        next.out
    );
    assert!(next.has("src/ui/widget.rs"), "{}", next.out);
    assert!(next.has("gdd brief a1 --nature"), "{}", next.out);
}

#[test]
fn two_briefs_report_their_shared_sealed_feature() {
    let r = Repo::new();
    let feature = "features/coupon.feature";
    for (id, goal) in [("a1", "fewer-requests"), ("a2", "fewer-mistakes")] {
        assert_eq!(
            r.gdd_as_is(&[
                "goal",
                goal,
                goal,
                "--know",
                "Fewer coupon questions",
                "--where",
                "Support inbox"
            ])
            .code,
            0
        );
        let brief = brief_md(&r, id);
        r.write(feature, &ok_feature(id));
        let seal = r.gdd(&["seal", id, &brief, feature]);
        assert_eq!(seal.code, 0, "{}", seal.out);
        let result = r.gdd_as_is(&["brief", id, &brief, feature, "--goal", goal]);
        assert_eq!(result.code, 0, "{}", result.out);
        if id == "a2" {
            let clash = &result.facts["clashes"][0];
            assert_eq!(clash["id"], "a1", "{}", result.out);
            assert_eq!(clash["goal"]["id"], "fewer-requests", "{}", result.out);
            assert_eq!(
                clash["features"],
                serde_json::json!([feature]),
                "{}",
                result.out
            );
        }
    }
    let first = r.gdd_as_is(&["brief", "a1"]);
    assert_eq!(first.code, 0, "{}", first.out);
    assert_eq!(first.facts["clashes"][0]["id"], "a2", "{}", first.out);
}

#[test]
fn legacy_promise_flags_create_an_implicit_goal() {
    let r = Repo::new();
    let brief = r.gdd_as_is(&[
        "brief",
        "a1",
        "--expected",
        "Clearer coupon messages",
        "--signal",
        "Fewer coupon questions",
        "--where",
        "Support inbox",
    ]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    assert_eq!(brief.facts["goal"]["id"], "a1", "{}", brief.out);
    assert_eq!(brief.facts["goal"]["implicit"], true, "{}", brief.out);
}

#[test]
fn a_retirement_raises_color_once_and_requires_the_checks_sweep() {
    let r = Repo::with(&BLUEPRINT.replace(
        "checks: [brief-approval, seal, tests, slow, review]",
        "checks: [seal, tests, slow, review]",
    ));
    let goal = r.fixture_goal();
    let missing = r.gdd(&["brief", "a1", "--goal", goal, "--retires"]);
    assert_eq!(missing.facts["refused"], "retirement-required", "{}", missing.out);
    let invalid = r.gdd(&["brief", "a1", "--nature", "tidy", "--retires", "--retirement", "Remove the old header"]);
    assert_eq!(invalid.facts["refused"], "retirement-nature", "{}", invalid.out);
    let args = ["brief", "a1", "--goal", goal, "--retires", "--retirement", "Remove the old header", "--paths", "src/ui/page.txt"];
    for _ in 0..2 {
        let brief = r.gdd_as_is(&args);
        assert_eq!(brief.code, 0, "{}", brief.out);
        assert_eq!(brief.facts["color"], "yellow", "{}", brief.out);
        assert_eq!(brief.facts["next"], "checks", "{}", brief.out);
        assert!(
            brief.has("old checks the retirement leaves wrong"),
            "{}",
            brief.out
        );
    }
    let launch = r.gdd(&["launch", "a1", "checks"]);
    assert!(launch.facts["prompt"].as_str().unwrap_or_default().contains("Remove the old header"), "{}", launch.out);
    let missing = r.gdd(&["brief", "a1", "--goal", goal, "--retires"]);
    assert_eq!(missing.facts["refused"], "retirement-required", "{}", missing.out);
    let report = r.report("a1", "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(report.code, 0, "{}", report.out);
    assert_eq!(report.facts["next"], "build", "{}", report.out);
}

#[test]
fn checks_and_debt_go_from_seal_to_gates_without_a_builder() {
    for nature in ["checks", "debt"] {
        let r = Repo::new();
        let brief = r.gdd_as_is(&["brief", "a1", "--nature", nature]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        assert_eq!(brief.facts["next"], "checks", "{}", brief.out);
        let files = [
            ("tests/coupon.test", "Existing coupon test\n"),
            ("features/coupon.feature", "Feature: Coupon\n"),
        ];
        r.commit_on("gdd-seal/a1", Some("main"), &files, "Seal the checks");
        let report = r.report("a1", "checks", &report_block("gdd-checks", "sealed"), &[]);
        assert_eq!(report.code, 0, "{}", report.out);
        assert_eq!(report.facts["next"], "gates", "{}", report.out);
        let build = r.gdd_as_is(&["launch", "a1", "build"]);
        assert!(build.has("no builder round"), "{}", build.out);
        let gates = r.gdd_as_is(&["gates", "a1"]);
        assert_eq!(gates.code, 0, "{}", gates.out);
        assert_eq!(gates.facts["next"], "review", "{}", gates.out);
    }
}

#[test]
fn debt_cannot_seal_a_product_edit() {
    let r = Repo::new();
    assert_eq!(r.gdd_as_is(&["brief", "a1", "--nature", "debt"]).code, 0);
    r.commit_on(
        "gdd-seal/a1",
        Some("main"),
        &[("src/ui/widget.rs", "fn widget() {}\n")],
        "Edit product code",
    );
    let report = r.report("a1", "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(report.facts["refused"], "nature-mismatch", "{}", report.out);
}

#[test]
fn undo_runs_the_gates_on_the_revert_without_a_build_report() {
    undo_round(Repo::new());
}

#[test]
fn an_undo_with_a_parallel_cap_opens_its_follow_up_without_hanging() {
    undo_round(Repo::with(&BLUEPRINT.replace("contract: gdd/1", "contract: gdd/1\nparallel: 2")));
}

fn undo_round(r: Repo) {
    let path = "src/ui/page.txt";
    let original = r.read(path);
    assert_eq!(r.gdd(&["brief", "shipped", "--paths", path]).code, 0);
    r.commit_on("work/shipped", Some("main"), &[(path, "Changed\n")], "Change page");
    assert_eq!(r.report("shipped", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "shipped"]).code, 0);
    let pass = r.review_pass("shipped", "green", "");
    assert_eq!(r.report("shipped", "review", &pass, &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge change", "work/shipped"]);
    assert_eq!(r.gdd(&["ship", "shipped", "--done", "main"]).code, 0);

    let brief = r.gdd_as_is(&["brief", "a1", "--nature", "undo", "--undoes", "shipped", "--paths", path]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    assert_eq!(brief.facts["next"], "gates", "{}", brief.out);
    r.commit_on("work/a1", Some("main"), &[(path, &original)], "Revert the change");
    let gates = r.gdd_as_is(&["gates", "a1"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(gates.facts["next"], "review", "{}", gates.out);
}

#[test]
fn a_fix_requires_a_failing_regression_check_before_building() {
    let r = Repo::new();
    r.write("tests/other.sh", "exit 1\n");
    r.commit("Record an unrelated check");
    let brief = r.gdd_as_is(&["brief", "a1", "--nature", "fix"]);
    assert_eq!(brief.facts["next"], "checks", "{}", brief.out);
    let base = r.git(&["rev-parse", "main"]);
    let seal = r.commit_on(
        "gdd-seal/a1",
        Some("main"),
        &[("tests/run.sh", "grep -q fixed src/ui/page.txt\n")],
        "Seal a regression check",
    );
    let report = report_block("gdd-checks", "sealed");
    let missing = r.report("a1", "checks", &report, &[]);
    assert_eq!(
        missing.facts["refused"], "missing-proofs",
        "{}",
        missing.out
    );
    let mut proofs = serde_json::json!([{
        "gate": "tests", "check": "rejects", "on": base, "test": "tests/other.sh",
        "command": "sh tests/run.sh", "exit": 1, "failed": "expected fixed", "tail": "expected fixed"
    }]);
    let path = r.dir.path().join("proofs.json");
    std::fs::write(&path, proofs.to_string()).unwrap();
    let unsealed = r.report("a1", "checks", &report, &["--proofs", path.to_str().unwrap()]);
    assert_eq!(unsealed.facts["refused"], "missing-proofs", "{}", unsealed.out);
    assert!(unsealed.facts["why"].as_str().unwrap().contains("tests/other.sh"));
    assert!(unsealed.facts["instead"].as_str().unwrap().contains("gdd report a1 checks"));
    assert!(!r.log_lines("a1").iter().any(|entry| entry["step"] == "checks"));

    proofs[0]["test"] = serde_json::json!("tests/run.sh");
    std::fs::write(&path, proofs.to_string()).unwrap();
    let checks = r.report(
        "a1",
        "checks",
        &report,
        &["--proofs", path.to_str().unwrap()],
    );
    assert_eq!(checks.code, 0, "{}", checks.out);
    assert_eq!(checks.facts["next"], "build", "{}", checks.out);
    r.commit_on(
        "work/a1",
        Some(&seal),
        &[("src/ui/page.txt", "fixed\n")],
        "Fix the page",
    );
    assert_eq!(
        r.report("a1", "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    let gates = r.gdd_as_is(&["gates", "a1"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert_eq!(gates.facts["next"], "review", "{}", gates.out);
}

#[test]
fn around_requires_a_person_when_its_seal_has_judging_files() {
    let r = Repo::new();
    r.write("src/ui/config.txt", "disabled\n");
    r.commit("Track the existing configuration");
    let files = sealed_brief(&r, "a1");
    let brief = r.gdd_as_is(&["brief", "a1", &files[0], &files[1], "--nature", "around"]);
    assert_eq!(brief.facts["next"], "build", "{}", brief.out);
    r.commit_on(
        "work/a1",
        Some("gdd-seal/a1"),
        &[("src/ui/config.txt", "enabled\n")],
        "Edit surrounding configuration",
    );
    let build = r.report("a1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd_as_is(&["gates", "a1"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    let launch = r.gdd_env(&["launch", "a1", "review"], &[("GDD_ENV", "fake")]);
    let review = r.report(
        "a1",
        "review",
        &launch.with_reviewed(&review_text("pass", "green", "")),
        &[],
    );
    assert_eq!(review.code, 0, "{}", review.out);
    assert_eq!(review.facts["next"], "ask", "{}", review.out);
    assert!(review.has("touching what judges it"), "{}", review.out);
}

#[test]
fn gates_use_the_touched_color_when_the_estimate_misses_a_zone() {
    let bp = BLUEPRINT
        .replace(
            "  - id: slow",
            "  - id: core-tests\n    type: machine\n    command: echo core gate ran\n  - id: slow",
        )
        .replace(
            "brief-approval, seal, tests, slow, review",
            "brief-approval, seal, tests, core-tests, slow, review",
        );
    let r = Repo::with(&bp);
    let brief = r.gdd_as_is(&[
        "brief",
        "a1",
        "--nature",
        "tidy",
        "--paths",
        "src/ui/page.txt",
    ]);
    assert_eq!(brief.facts["color"], "green", "{}", brief.out);
    r.commit_on(
        "work/a1",
        Some("main"),
        &[("src/core/app.txt", "ok, tidy\n")],
        "Tidy the application",
    );
    assert_eq!(
        r.report("a1", "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    let list = r.gdd_as_is(&["gates", "a1", "--list"]);
    assert_eq!(list.code, 0, "{}{}", list.out, list.err);
    let listed: serde_json::Value = serde_json::from_str(&list.out).unwrap();
    let gates = r.gdd_as_is(&["gates", "a1"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    assert!(gates.has("core-tests"), "{}", gates.out);
    let events = r.log_lines("a1");
    let judged: Vec<_> = events.last().unwrap()["gates"].as_array().unwrap().iter()
        .map(|gate| serde_json::json!({"id": gate["gate"], "command": gate["command"]}))
        .collect();
    assert_eq!(listed, serde_json::json!(judged));
}

#[test]
fn the_same_scenario_id_clashes_across_feature_files() {
    let r = Repo::new();
    for id in ["a1", "a2"] {
        let docs = brief_md(&r, id);
        let feature = format!("features/{id}.feature");
        r.write(
            &feature,
            &ok_feature(id).replace(&format!("@id:{id}-1"), "@id:coupon"),
        );
        let seal = r.gdd(&["seal", id, &docs, &feature]);
        assert_eq!(seal.code, 0, "{}", seal.out);
        let brief = r.gdd(&["brief", id, &docs, &feature]);
        assert_eq!(brief.code, 0, "{}", brief.out);
        if id == "a2" {
            let shared = &brief.facts["clashes"][0];
            assert_eq!(shared["id"], "a1", "{}", brief.out);
            assert_eq!(
                shared["scenarios"],
                serde_json::json!(["coupon"]),
                "{}",
                brief.out
            );
            assert_eq!(shared["features"], serde_json::json!([]), "{}", brief.out);
        }
    }
}

#[test]
fn debt_cannot_take_a_product_edit_from_a_later_seal() {
    let r = Repo::new();
    assert_eq!(r.gdd_as_is(&["brief", "a1", "--nature", "debt"]).code, 0);
    r.commit_on(
        "gdd-seal/a1",
        Some("main"),
        &[
            ("tests/coupon.test", "Existing coupon test\n"),
            ("features/coupon.feature", "Feature: Coupon\n"),
        ],
        "Seal the checks",
    );
    let checks = r.report("a1", "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(checks.code, 0, "{}", checks.out);
    r.write("src/ui/widget.rs", "fn widget() {}\n");
    let seal = r.gdd_as_is(&["seal", "a1", "src/ui/widget.rs"]);
    assert_eq!(seal.code, 0, "{}", seal.out);
    let next = r.gdd_as_is(&["next", "a1"]);
    assert_eq!(next.facts["refused"], "nature-mismatch", "{}", next.out);
    assert!(next.has("src/ui/widget.rs"), "{}", next.out);
}

#[test]
fn a_reviewer_is_asked_whether_a_new_product_file_fits_a_tidy() {
    let bp = BLUEPRINT.replace("contract: gdd/1", "contract: gdd/2")
        .replace("brief-approval, seal", "seal").replace("checks:", "gates:").replace("    cases: each change\n", "");
    let r = Repo::with(&bp);
    assert_eq!(r.gdd(&["brief", "promo", "--nature", "tidy"]).code, 0);
    let file = "src/ui/promo.txt";
    r.commit_on("work/promo", Some("main"), &[(file, "Free shipping\n")], "Add a promotion");
    let build = r.report("promo", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(build.code, 0, "{}", build.out);
    let gates = r.gdd(&["gates", "promo"]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    let review = r.gdd(&["launch", "promo", "review"]);
    let prompt = review.facts["prompt"].as_str().expect(&review.out);
    assert!(prompt.contains("fit the tidy nature") && prompt.contains(file), "{prompt}");
}
