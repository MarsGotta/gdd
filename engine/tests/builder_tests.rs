mod common;
use common::*;

fn assert_ok(run: Run) -> Run {
    assert_eq!(run.code, 0, "{}\n{}", run.out, run.err);
    run
}

fn repo(tests_are_protected: bool) -> Repo {
    let r = Repo::new();
    r.write("gdd/blueprint.md", &BLUEPRINT.replace(
        "checks: [brief-approval, seal, tests, slow, review]",
        "checks: [seal, tests, slow, review]",
    ).replace("runs_before_review: 1", "runs_before_review: 3"));
    assert_ok(r.gdd(&["upgrade-blueprint", "--split"]));
    r.write("gdd/trust.feature", "Feature: Trusted zones\n  Rule: ui\n    2026-12-05 because its gates caught regressions.\n    Scenario: UI files\n      Given a change that touches \"src/ui/**\"\n      Then its color is green\n");
    if tests_are_protected {
        r.write("gdd/protected", "/src/ui/private/ @owner\n");
    }
    r.write("src/ui/widget.test.js", "// existing check\n");
    r.write("features/widget.feature", "Feature: Widget\n  @id:widget-text\n  Scenario: Show the label\n    Given a widget\n    Then its label is visible\n");
    r.commit("Adopt the split plan and track a test");
    r
}

fn correction(r: &Repo) -> String {
    let commit = r.git(&["rev-parse", "main"]);
    let proof = serde_json::json!({"what": "widget selector", "commit": commit, "result": "visible",
        "command": "sh tests/run.sh", "output": "tests/run.sh"});
    report_block("gdd-build", "done").replace("caught: none", &format!(
        "caught: none\ntest-edit: src/ui/widget.test.js | widget-text\nproof: {proof}"
    ))
}

fn build(r: &Repo, id: &str, paths: &[(&str, &str)]) -> Run {
    r.commit_on(
        &format!("work/{id}"),
        Some("main"),
        paths,
        "Build and test the widget",
    );
    assert_ok(r.report(id, "build", &correction(r), &[]))
}

#[test]
fn a_text_change_can_correct_where_a_test_looks() {
    let r = repo(false);
    assert_ok(r.gdd(&["brief", "copy", "--nature", "text", "--paths", "src/ui/page.txt"]));
    build(&r, "copy", &[
        ("src/ui/page.txt", "Updated copy\n"),
        ("src/ui/widget.test.js", "// look at the container\n"),
    ]);
    assert_ok(r.gdd(&["gates", "copy"]));
    let launch = assert_ok(r.gdd(&["launch", "copy", "review"]));
    assert!(launch.has("src/ui/widget.test.js"), "{}", launch.out);
    let pass = launch.with_reviewed(&format!("pass\n{}", report_block("gdd-review", "pass")));
    assert_eq!(r.report("copy", "review", &pass, &[]).facts["refused"], "test-edits-unreviewed");
    let pass = pass.replace("caught: none", "caught: none\ntest-edit: src/ui/widget.test.js | kept");
    assert_ok(r.report("copy", "review", &pass, &[]));
    assert_eq!(r.log_lines("copy").iter().filter(|v| v["step"] == "brief").count(), 1);
}

#[test]
fn the_builder_can_fix_an_existing_test_and_the_reviewer_must_account_for_it() {
    let r = repo(false);
    assert_ok(r.gdd(&["brief", "widget", "--nature", "around", "--paths", "src/ui/widget.js"]));
    build(
        &r,
        "widget",
        &[
            ("src/ui/widget.js", "// product\n"),
            ("src/ui/widget.test.js", "// look at the container\n"),
            ("src/ui/new.test.js", "// builder's own test\n"),
        ],
    );
    let step = r.log_lines("widget").pop().unwrap();
    let files = serde_json::json!(["src/ui/widget.test.js"]);
    assert_eq!(step["test_edits"], files);
    let next = assert_ok(r.gdd(&["next", "widget"]));
    assert_eq!(next.facts["test_edits"], files);
    assert_eq!(next.facts["touched_color"], "yellow");
    assert_ok(r.gdd(&["gates", "widget"]));
    let launch = assert_ok(r.gdd(&["launch", "widget", "review"]));
    assert!(launch.has("src/ui/widget.test.js"));
    let pass = launch.with_reviewed(&format!("pass\n{}", report_block("gdd-review", "pass")));
    let refused = r.report("widget", "review", &pass, &[]);
    assert_eq!(
        refused.facts["refused"], "test-edits-unreviewed",
        "{}",
        refused.out
    );
    let loosened = pass.replace(
        "caught: none",
        "caught: none\ntest-edit: src/ui/widget.test.js | loosened",
    );
    assert_ok(r.report("widget", "review", &loosened, &[]));
    let next = r.gdd(&["next", "widget"]);
    assert_eq!(next.facts["state"]["next"]["step"], "checks", "{}", next.out);
}

#[test]
fn a_seal_merge_keeps_shipped_product_files_out_of_test_corrections() {
    let r = repo(false);
    let id = "resume";
    let seal = "gdd-seal/resume";
    let css = "src/ui/features/editor-pane.css";
    let product = "src/ui/editor.js";
    let helper = "src/ui/resume-check-helper.js";
    let brief = brief_md(&r, id);
    let feature = "features/resume.feature";
    r.write(feature, &ok_feature(id));
    assert_ok(r.gdd(&["seal", id, &brief, feature]));
    assert_ok(r.gdd(&["brief", id, &brief, feature, "--goal", r.fixture_goal(), "--paths", css]));
    r.commit_on(seal, None, &[
        ("tests/resume.sh", "grep -q resume src/ui/editor.js # gdd:resume-1\n"),
        (helper, "// support code sealed with the check\n"),
    ], "Seal the Resume checks");

    r.write(css, ".editor { color: red; }\n");
    r.write(product, "// shipped editor\n");
    r.commit("Ship the editor on main");
    r.merge_into(seal, &["main"]);
    r.write("src/ui/other.js", "// another shipped change\n");
    r.commit("Advance main before recording the seal merge");
    assert_ok(r.gdd(&["seal", id, "--merge-main"]));
    assert_ok(r.report(id, "checks", &sealed_case(id), &[]));

    r.commit_on("work/resume", Some(seal), &[
        (css, ".editor { color: blue; }\n"),
        (product, "// resume in the editor\n"),
    ], "Build Resume on the shipped editor");
    let report = report_block("gdd-build", "done");
    assert_ok(r.report(id, "build", &report, &["--check"]));
    let log = r.log_lines(id);
    let checks = &log.last().unwrap()["seal"]["checks"];
    assert!(checks[helper].is_string(), "{checks}");
    assert!(checks[css].is_null() && checks[product].is_null(), "{checks}");

    r.commit_on("work/resume", None, &[(helper, "// changed by the builder\n")], "Edit the sealed helper");
    let refused = r.report(id, "build", &report, &["--check"]);
    assert_eq!(refused.code, 0, "{}", refused.out);
    assert!(refused.has(&format!("no scenario explains the correction of {helper}")), "{}", refused.out);
}

fn seal_protects_unchanged_fixture(id: &str, merges: usize) {
    let r = repo(false);
    let fixture = "src/ui/fixtures/users.json";
    r.write(fixture, "[\"ana\"]\n");
    r.commit("Add an existing fixture to main");
    let seal = format!("gdd-seal/{id}");
    let brief = brief_md(&r, id);
    let feature = format!("features/{id}.feature");
    r.write(&feature, &ok_feature(id));
    assert_ok(r.gdd(&["seal", id, &brief, &feature, fixture]));
    assert!(r.log_lines(id).last().unwrap()["files"][fixture].is_string());
    assert_ok(r.gdd(&["brief", id, &brief, &feature, "--goal", r.fixture_goal(), "--paths", "src/ui/editor.js"]));
    r.commit_on(&seal, None, &[
        (&format!("tests/{id}.sh"), &format!("grep -q ok src/ui/editor.js # gdd:{id}-1\n")),
    ], "Seal the checks");
    for merge in 0..merges {
        r.write(&format!("src/ui/shipped-{merge}.js"), "// another shipped change\n");
        r.commit("Advance main");
        assert_ok(r.gdd(&["seal", id, "--merge-main"]));
    }
    assert_ok(r.report(id, "checks", &sealed_case(id), &[]));
    r.commit_on(&format!("work/{id}"), Some(&seal), &[
        ("src/ui/editor.js", "// ok\n"),
        (fixture, "[]\n"),
    ], "Build, and empty the sealed fixture");
    assert_ok(r.report(id, "build", &report_block("gdd-build", "done"), &[]));
    let gates = r.gdd(&["gates", id]);
    assert!(gates.has("the seal failed"), "{}", gates.out);
}

#[test]
fn without_a_merge_the_seal_protects_an_unchanged_fixture() {
    seal_protects_unchanged_fixture("plain", 0);
}

#[test]
fn after_several_main_merges_the_seal_still_protects_an_unchanged_fixture() {
    seal_protects_unchanged_fixture("merged", 2);
}

#[test]
fn a_helper_stays_a_check_when_main_ships_its_identical_copy() {
    let r = repo(false);
    let id = "shared-helper";
    let seal = "gdd-seal/shared-helper";
    let helper = "src/ui/window-helper.js";
    let contents = "// a helper for the sealed check\n";
    assert_ok(r.gdd(&["brief", id, "--nature", "around", "--paths", "src/ui/page.txt"]));
    r.commit_on(seal, Some("main"), &[(helper, contents)], "Write the check helper");
    assert_ok(r.report(id, "checks", &report_block("gdd-checks", "sealed"), &[]));
    r.write("src/ui/first.js", "// first sibling's product code\n");
    r.commit("Ship the first sibling");
    assert_ok(r.gdd(&["seal", id, "--merge-main"]));
    r.write(helper, contents);
    r.write("src/ui/second.js", "// second sibling's product code\n");
    r.commit("Ship the second sibling with the same helper");
    assert_ok(r.gdd(&["seal", id, "--merge-main"]));

    r.commit_on("work/shared-helper", Some(seal), &[
        ("src/ui/first.js", "// update the first product file\n"),
        ("src/ui/second.js", "// update the second product file\n"),
    ], "Build on both siblings");
    let report = report_block("gdd-build", "done");
    assert_ok(r.report(id, "build", &report, &["--check"]));
    r.commit_on("work/shared-helper", None, &[(helper, "// changed helper\n")], "Edit the sealed helper");
    let refused = r.report(id, "build", &report, &["--check"]);
    assert_eq!(refused.code, 0, "{}", refused.out);
    assert!(refused.has(&format!("no scenario explains the correction of {helper}")), "{}", refused.out);
}

#[test]
fn a_review_of_an_edited_earlier_seal_resumes_the_reviewer_for_an_answer() {
    let r = repo(false);
    let test = "src/ui/catalog.spec.mjs";
    let plan = r.read("gdd/gates.yaml").replace(
        "the Agent tool, with its model field",
        "sh role.sh <model>",
    );
    r.write("gdd/gates.yaml", &plan);
    r.commit("Configure a fixture reviewer");
    for (id, contents) in [
        ("catalogue", "// forbidden: carrito|cart|checkout\n"),
        ("cart", "// forbidden: checkout\n"),
    ] {
        assert_ok(r.gdd(&["brief", id, "--nature", "checks", "--paths", test]));
        r.commit_on(&format!("gdd-seal/{id}"), Some("main"), &[(test, contents)], "Seal catalogue check");
        assert_ok(r.report(id, "checks", &report_block("gdd-checks", "sealed"), &[]));
        assert_ok(r.gdd(&["gates", id]));
        if id == "catalogue" {
            let pass = r.review_pass(id, "green", "");
            assert_ok(r.report(id, "review", &pass, &[]));
            assert_ok(r.gdd(&["ship", id, "--merge"]));
        }
    }

    let review = assert_ok(r.gdd(&["launch", "cart", "review"]));
    assert!(review.has(&format!("The checks role edited these existing tests: {test}.")), "{}", review.out);
    let pass = review_text("pass", "green", "");
    let fix = pass.replace("caught: none", &format!("caught: none\ntest-edit: {test} | no"));
    let response = |message| {
        serde_json::json!({"type": "result", "result": message, "session_id": "cart-review"}).to_string()
    };
    r.write("role.sh", &format!(
        "case \"$*\" in *'--resume=cart-review '*) cat <<'END'\n{}\nEND\n;; *) cat <<'END'\n{}\nEND\n;; esac\n",
        response(fix), response(pass),
    ));
    let args = ["launch", "cart", "review", "--run", "--adapter", "claude"];
    let refused = r.gdd(&args);
    assert_eq!(refused.facts["refused"], "test-edits-unreviewed", "{}", refused.out);
    let why = refused.facts["why"].as_str().unwrap();
    assert!(why.contains(&format!("The checks role edited these existing tests: {test}.")), "{}", refused.out);
    assert_eq!(refused.facts["session_id"], "cart-review", "{}", refused.out);

    let resumed = assert_ok(r.gdd(&args));
    assert!(resumed.has("resuming the session of the last review: cart-review"), "{}", resumed.out);
    assert!(resumed.has(&format!("no answer for {test}")), "{}", resumed.out);
    let logged = r.log_lines("cart").pop().unwrap();
    assert_eq!(logged["test_edits"][test], "loosened");
    assert_eq!(logged["verdict"], "fix");
    assert_eq!(logged["fix_role"], "checks");
    assert_eq!(resumed.facts["next"], "checks", "{}", resumed.out);
}

#[test]
fn a_checks_edit_to_a_test_already_at_base_requires_a_review_answer() {
    let r = repo(false);
    let test = "src/ui/widget.test.js";
    let new_test = "src/ui/fresh.test.js";
    let id = "existing-test";
    assert_ok(r.gdd(&["brief", id, "--nature", "checks", "--paths", test]));
    r.commit_on("gdd-seal/existing-test", Some("main"), &[
        (test, "// replace the old check\n"),
        (new_test, "// add a check\n"),
    ], "Seal an edit and a new test");
    assert_ok(r.report(id, "checks", &report_block("gdd-checks", "sealed"), &[]));
    assert_ok(r.gdd(&["gates", id]));

    let review = assert_ok(r.gdd(&["launch", id, "review"]));
    let pass = review.with_reviewed(&review_text("pass", "green", ""));
    let refused = r.report(id, "review", &pass, &[]);
    assert_eq!(refused.facts["refused"], "test-edits-unreviewed", "{}", refused.out);
    assert!(refused.has(&format!("no answer for {test}")), "{}", refused.out);
    assert!(review.has(&format!("The checks role edited these existing tests: {test}.")), "{}", review.out);
    let pass = pass.replace("caught: none", &format!("caught: none\ntest-edit: {test} | yes"));
    assert_ok(r.report(id, "review", &pass, &[]));
    assert_eq!(r.log_lines(id).last().unwrap()["test_edits"], serde_json::json!({test: "kept"}));
}

#[test]
fn an_unlisted_kept_test_is_logged_even_with_no_required_answers() {
    let r = repo(false);
    assert_ok(r.gdd(&["brief", "copy", "--nature", "text", "--paths", "src/ui/page.txt"]));
    r.commit_on("work/copy", Some("main"), &[("src/ui/page.txt", "Updated copy\n")], "Edit only the copy");
    assert_ok(r.report("copy", "build", &report_block("gdd-build", "done"), &[]));
    assert_ok(r.gdd(&["gates", "copy"]));
    let review = assert_ok(r.gdd(&["launch", "copy", "review"]));
    assert!(review.has("Put no `test-edit:` lines"), "{}", review.out);
    let pass = review_text("pass", "green", "").replace(
        "caught: none", "caught: none\ntest-edit: src/ui/widget.test.js | kept",
    );
    assert_ok(r.report("copy", "review", &review.with_reviewed(&pass), &[]));
    let logged = r.log_lines("copy").pop().unwrap();
    assert_eq!(logged["test_edits"]["src/ui/widget.test.js"], "kept");
    assert_eq!(logged["verdict"], "pass");
}

#[test]
fn a_protected_change_sends_test_edits_back_as_a_proposal() {
    let r = repo(true);
    assert_ok(r.gdd(&["brief", "private-widget", "--nature", "around", "--paths", "src/ui/widget.js"]));
    r.commit_on("work/private-widget", Some("main"), &[
        ("src/ui/private/widget.js", "// product\n"),
        ("src/ui/widget.test.js", "// a changed test\n"),
    ], "Build and change a test");
    let report = r.report("private-widget", "build", &correction(&r), &[]);
    assert_eq!(report.facts["refused"], "test-proposal", "{}", report.out);
    assert!(report.facts["instead"].as_str().unwrap().contains("proposes:"), "{}", report.out);
    assert!(r.log_lines("private-widget").iter().all(|event| event["step"] != "build"));
}

#[test]
fn the_mutation_gate_receives_tests_from_the_whole_change() {
    let r = repo(false);
    let plan = r.read("gdd/gates.yaml").replacen("gates:\n", "gates:\n- id: mutation\n  type: machine\n  mutates: touched-tests\n  command: printf '%s\\\\n' <touched>\n", 1);
    r.write("gdd/gates.yaml", &plan);
    r.commit("Configure a mutation gate");
    let goal = r.fixture_goal();
    let brief = brief_md(&r, "mutation");
    let feature = "features/mutation.feature";
    r.write(feature, &ok_feature("mutation"));
    assert_ok(r.gdd(&["seal", "mutation", &brief, feature]));
    assert_ok(r.gdd(&[
        "brief",
        "mutation",
        &brief,
        feature,
        "--nature",
        "new",
        "--goal",
        goal,
        "--retires",
        "--retirement", "Remove the previous widget selector",
        "--paths",
        "src/ui/widget.js",
    ]));
    let sealed = r.commit_on(
        "gdd-seal/mutation",
        None,
        &[
            (
                "src/ui/widget.test.js",
                "// retired check fixed by checks\n",
            ),
            ("src/ui/retired.test.js", "// corrected during the sweep\n"),
            ("tests/mutation.sh", "grep -q source src/ui/widget.js # gdd:mutation-1\n"),
        ],
        "Seal the retirement sweep",
    );
    assert_ok(r.report(
        "mutation",
        "checks",
        &sealed_case("mutation"),
        &[],
    ));
    let prompt = assert_ok(r.gdd(&["launch", "mutation", "build"]));
    assert!(prompt.facts["prompt"].as_str().unwrap().contains("What stops being true: \"Remove the previous widget selector\""), "{}", prompt.out);
    r.commit_on(
        "work/mutation",
        Some(&sealed),
        &[
            ("src/ui/widget.js", "// source\n"),
            ("src/ui/widget.test.js", "// retarget the sealed check\n"),
            ("src/ui/extra.test.js", "// another check\n"),
        ],
        "Build with the sealed check",
    );
    assert_ok(r.report("mutation", "build", &correction(&r), &[]));
    assert_eq!(
        r.log_lines("mutation").last().unwrap()["test_edits"],
        serde_json::json!(["src/ui/widget.test.js"])
    );
    assert_ok(r.gdd(&["gates", "mutation"]));
    let event = r.log_lines("mutation").pop().unwrap();
    let run = event["gates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|gate| gate["gate"] == "mutation")
        .unwrap();
    let command = run["command"].as_str().unwrap();
    assert!(
        command.contains("src/ui/widget.test.js") && command.contains("src/ui/extra.test.js"),
        "{command}"
    );
    assert!(command.contains("src/ui/retired.test.js"), "{command}");
    assert!(!command.contains("src/ui/widget.js"), "{command}");
    let review = assert_ok(r.gdd(&["launch", "mutation", "review"]));
    assert!(review.has("Mutation evidence"), "{}", review.out);
    assert!(review.has("Remove the previous widget selector"), "{}", review.out);
    let pass = report_block("gdd-review", "pass").replace("caught: none",
        "caught: none\ntest-edit: src/ui/widget.test.js | yes");
    assert_ok(r.report("mutation", "review", &review.with_reviewed(&format!("pass\n{pass}")), &[]));
}

#[test]
fn the_checks_prompt_asks_for_hidden_examples_in_a_provisional_zone_only() {
    let r = repo(false);
    let plan = r
        .read("gdd/gates.yaml")
        .replace("guarantee: rule", "guarantee: platform");
    r.write(
        "gdd/gates.yaml",
        &format!("{plan}\nhidden: an external tests repository\n"),
    );
    r.commit("Set a location for hidden examples");
    for (id, path, hidden) in [
        ("trusted", "src/ui/widget.js", false),
        ("provisional", "src/core/widget.js", true),
    ] {
        assert_ok(r.gdd(&["brief", id, "--nature", "fix", "--paths", path]));
        let launched = assert_ok(r.gdd(&["launch", id, "checks"]));
        assert_eq!(
            launched.has("Write hidden examples"),
            hidden,
            "{}",
            launched.out
        );
    }
}

#[test]
fn the_checks_report_records_the_hidden_commit_when_the_plan_asks() {
    let r = repo(false);
    let plan = r
        .read("gdd/gates.yaml")
        .replace("guarantee: rule", "guarantee: platform");
    r.write(
        "gdd/gates.yaml",
        &format!("{plan}\nhidden: an external tests repository\n"),
    );
    r.commit("Set a location for hidden examples");
    assert_ok(r.gdd(&[
        "brief",
        "hidden-proof",
        "--nature",
        "checks",
        "--paths",
        "src/core/widget.js",
    ]));
    r.commit_on(
        "gdd-seal/hidden-proof",
        Some("main"),
        &[("tests/widget.test.js", "// a visible test\n")],
        "Seal the visible tests",
    );
    let message = report_block("gdd-checks", "sealed");
    let refused = r.report("hidden-proof", "checks", &message, &[]);
    assert_eq!(
        refused.facts["refused"], "hidden-examples-missing",
        "{}",
        refused.out
    );
    let hidden = "d".repeat(40);
    let message = message.replace("caught: none", &format!("caught: none\nhidden: {hidden}"));
    assert_ok(r.report("hidden-proof", "checks", &message, &[]));
    assert_eq!(
        r.log_lines("hidden-proof").last().unwrap()["seal"]["hidden"],
        hidden
    );
}

#[test]
fn a_protected_test_patch_goes_to_the_checks_role() {
    let r = repo(true);
    assert_ok(r.gdd(&[
        "brief",
        "proposal",
        "--nature",
        "around",
        "--paths",
        "src/ui/private/widget.js",
    ]));
    assert_ok(r.gdd(&["approve", "proposal", "--of", "brief", "--version", "1",
        "--who", "@owner", "--where", "conversation"]));
    let patch = "proposes:\n```diff\ndiff --git a/src/ui/widget.test.js b/src/ui/widget.test.js\n--- a/src/ui/widget.test.js\n+++ b/src/ui/widget.test.js\n@@ -1 +1 @@\n-// existing check\n+// corrected check\n```";
    r.commit_on(
        "work/proposal",
        Some("main"),
        &[("src/ui/private/widget.js", "// the protected change\n")],
        "Build without applying the test patch",
    );
    let message = format!("{patch}\n{}", report_block("gdd-build", "proposed"));
    let reported = assert_ok(r.report("proposal", "build", &message, &[]));
    assert_eq!(reported.facts["next"], "checks", "{}", reported.out);
    let gates = r.gdd(&["gates", "proposal"]);
    assert_eq!(gates.facts["refused"], "out-of-order", "{}", gates.out);
    let launch = assert_ok(r.gdd(&["launch", "proposal", "checks"]));
    assert!(launch.has("+// corrected check"), "{}", launch.out);
}

#[test]
fn a_tidy_test_correction_keeps_missing_citations_and_measurements_visible() {
    let r = repo(false);
    let base = r.git(&["rev-parse", "main"]);
    assert_ok(r.gdd(&["brief", "tidy-widget", "--nature", "tidy", "--paths", "src/ui/widget.js"]));
    r.commit_on("work/tidy-widget", Some("main"), &[
        ("src/ui/widget.js", "// rename label to caption\n"),
        ("src/ui/widget.test.js", "// find the caption\n"),
    ], "Rename the label selector");
    let report = report_block("gdd-build", "done");
    let missing = assert_ok(r.report("tidy-widget", "build", &report, &["--check"]));
    assert!(missing.has("no scenario explains the correction"), "{}", missing.out);
    let add = |scenario: &str| report.replace("caught: none", &format!(
        "caught: none\ntest-edit: src/ui/widget.test.js | {scenario}\nproof: {{\"what\":\"widget label\",\"commit\":\"{base}\",\"result\":\"visible\",\"command\":\"sh tests/run.sh\",\"output\":\"tests/run.sh\"}}"
    ));
    let unknown = assert_ok(r.report("tidy-widget", "build", &add("not-a-scenario"), &["--check"]));
    assert!(unknown.has("must name one changed test and an existing scenario"), "{}", unknown.out);
    let no_proof = add("widget-text").lines().filter(|line| !line.starts_with("proof:")).collect::<Vec<_>>().join("\n");
    let omitted = assert_ok(r.report("tidy-widget", "build", &no_proof, &["--check"]));
    assert!(omitted.has("no measurement supplied"), "{}", omitted.out);
    let plain = format!("{}\n", no_proof.replace("test-edit:", "proof: The renamed selector finds the caption.\ntest-edit:"));
    assert_ok(r.report("tidy-widget", "build", &plain, &[]));
    assert_eq!(r.log_lines("tidy-widget").last().unwrap()["proof"], "The renamed selector finds the caption.");
    assert_ok(r.gdd(&["gates", "tidy-widget"]));
    let launch = assert_ok(r.gdd(&["launch", "tidy-widget", "review"]));
    assert!(launch.has("widget-text"), "{}", launch.out);
    let verdict = report_block("gdd-review", "pass").replace("caught: none",
        "caught: none\ntest-edit: src/ui/widget.test.js | yes");
    assert_ok(r.report("tidy-widget", "review", &launch.with_reviewed(&format!("pass\n{verdict}")), &[]));
}

#[test]
fn an_around_change_that_only_edits_tests_goes_to_checks() {
    let r = repo(false);
    assert_ok(r.gdd(&["brief", "tests-only", "--nature", "around", "--paths", "src/ui/widget.test.js"]));
    r.commit_on("work/tests-only", Some("main"), &[("src/ui/widget.test.js", "// fewer assertions\n")], "Edit only a test");
    let report = r.report("tests-only", "build", &report_block("gdd-build", "done"), &[]);
    assert_ne!(report.code, 0, "{}", report.out);
    let next = r.gdd(&["next", "tests-only"]);
    assert!(next.has("--nature checks"), "{}", next.out);
    let brief = assert_ok(r.gdd(&["brief", "tests-only", "--nature", "checks"]));
    assert_eq!(brief.facts["next"], "checks", "{}", brief.out);
    let seal = r.commit_on("gdd-seal/tests-only", Some("main"), &[
        ("src/ui/widget.test.js", "// the checks role's correction\n"),
    ], "Seal the corrected test");
    assert_ok(r.report("tests-only", "checks", &report_block("gdd-checks", "sealed"), &[]));
    assert_ok(r.gdd(&["gates", "tests-only"]));
    assert_eq!(r.log_lines("tests-only").last().unwrap()["head"], seal);
}

#[test]
fn a_gate_runner_correction_goes_to_the_checks_role_as_a_patch() {
    let r = repo(false);
    assert_ok(r.gdd(&["brief", "runner", "--nature", "tidy", "--paths", "src/ui/page.txt"]));
    let before = r.read("tests/run.sh");
    let changed = format!("{}\n# corrected runner\n", before.trim_end());
    r.commit_on("work/runner", Some("main"), &[("src/ui/page.txt", "Tidy the page\n"), ("tests/run.sh", &changed)], "Edit the gate runner");
    let denied = r.report("runner", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(denied.facts["refused"], "test-proposal", "{}", denied.out);
    assert!(denied.facts["instead"].as_str().unwrap().contains("proposes:"));
    let patch = r.git(&["diff", "main", "work/runner", "--", "tests/run.sh"]);
    let head = r.commit_on("work/runner", None, &[("tests/run.sh", &before)], "Leave the runner correction to the checks role");
    let proof = serde_json::json!({
        "what": "the runner accepts a valid result", "commit": head, "result": "passes with the proposed patch",
        "command": "sh tests/run.sh", "output": "tests/run.sh"
    });
    let report = report_block("gdd-build", "proposed").replace("caught: none", &format!("caught: none\nproof: {proof}"));
    let msg = format!("proposes:\n```diff\n{patch}\n```\n{report}");
    let proposed = assert_ok(r.report("runner", "build", &msg, &[]));
    assert_eq!(proposed.facts["next"], "checks", "{}", proposed.out);
    let launch = assert_ok(r.gdd(&["launch", "runner", "checks"]));
    assert!(launch.has("corrected runner"), "{}", launch.out);
    assert!(launch.has("passes with the proposed patch"), "{}", launch.out);
    r.commit_on("gdd-seal/runner", Some("main"), &[("tests/run.sh", &changed)], "Seal the corrected gate runner");
    assert_ok(r.report("runner", "checks", &report_block("gdd-checks", "sealed"), &[]));
}

const WINDOW_CHANGE: &str = "quiet-gate-windows";
const SCREEN_CHECK: &str = "tests/whole/support/screen.mjs";

fn answer_about_a_sealed_check(r: &Repo, answer: &str) -> String {
    let id = WINDOW_CHANGE;
    let screen = SCREEN_CHECK;
    let plan = r.read("gdd/gates.yaml")
        .replace("sh tests/run.sh", &format!("sh tests/run.sh {screen}"))
        .replace("    checks: each change\n", "");
    r.write("gdd/gates.yaml", &plan);
    r.commit("Name the screen helper in the gate");
    assert_ok(r.gdd(&["brief", id, "--nature", "around", "--paths", "src/ui/page.txt"]));
    let seal = r.commit_on("gdd-seal/quiet-gate-windows", Some("main"), &[
        (screen, "const windows = allWindows.filter(window => window.onscreen);\n"),
    ], "Seal the screen helper");
    assert_ok(r.report(id, "checks", &report_block("gdd-checks", "sealed"), &[]));
    let head = r.commit_on("work/quiet-gate-windows", Some(&seal), &[
        ("src/ui/page.txt", "Start the window off screen\n"),
    ], "Build with the original helper");
    let question = format!("May the sealed check in {screen} find the window without its onscreen flag?");
    let proof = serde_json::json!({
        "what": "quiet-1 and quiet-2", "commit": head, "result": "0 of 3 as sealed, 5 of 5 with the correction",
        "command": "sh tests/run.sh", "output": "tests/run.sh"
    });
    let message = report_block("gdd-build", "done").replace("caught: none", &format!(
        "caught: none\nquestion: {question}\nquestion-scope: protected\nproof: {proof}"
    ));
    let reported = assert_ok(r.report(id, "build", &message, &[]));
    let line = reported.facts["question_line"].to_string();
    let answered = assert_ok(r.gdd(&["--no-journal", "answer", id, "--question", &line, "--by", "person", answer]));
    assert_eq!(answered.facts["next"], "checks", "{}", answered.out);
    assert_eq!(r.gdd(&["gates", id]).facts["refused"], "out-of-order");
    question
}

#[test]
fn a_persons_answer_about_a_sealed_check_goes_to_checks_then_build_before_the_gates() {
    let r = repo(false);
    let id = WINDOW_CHANGE;
    let answer = "Yes: find the window without its onscreen flag and keep checking that it lies outside every screen.";
    let question = answer_about_a_sealed_check(&r, answer);
    let launch = assert_ok(r.gdd(&["launch", id, "checks"]));
    for words in [question.as_str(), answer, "0 of 3 as sealed, 5 of 5 with the correction"] {
        assert!(launch.has(words), "{}", launch.out);
    }

    r.commit_on("gdd-seal/quiet-gate-windows", None, &[
        (SCREEN_CHECK, "const windows = allWindows;\n"),
    ], "Seal the corrected window lookup");
    let sealed = assert_ok(r.report(id, "checks", &report_block("gdd-checks", "sealed"), &[]));
    assert_eq!(sealed.facts["next"], "build", "{}", sealed.out);
    assert_eq!(r.gdd(&["gates", id]).facts["refused"], "out-of-order");
    let build = assert_ok(r.gdd(&["launch", id, "build"]));
    for words in [answer, "proposes:", "proof:", "unapplied", "checks role", "seals"] {
        assert!(build.has(words), "{}", build.out);
    }
    let report = report_block("gdd-build", "done");
    assert_eq!(r.report(id, "build", &report, &["--check"]).facts["refused"], "start-missing");
    r.git(&["switch", "work/quiet-gate-windows"]);
    r.git(&["merge", "--no-edit", "gdd-seal/quiet-gate-windows"]);
    assert_ok(r.report(id, "build", &report, &[]));
    let gates = assert_ok(r.gdd(&["gates", id]));
    assert!(gates.has("seal"), "{}", gates.out);
}

fn declining_a_test_correction_resumes_the_builder(answer: &str, reason: &str) {
    let r = repo(false);
    let id = WINDOW_CHANGE;
    answer_about_a_sealed_check(&r, answer);
    let seal = r.git(&["rev-parse", "gdd-seal/quiet-gate-windows"]);
    let stopped = report_block("gdd-checks", "stopped");
    let retry = assert_ok(r.report(id, "checks", &stopped, &[]));
    assert_eq!(retry.facts["next"], "checks", "{}", retry.out);
    let stopped = assert_ok(r.report(id, "checks", &format!("CANNOT: kept {SCREEN_CHECK}:1 {reason}\n{stopped}"), &[]));
    assert_eq!(stopped.facts["next"], "build", "{}", stopped.out);
    assert_eq!(r.gdd(&["gates", id]).facts["refused"], "out-of-order");
    assert_eq!(r.git(&["rev-parse", "gdd-seal/quiet-gate-windows"]), seal);
    let build = assert_ok(r.gdd(&["launch", id, "build"]));
    let prompt = build.facts["prompt"].as_str().unwrap();
    assert!(prompt.contains(answer) && prompt.contains(reason), "{prompt}");
    r.commit_on("work/quiet-gate-windows", None, &[
        ("src/ui/page.txt", "Use the existing window lookup on the main screen\n"),
    ], "Build with the existing check");
    assert_ok(r.report(id, "build", &report_block("gdd-build", "done"), &[]));
    assert_ok(r.gdd(&["gates", id]));
}

#[test]
fn a_no_about_a_sealed_check_reaches_the_builder() {
    declining_a_test_correction_resumes_the_builder(
        "No: keep the onscreen flag and open the window on the main screen in src/ui/page.txt instead.",
        "the person kept the onscreen flag, so the helper stays as sealed",
    );
}

#[test]
fn a_correction_that_breaks_the_scenario_goes_back_to_build_with_the_answer() {
    declining_a_test_correction_resumes_the_builder(
        "Yes: find the window without its onscreen flag if it still identifies the active window.",
        "the lookup would include inactive windows and break the scenario, so the helper stays as sealed",
    );
}

#[test]
fn ordinary_checks_commit_on_the_change_branch_and_the_gates_protect_the_brief() {
    for (color, product) in [("green", "src/ui/widget.js"), ("yellow", "src/core/widget.js")] {
        let r = Repo::new();
        let id = "branch-checks";
        let prose = "gdd/briefs/branch-checks.md";
        let feature = "features/branch-checks.feature";
        let test = "tests/branch-checks.sh";
        let fixture = "fixtures/branch-checks.txt";
        let scenario = ok_feature(id);
        r.write(prose, "# The change\n");
        let brief = r.read(prose);
        r.write(feature, &scenario);
        let recorded = assert_ok(r.gdd(&["brief", id, prose, feature, "--paths", product]));
        assert_eq!(recorded.facts["color"], color);
        if color == "yellow" {
            assert_ok(r.gdd(&["approve", id, "--of", "brief", "--who", "Person", "--where", "conversation", feature]));
        }
        assert!(!git_ok(&r.root, &["show-ref", "--verify", "refs/heads/gdd-seal/branch-checks"]));
        let launch = assert_ok(r.gdd(&["launch", id, "checks"]));
        assert!(launch.has("work/branch-checks"), "{}", launch.out);
        let start = r.commit_on("work/branch-checks", Some("main"),
            &[(prose, &brief), (feature, &scenario), (test, "true\n"), (fixture, "original\n")], "Write checks");
        assert_ok(r.report(id, "checks", &sealed_case(id), &[]));
        let recorded = r.log_lines(id).pop().unwrap();
        assert_eq!(recorded["seal"]["commit"], start);
        assert_eq!(recorded["seal"]["checks"][fixture], r.git(&["rev-parse", &format!("{start}:{fixture}")]));
        r.commit_on("work/branch-checks", None, &[(feature, "Feature: Changed\n"), (product, "built\n")], "Build");
        assert_ok(r.report(id, "build", &report_block("gdd-build", "done"), &[]));
        let gates = r.gdd(&["gates", id]);
        assert_eq!(gates.facts["refused"], "brief-changed", "{}", gates.out);
        assert!(gates.has(feature), "{}", gates.out);
    }
}

#[test]
fn the_reviewer_sees_a_builder_edit_to_a_fixture_written_by_checks() {
    let r = Repo::new();
    let id = "edited-fixture";
    let prose = brief_md(&r, id);
    let scenario_path = format!("features/{id}.feature");
    let test = format!("tests/{id}.sh");
    let fixture = "fixtures/expected.txt";
    let branch = format!("work/{id}");
    let scenario = ok_feature(id);
    r.write(&scenario_path, &scenario);
    assert_ok(r.gdd(&["brief", id, &prose, &scenario_path, "--paths", "src/ui/widget.js"]));
    let brief = r.read(&prose);
    let start = r.commit_on(&branch, Some("main"), &[
        (&prose, &brief), (&scenario_path, &scenario), (&test, "true\n"), (fixture, "expected\n"),
    ], "Write the checks");
    assert_ok(r.report(id, "checks", &sealed_case(id), &[]));
    r.commit_on(&branch, None, &[(fixture, "changed by builder\n"), ("src/ui/widget.js", "built\n")], "Build");
    assert_ok(r.report(id, "build", &report_block("gdd-build", "done"), &[]));
    let build = r.log_lines(id).pop().unwrap();
    assert_eq!(build["touched_color"], "yellow", "{build}");
    assert_eq!(build["test_edits"], serde_json::json!([fixture]));
    let gates = assert_ok(r.gdd(&["gates", id]));
    assert_eq!(gates.facts["start"], start);
    let launch = assert_ok(r.gdd(&["launch", id, "review"]));
    assert!(launch.has(fixture) && launch.has("+changed by builder"), "{}", launch.out);
    let pass = r.review_pass(id, "yellow", "");
    assert_eq!(r.report(id, "review", &pass, &[]).facts["refused"], "test-edits-unreviewed");
    let pass = pass.replace("caught: none", &format!("caught: none\ntest-edit: {fixture} | yes"));
    assert_ok(r.report(id, "review", &pass, &[]));
}

#[test]
fn briefing_red_work_keeps_its_own_seal() {
    let r = Repo::new();
    let id = "red-seal";
    let prose = brief_md(&r, id);
    let feature = format!("features/{id}.feature");
    r.write(&feature, &ok_feature(id));
    assert_ok(r.gdd(&["brief", id, &prose, &feature, "--paths", "src/pay/pay.txt"]));
    let brief = r.log_lines(id).pop().unwrap();
    let tip = r.git(&["rev-parse", "refs/heads/gdd-seal/red-seal"]);
    assert_eq!(brief["seal"], tip);
    assert_eq!(brief["color"]["color"], "red");
}
