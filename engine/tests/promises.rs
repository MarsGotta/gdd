//! What the Manifesto promises and the layer used to leave to the skills: a person's approval of a
//! change holds for the commit they saw, nothing red ships without a way to undo it or a person's
//! decision, a change's color is counted on what the change itself touched, and the way back the
//! layer prints is one that works.

mod common;
use common::*;
use serde_json::json;

/// What a reviewer on red ran, the json block right above its report.
const RAN: &str = "```json\n[{\"command\":\"sh tests/r1.sh\",\"exit\":0,\"tail\":\"1 passed\"}]\n```";

/// A red change, read, approved, sealed, built and through its gates. Its brief says how it is
/// undone as `undoing` writes it, a whole section or nothing.
fn red_through_gates(r: &Repo, id: &str, undoing: &str) {
    let (brief, feature) = (format!("gdd/briefs/{id}.md"), format!("features/{id}.feature"));
    let closing = "## Closing it\n\nNothing to close: it promises nothing to whoever uses it\n";
    r.write_as_it_is(&brief, &format!("---\ncontract: gdd/1\nid: {id}\nversion: 1\n---\n\n# Pay\n\n{undoing}{closing}"));
    r.write(&feature, &format!("Feature: Pay\n  Rule: The result is visible\n    @brief:{id} @id:{id}-1\n    Scenario: x\n      When I read the result\n      Then I see it\n"));
    assert_eq!(r.gdd(&["seal", id, &brief, &feature]).code, 0);
    let b = r.gdd(&["brief", id, &brief, &feature, "--paths", "src/pay/pay.txt"]);
    assert_eq!(b.facts["color"], "red", "{}", b.out);
    assert_eq!(r.report(id, "reading", &report_block("gdd-review", "pass"), &[]).code, 0);
    let yes = ["approve", id, "--of", "brief", "--who", "Person", "--where", "conversation", &feature, &brief];
    assert_eq!(r.gdd(&yes).code, 0);
    r.commit_on(&format!("gdd-seal/{id}"), None, &[(&format!("tests/{id}.sh"), "true\n")], "Seal");
    assert_eq!(r.report(id, "checks", &sealed_case(id), &[]).code, 0);
    let start = r.git(&["rev-parse", &format!("gdd-seal/{id}")]);
    r.commit_on(&format!("work/{id}"), Some(&start), &[("src/pay/pay.txt", "pay once\n")], "Pay");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
}

const UNDOING: &str = "## Undoing it\n\nUndo: Revert the merge: nothing is charged twice.\n\n";
const NO_WAY_BACK: &str = "## Undoing it\n\nNo way back: a charge can't be taken back once the bank has it.\n\n";

fn review_passes(r: &Repo, id: &str) {
    let launch = r.gdd(&["launch", id, "review"]);
    let pass = r.report(id, "review", &launch.with_reviewed(&review_text("pass", "red", RAN)), &[]);
    assert_eq!(pass.code, 0, "{}", pass.out);
}

/// Their yes to the question of this line, as it arrives.
fn yes_to(r: &Repo, id: &str, question: &serde_json::Value) -> Run {
    let line = question.to_string();
    r.gdd(&["approve", id, "--of", "change", "--ask", &line, "--who", "Person", "--where", "conversation"])
}

/// The question that shows the person the change as it was judged: its line in the log.
fn asks_about(r: &Repo, id: &str) -> serde_json::Value {
    let asked = r.gdd(&["ask", id, "--of", "change", "Here is the change: do you approve it?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    let then = asked.facts["then"].as_str().unwrap_or("");
    assert!(then.starts_with(&format!("gdd approve {id} --of change --version 1 --ask {} --who <person>", asked.facts["line"])), "{}", asked.out);
    asked.facts["line"].clone()
}

/// The person is shown the change as it was judged, and approves it.
fn person_approves(r: &Repo, id: &str) -> Run {
    let question = asks_about(r, id);
    yes_to(r, id, &question)
}

fn step_of(r: &Repo, id: &str) -> String {
    let n = r.gdd(&["next", id]);
    n.facts["state"]["next"]["step"].as_str().unwrap_or("").to_string()
}

#[test]
fn a_persons_review_holds_for_the_commit_they_saw() {
    let r = Repo::new();
    red_through_gates(&r, "r1", UNDOING);
    review_passes(&r, "r1");
    assert_eq!(step_of(&r, "r1"), "ask");
    // Their yes names what they saw: the commit its gates judged.
    let saw = r.git(&["rev-parse", "work/r1"]);
    assert_eq!(person_approves(&r, "r1").code, 0);
    assert_eq!(r.log_lines("r1").pop().unwrap()["head"], json!(saw));
    assert_eq!(step_of(&r, "r1"), "ship");
    // The branch moves with no build step, and goes through its gates and its review again.
    r.commit_on("work/r1", None, &[("src/pay/pay.txt", "pay once, and something more\n")], "Something more");
    assert_eq!(r.gdd(&["gates", "r1"]).code, 0);
    review_passes(&r, "r1");
    // What they approved is not what would ship: their approval no longer holds.
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ask", "{}", n.out);
    assert!(n.has("the person reviews the change again"), "{}", n.out);
    assert!(n.has(&format!("what they approved was {}", &saw[..12])), "{}", n.out);
    let s = r.gdd(&["ship", "r1", "--merge"]);
    assert_eq!(s.facts["refused"], "needs-approval", "{}", s.out);
    // Approved as it is now, it ships, and verify reads two approvals of two commits.
    assert_eq!(person_approves(&r, "r1").code, 0);
    assert_eq!(step_of(&r, "r1"), "ship");
    let s = r.gdd(&["ship", "r1", "--merge"]);
    assert_eq!(s.code, 0, "{}", s.out);
    let v = r.gdd(&["verify", "r1"]);
    assert_eq!((v.facts["errors"].clone(), v.facts["warnings"].clone()), (json!(0), json!(0)), "{}", v.out);
}

/// The second review read the order "I read A, B is judged, my yes to A arrives": the question
/// kept no commit, and the approval took the last one judged, which the person never saw.
#[test]
fn a_yes_is_for_the_commit_its_question_showed_and_for_no_other() {
    let r = Repo::new();
    red_through_gates(&r, "r1", UNDOING);
    review_passes(&r, "r1");
    let shown = r.git(&["rev-parse", "work/r1"]);
    let first = asks_about(&r, "r1");
    assert_eq!(r.log_lines("r1").pop().unwrap()["head"], json!(shown), "the ask says which commit it shows");
    // The change moves on and is judged and reviewed again, while the person reads.
    r.commit_on("work/r1", None, &[("src/pay/pay.txt", "pay once, and something more\n")], "Something more");
    assert_eq!(r.gdd(&["gates", "r1"]).code, 0);
    review_passes(&r, "r1");
    // A yes names the question it answers: with none named it would be stamped with the newer commit.
    let bare = r.gdd(&["approve", "r1", "--of", "change", "--who", "Person", "--where", "conversation"]);
    assert_eq!(bare.facts["refused"], "out-of-order", "{}", bare.out);
    assert!(bare.has(&format!("an approval of r1 names the question it answers: the one that waits is line {first}")), "{}", bare.out);
    // Their yes to the first question arrives: it is for what that question showed.
    let yes = yes_to(&r, "r1", &first);
    assert_eq!(yes.code, 0, "{}", yes.out);
    let approval = r.log_lines("r1").pop().unwrap();
    assert_eq!((&approval["head"], &approval["ask"]), (&json!(shown), &first));
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ask", "{}", n.out);
    assert!(n.has(&format!("what they approved was {}", &shown[..12])), "{}", n.out);
    assert_eq!(r.gdd(&["ship", "r1", "--merge"]).facts["refused"], "needs-approval");
    // Asked about the commit as it is now, a yes to the earlier question answers nothing.
    let second = asks_about(&r, "r1");
    let late = yes_to(&r, "r1", &first);
    assert_eq!(late.facts["refused"], "out-of-order", "{}", late.out);
    assert!(late.has(&format!("the question of line {first} is no longer the one that waits about r1: it was asked again at line {second}")), "{}", late.out);
    // Their yes to the question that waits is for this commit.
    assert_eq!(yes_to(&r, "r1", &second).code, 0);
    assert_eq!(r.log_lines("r1").pop().unwrap()["head"], json!(r.git(&["rev-parse", "work/r1"])));
    assert_eq!(step_of(&r, "r1"), "ship");
}

/// And a yes was taken after the person had answered "not yet", with no question waiting.
#[test]
fn a_yes_after_a_not_yet_needs_a_new_question() {
    let r = Repo::new();
    red_through_gates(&r, "r1", UNDOING);
    review_passes(&r, "r1");
    let question = asks_about(&r, "r1");
    assert_eq!(r.gdd(&["answer", "r1", "Not yet: I want to see the refund first"]).code, 0);
    let yes = yes_to(&r, "r1", &question);
    assert_eq!(yes.facts["refused"], "out-of-order", "{}", yes.out);
    assert!(yes.has(&format!("the question of line {question} no longer waits about r1: it was answered")), "{}", yes.out);
    assert_eq!(person_approves(&r, "r1").code, 0);
}

/// The second review approved a red change after its gates and before its review, and after the
/// reviewer's pass it shipped: the person reviews what the review passed.
#[test]
fn a_person_approves_a_change_once_its_review_passed() {
    let r = Repo::new();
    red_through_gates(&r, "r1", UNDOING);
    let early = yes_to(&r, "r1", &json!(1));
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    assert!(early.has("the question of line 1 no longer waits about r1"), "{}", early.out);
    assert!(r.log_lines("r1").iter().all(|e| e["event"] != "approval" || e["of"] != "change"));
    // Nor are they asked before it: a question with no commit let a later yes stand for any.
    let asked = r.gdd(&["ask", "r1", "--of", "change", "Do you approve it?"]);
    assert_eq!(asked.facts["refused"], "out-of-order", "{}", asked.out);
    assert!(asked.has("the person is asked about what the review passed, and the review of r1 hasn't passed on the commit its gates judged"), "{}", asked.out);
    assert!(r.log_lines("r1").iter().all(|e| e["event"] != "ask" || e["of"] != "change"));
    review_passes(&r, "r1");
    assert_eq!(step_of(&r, "r1"), "ask");
    assert_eq!(person_approves(&r, "r1").code, 0);
    assert_eq!(step_of(&r, "r1"), "ship");
}

/// Running the gates again on the head that only added the bookkeeping voided their approval.
#[test]
fn a_persons_approval_holds_for_a_head_that_only_added_the_bookkeeping() {
    let r = Repo::new();
    r.write(".gitignore", "");
    r.commit("Track the logs");
    red_through_gates(&r, "r1", UNDOING);
    review_passes(&r, "r1");
    assert_eq!(person_approves(&r, "r1").code, 0);
    let saw = r.git(&["rev-parse", "work/r1"]);
    let b = r.gdd(&["ship", "r1", "--bookkeeping"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_ne!(r.git(&["rev-parse", "work/r1"]), saw);
    // Someone runs the gates again, on the head that carries the bookkeeping and nothing else.
    let g = r.gdd(&["gates", "r1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let n = r.gdd(&["next", "r1"]);
    assert_ne!(n.facts["state"]["next"]["step"], "ask", "{}", n.out);
    assert!(!n.has("the person reviews the change again"), "{}", n.out);
}

/// "It can't be undone" is three words, and shipped: on red the layer reads one of two lines.
#[test]
fn a_red_brief_says_how_it_is_undone_or_that_it_cannot_be_in_a_line_the_layer_reads() {
    let template = "## Undoing it\n\n<In one line, how it's undone if it goes wrong and what its gates can't see.>\n\n";
    let quoted = "## What changes\n\n```\n## Undoing it\n\nUndo: Revert the merge of the change.\n```\n\n";
    let both = "## Undoing it\n\nUndo: Revert the merge commit.\nNo way back: the charge is kept.\n\n";
    let free = "## Undoing it\n\nIt can't be undone.\n\n";
    let unfilled = "## Undoing it\n\nUndo: <how it is undone>\n\n";
    for missing in ["", "## Undoing it\n\n", template, quoted, both, free, unfilled] {
        let r = Repo::new();
        let closing = "## Closing it\n\nNothing to close: it promises nothing to whoever uses it\n";
        r.write_as_it_is("gdd/briefs/r1.md", &format!("---\ncontract: gdd/1\nid: r1\nversion: 1\n---\n\n# Pay\n\n{missing}{closing}"));
        r.write("features/r1.feature", &ok_feature("r1"));
        let files = ["gdd/briefs/r1.md", "features/r1.feature"];
        assert_eq!(r.gdd(&[&["seal", "r1"][..], &files].concat()).code, 0);
        let b = r.gdd(&[&["brief", "r1"][..], &files, &["--paths", "src/pay/pay.txt"]].concat());
        assert_eq!(b.facts["refused"], "undoing-form", "{missing:?}: {}", b.out);
        assert!(b.has("gdd/briefs/r1.md doesn't say how the change is undone"), "{}", b.out);
        assert!(b.has("Undo: <how it is undone if it goes wrong") && b.has("No way back: <what can't be taken back, and why>"), "{}", b.out);
        assert!(b.has("gdd seal r1 gdd/briefs/r1.md"), "{}", b.out);
        assert!(!r.path("gdd/log/r1.jsonl").is_file() || r.log_lines("r1").iter().all(|e| e["step"] != "brief"));
    }
    // What it read is kept in the brief step, as how it closes is.
    let r = Repo::new();
    red_through_gates(&r, "r1", UNDOING);
    let brief = r.log_lines("r1").into_iter().find(|e| e["step"] == "brief").unwrap();
    assert_eq!(brief["undoing"], json!({"undo": "Revert the merge: nothing is charged twice."}));
    assert!(!r.gdd(&["next", "r1"]).has("no way back"));
    // Text that is no placeholder is all each line needs.
    let r = Repo::new();
    red_through_gates(&r, "r1", "## Undoing it\n\nUndo: make rollback\n\n");
    let brief = r.log_lines("r1").into_iter().find(|e| e["step"] == "brief").unwrap();
    assert_eq!(brief["undoing"], json!({"undo": "make rollback"}));
    // With a list mark in front and in any case it is the same line.
    let r = Repo::new();
    red_through_gates(&r, "r1", "## Undoing it\n\n- no way back: the money left\n\n");
    let brief = r.log_lines("r1").into_iter().find(|e| e["step"] == "brief").unwrap();
    assert_eq!(brief["undoing"], json!({"no_way_back": "the money left"}));
}

/// With `No way back`, every way of shipping waits for the person's decision for that brief.
#[test]
fn a_red_change_with_no_way_back_ships_only_with_the_persons_decision() {
    let r = Repo::new();
    red_through_gates(&r, "r1", NO_WAY_BACK);
    let brief = r.log_lines("r1").into_iter().find(|e| e["step"] == "brief").unwrap();
    assert_eq!(brief["undoing"], json!({"no_way_back": "a charge can't be taken back once the bank has it."}));
    // Said from the brief on.
    let early = r.gdd(&["next", "r1"]);
    assert_eq!(early.facts["state"]["next"]["step"], "review", "{}", early.out);
    assert!(early.has("r1 is red and its brief says there is no way back (a charge can't be taken back once the bank has it.)"), "{}", early.out);
    review_passes(&r, "r1");
    assert_eq!(person_approves(&r, "r1").code, 0);
    // Where it would ship, it waits for the person, who is asked.
    let n = r.gdd(&["next", "r1"]);
    let next = &n.facts["state"]["next"];
    assert_eq!((&next["step"], &next["blocked"]), (&json!("ask"), &json!("needs-person")), "{}", n.out);
    assert!(n.has("it ships only with the person's decision for this brief"), "{}", n.out);
    assert!(n.has("gdd waiver r1 --who <person> --check undoing-it --why \"<their words>\" --backlog <item>"), "{}", n.out);
    for how in [&["--merge"][..], &["--bookkeeping"], &["--done", "main"]] {
        let s = r.gdd(&[&["ship", "r1"], how].concat());
        assert_eq!(s.facts["refused"], "needs-person", "{how:?}: {}", s.out);
    }
    assert!(r.log_lines("r1").iter().all(|e| e["step"] != "ship"));
    // Their decision, in their words, and it ships.
    let theirs = ["waiver", "r1", "--who", "Person", "--check", "undoing-it", "--why", "a charge can't be taken back, and it ships", "--backlog", "r1-undoing"];
    let w = r.gdd(&theirs);
    assert_eq!(w.code, 0, "{}", w.out);
    assert!(w.has("Person decided r1 ships with no way to undo it written"), "{}", w.out);
    assert!(w.has("added r1-undoing to the backlog") && !w.has("goes through what it left afterwards"), "{}", w.out);
    assert!(r.read("gdd/backlog.md").contains("| r1-undoing | r1 ships with no way to undo it written, as Person decided |"), "{}", r.read("gdd/backlog.md"));
    // It is given for the brief as it stands: its version, and the file itself.
    let waiver = r.log_lines("r1").pop().unwrap();
    let blob = r.git(&["rev-parse", "gdd-seal/r1:gdd/briefs/r1.md"]);
    assert_eq!((&waiver["version"], &waiver["files"]["gdd/briefs/r1.md"]), (&json!(1), &json!(blob)));
    assert_eq!(step_of(&r, "r1"), "ship");
    let s = r.gdd(&["ship", "r1", "--merge"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert_eq!(r.gdd(&["verify", "r1"]).facts["errors"], 0);
}

/// A red change in flight whose brief step holds nothing read shipped with "it can't be undone"
/// in its brief: on red nothing ships until the layer has read one of the two lines.
#[test]
fn a_red_change_whose_brief_step_holds_nothing_read_goes_back_to_its_brief() {
    let r = Repo::new();
    red_through_gates(&r, "r1", "## Undoing it\n\nUndo: Revert the merge commit.\n\n");
    let log = r.read("gdd/log/r1.jsonl");
    let read = ",\"undoing\":{\"undo\":\"Revert the merge commit.\"}";
    assert!(log.contains(read), "{log}");
    r.write_as_it_is("gdd/log/r1.jsonl", &log.replace(read, ""));
    let said = "r1 is red and its brief step doesn't hold how it is undone, which the layer reads from one of two lines";
    assert!(r.gdd(&["next", "r1"]).has(said), "said from here on");
    review_passes(&r, "r1");
    assert_eq!(person_approves(&r, "r1").code, 0);
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "brief", "{}", n.out);
    assert!(n.has(said) && n.has("log a new version of its brief with one of the two lines under `## Undoing it`"), "{}", n.out);
    let s = r.gdd(&["ship", "r1", "--merge"]);
    assert_eq!(s.facts["refused"], "undoing-form", "{}", s.out);
    assert!(s.has("gdd brief r1 <files> --paths <path>..."), "{}", s.out);
    // Logged again, also as it was, its brief is read.
    let b = r.gdd(&["brief", "r1", "gdd/briefs/r1.md", "features/r1.feature", "--paths", "src/pay/pay.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.log_lines("r1").pop().unwrap()["undoing"], json!({"undo": "Revert the merge commit."}));
}

/// A zone that appeared at build has its person too: the reviewer recorded both zones, and the
/// ship took the yes of the planned zone's person alone.
#[test]
fn the_persons_review_of_a_change_answers_for_the_zones_it_touched() {
    let named = BLUEPRINT.replace("  - id: core\n    color: yellow\n", "  - id: core\n    color: yellow\n    who: Ana\n");
    assert_ne!(named, BLUEPRINT);
    let r = Repo::with(&named);
    red_through_gates(&r, "r1", UNDOING);
    // Its build also touches the core, which its brief didn't plan.
    r.commit_on("work/r1", None, &[("src/core/app.txt", "ok, and more\n")], "The core too");
    assert_eq!(r.gdd(&["gates", "r1"]).code, 0);
    review_passes(&r, "r1");
    assert_eq!(r.log_lines("r1").pop().unwrap()["color"]["zones"], json!(["core", "pay"]));
    // Anyone's yes covers the payments, which name nobody, and not the core.
    let question = asks_about(&r, "r1");
    let yes = yes_to(&r, "r1", &question);
    assert_eq!(yes.code, 0, "{}", yes.out);
    assert!(yes.has("the approval of the change waits for Ana for zone core"), "{}", yes.out);
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["blocked"], "needs-person", "{}", n.out);
    assert_eq!(n.facts["approvals_missing"], json!({"core": "Ana"}), "{}", n.out);
    assert_eq!(r.gdd(&["ship", "r1", "--merge"]).facts["refused"], "needs-approval");
    // The question waits until each person its zones name has answered it.
    let line = question.to_string();
    let ana = r.gdd(&["approve", "r1", "--of", "change", "--ask", &line, "--who", "Ana", "--where", "conversation"]);
    assert_eq!(ana.code, 0, "{}", ana.out);
    assert_eq!(step_of(&r, "r1"), "ship");
}

/// The waiver had no version, and then only a number: a brief that changed kept the decision.
#[test]
fn the_decision_to_ship_with_no_way_back_holds_for_the_brief_it_was_given_for() {
    let r = Repo::new();
    red_through_gates(&r, "r1", NO_WAY_BACK);
    let theirs = ["waiver", "r1", "--who", "Person", "--check", "undoing-it", "--why", "a charge can't be taken back", "--backlog", "r1-undoing"];
    assert_eq!(r.gdd(&theirs).code, 0);
    let waits = |r: &Repo| r.gdd(&["next", "r1"]).has("its brief says there is no way back");
    assert!(!waits(&r));
    let brief_again = |text: &str| {
        r.write_as_it_is("gdd/briefs/r1.md", text);
        assert_eq!(r.gdd(&["seal", "r1", "gdd/briefs/r1.md"]).code, 0);
        let b = r.gdd(&["brief", "r1", "gdd/briefs/r1.md", "features/r1.feature", "--paths", "src/pay/pay.txt"]);
        assert_eq!(b.code, 0, "{}", b.out);
    };
    // A new version of the brief: their decision was for version 1.
    let second = r.read("gdd/briefs/r1.md").replace("version: 1", "version: 2").replace("# Pay", "# Pay, and refund");
    brief_again(&second);
    assert!(waits(&r));
    assert_eq!(r.gdd(&theirs).code, 0);
    assert_eq!(r.log_lines("r1").pop().unwrap()["version"], 2);
    assert!(!waits(&r));
    // The brief changes and keeps its number: it is another brief all the same.
    brief_again(&second.replace("once the bank has it", "once the bank has it, nor the fee"));
    assert!(waits(&r), "their decision was for the brief as it was");
}

#[test]
fn the_decision_to_ship_with_no_way_back_is_only_for_a_red_change() {
    let r = Repo::new();
    yellow_brief(&r, "y1", "src/core/app.txt");
    let w = r.gdd(&["waiver", "y1", "--who", "Person", "--check", "undoing-it", "--why", "it ships as it is", "--backlog", "y1-undoing"]);
    assert_eq!(w.facts["refused"], "out-of-order", "{}", w.out);
    assert!(w.has("y1 is yellow: only a red change waits for its way to undo it, or for a person's decision to ship with none"), "{}", w.out);
    assert!(r.log_lines("y1").iter().all(|e| e["event"] != "waiver"));
    assert!(!r.read("gdd/backlog.md").contains("y1-undoing"));
}

#[test]
fn a_change_that_is_not_red_ships_whatever_its_brief_says_of_undoing_it() {
    let r = Repo::new();
    r.write_as_it_is("gdd/briefs/y1.md", "---\ncontract: gdd/1\nid: y1\nversion: 1\n---\n\n# Ok\n\n## Closing it\n\nNothing to close: it promises nothing\n");
    r.write("features/y1.feature", &ok_feature("y1"));
    let files = ["gdd/briefs/y1.md", "features/y1.feature"];
    assert_eq!(r.gdd(&[&["seal", "y1"][..], &files].concat()).code, 0);
    assert_eq!(r.gdd(&[&["brief", "y1"][..], &files, &["--paths", "src/core/app.txt"]].concat()).code, 0);
    let n = r.gdd(&["next", "y1"]);
    assert!(!n.has("way to undo it"), "{}", n.out);
}

#[test]
fn a_weaker_higher_color_and_a_missing_cap_are_warnings_that_stop_nothing() {
    // The fixtures' blueprint: red asks for no slow, which green and yellow do, and no color caps tokens.
    let r = Repo::new();
    let v = r.gdd(&["verify", "--all"]);
    assert_eq!(v.code, 0, "{}", v.out);
    assert!(v.has("warning gdd/blueprint.md: red leaves out slow, which a lower color asks for"), "{}", v.out);
    assert!(v.has("warning gdd/blueprint.md: green, yellow and red have no cap on tokens (tokens_per_change)"), "{}", v.out);
    assert_eq!(v.facts["blueprint_warnings"].as_array().unwrap().len(), 2, "{}", v.out);
    assert_eq!(v.facts["warnings"], 0, "they are the blueprint's, not a log's: {}", v.out);
    // The person hears them with the question about the blueprint, before their yes.
    r.proposed();
    // At the first approval they wait: its message is counted, and the blueprint says them.
    let message = r.approval_message(40);
    let asked = r.gdd(&["ask", "blueprint", "--of", "blueprint", "Approve the blueprint?", "--message", &message]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(!asked.has("say it with the question"), "{}", asked.out);
    // A cap one color lacks is named with the color.
    let no_minutes = BLUEPRINT.replacen("      minutes_per_change: 600\n", "", 1);
    let r = Repo::with(&no_minutes);
    let v = r.gdd(&["verify", "--all"]);
    assert!(v.has("warning gdd/blueprint.md: green has no cap on minutes (minutes_per_change)"), "{}", v.out);
    // Where every color asks at least what the one below does and has its three caps, nothing is said.
    let whole = BLUEPRINT
        .replace("checks: [brief-approval, seal, tests, review, person-review]", "checks: [brief-approval, seal, tests, slow, review, person-review]")
        .replace("limits:\n  lines_per_change: 400", "limits:\n  tokens_per_change: 900000\n  lines_per_change: 400");
    let r = Repo::with(&whole);
    let v = r.gdd(&["verify", "--all"]);
    assert!(!v.has("gdd/blueprint.md") && v.facts["blueprint_warnings"] == json!([]), "{}", v.out);
}

/// A yellow change with its checks sealed, built, and through its gates.
fn yellow_through_gates(r: &Repo, id: &str) {
    yellow_brief(r, id, "src/core/app.txt");
    let yes = ["approve", id, "--of", "brief", "--who", "Person", "--where", "conversation", &format!("features/{id}.feature")];
    assert_eq!(r.gdd(&yes).code, 0);
    r.commit_on(&format!("gdd-seal/{id}"), None, &[(&format!("tests/{id}.sh"), "true\n")], "Seal");
    assert_eq!(r.report(id, "checks", &sealed_case(id), &[]).code, 0);
    let start = r.git(&["rev-parse", &format!("gdd-seal/{id}")]);
    r.commit_on(&format!("work/{id}"), Some(&start), &[("src/core/app.txt", "ok, built\n")], "Build");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
}

#[test]
fn what_the_main_branch_brought_to_the_seal_is_not_what_the_change_touched() {
    let r = Repo::new();
    yellow_through_gates(&r, "y1");
    // Someone else's change to the payments ships, and the seal takes the main branch in before
    // the review is reported: the seal now holds a path the change never touched.
    r.write("src/pay/pay.txt", "pay, by someone else\n");
    r.commit("Someone else's change to the payments");
    let launch = r.gdd(&["launch", "y1", "review"]);
    assert_eq!(r.gdd(&["seal", "y1", "--merge-main"]).code, 0);
    let c = r.gdd(&["color", "y1"]);
    assert_eq!((c.facts["color"].as_str(), c.facts["rose"].as_bool()), (Some("yellow"), Some(false)), "{}", c.out);
    assert_eq!(c.facts["paths"], json!(["src/core/app.txt"]), "{}", c.out);
    // The review's color is counted on the same: what the change itself touched.
    let pass = r.report("y1", "review", &launch.with_reviewed(&review_text("pass", "yellow", "")), &[]);
    assert_eq!(pass.code, 0, "{}", pass.out);
    let review = r.log_lines("y1").pop().unwrap();
    assert_eq!(review["color"]["color"], "yellow", "{review}");
    assert_eq!(review["color"]["zones"], json!(["core"]), "{review}");
    assert_ne!(r.gdd(&["next", "y1"]).facts["state"]["next"]["step"], "brief");
}

#[test]
fn the_way_back_the_layer_prints_works_on_a_change_it_merged() {
    // A project that tracks its logs, as a real one does.
    let r = Repo::new();
    r.write(".gitignore", "");
    r.commit("Track the logs");
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a better page\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    // Its brief says nothing of undoing it, so the description gives the layer's own way back.
    let d = r.gdd(&["ship", "g1", "--describe"]);
    let way = "Revert its merge commit (`git revert -m 1 <merge>`). Where git stops on the change's log or the backlog, which went on after the merge, keep them as they are and go on: `git checkout HEAD -- gdd/log gdd/backlog.md`, then `git revert --continue`.";
    assert!(d.has(way), "{}", d.out);
    let s = r.gdd(&["ship", "g1", "--merge"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert_eq!(r.git(&["status", "--porcelain"]), "", "the layer left the checkout clean");
    // Followed as printed: git stops on the log, which the merge brought and the ship went on in.
    let merge = r.git(&["log", "--merges", "-1", "--format=%H"]);
    assert!(!git_ok(&r.root, &["-c", "user.name=T", "-c", "user.email=t@example.com", "revert", "--no-edit", "-m", "1", &merge]));
    r.git(&["checkout", "HEAD", "--", "gdd/log", "gdd/backlog.md"]);
    r.git(&["-c", "core.editor=true", "revert", "--continue"]);
    // The page is as it was, the log is kept whole, and the layer reads the revert.
    assert_eq!(r.read("src/ui/page.txt"), "a page\n");
    assert_eq!(r.git(&["status", "--porcelain"]), "");
    assert!(r.log_lines("g1").iter().any(|e| e["step"] == "ship"));
    let look = r.gdd(&["metrics", "g1"]).out.replace(": ", ":");
    let revert = r.git(&["rev-parse", "HEAD"]);
    assert!(look.contains(&format!("\"undone\":\"{revert}\"")), "{look}");
}

#[test]
fn a_builder_still_hears_what_the_last_review_found_after_a_new_brief() {
    let r = Repo::new();
    yellow_through_gates(&r, "y1");
    let found = "f1 src/core/app.txt:1 it says ok where the brief asks for the price | @id:y1-1";
    let fix = r.report("y1", "review", &review_text("fix", "yellow", found), &[]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    // The brief gets a new version before the fix round, as when a color rises.
    let files = ["gdd/briefs/y1.md", "features/y1.feature"];
    r.write(files[0], &r.read(files[0]).replace("version: 1", "version: 2"));
    assert_eq!(r.gdd(&["seal", "y1", files[0]]).code, 0);
    let b = r.gdd(&[&["brief", "y1"][..], &files, &["--paths", "src/core/app.txt"]].concat());
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.report("y1", "checks", &sealed_case("y1"), &[]).code, 0);
    // The builder of the next round gets the findings, as the next reviewer does.
    let launch = r.gdd(&["launch", "y1", "build"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or("").to_string();
    assert!(prompt.contains("- f1 src/core/app.txt:1: it says ok where the brief asks for the price"), "{prompt}");
    assert!(prompt.contains("The brief changed after that review"), "{prompt}");
}

/// A red change read, approved and with its test sealed: the checks role reports next.
fn red_sealed(r: &Repo, id: &str) {
    let (brief, feature) = (format!("gdd/briefs/{id}.md"), format!("features/{id}.feature"));
    r.write(&brief, &format!("---\ncontract: gdd/1\nid: {id}\nversion: 1\n---\n\n# Pay\n"));
    r.write(&feature, &format!("Feature: Pay\n  Rule: The result is visible\n    @brief:{id} @id:{id}-1\n    Scenario: x\n      When I read the result\n      Then I see it\n"));
    assert_eq!(r.gdd(&["seal", id, &brief, &feature]).code, 0);
    assert_eq!(r.gdd(&["brief", id, &brief, &feature, "--paths", "src/pay/pay.txt"]).facts["color"], "red");
    assert_eq!(r.report(id, "reading", &report_block("gdd-review", "pass"), &[]).code, 0);
    let yes = ["approve", id, "--of", "brief", "--who", "Person", "--where", "conversation", &feature, &brief];
    assert_eq!(r.gdd(&yes).code, 0);
    r.commit_on(&format!("gdd-seal/{id}"), None, &[(&format!("tests/{id}.sh"), "true\n")], "Seal");
}

/// A checks report whose proofs are a rejecting entry as given and a passing one.
fn checks_report(id: &str, mut rejecting: serde_json::Value) -> String {
    rejecting["scenario"] = json!(format!("{id}-1"));
    rejecting["example"] = json!(format!("tests/{id}.sh:1"));
    let passing = json!({"check": "tests", "case": "passes", "command": "sh tests/run.sh", "exit": 0, "tail": "ok"});
    report_text("gdd-checks", "sealed", &format!("```json\n{}\n```", json!([rejecting, passing])))
}

#[test]
fn on_red_each_scenario_test_is_seen_rejecting_its_wrong_solution() {
    let r = Repo::new();
    red_sealed(&r, "r1");
    // The role is told in its prompt.
    let prompt = r.gdd(&["launch", "r1", "checks"]).facts["prompt"].as_str().unwrap_or("").to_string();
    assert!(prompt.contains("its run on your correct throwaway version made wrong as its `wrong` says, with \"on\":\"wrong\", the tail of that run and, in \"failed\", the expectation that failed as that tail prints it"), "{prompt}");
    let entry = |more: serde_json::Value| {
        let mut e = json!({"check": "tests", "case": "rejects", "test": "pays once", "wrong": "charges twice", "command": "sh tests/run.sh", "exit": 1, "tail": "expected one charge, got two"});
        e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        e
    };
    // Read from the test and run on the code as it is, as before: on red it is no proof.
    let expectation = json!("expected one charge, got two");
    for lacking in [json!({"failed": expectation}), json!({"on": "code", "failed": expectation}), json!({"on": "wrong", "tail": " ", "failed": " "})] {
        let c = r.report("r1", "checks", &checks_report("r1", entry(lacking.clone())), &[]);
        assert_eq!(c.facts["refused"], "missing-proofs", "{lacking}: {}", c.out);
        assert!(c.has("on red, the rejects proof of each scenario test is its run on a correct throwaway version made wrong"), "{}", c.out);
        assert!(c.has("the one for tests pays once isn't"), "{}", c.out);
        assert!(r.log_lines("r1").iter().all(|e| e["step"] != "checks"), "nothing was logged");
    }
    // A test that never started exits with a failure too: the outside review got one taken as
    // the run on the wrong version. The entry says which expectation failed, as its tail has it.
    let never_ran = "ModuleNotFoundError: No module named 'shop'\nFAILED (errors=1)";
    for lacking in [
        json!({"on": "wrong"}),
        json!({"on": "wrong", "failed": "  "}),
        json!({"on": "wrong", "tail": never_ran, "failed": expectation}),
    ] {
        let c = r.report("r1", "checks", &checks_report("r1", entry(lacking.clone())), &[]);
        assert_eq!(c.facts["refused"], "missing-proofs", "{lacking}: {}", c.out);
        assert!(
            c.has("on red, the rejects proof of each scenario test says in `failed` the expectation that failed, as its tail prints it: the one for tests pays once has none, or one its tail doesn't hold. A test that never started rejected nothing"),
            "{}",
            c.out
        );
        assert!(r.log_lines("r1").iter().all(|e| e["step"] != "checks"), "nothing was logged");
    }
    // Seen failing on the version made wrong, on the expectation it names: that run is its rejecting entry.
    let c = r.report("r1", "checks", &checks_report("r1", entry(json!({"on": "wrong", "failed": expectation}))), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let proof = r.log_lines("r1").pop().unwrap()["seal"]["proofs"][0].clone();
    assert_eq!((&proof["on"], &proof["failed"]), (&json!("wrong"), &expectation));
    // Below red an entry with no `on` reads as it did.
    yellow_brief(&r, "y1", "src/core/app.txt");
    let yes = ["approve", "y1", "--of", "brief", "--who", "Person", "--where", "conversation", "features/y1.feature"];
    assert_eq!(r.gdd(&yes).code, 0);
    r.commit_on("gdd-seal/y1", None, &[("tests/y1.sh", "true\n")], "Seal");
    let c = r.report("y1", "checks", &checks_report("y1", entry(json!({}))), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    assert!(!r.gdd(&["launch", "y1", "build"]).has("\"on\":\"wrong\""));
}

#[test]
fn a_red_proof_logged_before_the_rule_is_answered_by_a_run_on_the_version_made_wrong() {
    let r = Repo::new();
    red_sealed(&r, "r1");
    let entry = |on: Option<&str>| {
        let mut e = json!({"check": "tests", "case": "rejects", "test": "pays once", "wrong": "charges twice", "command": "sh tests/run.sh", "exit": 1, "tail": "expected one charge, got two"});
        if let Some(on) = on {
            e["on"] = json!(on);
            e["failed"] = json!("expected one charge");
        }
        e
    };
    assert_eq!(r.report("r1", "checks", &checks_report("r1", entry(Some("wrong"))), &[]).code, 0);
    // As a layer before the rule logged it: the entry has no `on`.
    let log = r.read("gdd/log/r1.jsonl");
    let since = ",\"on\":\"wrong\",\"failed\":\"expected one charge\"";
    assert!(log.contains(since), "{log}");
    r.write_as_it_is("gdd/log/r1.jsonl", &log.replace(since, ""));
    // A new version of the brief in prose only: the checks sealed before stand, and their proofs
    // are copied. On red the copied entry is no proof by itself, and a new run beside it is.
    let text = r.read("gdd/briefs/r1.md").replace("version: 1", "version: 2").replace("# Pay", "# Pay, plainly");
    r.write("gdd/briefs/r1.md", &text);
    assert_eq!(r.gdd(&["seal", "r1", "gdd/briefs/r1.md"]).code, 0);
    let b = r.gdd(&["brief", "r1", "gdd/briefs/r1.md", "features/r1.feature", "--paths", "src/pay/pay.txt"]);
    assert_eq!(b.facts["next"], "checks", "{}", b.out);
    let copied = r.report("r1", "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(copied.facts["refused"], "missing-proofs", "{}", copied.out);
    assert!(copied.has("the one for tests pays once isn't"), "{}", copied.out);
    let seen = r.report("r1", "checks", &checks_report("r1", entry(Some("wrong"))), &[]);
    assert_eq!(seen.code, 0, "{}", seen.out);
    assert!(seen.has("the checks sealed before stand for this version of the brief"), "{}", seen.out);
}

#[test]
fn a_red_checks_step_logged_before_the_rule_reads_as_before() {
    let r = Repo::new();
    let line = |second: u32, rest: &str| format!("{{\"contract\":\"gdd/1\",\"ts\":\"2026-11-10T10:00:{second:02}Z\",\"brief\":\"old\",{rest}}}");
    let brief = line(0, r#""event":"step","step":"brief","version":1,"report":{"skill":"gdd-brief","result":"red"},"color":{"base":"b0","color":"red"},"files":{"gdd/briefs/old.md":"1111111111111111111111111111111111111111"},"seal":"s1""#);
    let approval = line(1, r#""event":"approval","who":"P","of":"brief","version":1,"files":{"gdd/briefs/old.md":"1111111111111111111111111111111111111111"},"where":"conversation""#);
    let checks = line(2, r#""event":"step","step":"checks","report":{"skill":"gdd-checks","result":"sealed"},"seal":{"ref":"gdd-seal/old","commit":"s2","checks":{},"proofs":[{"check":"tests","case":"rejects","test":"pays once","wrong":"charges twice","command":"t","exit":1,"tail":"FAILED"}]}"#);
    r.write_as_it_is("gdd/log/old.jsonl", &format!("{brief}\n{approval}\n{checks}\n"));
    let v = r.gdd(&["verify", "old", "--no-git"]);
    assert_eq!((v.code, v.facts["errors"].clone()), (0, json!(0)), "{}", v.out);
    assert!(!v.out.contains("wrong") && !v.out.contains("proof"), "{}", v.out);
}

/// With the core turned green in the copy only, a change to it was briefed green, reviewed green
/// and shipped; with `cases: each change` deleted in the copy, a red checks step took no proofs.
#[test]
fn an_edit_of_the_copys_blueprint_that_nobody_committed_decides_nothing_for_a_change() {
    let r = Repo::new();
    let greener = BLUEPRINT.replace("  - id: core\n    color: yellow\n", "  - id: core\n    color: green\n");
    assert_ne!(greener, BLUEPRINT);
    r.write("gdd/blueprint.md", &greener);
    // Its brief reads the blueprint the main branch holds: the core is yellow there.
    let b = r.gdd(&["brief", "y1", "--paths", "src/core/app.txt"]);
    assert_eq!(b.facts["refused"], "no-brief", "{}", b.out);
    assert!(b.has("y1 is yellow"), "{}", b.out);
    assert!(b.has("the copy's blueprint differs from the one this change obeys"), "{}", b.out);
    assert!(b.has("When the copy's is the one the person approved, commit it to the main branch as the constitution says"), "{}", b.out);
    yellow_brief(&r, "y1", "src/core/app.txt");
    assert_eq!(r.log_lines("y1").pop().unwrap()["color"]["color"], "yellow");
    // And what a checks report must prove is what the blueprint its gates read asks for.
    let r = Repo::new();
    red_sealed(&r, "r1");
    r.write("gdd/blueprint.md", &BLUEPRINT.replace("    cases: each change\n", ""));
    let c = r.report("r1", "checks", &report_block("gdd-checks", "sealed"), &[]);
    assert_eq!(c.facts["refused"], "missing-proofs", "{}", c.out);
}

/// A red change took the main branch in after the person's approval and shipped with no new
/// question: the review carries over such a merge, and the person's approval carried with it.
#[test]
fn a_persons_approval_does_not_carry_over_a_merge_of_the_main_branch() {
    let r = Repo::new();
    red_through_gates(&r, "r1", UNDOING);
    review_passes(&r, "r1");
    assert_eq!(person_approves(&r, "r1").code, 0);
    assert_eq!(step_of(&r, "r1"), "ship");
    let saw = r.git(&["rev-parse", "work/r1"]);
    // The main branch moves, in a file the change doesn't touch, and the change takes it in.
    r.write("src/ui/other.txt", "another page\n");
    r.commit("Another page");
    assert_eq!(r.gdd(&["seal", "r1", "--merge-main"]).code, 0);
    r.merge_into("work/r1", &["gdd-seal/r1"]);
    assert_eq!(r.gdd(&["gates", "r1"]).code, 0);
    // Whatever the review carries over, the person is asked again: they saw another commit.
    let n = r.gdd(&["next", "r1"]);
    assert_ne!(n.facts["state"]["next"]["step"], "ship", "{}", n.out);
    if n.facts["state"]["next"]["step"] == "review" {
        review_passes(&r, "r1");
    }
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ask", "{}", n.out);
    assert!(n.has(&format!("what they approved was {}", &saw[..12])), "{}", n.out);
    assert_eq!(r.gdd(&["ship", "r1", "--merge"]).facts["refused"], "needs-approval");
}

/// A question an older layer wrote carries no commit: it is a question that waits all the same.
#[test]
fn a_question_written_before_questions_carried_a_commit_still_takes_its_yes() {
    let r = Repo::new();
    red_through_gates(&r, "r1", UNDOING);
    review_passes(&r, "r1");
    let question = asks_about(&r, "r1");
    let judged = r.git(&["rev-parse", "work/r1"]);
    let log = r.read("gdd/log/r1.jsonl");
    let head = format!(",\"head\":\"{judged}\"}}\n");
    assert!(log.ends_with(&head), "{log}");
    r.write_as_it_is("gdd/log/r1.jsonl", &format!("{}}}\n", log.strip_suffix(&head).unwrap()));
    // What waits names the command, with the line of that question.
    let n = r.gdd(&["next", "r1"]);
    let command = n.facts["state"]["next"]["command"].as_str().unwrap().to_string();
    assert!(command.starts_with(&format!("gdd approve r1 --of change --version 1 --ask {question} --who <person>")), "{}", n.out);
    // Without it, the refusal says which question waits and gives the command whole.
    let bare = r.gdd(&["approve", "r1", "--of", "change", "--who", "Person", "--where", "conversation"]);
    assert_eq!(bare.facts["refused"], "out-of-order", "{}", bare.out);
    assert!(bare.has(&format!("the one that waits is line {question}")) && bare.has(&format!("gdd approve r1 --of change --ask {question} --who <person>")), "{}", bare.out);
    // Their yes is taken, and stamped with the commit the last gates judged, as it was before.
    assert_eq!(yes_to(&r, "r1", &question).code, 0);
    assert_eq!(r.log_lines("r1").pop().unwrap()["head"], json!(judged));
    assert_eq!(step_of(&r, "r1"), "ship");
}

/// A setup log's question about what it set up waits for its trial, as a change's for its review.
#[test]
fn a_setup_log_is_asked_about_once_its_trial_passed() {
    let r = Repo::new();
    let early = r.gdd(&["ask", "gates-pay", "--of", "change", "Here are the payments' own checks: do you approve them?"]);
    assert_eq!(early.facts["refused"], "out-of-order", "{}", early.out);
    assert!(early.has("the person is asked about what the review passed"), "{}", early.out);
}

/// On `rule` nothing stops a builder from moving `gdd-seal/<id>`: the blueprint a change obeys
/// comes only from commits its log recorded, never from where the ref points now.
#[test]
fn a_seal_moved_after_the_log_recorded_it_changes_nothing_the_change_obeys() {
    let r = Repo::new();
    yellow_brief(&r, "y1", "src/core/app.txt");
    let yes = ["approve", "y1", "--of", "brief", "--who", "Person", "--where", "conversation", "features/y1.feature"];
    assert_eq!(r.gdd(&yes).code, 0);
    r.commit_on("gdd-seal/y1", None, &[("tests/y1.sh", "true\n")], "Seal its test");
    assert_eq!(r.report("y1", "checks", &sealed_case("y1"), &[]).code, 0);
    let sealed = r.git(&["rev-parse", "gdd-seal/y1"]);
    r.commit_on("work/y1", Some(&sealed), &[("src/core/app.txt", "ok, built\n")], "Build");
    assert_eq!(r.report("y1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y1"]).code, 0);
    // The ref moves to a commit whose blueprint turns the core green and asks green for nothing.
    let greener = BLUEPRINT
        .replace("  - id: core\n    color: yellow\n", "  - id: core\n    color: green\n")
        .replace("    checks: [seal, tests, slow, review]\n", "    checks: [seal]\n");
    r.commit_on("gdd-seal/y1", None, &[("gdd/blueprint.md", &greener)], "A greener blueprint");
    let moved = "gdd-seal/y1 is at";
    // Its next step is still the one the logged blueprint gives, and the move is said.
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "review", "{}", n.out);
    assert!(n.has(moved) && n.has("the seal moved where the layer didn't record it"), "{}", n.out);
    assert_eq!(n.facts["seal_moved"], true, "{}", n.out);
    // The color its review logs is computed under the logged blueprint, and the report says it too.
    let launch = r.gdd(&["launch", "y1", "review"]);
    let rv = r.report("y1", "review", &launch.with_reviewed(&review_text("pass", "green", "")), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    assert!(rv.has(moved), "{}", rv.out);
    assert_eq!(r.log_lines("y1").pop().unwrap()["color"]["color"], "yellow");
    // And nothing ships from a seal that moved, as nothing is judged from one.
    for how in [&["--merge"][..], &["--bookkeeping"], &["--done", "main"]] {
        let s = r.gdd(&[&["ship", "y1"], how].concat());
        assert_eq!(s.facts["refused"], "seal-moved", "{how:?}: {}", s.out);
    }
}
