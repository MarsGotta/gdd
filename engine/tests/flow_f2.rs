mod common;
use common::*;

#[test]
fn briefing_requires_the_persons_approval_of_the_current_plan() {
    let r = Repo::new();
    let args = ["brief", "copy", "--nature", "text"];
    let refused = run_gdd(&r.root, &args, &[]);
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    assert!(refused.has("gdd approve blueprint"));
    r.context_answered();
    let approved = r.gdd(&["approve", "blueprint", "--of", "blueprint", "--who", "Person",
        "--where", "conversation", "gdd/blueprint.md"]);
    assert_eq!(approved.code, 0, "{}", approved.out);
    assert_eq!(r.gdd(&["upgrade-blueprint", "--split"]).code, 0);
    r.commit("Adopt a split plan");
    let refused = run_gdd(&r.root, &args, &[]);
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    assert!(refused.has("gdd/gates.yaml"));
    r.approve_fixture_plan();
    let brief = run_gdd(&r.root, &args, &[]);
    assert_eq!(brief.code, 0, "{}", brief.out);
}

#[test]
fn a_red_build_without_a_brief_file_keeps_its_review_when_undo_is_recorded() {
    let bp = BLUEPRINT.replace("contract: gdd/1", "contract: gdd/2")
        .replace("checks:", "gates:")
        .replace("    cases: each change\n", "")
        .replace("gates: [brief-approval, seal, tests, review, person-review]", "gates: [seal, tests, review, person-review]");
    let r = Repo::with(&bp);
    let id = "copy";
    let started = r.gdd(&["brief", id, "--nature", "text", "--paths", "src/ui/page.txt"]);
    assert_eq!(started.code, 0, "{}", started.out);
    let head = r.commit_on("work/copy", Some("main"), &[("src/pay/pay.txt", "New copy\n")], "Edit text");
    let built = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let gates = r.gdd(&["gates", id]);
    assert_eq!(gates.code, 0, "{}", gates.out);
    let ran = "```json\n[{\"command\":\"sh tests/run.sh\",\"exit\":0,\"tail\":\"pass\"}]\n```";
    let review = r.report(id, "review", &r.review_pass(id, "red", ran), &[]);
    assert_eq!(review.code, 0, "{}", review.out);
    let asked = r.gdd(&["ask", id, "--of", "change", "Does this copy look right?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    let question = asked.facts["line"].to_string();
    let approved = r.gdd(&["approve", id, "--of", "change", "--ask", &question,
        "--who", "Person", "--where", "conversation"]);
    assert_eq!(approved.code, 0, "{}", approved.out);
    let next = r.gdd(&["next", id]);
    assert_eq!(next.facts["state"]["next"]["step"], "undo", "{}", next.out);
    assert!(next.has("gdd correct copy --line 1 --undo"), "{}", next.out);
    let refused = r.gdd(&["ship", id, "--merge"]);
    assert_eq!(refused.facts["refused"], "undoing-form", "{}", refused.out);
    let amended = r.gdd(&["correct", id, "--line", "1", "--undo", "Revert the change's merge commit."]);
    assert_eq!(amended.code, 0, "{}", amended.out);
    assert_eq!(amended.facts["next"], "ship", "{}", amended.out);
    assert_eq!(r.git(&["rev-parse", "work/copy"]).trim(), head.trim());
    let ship = r.gdd(&["ship", id, "--merge"]);
    assert_eq!(ship.code, 0, "{}", ship.out);
    let log = r.log_lines(id);
    for step in ["brief", "build", "gates", "review"] {
        assert_eq!(log.iter().filter(|v| v["step"] == step).count(), 1);
    }
    assert_eq!(log.iter().filter(|v| v["event"] == "approval").count(), 1);
    let verified = r.gdd(&["verify", id]);
    assert_eq!(verified.code, 0, "{}", verified.out);
}
