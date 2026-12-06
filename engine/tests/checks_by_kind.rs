//! Gates adapt to what a change touches as well as to its color: a check's `when` makes it judge
//! only a change that touches its paths. `gdd brief` says which apply and keeps them, the approval
//! tells the person, and `gdd zones` names the kinds of file no such check looks at.

mod common;
use common::*;
use serde_json::json;

const CORE: &str = "src/core/app.txt";
const UI: &str = "src/ui/page.txt";

fn approval_line(r: &Repo, id: &str) -> Option<String> {
    let next = r.gdd(&["next", id]);
    next.out.lines().find(|l| l.starts_with("gates: ")).map(str::to_string)
}

#[test]
fn a_brief_says_the_checks_that_apply_and_keeps_them() {
    let r = Repo::new();
    yellow_brief(&r, "y1", CORE);
    let step = r.log_lines("y1").pop().unwrap();
    assert_eq!(step["gates"], json!(["seal", "tests"]), "{step}");
    // Briefed again, it says them again.
    let again = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", CORE, UI]);
    assert_eq!(again.code, 0, "{}", again.out);
    assert!(again.has("  machine gates that apply: seal, tests, slow"), "{}", again.out);
    assert_eq!(r.log_lines("y1").pop().unwrap()["gates"], json!(["seal", "tests", "slow"]));
    assert_eq!(again.facts["gates"], json!(["seal", "tests", "slow"]), "{}", again.out);
    assert_eq!(approval_line(&r, "y1").as_deref(), Some("gates: slow looks at what it touches"));
    let v = r.gdd(&["verify", "y1"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

#[test]
fn the_first_brief_prints_what_does_not_apply_and_why() {
    let r = Repo::new();
    r.write("gdd/briefs/y1.md", "# y1\n");
    r.write("features/y1.feature", &ok_feature("y1"));
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/y1.feature"]).code, 0);
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", CORE]);
    assert_eq!(b.code, 0, "{}", b.out);
    assert!(b.has("  machine gates that apply: seal, tests"), "{}", b.out);
    assert!(b.has("slow       skipped: the change touched none of :(glob)src/ui/**"), "{}", b.out);
    assert_eq!(b.facts["skipped"][0]["gate"], "slow", "{}", b.out);
    assert_eq!(approval_line(&r, "y1").as_deref(), Some("gates: slow doesn't apply"));
    assert!(r.gdd(&["next", "y1"]).has("Say which gates judge this change by what it touches"));
}

#[test]
fn where_no_check_looks_at_some_paths_the_approval_says_nothing_of_it() {
    let bp = BLUEPRINT.replace("    when: [':(glob)src/ui/**']\n", "");
    assert_ne!(bp, BLUEPRINT);
    let r = Repo::with(&bp);
    yellow_brief(&r, "y1", CORE);
    assert_eq!(r.log_lines("y1").pop().unwrap()["gates"], json!(["seal", "tests", "slow"]));
    assert_eq!(approval_line(&r, "y1"), None);
    assert!(!r.gdd(&["next", "y1"]).has("by what it touches"));
}

#[test]
fn zones_names_the_kinds_of_file_only_the_checks_that_look_at_everything_look_at() {
    let r = Repo::new();
    for (path, text) in [("src/ui/index.html", "<p>shop</p>\n"), ("src/ui/style.css", "p {}\n"), ("db/schema.sql", "create table t;\n"), ("db/seed.sql", "insert;\n"), ("scripts/run.sh", "echo\n"), ("Makefile", "all:\n")] {
        r.write(path, text);
    }
    r.commit("Files of other kinds");
    let z = r.gdd(&["zones"]);
    assert_eq!(z.code, 0, "{}", z.out);
    // The fixture's slow looks at src/ui/**: .txt, .html and .css have it, .sql and .sh don't, nor
    // Makefile and .gitignore, which have no extension.
    assert!(z.has("looked at only by the gates that look at everything: .sh (2 files), .sql (2 files), no extension (2 files)"), "{}", z.out);
    assert!(z.has("the layer can't tell what a gate's command really checks: a question for Prepare, not a gap it found"), "{}", z.out);
    assert!(z.has("  .txt (3 files): slow\n") && z.has("  .html (1 file): slow\n"), "{}", z.out);
    assert_eq!(
        z.facts["unwatched_kinds"],
        json!([{"kind": ".sh", "files": 2}, {"kind": ".sql", "files": 2}, {"kind": "", "files": 2}]),
        "{}",
        z.out
    );
    // Nothing of gdd/, features/ or the agents' files counts.
    assert!(!z.has(".md ("), "{}", z.out);
}

#[test]
fn zones_says_nothing_of_kinds_where_no_check_looks_at_some_paths() {
    let r = Repo::with(&BLUEPRINT.replace("    when: [':(glob)src/ui/**']\n", ""));
    let z = r.gdd(&["zones"]);
    assert_eq!(z.code, 0, "{}", z.out);
    assert!(!z.has("looked at only by"), "{}", z.out);
    assert_eq!(z.facts["unwatched_kinds"], json!([]), "{}", z.out);
}

#[test]
fn an_approval_without_planned_paths_leaves_path_gates_to_the_change() {
    let r = Repo::new();
    let files = sealed_brief(&r, "no-estimate");
    let brief = r.gdd(&["brief", "no-estimate", &files[0], &files[1], "--color", "yellow"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    assert!(!brief.has("slow       skipped:"), "{}", brief.out);
    let next = r.gdd(&["next", "no-estimate"]);
    let line = next.out.lines().find(|line| line.starts_with("gates: ")).expect(&next.out);
    assert!(line.contains("slow") && line.contains("what the change touches"), "{line}");
    assert!(!line.contains("apply"), "{line}");
}
