//! The emergency gate: a person leaves for afterwards a check the blueprint lets an urgent change
//! leave, the change ships owing it, and its gates run it once it is in use.

mod common;
use common::*;
use serde_json::{Value, json};
use std::path::Path;

/// A project whose blueprint lets an urgent change leave `slow`, which fails while `flag` is there.
fn project(flag: &Path) -> Repo {
    project_leaving(flag, "[slow]")
}

/// The same, with the list of what an urgent change may leave as given, and the person's
/// approval of that blueprint: the emergency gate opens on no other.
fn project_leaving(flag: &Path, may_leave: &str) -> Repo {
    let r = unapproved(flag, may_leave);
    approve_blueprint(&r);
    r
}

/// The same project, before the person approved its blueprint.
fn unapproved(flag: &Path, may_leave: &str) -> Repo {
    let slow = format!("    command: test ! -e '{}'\n", flag.display());
    let emergency = format!("emergency:\n  who: the owner\n  may_leave: {may_leave}");
    let r = Repo::with(
        &BLUEPRINT
            .replace("    command: sh -c 'echo the slow check ran'\n", &slow)
            .replace("      runs_before_review: 1\n", "      runs_before_review: 3\n")
            .replace("context: []", &format!("closing:\n  days: 7\n{emergency}\ncontext: []")),
    );
    r.context_answered();
    r
}

/// The person approves the blueprint as the copy holds it.
fn approve_blueprint(r: &Repo) {
    approve_blueprint_at(r, &[]);
}

fn approve_blueprint_at(r: &Repo, env: &[(&str, &str)]) {
    let yes = ["approve", "blueprint", "--of", "blueprint", "--version", "1", "--who", "Person", "--where", "conversation", "gdd/blueprint.md"];
    let a = r.gdd_env(&yes, env);
    assert_eq!(a.code, 0, "{}", a.out);
}

/// The blueprint with `slow` passing whatever the product does: the edit that would pay a debt.
fn with_slow_always_passing(r: &Repo, flag: &Path) -> String {
    let real = format!("    command: test ! -e '{}'\n", flag.display());
    r.read("gdd/blueprint.md").replace(&real, "    command: 'true'\n")
}

/// A change that left `slow`, shipped by a squash: the main branch holds what was judged in a
/// commit of its own, and the judged commit only while the change's branch is there.
fn squashed_owing(r: &Repo, id: &str) {
    built(r, id);
    assert_eq!(waive(r, id, "slow").code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    assert_eq!(r.report(id, "review", &r.review_pass(id, "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--squash", &format!("work/{id}")]);
    r.git(&["commit", "-q", "-m", "Fix the page (squash)"]);
    assert_eq!(r.gdd(&["ship", id, "--done", "main"]).code, 0);
}

/// The change's branch deleted and pruned: the repository no longer holds the judged commit.
fn branch_gone(r: &Repo, id: &str) {
    r.git(&["branch", "-q", "-D", &format!("work/{id}")]);
    r.git(&["reflog", "expire", "--expire=now", "--all"]);
    r.git(&["gc", "-q", "--prune=now"]);
}

/// A green change that touches what `slow` judges, built and reported: its gates come next.
fn built(r: &Repo, id: &str) {
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on(&format!("work/{id}"), Some("main"), &[("src/ui/page.txt", "a better page\n")], "Fix the page");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
}

/// The person opens the emergency gate for a check.
fn waive(r: &Repo, id: &str, check: &str) -> Run {
    let item = format!("{id}-{check}");
    r.gdd(&["waiver", id, "--who", "Person", "--check", check, "--why", "the shop is down", "--backlog", &item])
}

/// Through its review and into the main branch.
fn shipped(r: &Repo, id: &str) {
    assert_eq!(r.report(id, "review", &r.review_pass(id, "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", &format!("work/{id}")]);
    assert_eq!(r.gdd(&["ship", id, "--done", "main"]).code, 0);
}

/// A change that left `slow` and shipped owing it.
fn shipped_owing(r: &Repo, id: &str) {
    built(r, id);
    assert_eq!(waive(r, id, "slow").code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    shipped(r, id);
}

fn verdict(r: &Repo, id: &str, verdict: &str) -> Run {
    let mut args = vec!["close", id, "--verdict", verdict, "--who", "Person", "--where", "conversation", "--saw", "The page loads"];
    if verdict != "yes" {
        args.extend(["--missing-gate", "none"]);
    }
    r.gdd(&args)
}

fn steps(r: &Repo, id: &str, step: &str) -> Vec<Value> {
    r.log_lines(id).into_iter().filter(|e| e["step"] == step).collect()
}

#[test]
fn a_check_the_blueprint_doesnt_list_is_never_left() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    // Before its brief there is nothing to leave.
    assert_eq!(waive(&r, "g1", "slow").facts["refused"], "out-of-order");
    built(&r, "g1");
    for check in ["tests", "seal", "review", "person-review"] {
        let w = waive(&r, "g1", check);
        assert_eq!(w.facts["refused"], "not-leavable", "{check}: {}", w.out);
        assert!(w.has("in Prepare"), "{}", w.out);
    }
    // Listed only in the copy: an edit the main branch doesn't hold opens nothing.
    let copy = r.read("gdd/blueprint.md").replace("may_leave: [slow]", "may_leave: [slow, tests]");
    r.write("gdd/blueprint.md", &copy);
    assert_eq!(waive(&r, "g1", "tests").facts["refused"], "not-leavable");
    assert!(r.log_lines("g1").iter().all(|e| e["event"] != "waiver"));
    // What is no check of the blueprint is written as before.
    assert_eq!(waive(&r, "g1", "a-promise").code, 0);
}

#[test]
fn the_gates_leave_a_listed_check_and_the_change_ships_owing_it() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    // If slow ran, it would fail.
    std::fs::write(&flag, "").unwrap();
    built(&r, "g1");
    let w = waive(&r, "g1", "slow");
    assert_eq!(w.code, 0, "{}", w.out);
    assert!(w.has("Person left the gate slow for afterwards"), "{}", w.out);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["passed"], &g.facts["left"]), (0, &json!(true), &json!(["slow"])), "{}", g.out);
    assert!(g.has("skipped: Person left it for afterwards (waiver, line 3)"), "{}", g.out);
    let step = steps(&r, "g1", "gates").pop().unwrap();
    assert_eq!(step["left"], json!(["slow"]));
    assert!(step["gates"].as_array().unwrap().iter().all(|g| g["gate"] != "slow"), "{step}");
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    let d = r.gdd(&["ship", "g1", "--describe"]);
    assert!(d.has("- slow: left for afterwards by Person, in their words: \"the shop is down\""), "{}", d.out);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    assert_eq!(r.gdd(&["ship", "g1", "--done", "main"]).code, 0);
    // Shipped, it owes it: nothing more of it is left, and verify keeps it in sight.
    assert_eq!(waive(&r, "g1", "slow").facts["refused"], "out-of-order");
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!((v.code, &v.facts["errors"]), (0, &json!(0)), "{}", v.out);
    assert!(v.has("it shipped owing slow"), "{}", v.out);
}

#[test]
fn a_shipped_change_runs_what_it_owes_before_it_takes_a_yes() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    shipped_owing(&r, "g1");
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"], json!({"step": "gates", "command": "gdd gates g1", "blocked": null}), "{}", n.out);
    assert!(n.has("it owes slow, which Person left for afterwards (waiver, line 3)"), "{}", n.out);
    let all = r.gdd(&["next"]);
    assert!(all.has("in use, owing what an emergency left: g1, 0 minutes; it owes slow") && all.has("run gdd gates g1 now"), "{}", all.out);
    // Its days go by, and it doesn't close by itself.
    let later = gdd::time::format(gdd::time::now() + 8 * 86_400);
    let waits = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(waits.facts["state"]["close"], "waiting", "{}", waits.out);
    let yes = verdict(&r, "g1", "yes");
    assert_eq!(yes.facts["refused"], "out-of-order", "{}", yes.out);
    assert!(yes.has("a yes while the change owes slow") && yes.has("instead: gdd gates g1"), "{}", yes.out);
    assert!(r.gdd(&["close", "g1"]).has("it owes slow"));
    // Its gates run only what it owes, and say so.
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["owed"], &g.facts["passed"]), (0, &json!(true), &json!(true)), "{}", g.out);
    let step = steps(&r, "g1", "gates").pop().unwrap();
    assert_eq!(step["owed"], true);
    let ran: Vec<&Value> = step["gates"].as_array().unwrap().iter().map(|g| &g["gate"]).collect();
    assert_eq!(ran, vec!["slow"]);
    // The item its waiver named is the orchestrator's to set, and a limit is raised for no
    // shipped change.
    assert!(g.has("gdd backlog done g1-slow"), "{}", g.out);
    let backlog = r.read("gdd/backlog.md");
    assert!(backlog.lines().any(|l| l.starts_with("| g1-slow |") && l.ends_with("| todo |")), "{backlog}");
    let more = ["waiver", "g1", "--who", "Person", "--check", "rounds_per_change", "--why", "one more", "--backlog", "g1-more", "--limit", "rounds_per_change", "--to", "4"];
    assert_eq!(r.gdd(&more).facts["refused"], "out-of-order");
    // It owes nothing now: it stands as any change that promised nothing, and takes a yes.
    let v = r.gdd(&["verify", "g1"]);
    assert!(v.code == 0 && !v.has("owing"), "{}", v.out);
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["close"], "quiet");
    assert!(r.gdd(&["close", "g1"]).has("what an emergency left ran once it shipped (line 7): slow passed"));
    assert_eq!(r.gdd(&["gates", "g1"]).facts["refused"], "out-of-order");
    assert_eq!(verdict(&r, "g1", "yes").code, 0);
}

/// A no closes the change and leaves what it owes in sight: its gates are still the next step,
/// for the change and in the overview, until they run.
#[test]
fn a_no_leaves_what_it_owes_in_sight() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    shipped_owing(&r, "g1");
    let no = verdict(&r, "g1", "no");
    assert_eq!(no.code, 0, "{}", no.out);
    // The verdict is kept, and the change isn't closed yet: the message said it was.
    assert!(no.has("the verdict is kept, and g1 still owes slow, which Person left for afterwards"), "{}", no.out);
    assert!(no.has("run gdd gates g1, and then it is closed") && !no.has("g1 is closed"), "{}", no.out);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["command"], "gdd gates g1", "{}", n.out);
    let all = r.gdd(&["next"]);
    assert!(all.has("owing what an emergency left: g1") && all.has("run gdd gates g1 now"), "{}", all.out);
    // Once they run, it is closed as the person said.
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["owed"]), (0, &json!(true)), "{}", g.out);
    let after = r.gdd(&["next", "g1"]);
    assert_eq!(after.facts["state"]["next"]["step"], "done", "{}", after.out);
    assert!(after.has("Person said no"), "{}", after.out);
    assert!(!r.gdd(&["next"]).has("owing what an emergency left"));
}

/// The second review read "in use, owing" in the overview before any release held the change.
#[test]
fn a_change_no_release_holds_is_not_said_to_be_in_use_while_it_owes() {
    let flags = tempfile::tempdir().unwrap();
    let r = unapproved(&flags.path().join("slow-fails"), "[slow]");
    let from_release = r.read("gdd/blueprint.md").replace("closing:\n  days: 7\n", "closing:\n  days: 7\n  from: release\n");
    r.write("gdd/blueprint.md", &from_release);
    r.commit("Count from a release");
    approve_blueprint(&r);
    shipped_owing(&r, "g1");
    let all = r.gdd(&["next"]);
    assert!(all.has("shipped and not in use yet, owing what an emergency left: g1") && all.has("run gdd gates g1 now"), "{}", all.out);
    assert!(!all.has("in use, owing"), "{}", all.out);
    // Once a release holds it, it is in use, and still owes.
    assert_eq!(r.gdd(&["release"]).code, 0);
    assert!(r.gdd(&["next"]).has("in use, owing what an emergency left: g1"));
}

#[test]
fn what_it_owed_and_failed_is_recorded_and_fixed_by_another_change() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    shipped_owing(&r, "g1");
    std::fs::write(&flag, "").unwrap();
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["passed"]), (1, &json!(false)), "{}", g.out);
    assert!(g.has("slow failed, and it is recorded") && g.has("gdd brief <new id> --fixes g1"), "{}", g.out);
    let step = steps(&r, "g1", "gates").pop().unwrap();
    assert_eq!((&step["owed"], &step["gates"][0]["result"]), (&json!(true), &json!("fail")));
    // It owes nothing more, and the failure counts against it as a revert does: its days go by
    // and it still waits for a verdict, with its failure said where its standing is.
    let later = gdd::time::format(gdd::time::now() + 8 * 86_400);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "waiting", "{}", n.out);
    assert!(n.has("what it owed failed, so it no longer closes by itself"), "{}", n.out);
    assert!(n.has("slow failed") && n.has("gdd brief <new id> --fixes g1"), "{}", n.out);
    assert!(r.gdd(&["close", "g1"]).has("slow failed"));
    let all = r.gdd(&["next"]);
    assert!(all.has("in use, waiting for a verdict: g1") && all.has("slow failed"), "{}", all.out);
    // It was no round, and the metrics keep what was left.
    let rows: Vec<Value> = r
        .gdd(&["metrics", "g1", "--format", "jsonl"])
        .out
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let row = rows.iter().find(|row| row["table"] == "changes").unwrap();
    assert_eq!((&row["left"], &row["owes"], &row["sent_back_gates_used"]), (&json!(["slow"]), &json!([]), &json!(0.0)));
    let summary = r.gdd(&["metrics", "--all", "--summary"]);
    assert!(summary.has("changes whose gates left a gate for afterwards: g1; still owing it: none"), "{}", summary.out);
    // The verdict is the person's, a yes too, and it ends what the overview says.
    assert_eq!(verdict(&r, "g1", "yes").code, 0);
    assert!(!r.gdd(&["next"]).has("slow failed"));
}

#[test]
fn a_check_left_after_it_failed_has_the_gates_run_again_with_no_round() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    std::fs::write(&flag, "").unwrap();
    built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 1);
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["next"]["step"], "build");
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["next"]["command"], "gdd gates g1");
    let again = r.gdd(&["gates", "g1"]);
    assert_eq!((again.code, &again.facts["left"]), (0, &json!(["slow"])), "{}", again.out);
    assert_eq!(steps(&r, "g1", "build").len(), 1);
}

#[test]
fn verify_finds_a_check_nobody_left_and_gates_owed_before_the_ship() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    // A gates step written by hand to say it left a check, with no waiver before it.
    let mut lines = r.log_lines("g1");
    lines.last_mut().unwrap()["left"] = json!(["slow"]);
    let write = |lines: &[Value]| {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        r.write("gdd/log/g1.jsonl", &text);
    };
    write(&lines);
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.code, 1, "{}", v.out);
    assert!(v.has("its gates left slow, and no waiver of it comes before"), "{}", v.out);
    // And one that says it ran what the change owed, before any ship.
    lines.last_mut().unwrap()["left"] = json!([]);
    lines.last_mut().unwrap()["owed"] = json!(true);
    write(&lines);
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.code, 1, "{}", v.out);
    assert!(v.has("gates that run what the change owes, before it shipped"), "{}", v.out);
}

/// What an emergency may leave is set beforehand: a list that grew in the main branch after the
/// change started opens nothing for it until the change takes the main branch in.
#[test]
fn a_list_that_grew_after_the_change_started_waits_for_the_main_branch() {
    let flags = tempfile::tempdir().unwrap();
    let r = project_leaving(&flags.path().join("slow-fails"), "[]");
    built(&r, "g1");
    let longer = r.read("gdd/blueprint.md").replace("may_leave: []", "may_leave: [slow]");
    r.write("gdd/blueprint.md", &longer);
    r.commit("Let an urgent change leave slow");
    approve_blueprint(&r);
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "needs-approval", "{}", g.out);
    assert!(g.has("the commit these gates judge, is not the one the person last approved"), "{}", g.out);
    assert!(g.has("the change takes in the blueprint they approved: merge main into the change's branch, then gdd gates g1"), "{}", g.out);
    assert!(steps(&r, "g1", "gates").is_empty());
    // With the main branch taken in, its gates leave the check, and verify agrees with them.
    r.merge_into("work/g1", &["main"]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["left"]), (0, &json!(["slow"])), "{}", g.out);
    shipped(&r, "g1");
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!((v.code, &v.facts["errors"]), (0, &json!(0)), "{}", v.out);
}

/// What a gates step left is checked against the list at the commit it judged: a person who
/// shortens the list later doesn't turn older logs into errors.
#[test]
fn verify_reads_the_list_as_it_was_when_the_gates_ran() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    shipped_owing(&r, "g1");
    let shorter = r.read("gdd/blueprint.md").replace("may_leave: [slow]", "may_leave: []");
    r.write("gdd/blueprint.md", &shorter);
    r.commit("Leave nothing from now on");
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!((v.code, &v.facts["errors"]), (0, &json!(0)), "{}", v.out);
    // A step written by hand to have left the tests too, which the list didn't have then.
    let mut lines = r.log_lines("g1");
    let waiver = lines.iter().position(|l| l["event"] == "waiver").unwrap();
    lines.insert(waiver + 1, lines[waiver].clone());
    lines[waiver + 1]["gate"] = json!("tests");
    let gates = lines.iter().position(|l| l["step"] == "gates").unwrap();
    lines[gates]["left"] = json!(["slow", "tests"]);
    let write = |lines: &[Value]| {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        r.write("gdd/log/g1.jsonl", &text);
    };
    write(&lines);
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.code, 1, "{}", v.out);
    assert!(v.has("its gates left tests, which the blueprint's emergency.may_leave didn't list at the commit they judged"), "{}", v.out);
    assert!(!v.has("its gates left slow"), "{}", v.out);
    // Where the repository doesn't hold that commit, today's list is the one read.
    lines[gates]["head"] = json!("0".repeat(40));
    write(&lines);
    let v = r.gdd(&["verify", "g1"]);
    assert!(v.has("its gates left slow, which the blueprint's emergency.may_leave doesn't list today"), "{}", v.out);
}

#[test]
fn the_blueprint_says_what_an_emergency_never_leaves() {
    let bp = |emergency: &str| {
        let text = BLUEPRINT.replace("context: []", &format!("emergency:\n{emergency}\ncontext: []"));
        gdd::blueprint::Blueprint::parse(&text).unwrap()
    };
    let b = bp("  who: the owner\n  may_leave: [slow, seal, review, nope]");
    assert_eq!((b.may_leave(), b.emergency_who()), (vec!["slow".to_string()], Some("the owner".into())));
    assert_eq!(
        b.problems(),
        vec![
            "emergency.may_leave has \"seal\", and the seal is never left",
            "emergency.may_leave has \"review\", which is no machine gate: the review and a person's approval are never left",
            "emergency.may_leave has \"nope\", which the blueprint does not list as a gate",
        ]
    );
    // The template's placeholder and its empty list are no problem, and open no gate.
    let template = bp("  who: <who opens it, such as whoever answers for the product>\n  may_leave: []");
    assert!(template.problems().is_empty() && template.may_leave().is_empty(), "{:?}", template.problems());
    // A list that holds anything but ids is read as a whole: it leaves nothing, and says so.
    for wrong in ["slow", "[slow, 5]"] {
        let b = bp(&format!("  may_leave: {wrong}"));
        assert!(b.problems()[0].contains("emergency.may_leave is not a list of gate ids"), "{wrong}");
        assert!(b.may_leave().is_empty(), "{wrong}");
    }
}

/// What a change owes runs as the blueprint the person last approved has it, in the main branch,
/// by its id: an edit of the copy pays nothing, and neither does a color that no longer asks
/// for the check.
#[test]
fn what_it_owes_runs_as_the_approved_blueprint_has_it() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    shipped_owing(&r, "g1");
    std::fs::write(&flag, "").unwrap();
    let easy = r
        .read("gdd/blueprint.md")
        .replace(&format!("    command: test ! -e '{}'\n", flag.display()), "    command: 'true'\n")
        .replace("    checks: [seal, tests, slow, review]", "    checks: [seal, tests, review]");
    r.write("gdd/blueprint.md", &easy);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["passed"]), (1, &json!(false)), "{}", g.out);
    let step = steps(&r, "g1", "gates").pop().unwrap();
    assert!(step["gates"][0]["command"].as_str().unwrap().starts_with("test ! -e"), "{step}");
}

/// The approved blueprint with `slow` as `edit` leaves it, committed to the main branch, and the
/// person's approval of it: what the team decided after the urgent change shipped.
fn approved_since(r: &Repo, flag: &Path, edit: &str, env: &[(&str, &str)]) {
    let slow = format!("  - id: slow\n    type: machine\n    command: test ! -e '{}'\n", flag.display());
    let now = match edit {
        "loosened" => r.read("gdd/blueprint.md").replace(&slow, &slow.replace(&format!("test ! -e '{}'", flag.display()), "'true'")),
        _ => r
            .read("gdd/blueprint.md")
            .replace(&format!("{slow}    runs: before review\n    when: [':(glob)src/ui/**']\n"), "")
            .replace(", slow,", ",")
            .replace("may_leave: [slow]", "may_leave: []"),
    };
    assert_ne!(now, r.read("gdd/blueprint.md"), "{edit}");
    r.write("gdd/blueprint.md", &now);
    r.commit(&format!("The team {edit} slow"));
    approve_blueprint_at(r, env);
}

/// What an emergency left is paid with the question it left: the check as the blueprint the person
/// had approved when they opened the gate, which the waiver names by its blob. Loosened or removed
/// since, approved and on the main branch, the check runs as it was, and `gdd verify` holds an
/// owed step to that command.
#[test]
fn what_it_owes_is_paid_with_the_check_its_waiver_was_given_for() {
    for edit in ["loosened", "removed"] {
        let flags = tempfile::tempdir().unwrap();
        let flag = flags.path().join("slow-fails");
        let r = project(&flag);
        let approved = r.git(&["rev-parse", "main:gdd/blueprint.md"]);
        shipped_owing(&r, "g1");
        let waiver = r.log_lines("g1").into_iter().find(|e| e["event"] == "waiver").unwrap();
        assert_eq!(waiver["blueprint"], approved.as_str(), "{waiver}");
        std::fs::write(&flag, "").unwrap();
        let approval = waiver["blueprint_approval"].as_u64().unwrap() as usize;
        assert_eq!(r.log_lines("blueprint")[approval - 1]["files"]["gdd/blueprint.md"], approved.as_str());
        // The clock cannot order these two events. Their approval reference does.
        approved_since(&r, &flag, edit, &[("GDD_NOW", waiver["ts"].as_str().unwrap())]);
        let g = r.gdd(&["gates", "g1"]);
        assert_eq!((g.code, &g.facts["owed"], &g.facts["passed"]), (1, &json!(true), &json!(false)), "{edit}: {}", g.out);
        let step = steps(&r, "g1", "gates").pop().unwrap();
        assert!(step["gates"][0]["command"].as_str().unwrap().starts_with("test ! -e"), "{step}");
        assert_eq!(r.gdd(&["verify", "g1"]).facts["errors"], json!(0));
        // An owed step whose command isn't the one owed is an error.
        let mut lines = r.log_lines("g1");
        lines.last_mut().unwrap()["gates"][0]["command"] = json!("true");
        r.write("gdd/log/g1.jsonl", &lines.iter().map(|l| format!("{l}\n")).collect::<String>());
        let v = r.gdd(&["verify", "g1"]);
        assert!(v.code == 1 && v.has("it ran slow as owed with true, and its waiver was given for test ! -e"), "{edit}: {}", v.out);
    }
}

/// A historical waiver names a blob, but no approval line. When two versions share its second,
/// the original judged commit can confirm that blob. Without it, neither version wins by accident.
#[test]
fn an_old_waiver_with_tied_approvals_needs_corroboration() {
    for keep_judged in [true, false] {
        let flags = tempfile::tempdir().unwrap();
        let flag = flags.path().join("slow-fails");
        let r = project(&flag);
        squashed_owing(&r, "g1");
        let mut lines = r.log_lines("g1");
        let waiver = lines.iter_mut().find(|v| v["event"] == "waiver").unwrap();
        waiver.as_object_mut().unwrap().remove("blueprint_approval");
        approved_since(&r, &flag, "loosened", &[("GDD_NOW", waiver["ts"].as_str().unwrap())]);
        r.write("gdd/log/g1.jsonl", &lines.iter().map(|l| format!("{l}\n")).collect::<String>());
        // An old waiver came with an old journal, whose receipts kept no fingerprint (decision 414).
        let journal: String = r.read("gdd/log/g1.engine.jsonl").lines().map(|line| {
            let mut call: Value = serde_json::from_str(line).unwrap();
            if let Some(wrote) = call.get_mut("wrote").and_then(Value::as_object_mut) {
                wrote.remove("sum");
            }
            format!("{call}\n")
        }).collect();
        r.write("gdd/log/g1.engine.jsonl", &journal);
        if !keep_judged {
            branch_gone(&r, "g1");
        }
        std::fs::write(&flag, "").unwrap();
        let g = r.gdd(&["gates", "g1"]);
        if keep_judged {
            assert_eq!((g.code, &g.facts["passed"]), (1, &json!(false)), "{}", g.out);
            assert_eq!(r.gdd(&["verify", "g1"]).facts["errors"], json!(0));
        } else {
            assert_eq!(g.facts["refused"], "ambiguous-approval", "{}", g.out);
            assert!(steps(&r, "g1", "gates").iter().all(|s| s["owed"] != true));
        }
    }
}

/// An approval invalidated after the change shipped cannot authorize a different check in its place.
#[test]
fn a_voided_waiver_approval_keeps_the_check_owed() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    shipped_owing(&r, "g1");
    let waiver = r.log_lines("g1").into_iter().find(|v| v["event"] == "waiver").unwrap();
    let line = waiver["blueprint_approval"].as_u64().unwrap().to_string();
    approved_since(&r, &flag, "loosened", &[]);
    assert_eq!(r.gdd(&["correct", "blueprint", "--line", &line, "--void", "--who", "P", "--why", "recorded in error"]).code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "ambiguous-approval", "{}", g.out);
    assert!(steps(&r, "g1", "gates").iter().all(|s| s["owed"] != true));
}

#[test]
fn verify_reports_a_voided_waiver_approval_even_with_a_payment_receipt() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    let approval = r.log_lines("blueprint").len().to_string();
    shipped_owing(&r, "g1");
    let paid = r.gdd(&["gates", "g1"]);
    assert_eq!((paid.code, &paid.facts["owed"]), (0, &json!(true)), "{}", paid.out);
    assert!(r.log_lines("g1.engine").iter().any(|j| j["command"] == "gates" && j["wrote"]["line"] == paid.facts["line"]));
    approved_since(&r, &flag, "loosened", &[]);
    assert_eq!(r.gdd(&["correct", "blueprint", "--line", &approval, "--void", "--who", "P", "--why", "recorded in error"]).code, 0);
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.code, 1, "{}", v.out);
    assert!(v.has("the historical approval of slow cannot be confirmed"), "{}", v.out);
    assert!(!v.has("main branch's approved blueprint"), "{}", v.out);
}

/// A waiver whose blob no approval of the person named, as a line typed by hand can have, pays
/// nothing with that blueprint: what it owes runs from the main branch's approved one, and
/// `gdd verify` says so.
#[test]
fn a_waiver_that_names_a_blueprint_nobody_approved_pays_with_the_approved_one() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    shipped_owing(&r, "g1");
    // A blueprint whose slow passes whatever the product does, in the repository and approved by
    // no one, named by the waiver as if the gate had opened under it.
    let weak = with_slow_always_passing(&r, &flag);
    let path = r.path("weak-blueprint.md");
    std::fs::write(&path, weak).unwrap();
    let blob = r.git(&["hash-object", "-w", path.to_str().unwrap()]);
    let mut lines = r.log_lines("g1");
    let waiver = lines.iter_mut().find(|e| e["event"] == "waiver").unwrap();
    waiver["blueprint"] = json!(blob.trim());
    r.write("gdd/log/g1.jsonl", &lines.iter().map(|l| format!("{l}\n")).collect::<String>());
    std::fs::write(&flag, "").unwrap();
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["owed"], &g.facts["passed"]), (1, &json!(true), &json!(false)), "{}", g.out);
    let step = steps(&r, "g1", "gates").pop().unwrap();
    assert!(step["gates"][0]["command"].as_str().unwrap().starts_with("test ! -e"), "{step}");
    let v = r.gdd(&["verify", "g1"]);
    assert!(v.code == 1 && v.has("which no approval of the person named when it was written"), "{}", v.out);
}

/// A waiver written before waivers named their blueprint is paid as it was: from the main branch's
/// blueprint, the one the person last approved.
#[test]
fn a_waiver_written_before_is_paid_from_the_main_branch() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    shipped_owing(&r, "g1");
    as_written_before(&r, "g1");
    std::fs::write(&flag, "").unwrap();
    approved_since(&r, &flag, "loosened", &[]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["passed"]), (0, &json!(true)), "{}", g.out);
    let r = project(&flag);
    shipped_owing(&r, "g2");
    as_written_before(&r, "g2");
    approved_since(&r, &flag, "removed", &[]);
    assert_eq!(r.gdd(&["gates", "g2"]).facts["refused"], "bad-blueprint");
}

/// A change's log as a layer wrote it before waivers named the blueprint they were given under.
fn as_written_before(r: &Repo, id: &str) {
    let mut lines = r.log_lines(id);
    for l in lines.iter_mut().filter(|l| l["event"] == "waiver") {
        l.as_object_mut().unwrap().remove("blueprint");
        l.as_object_mut().unwrap().remove("blueprint_approval");
    }
    r.write(&format!("gdd/log/{id}.jsonl"), &lines.iter().map(|l| format!("{l}\n")).collect::<String>());
}

/// A gates step written by hand to say the debt is paid pays nothing: on another commit, or
/// naming a check the change doesn't owe, it is an error and the change still owes.
#[test]
fn a_gates_step_that_is_not_the_run_of_what_it_owes_pays_nothing() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    shipped_owing(&r, "g1");
    let lines = r.log_lines("g1");
    let judged = lines[3]["head"].clone();
    let forged = |head: &Value, checks: &[&str]| {
        let mut step = lines[3].clone();
        step["head"] = head.clone();
        step["owed"] = json!(true);
        step["gates"] = checks.iter().map(|c| json!({"check": c, "seconds": 1, "result": "pass"})).collect();
        step.as_object_mut().unwrap().remove("left");
        let text: String = lines.iter().chain([&step]).map(|l| format!("{l}\n")).collect();
        r.write("gdd/log/g1.jsonl", &text);
        r.gdd(&["verify", "g1"])
    };
    let elsewhere = forged(&json!(r.git(&["rev-parse", "main"])), &["slow"]);
    assert!(elsewhere.code == 1 && elsewhere.has("which is neither the commit its gates judged nor the one it shipped in"), "{}", elsewhere.out);
    let more = forged(&judged, &["slow", "tests"]);
    assert!(more.code == 1 && more.has("they ran tests as owed, and the change doesn't owe it"), "{}", more.out);
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["next"]["command"], "gdd gates g1");
    assert_eq!(verdict(&r, "g1", "yes").facts["refused"], "out-of-order");
}

/// Every blueprint the emergency path reads is one the person approved. A change that carries
/// another one, as after an edit in the main branch it took in and the main branch then took
/// back, leaves nothing until it holds the approved one again.
#[test]
fn a_change_that_carries_a_blueprint_nobody_approved_leaves_nothing() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    built(&r, "g1");
    r.write("gdd/blueprint.md", &with_slow_always_passing(&r, &flag));
    r.commit("Tidy the blueprint");
    r.merge_into("work/g1", &["main"]);
    r.git(&["revert", "--no-edit", "HEAD"]);
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "needs-approval", "{}", g.out);
    assert!(g.has("the commit these gates judge, is not the one the person last approved"), "{}", g.out);
    r.merge_into("work/g1", &["main"]);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["left"], json!(["slow"]));
}

/// What it owes runs only with the commands of a blueprint the person approved. Its waiver names
/// the one they had approved, and a main branch nobody approved pays nothing with a weaker check.
/// A waiver written before names none: there an approval that no longer counts, or a main branch
/// nobody approved once the judged commit is gone, runs nothing.
#[test]
fn what_it_owes_runs_only_from_a_blueprint_the_person_approved() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    shipped_owing(&r, "g1");
    as_written_before(&r, "g1");
    let approval = r.log_lines("blueprint").iter().position(|l| l["event"] == "approval").unwrap() + 1;
    assert_eq!(r.gdd(&["correct", "blueprint", "--line", &approval.to_string(), "--void", "--who", "P", "--why", "not theirs"]).code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "needs-approval", "{}", g.out);
    assert!(g.has("the blueprint has no approval of the person's that counts now"), "{}", g.out);
    approve_blueprint(&r);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["passed"], true);

    for before in [true, false] {
        let r = project(&flag);
        squashed_owing(&r, "g2");
        branch_gone(&r, "g2");
        if before {
            as_written_before(&r, "g2");
        }
        std::fs::write(&flag, "").unwrap();
        r.write("gdd/blueprint.md", &with_slow_always_passing(&r, &flag));
        r.commit("Tidy the blueprint");
        let g = r.gdd(&["gates", "g2"]);
        if !before {
            assert_eq!((g.code, &g.facts["passed"]), (1, &json!(false)), "{}", g.out);
            continue;
        }
        assert_eq!(g.facts["refused"], "needs-approval", "{}", g.out);
        assert!(g.has("the blueprint in main is not the one the person last approved"), "{}", g.out);
        assert!(steps(&r, "g2", "gates").iter().all(|s| s["owed"] != true));
    }
}

/// A project whose blueprint the person approved twice: first with a `slow` that always passes
/// and a list that has the tests too, then as `project` has it, which is the last approval.
/// Returns it with the text of the older blueprint.
fn approved_twice(flag: &Path) -> (Repo, String) {
    let r = unapproved(flag, "[slow]");
    let today = r.read("gdd/blueprint.md");
    let older = with_slow_always_passing(&r, flag).replace("may_leave: [slow]", "may_leave: [slow, tests]");
    for (blueprint, said) in [(&older, "The blueprint, as it was first"), (&today, "The blueprint, as it is")] {
        r.write("gdd/blueprint.md", blueprint);
        r.commit(said);
        approve_blueprint(&r);
    }
    (r, older)
}

/// There is one approved blueprint, the last one. With the older one back in the main branch and
/// in the change, its longer list opens nothing: not while the last approval stands, not once it
/// names no blob, and not once it is voided. No older approval stands in for it.
#[test]
fn no_older_approval_stands_in_for_the_last() {
    let flags = tempfile::tempdir().unwrap();
    let (r, _) = approved_twice(&flags.path().join("slow-fails"));
    built(&r, "g1");
    r.git(&["revert", "--no-edit", "HEAD"]);
    r.merge_into("work/g1", &["main"]);
    let refused = |when: &str| {
        let w = waive(&r, "g1", "tests");
        assert_eq!(w.facts["refused"], "needs-approval", "{when}: {}", w.out);
    };
    refused("the last approval stands");
    let lines = r.log_lines("blueprint");
    let newest = lines.iter().rposition(|l| l["event"] == "approval").unwrap();
    let mut hashless = lines.clone();
    hashless[newest]["files"] = json!({});
    let text = |lines: &[Value]| lines.iter().map(|l| format!("{l}\n")).collect::<String>();
    r.write("gdd/log/blueprint.jsonl", &text(&hashless));
    refused("it names no blob");
    r.write("gdd/log/blueprint.jsonl", &text(&lines));
    let line = (newest + 1).to_string();
    assert_eq!(r.gdd(&["correct", "blueprint", "--line", &line, "--void", "--who", "P", "--why", "superseded"]).code, 0);
    refused("it is voided");
    assert!(r.gdd(&["next"]).has("no approval of the blueprint"));
}

/// An older blueprint the person once approved, with a weaker check, pays no debt: a change that
/// carries it leaves nothing, and what a change owes runs with the commands of the last approval,
/// whatever branch is named as the main one. Its seal is no way to carry it: the builder's branch
/// is all that is left, and the gates read the blueprint it holds before they run anything.
#[test]
fn an_older_approved_blueprint_opens_nothing_and_pays_nothing() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let (r, older) = approved_twice(&flag);
    let old = r.git(&["rev-parse", "HEAD~1"]);
    let today = r.read("gdd/blueprint.md");
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.write("gdd/blueprint.md", &older);
    assert_eq!(r.gdd(&["seal", "g1", "gdd/blueprint.md"]).facts["refused"], "needs-approval");
    r.write("gdd/blueprint.md", &today);
    let carried = [("src/ui/page.txt", "a better page\n"), ("gdd/blueprint.md", older.as_str())];
    r.commit_on("work/g1", Some("main"), &carried, "Fix the page");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "needs-approval", "{}", g.out);
    assert!(g.has("the commit these gates judge, is not the one the person last approved"), "{}", g.out);

    // Shipped owing under the last approval, its judged commit gone, and a branch at the older
    // blueprint named as the main one: a waiver written before runs nothing, and one that names
    // its blueprint runs the check as the last approval has it.
    squashed_owing(&r, "g2");
    branch_gone(&r, "g2");
    std::fs::write(&flag, "").unwrap();
    r.git(&["branch", "old", &old]);
    let named = r.log_lines("g2");
    as_written_before(&r, "g2");
    let g = r.gdd_env(&["gates", "g2"], &[("GDD_MAIN", "old")]);
    assert_eq!(g.facts["refused"], "needs-approval", "{}", g.out);
    assert!(g.has("the blueprint in old is not the one the person last approved"), "{}", g.out);
    r.write("gdd/log/g2.jsonl", &named.iter().map(|l| format!("{l}\n")).collect::<String>());
    let g = r.gdd_env(&["gates", "g2"], &[("GDD_MAIN", "old")]);
    assert_eq!((g.code, &g.facts["passed"]), (1, &json!(false)), "{}", g.out);
}

/// An approval typed with another spelling of the blueprint's path is the same approval.
#[test]
fn an_approval_names_the_blueprint_however_its_path_is_typed() {
    let flags = tempfile::tempdir().unwrap();
    let r = unapproved(&flags.path().join("slow-fails"), "[slow]");
    let yes = ["approve", "blueprint", "--of", "blueprint", "--version", "1", "--who", "Person", "--where", "conversation", "./gdd/blueprint.md"];
    assert_eq!(r.gdd(&yes).code, 0);
    assert!(r.gdd(&["next"]).has("the blueprint is approved as it is now"));
    built(&r, "g1");
    assert_eq!(waive(&r, "g1", "slow").code, 0);
}

/// The emergency gate opens only on a blueprint the person approved: a longer list an agent
/// commits, or one on a branch it names as the main one, opens nothing.
#[test]
fn the_gate_opens_only_on_a_list_the_person_approved() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g1");
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    let longer = r.read("gdd/blueprint.md").replace("may_leave: [slow]", "may_leave: [slow, tests]");
    r.write("gdd/blueprint.md", &longer);
    r.commit("Tidy the blueprint");
    r.merge_into("work/g1", &["main"]);
    for check in ["tests", "slow"] {
        let w = waive(&r, "g1", check);
        assert_eq!(w.facts["refused"], "needs-approval", "{check}: {}", w.out);
        assert!(w.has("gdd approve blueprint --of blueprint"), "{}", w.out);
    }
    // Its gates don't leave what the person left on the list they approved, either.
    assert_eq!(r.gdd(&["gates", "g1"]).facts["refused"], "needs-approval");
    // With their yes to the blueprint as it is, the gate opens again.
    approve_blueprint(&r);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["left"], json!(["slow"]));

    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g2");
    let longer = r.read("gdd/blueprint.md").replace("may_leave: [slow]", "may_leave: [slow, tests]");
    r.commit_on("work/g2", None, &[("gdd/blueprint.md", &longer)], "The list, on its own branch");
    r.write("gdd/blueprint.md", &longer);
    let item = ["waiver", "g2", "--who", "Person", "--check", "tests", "--why", "urgent", "--backlog", "g2-tests"];
    assert_eq!(r.gdd_env(&item, &[("GDD_MAIN", "work/g2")]).facts["refused"], "needs-approval");
}

#[test]
fn a_waiver_the_gates_acted_on_is_never_voided() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g1");
    // Before any gates left its check, the person takes it back as any line.
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    assert_eq!(r.gdd(&["correct", "g1", "--line", "3", "--void", "--who", "P", "--why", "they took it back"]).code, 0);
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["left"], json!(["slow"]));
    let void = r.gdd(&["correct", "g1", "--line", "5", "--void", "--who", "P", "--why", "they took it back"]);
    assert_eq!(void.facts["refused"], "never-voided", "{}", void.out);
    assert!(void.has("a waiver of a gate the change still owes"), "{}", void.out);
}

#[test]
fn nobody_opens_the_gate_with_no_name_and_no_words() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g1");
    for (who, why) in [("", "the shop is down"), ("Person", " "), ("<person>", "the shop is down")] {
        let w = r.gdd(&["waiver", "g1", "--who", who, "--check", "slow", "--why", why, "--backlog", "g1-slow"]);
        assert_eq!(w.facts["refused"], "needs-person", "{who:?} {why:?}: {}", w.out);
    }
    let limit = ["waiver", "g1", "--who", "Person", "--check", "rounds_per_change", "--why", "", "--backlog", "g1-more", "--limit", "rounds_per_change", "--to", "4"];
    assert_eq!(r.gdd(&limit).facts["refused"], "needs-person");
    assert!(r.log_lines("g1").iter().all(|e| e["event"] != "waiver"));
}

/// Judging again holds for the commit the failed gates judged: a branch that moved since has its
/// round reported first, as after any gates that failed.
#[test]
fn a_branch_that_moved_is_reported_before_its_gates_run_again() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    std::fs::write(&flag, "").unwrap();
    built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 1);
    r.commit_on("work/g1", None, &[("src/ui/page.txt", "a round nobody reported\n")], "More");
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "out-of-order", "{}", g.out);
    assert!(g.has("the round that moved the branch is reported before it is judged"), "{}", g.out);
    let n = r.gdd(&["next", "g1"]);
    assert!(n.facts["state"]["next"]["command"].as_str().unwrap().starts_with("gdd report g1 build"), "{}", n.out);
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["left"], json!(["slow"]));
}

/// A round nobody reported, when no round is left: its report would be refused, so the person
/// hears of the cap first.
#[test]
fn a_branch_that_moved_with_no_round_left_asks_for_room_first() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    std::fs::write(&flag, "").unwrap();
    built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 1);
    r.commit_on("work/g1", None, &[("src/ui/page.txt", "a second try\n")], "Round two");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 1);
    r.commit_on("work/g1", None, &[("src/ui/page.txt", "a third try, unreported\n")], "Round three");
    assert_eq!(waive(&r, "g1", "slow").code, 0);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["blocked"], "cap-spent", "{}", n.out);
    assert!(n.has("rounds: 1 of 1 used") && n.has("gdd ask g1 --of waiver"), "{}", n.out);
}

/// Shipped by a squash, with its branch gone: the repository no longer holds the commit its gates
/// judged, and what it owes runs on the commit of the main branch it shipped in.
#[test]
fn after_a_squash_what_it_owes_runs_on_the_commit_it_shipped_in() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    squashed_owing(&r, "g1");
    // While the repository holds the judged commit, a step on the commit it shipped in is no run
    // of what it owes.
    let lines = r.log_lines("g1");
    let mut forged = lines[3].clone();
    forged["head"] = lines[5]["in"].clone();
    forged["owed"] = json!(true);
    forged["gates"] = json!([{"check": "slow", "seconds": 1, "result": "pass"}]);
    forged.as_object_mut().unwrap().remove("left");
    let text = |lines: &[Value]| lines.iter().map(|l| format!("{l}\n")).collect::<String>();
    r.write("gdd/log/g1.jsonl", &text(&[lines.clone(), vec![forged]].concat()));
    let v = r.gdd(&["verify", "g1"]);
    assert!(v.has("it ran what the change owes on the commit it shipped in, and the repository holds"), "{}", v.out);
    r.write("gdd/log/g1.jsonl", &text(&lines));
    branch_gone(&r, "g1");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, &g.facts["passed"]), (0, &json!(true)), "{}", g.out);
    assert!(g.has("the commit it shipped in, since the one its gates judged is gone"), "{}", g.out);
    let lines = r.log_lines("g1");
    assert_eq!(lines.last().unwrap()["head"], steps(&r, "g1", "ship")[0]["in"]);
    let v = r.gdd(&["verify", "g1"]);
    assert!(!v.has("(order)") && !v.has("(left)") && !v.has("(owes)"), "{}", v.out);
    assert_eq!(verdict(&r, "g1", "yes").code, 0);
}

/// With journaling off, another approval before shipping ends the evidence for the old pin.
#[test]
fn an_unjournaled_waiver_needs_one_blueprint_through_shipping() {
    for journal in [true, false] {
        let flags = tempfile::tempdir().unwrap();
        let flag = flags.path().join("slow-fails");
        let r = project(&flag);
        built(&r, "g1");
        let waiver = if journal { waive(&r, "g1", "slow") } else {
            r.gdd(&["--no-journal", "waiver", "g1", "--who", "Person", "--check", "slow", "--why", "urgent", "--backlog", "later"])
        };
        assert_eq!(waiver.code, 0, "{}", waiver.out);
        assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
        assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
        r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
        let updated = r.read("gdd/blueprint.md").replace("test ! -e", "test ! -f");
        r.write("gdd/blueprint.md", &updated);
        r.commit("Revise the check before the ship is recorded");
        let approve = ["approve", "blueprint", "--of", "blueprint", "--version", "2", "--who", "Person", "--where", "conversation", "gdd/blueprint.md"];
        assert_eq!(r.gdd_env(&approve, &[("GDD_NOW", "2099-01-01T00:00:00Z")]).code, 0);
        let ship = r.gdd_env(&["ship", "g1", "--done", "main"], &[("GDD_NOW", "2099-01-02T00:00:00Z")]);
        assert_eq!(ship.code, 0, "{}", ship.out);
        let paid = r.gdd_env(&["gates", "g1"], &[("GDD_NOW", "2099-01-03T00:00:00Z")]);
        assert_eq!(paid.code, 0, "{}", paid.out);
        let step = steps(&r, "g1", "gates").pop().unwrap();
        assert!(step["gates"][0]["command"].as_str().unwrap().starts_with(if journal { "test ! -e" } else { "test ! -f" }), "{step}");
        let v = r.gdd(&["verify", "g1"]);
        assert_eq!(v.has("main branch's approved blueprint"), !journal, "{}", v.out);
        assert_eq!(v.facts["errors"], 0, "{}", v.out);
        assert!(!v.has("it ran slow as owed with"), "{}", v.out);

        r.write("gdd/blueprint.md", &updated.replace("test ! -f", "test ! -d"));
        r.commit("Draft the next check after the debt has been paid");
        let receipt = "gdd/log/g1.engine.jsonl";
        if !journal {
            // The last approved command is still in main, even with a newer draft at its tip.
            let saved = r.read(receipt);
            std::fs::remove_file(r.path(receipt)).unwrap();
            let v = r.gdd(&["--no-journal", "verify", "g1"]);
            assert_eq!(v.facts["errors"], 0, "{}", v.out);
            assert!(!v.has("is unavailable") && !v.has("currently approved command differs"), "{}", v.out);
            r.write(receipt, &saved);
        }
        // A later approval changes future checks. The completed run keeps the one it used.
        let mut approval = approve;
        approval[5] = "3";
        assert_eq!(r.gdd_env(&approval, &[("GDD_NOW", "2099-01-04T00:00:00Z")]).code, 0);
        let v = r.gdd(&["verify", "g1"]);
        assert_eq!(v.facts["errors"], 0, "{}", v.out);
        // Losing the whole journal can make a genuine pin uncertain too. Either historical
        // command may have been right when paid and the current approval establishes neither.
        std::fs::remove_file(r.path(receipt)).unwrap();
        let v = r.gdd(&["--no-journal", "verify", "g1"]);
        assert_eq!(v.facts["errors"], 0, "{}", v.out);
        assert!(v.has("currently approved command differs"), "{}", v.out);
    }
}

#[test]
fn verify_warns_when_the_approved_payment_blob_is_unavailable() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    shipped_owing(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let pinned = r.git(&["rev-parse", "main:gdd/blueprint.md"]);
    // An exported log can name an approved blob this repository does not have.
    let missing = "a".repeat(40);
    for path in ["gdd/log/g1.jsonl", "gdd/log/blueprint.jsonl"] {
        let log = r.read(path);
        assert!(log.contains(&pinned));
        r.write(path, &log.replace(&pinned, &missing));
    }
    assert!(!git_ok(&r.root, &["cat-file", "-e", &missing]));
    let v = r.gdd(&["--no-journal", "verify", "g1"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    assert!(v.has("the approved blueprint for the owed gate slow is unavailable"), "{}", v.out);
}

#[test]
fn a_stable_approval_supports_a_waiver_without_its_journal() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    shipped_owing(&r, "g1");
    std::fs::remove_file(r.path("gdd/log/g1.engine.jsonl")).unwrap();
    let later = with_slow_always_passing(&r, &flag);
    r.write("gdd/blueprint.md", &later);
    r.commit("Change the check after shipping");
    let approval = ["approve", "blueprint", "--of", "blueprint", "--version", "2", "--who", "Person", "--where", "conversation", "gdd/blueprint.md"];
    assert_eq!(r.gdd_env(&approval, &[("GDD_NOW", "2099-01-01T00:00:00Z")]).code, 0);
    let paid = r.gdd_env(&["gates", "g1"], &[("GDD_NOW", "2099-01-02T00:00:00Z")]);
    assert_eq!(paid.code, 0, "{}", paid.out);
    let step = steps(&r, "g1", "gates").pop().unwrap();
    assert!(step["gates"][0]["command"].as_str().unwrap().starts_with("test ! -e"), "{step}");
    std::fs::remove_file(r.path("gdd/log/g1.engine.jsonl")).unwrap();
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    assert!(!v.has("main branch's approved blueprint"), "{}", v.out);
}

/// The judged commit settles a legacy tie, but a different approval before shipping still
/// determines the payment when the layer has no receipt for writing the waiver.
#[test]
fn a_legacy_tie_still_needs_a_receipt_if_the_approval_changed_before_shipping() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("slow-fails");
    let r = project(&flag);
    built(&r, "g1");
    let w = r.gdd(&["--no-journal", "waiver", "g1", "--who", "Person", "--check", "slow", "--why", "urgent", "--backlog", "later"]);
    assert_eq!(w.code, 0, "{}", w.out);
    let mut lines = r.log_lines("g1");
    let waiver = lines.last_mut().unwrap();
    waiver.as_object_mut().unwrap().remove("blueprint_approval");
    let at = waiver["ts"].as_str().unwrap().to_owned();
    r.write("gdd/log/g1.jsonl", &lines.iter().map(|l| format!("{l}\n")).collect::<String>());
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    approved_since(&r, &flag, "loosened", &[("GDD_NOW", &at)]);
    assert_eq!(r.gdd(&["ship", "g1", "--done", "main"]).code, 0);
    std::fs::write(&flag, "").unwrap();
    let paid = r.gdd(&["gates", "g1"]);
    assert_eq!((paid.code, &paid.facts["passed"]), (0, &json!(true)), "{}", paid.out);
    assert_eq!(steps(&r, "g1", "gates").last().unwrap()["gates"][0]["command"], "true");
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    assert!(v.has("main branch's approved blueprint"), "{}", v.out);
}

#[test]
fn naming_an_existing_product_item_in_a_waiver_does_not_complete_it() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g1");
    let w = r.gdd(&["waiver", "g1", "--who", "Person", "--check", "rounds_per_change", "--limit", "rounds_per_change", "--to", "4", "--why", "one more try", "--backlog", "y1"]);
    assert_eq!(w.code, 0, "{}", w.out);
    assert_eq!(r.log_lines("g1").last().unwrap()["opened_backlog"], false);
    assert_eq!(r.gdd(&["backlog", "done", "y1"]).code, 1);
    assert!(r.read("gdd/backlog.md").contains("| y1 | A yellow change | yellow | 1 | | todo |"));
}

#[test]
fn a_waiver_follow_up_waits_for_every_check_that_named_it() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g1");
    let w = r.gdd(&["waiver", "g1", "--who", "Person", "--check", "rounds_per_change", "--limit", "rounds_per_change", "--to", "4", "--why", "one more try", "--backlog", "later"]);
    assert_eq!(w.code, 0, "{}", w.out);
    let w = r.gdd(&["waiver", "g1", "--who", "Person", "--check", "slow", "--why", "urgent", "--backlog", "later"]);
    assert_eq!(w.code, 0, "{}", w.out);
    let done = || r.gdd(&["backlog", "done", "later"]);
    assert_eq!(done().code, 1);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    shipped(&r, "g1");
    assert_eq!(done().code, 1);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(done().code, 0);
    // Even when the person names the closed follow-up, the new change still owes the check.
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt"]).code, 0);
    let w = r.gdd(&["waiver", "g2", "--who", "Person", "--check", "slow", "--why", "urgent", "--backlog", "later"]);
    assert_eq!(w.code, 0, "{}", w.out);
    assert_eq!(r.log_lines("g2").last().unwrap()["opened_backlog"], false);
}

#[test]
fn waivers_record_the_decision_when_the_board_cannot_take_a_row() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    built(&r, "g1");
    let board = r.root.join("gdd/backlog.md");
    let limit = ["waiver", "g1", "--who", "Person", "--check", "rounds_per_change", "--limit", "rounds_per_change", "--to", "4", "--why", "one more", "--backlog", "later"];
    for bytes in ["The work lives in our tracker.\n".as_bytes(), &[0xffu8]] {
        std::fs::write(&board, bytes).unwrap();
        for result in [r.gdd(&limit), waive(&r, "g1", "slow")] {
            assert_eq!(result.code, 0, "{}", result.out);
        }
        let events = r.log_lines("g1");
        let last = &events[events.len() - 2..];
        assert_eq!(last[0]["limit"], "rounds_per_change");
        assert_eq!(last[1]["gate"], "slow");
        assert!(last.iter().all(|event| event["event"] == "waiver" && event["opened_backlog"] == false));
        assert_eq!(std::fs::read(&board).unwrap(), bytes);
    }
}

#[test]
fn an_emergency_still_owes_its_check_when_the_named_item_has_finished() {
    let flags = tempfile::tempdir().unwrap();
    for state in ["integrated", "done"] {
        let r = project(&flags.path().join("slow-fails"));
        built(&r, "g1");
        let board = r.read("gdd/backlog.md").replace("A yellow change | yellow | 1 | | todo", &format!("A yellow change | yellow | 1 | | {state}"));
        r.write("gdd/backlog.md", &board);
        let w = r.gdd(&["waiver", "g1", "--who", "Person", "--check", "slow", "--why", "urgent", "--backlog", "y1"]);
        assert_eq!(w.code, 0, "{}", w.out);
        assert_eq!(r.log_lines("g1").last().unwrap()["opened_backlog"], false);
        assert_eq!(r.read("gdd/backlog.md"), board);
        assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
        shipped(&r, "g1");
        assert!(r.gdd(&["next", "g1"]).has("it owes slow"));
        assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    }
}

#[test]
fn reserved_project_ids_cannot_receive_waivers_or_open_backlog_rows() {
    let flags = tempfile::tempdir().unwrap();
    let r = project(&flags.path().join("slow-fails"));
    let board = r.read("gdd/backlog.md");
    for id in ["blueprint", "adjust-tests", "explore-pages", "harden-tests", "gates-absent", "standing-checks-absent"] {
        let before = r.log_lines(id);
        let w = r.gdd(&["waiver", id, "--who", "Person", "--check", "rounds_per_change", "--limit", "rounds_per_change", "--to", "4", "--why", "one more", "--backlog", "later"]);
        assert_eq!(w.facts["refused"], "reserved-id", "{}", w.out);
        assert_eq!(r.log_lines(id), before);
        assert_eq!(r.read("gdd/backlog.md"), board);
    }
}

#[test]
fn a_reserved_waiver_backlog_is_a_usage_error() {
    let r = Repo::new();
    let board = r.read("gdd/backlog.md");
    let log = r.log_lines("g1");
    for item in ["blueprint", "standing-checks", "standing-checks-tests", "gates-new-check",
                 "adjust-tests", "explore-pages", "harden-tests"] {
        let w = r.gdd(&["waiver", "g1", "--who", "Person", "--check", "rounds_per_change",
                        "--limit", "rounds_per_change", "--to", "4", "--why", "one more", "--backlog", item]);
        assert_eq!(w.code, 2, "{}", w.out);
        assert_eq!(w.facts["reason"], "usage", "{}", w.out);
        assert!(w.has("--backlog") && w.has("reserved") && w.has(item), "{}", w.out);
        assert_eq!(r.log_lines("g1"), log);
        assert_eq!(r.read("gdd/backlog.md"), board);
    }
}

#[test]
fn a_waiver_leaves_no_new_row_if_its_log_cannot_be_written() {
    let r = Repo::new();
    let board = r.read("gdd/backlog.md");
    std::fs::create_dir_all(r.root.join("gdd/log/g1.jsonl")).unwrap();
    let w = r.gdd(&["waiver", "g1", "--who", "Person", "--check", "rounds_per_change", "--limit", "rounds_per_change", "--to", "4", "--why", "one more", "--backlog", "later"]);
    assert_ne!(w.code, 0, "{}", w.out);
    assert_eq!(r.read("gdd/backlog.md"), board);
}
