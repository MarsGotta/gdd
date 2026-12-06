//! A zone may say who answers for what can go wrong there: where a change that touches it waits for
//! a person, the layer names them, and it takes an approval from anyone, saying whom the zone names.

mod common;
use common::*;
use serde_json::json;

/// The fixtures' blueprint with someone who answers for the core and for the payments.
fn with_who() -> Repo {
    let named = BLUEPRINT
        .replace("  - id: core\n    color: yellow\n", "  - id: core\n    color: yellow\n    who: Ana\n")
        .replace("  - id: pay\n    color: red\n", "  - id: pay\n    color: red\n    who: Luis, who keeps the accounts\n");
    assert_eq!(named.matches("    who: ").count(), 2);
    Repo::with(&named)
}

const ANA: &str = "who answers for what can go wrong there: Ana for zone core";

fn approve(r: &Repo, id: &str, who: &str) -> Run {
    let feature = format!("features/{id}.feature");
    r.gdd(&["approve", id, "--of", "brief", "--who", who, "--where", "conversation", &feature])
}

#[test]
fn a_change_that_waits_for_a_person_names_who_answers_for_its_zones() {
    let r = with_who();
    assert!(!r.gdd(&["next"]).has("the blueprint: "), "who is a key of the blueprint's zones");
    yellow_brief(&r, "y1", "src/core/app.txt");
    // Its brief waits for a yes: the next step says whose.
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["blocked"], "needs-person", "{}", n.out);
    assert!(n.has(ANA), "{}", n.out);
    assert_eq!(n.facts["answers"], json!({"core": "Ana"}), "{}", n.out);
    // So does the question when it goes out, and the list of what waits.
    let asked = r.gdd(&["ask", "y1", "--of", "brief", "Approve what it has to do?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(asked.has(ANA), "{}", asked.out);
    let overview = r.gdd(&["next"]);
    assert!(overview.has(&format!("y1, brief: Approve what it has to do? ({ANA})")), "{}", overview.out);
    assert!(r.gdd(&["next", "y1"]).has(ANA));
}

#[test]
fn an_approval_from_someone_else_is_written_and_the_zone_still_waits_for_whom_it_names() {
    let r = with_who();
    yellow_brief(&r, "y1", "src/core/app.txt");
    // The layer can't tell who typed: it writes it as it came, and says what it doesn't cover.
    let other = approve(&r, "y1", "Person");
    assert_eq!(other.code, 0, "{}", other.out);
    assert_eq!(r.log_lines("y1").pop().unwrap()["who"], "Person");
    assert!(other.has("Person gave this approval, and no zone the change touches names them: it is written as it came, and covers none of those zones"), "{}", other.out);
    assert!(other.has("the approval of the brief waits for Ana for zone core"), "{}", other.out);
    // The change keeps waiting, and says for whom.
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["blocked"], "needs-person", "{}", n.out);
    assert_eq!(n.facts["approvals_missing"], json!({"core": "Ana"}), "{}", n.out);
    assert_eq!(r.gdd(&["launch", "y1", "checks"]).facts["refused"], "needs-approval");
    // From whom the zone names, however they wrote their name, it counts and nothing is added.
    let named = approve(&r, "y1", "ana");
    assert_eq!(named.code, 0, "{}", named.out);
    assert!(!named.has("waits for") && named.facts["approvals_missing"].is_null(), "{}", named.out);
    let n = r.gdd(&["next", "y1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "checks", "{}", n.out);
    assert!(!n.has("who answers"), "once nothing waits for a person, nobody is named");
    // A zone that names nobody is covered by any approval, as before.
    let plain = Repo::new();
    yellow_brief(&plain, "y1", "src/core/app.txt");
    assert_eq!(approve(&plain, "y1", "Person").code, 0);
    assert_eq!(plain.gdd(&["next", "y1"]).facts["state"]["next"]["step"], "checks");
}

#[test]
fn each_zone_names_its_own_once_and_one_that_names_nobody_reads_as_before() {
    let r = with_who();
    // A red change that touches the core and the payments, in several files of each.
    r.write("gdd/briefs/r1.md", "---\ncontract: gdd/1\nid: r1\nversion: 1\nscenarios: [r1-1]\n---\n\n# A red change\n\n## Request\n\n\"Charge it.\"\n\n## Undoing it\n\nUndo: Revert the merge commit.\n");
    r.write("features/r1.feature", &ok_feature("r1"));
    let files = ["gdd/briefs/r1.md", "features/r1.feature"];
    assert_eq!(r.gdd(&[&["seal", "r1"][..], &files].concat()).code, 0);
    let paths = ["--paths", "src/core/app.txt", "src/core/more.txt", "src/pay/pay.txt", "src/ui/page.txt"];
    let b = r.gdd(&[&["brief", "r1"][..], &files, &paths].concat());
    assert_eq!(b.code, 0, "{}", b.out);
    // Its brief is read first, and nobody waits; a question about it does wait for a person.
    assert!(!r.gdd(&["next", "r1"]).has("who answers"));
    assert_eq!(r.gdd(&["ask", "r1", "--of", "decision", "Charge in cents?"]).code, 0);
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["answers"], json!({"core": "Ana", "pay": "Luis, who keeps the accounts"}), "{}", n.out);
    assert!(
        n.has("who answers for what can go wrong there: Ana for zone core; Luis, who keeps the accounts for zone pay"),
        "{}",
        n.out
    );
    // The pages name nobody: a change that touches only them hears nothing new.
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    let asked = r.gdd(&["ask", "g1", "--of", "decision", "Two columns or three?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(!asked.has("who answers") && asked.facts["answers"].is_null(), "{}", asked.out);
    assert!(!r.gdd(&["next", "g1"]).has("who answers"));
}

/// The second review had two zones name two people, and one yes move the change on: each of
/// them answers for a different harm, so the approval counts once both gave it.
#[test]
fn where_two_zones_name_two_people_the_approval_counts_once_both_gave_it() {
    let r = with_who();
    r.write("gdd/briefs/r1.md", "---\ncontract: gdd/1\nid: r1\nversion: 1\nscenarios: [r1-1]\n---\n\n# A red change\n\n## Request\n\n\"Charge it.\"\n");
    r.write("features/r1.feature", &ok_feature("r1"));
    let files = ["gdd/briefs/r1.md", "features/r1.feature"];
    assert_eq!(r.gdd(&[&["seal", "r1"][..], &files].concat()).code, 0);
    let b = r.gdd(&[&["brief", "r1"][..], &files, &["--paths", "src/core/app.txt", "src/pay/pay.txt"]].concat());
    assert_eq!(b.code, 0, "{}", b.out);
    assert_eq!(r.report("r1", "reading", &report_block("gdd-review", "pass"), &[]).code, 0);
    assert!(r.gdd(&["next", "r1"]).facts["approvals_missing"].is_null(), "nobody approved yet");
    // Ana's yes is written, and the change waits for the other one.
    let ana = approve(&r, "r1", "Ana");
    assert_eq!(ana.code, 0, "{}", ana.out);
    let missing = "the approval of the brief waits for Luis, who keeps the accounts for zone pay: the blueprint names them, and theirs isn't in the log";
    assert!(ana.has(missing), "{}", ana.out);
    assert_eq!(ana.facts["approvals_missing"], json!({"pay": "Luis, who keeps the accounts"}), "{}", ana.out);
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["blocked"], "needs-person", "{}", n.out);
    assert!(n.has(missing), "{}", n.out);
    assert_eq!(n.facts["approvals_missing"], json!({"pay": "Luis, who keeps the accounts"}), "{}", n.out);
    assert_eq!(r.gdd(&["launch", "r1", "checks"]).facts["refused"], "needs-approval");
    // With the other's yes, names compared without case, it counts.
    let luis = approve(&r, "r1", "luis, who keeps the accounts");
    assert_eq!(luis.code, 0, "{}", luis.out);
    assert!(!luis.has("waits for") && luis.facts["approvals_missing"].is_null(), "{}", luis.out);
    let n = r.gdd(&["next", "r1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "checks", "{}", n.out);
    assert!(n.facts["approvals_missing"].is_null(), "{}", n.out);
}

#[test]
fn a_who_that_names_nobody_is_a_problem_of_the_blueprint() {
    let r = Repo::with(&BLUEPRINT.replace("  - id: ui\n    color: green\n", "  - id: ui\n    color: green\n    who: <who answers for what can go wrong here>\n"));
    let n = r.gdd(&["next"]);
    assert!(n.has("the blueprint: the zone ui has a who that names nobody"), "{}", n.out);
}

#[test]
fn a_zone_owners_approval_counts_without_the_at_sign() {
    let r = Repo::with(&BLUEPRINT.replace("  - id: core\n    color: yellow\n",
        "  - id: core\n    color: yellow\n    who: '@ana'\n"));
    yellow_brief(&r, "y1", "src/core/app.txt");
    let named = approve(&r, "y1", "Ana");
    assert_eq!(named.code, 0, "{}", named.out);
    assert!(!named.has("covers none"), "{}", named.out);
    assert_eq!(r.gdd(&["next", "y1"]).facts["state"]["next"]["step"], "checks");
}
