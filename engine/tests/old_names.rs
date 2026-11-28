//! The fifth moment was Harden before it was Adjust. What a project wrote under the old name is
//! still read: the step in the blueprint's log, the key of the blueprint's figures and the ids of
//! the backlog items the layer added.

mod common;
use common::*;
use serde_json::{Value, json};

/// A green change through every step and in the main branch. `extra` goes to its brief.
fn green_shipped(r: &Repo, id: &str, extra: &[&str]) {
    let brief = [&["brief", id, "--paths", "src/ui/page.txt"], extra].concat();
    assert_eq!(r.gdd(&brief).code, 0);
    let page = format!("a better page, by {id}\n");
    r.commit_on(&format!("work/{id}"), Some("main"), &[("src/ui/page.txt", &page)], "Fix the page");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    assert_eq!(r.report(id, "review", &r.review_pass(id, "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", &format!("work/{id}")]);
    assert_eq!(r.gdd(&["ship", id, "--done", "main"]).code, 0);
}

/// A project whose blueprint has `front` before its context.
fn project(front: &str) -> Repo {
    Repo::with(&BLUEPRINT.replace("context: []", &format!("{front}\ncontext: []")))
}

/// Two green changes shipped: the second run in a row of each check that rejected nothing. What
/// the backlog holds afterwards.
fn backlog_after_two(r: &Repo) -> String {
    green_shipped(r, "g1", &[]);
    green_shipped(r, "g2", &[]);
    r.read("gdd/backlog.md")
}

#[test]
fn harden_on_the_command_line_writes_an_adjust_step() {
    let r = Repo::new();
    let wrote = r.gdd(&["step", "blueprint", "harden", "--crack", "missing test", "--proposal", "check refunds"]);
    assert_eq!(wrote.code, 0, "{}", wrote.out);
    assert!(wrote.has("wrote the adjust step"), "{}", wrote.out);
    let line = &r.log_lines("blueprint")[0];
    assert_eq!((&line["step"], &line["report"]["skill"]), (&json!("adjust"), &json!("gdd-adjust")));
    // A line of an older layer given to gdd log gets the command of today.
    let refused = r.gdd(&["log", "blueprint", r#"{"event":"step","step":"harden"}"#]);
    assert!(refused.has("gdd step blueprint adjust"), "{}", refused.out);
}

/// A `harden` line an older layer wrote is an adjustment record: the fix that waits for one
/// stops waiting (decision 143), and the metrics have its row.
#[test]
fn a_harden_line_in_the_log_is_an_adjustment_record() {
    let r = project("closing:\n  days: 7");
    green_shipped(&r, "g1", &[]);
    green_shipped(&r, "g2", &["--fixes", "g1"]);
    let later = gdd::time::format(gdd::time::now() + 8 * 86_400);
    let waits = r.gdd_env(&["next", "g2"], &[("GDD_NOW", &later)]);
    assert_eq!(waits.facts["state"]["close"], "waiting", "{}", waits.out);
    assert!(waits.has("it closes once an adjustment record names g1"), "{}", waits.out);
    let old = json!({
        "contract": "gdd/1", "ts": gdd::time::format(gdd::time::now()), "brief": "blueprint",
        "event": "step", "step": "harden",
        "report": {"skill": "gdd-harden", "version": "0.22.0", "level": "deep", "model": null, "round": 1, "result": "proposed", "caught": "none", "seconds": null, "tokens": null},
        "change": "g1", "crack": "no check read the page", "expected_check": "none",
        "caught_by": "person", "scenario": null, "proposal": "nothing: a one-off",
    });
    r.write("gdd/log/blueprint.jsonl", &format!("{old}\n"));
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!((v.code, &v.facts["errors"]), (0, &json!(0)), "{}", v.out);
    let closed = r.gdd_env(&["next", "g2"], &[("GDD_NOW", &later)]);
    assert_eq!(closed.facts["state"]["close"], "closed", "{}", closed.out);
    let rows: Vec<Value> = r
        .gdd(&["metrics", "--all", "--format", "jsonl"])
        .out
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let adjustments: Vec<_> = rows.iter().filter(|row| row["table"] == "adjustments").collect();
    assert_eq!(adjustments.len(), 1, "{rows:?}");
    assert_eq!((&adjustments[0]["change"], &adjustments[0]["caught_by"]), (&json!("g1"), &json!("person")));
    let g2 = rows.iter().find(|row| row["table"] == "changes" && row["change"] == "g2").unwrap();
    assert_eq!(g2["fix_adjusted"], true);
    // Its role counts with the skill's name of today.
    let step = rows.iter().find(|row| row["table"] == "steps" && row["step"] == "adjust").unwrap();
    assert_eq!(step["role"], "gdd-adjust");
    // The next record is the second round, after theirs.
    let next = r.gdd(&["step", "blueprint", "adjust", "--crack", "another", "--proposal", "nothing"]);
    assert_eq!(next.facts["round"], 2, "{}", next.out);
}

#[test]
fn harden_figures_in_the_blueprint_open_the_same_proposal() {
    let new = backlog_after_two(&project("adjust:\n  silent_runs: 2"));
    assert!(new.contains("| adjust-silent-tests | tests ran 2 times in a row"), "{new}");
    let old = project("harden:\n  silent_runs: 2");
    assert_eq!(backlog_after_two(&old), new);
    assert!(!old.gdd(&["next"]).has("the blueprint: "));
    // With both, only adjust is read, and the blueprint's problems say so.
    let both = project("adjust:\n  silent_runs: 9\nharden:\n  silent_runs: 2");
    assert!(!backlog_after_two(&both).contains("adjust-silent-"));
    let n = both.gdd(&["next"]);
    assert!(n.has("the blueprint: harden is the old name of adjust: only adjust is read"), "{}", n.out);
}

#[test]
fn a_backlog_item_under_the_old_id_counts_as_the_new_one() {
    let with_old_item = |state: &str| {
        let r = project("adjust:\n  silent_runs: 2");
        let item = format!("| harden-silent-tests | tests rejected nothing | red | | | {state} |\n");
        r.write("gdd/backlog.md", &format!("{BACKLOG}{item}"));
        r.commit("An item an older layer added");
        backlog_after_two(&r)
    };
    // Still to do, it holds the new one back.
    assert!(!with_old_item("todo").contains("adjust-silent-tests"));
    // Done, it counts for the number of the next one.
    assert!(with_old_item("done").contains("| adjust-silent-tests-2 | tests ran 2 times in a row"));
}
