//! What the second outside review found when it tried to break the layer (28 November 2026):
//! a check with two results, a placeholder that wasn't one, a check that passed with no test run,
//! a late yes for a commit nobody saw, a waiver with no version, and two blueprints for one change.

mod common;
use common::*;
use serde_json::json;

const PAGE: &str = "src/ui/page.txt";

/// A green change with no brief file, built on the page and reported: its gates come next.
fn green_built(r: &Repo, id: &str) {
    assert_eq!(r.gdd(&["brief", id, "--paths", PAGE]).code, 0);
    r.commit_on(&format!("work/{id}"), Some("main"), &[(PAGE, "a better page\n")], "Fix the page");
    assert_eq!(r.report(id, "build", &report_block("gdd-build", "done"), &[]).code, 0);
}

/// The entry of a check in the last gates step of a log.
fn logged(r: &Repo, id: &str, check: &str) -> serde_json::Value {
    let last = r.log_lines(id).pop().unwrap();
    last["gates"].as_array().unwrap().iter().find(|g| g["gate"] == check).cloned().unwrap()
}

/// The entry of a check in the facts `gdd gates` printed.
fn said(g: &Run, check: &str) -> serde_json::Value {
    g.facts["gates"].as_array().unwrap().iter().find(|c| c["gate"] == check).cloned().unwrap()
}

#[test]
fn a_check_that_only_reports_has_one_result_in_the_log_and_in_what_gates_prints() {
    let reports = "    command: sh -c 'echo two survived; exit 1'\n    runs: before review\n    state: reports\n";
    let bp = BLUEPRINT.replace("    command: sh -c 'echo the slow check ran'\n    runs: before review\n", reports);
    let r = Repo::with(&bp);
    green_built(&r, "g1");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, g.facts["passed"].clone()), (0, json!(true)), "{}", g.out);
    // Whoever reads the facts got `fail`, the word that sends a change back to its builder.
    assert_eq!(said(&g, "slow")["result"], "reported", "{}", g.out);
    assert_eq!(logged(&r, "g1", "slow")["result"], "reported");
    assert_eq!(logged(&r, "g1", "slow")["reports"], true);
    assert!(g.has("reported exit 1") && !g.has("FAIL"), "{}", g.out);
    // The others read as they did.
    assert_eq!((said(&g, "tests")["result"].clone(), logged(&r, "g1", "tests")["result"].clone()), (json!("pass"), json!("pass")));
    assert!(logged(&r, "g1", "tests").get("reports").is_none());
}

/// The blueprint with the command of `tests` and what comes right after it.
fn tests_run(command: &str, more: &str) -> String {
    BLUEPRINT.replace("    command: sh tests/run.sh\n", &format!("    command: {command}\n{more}"))
}

/// A runner that selected no test printed `Ran 0 tests` and `OK`, exited 0, and the check
/// passed. The blueprint's `passes` is words for people: `fails_on` is what the layer reads.
#[test]
fn a_check_whose_output_holds_what_the_blueprint_says_is_no_pass_fails_whatever_its_exit() {
    let none_ran = "sh -c 'echo Ran 0 tests in 0.000s; echo OK'";
    let r = Repo::with(&tests_run(none_ran, "    fails_on: ['no tests ran', 'Ran 0 tests']\n"));
    green_built(&r, "g1");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, g.facts["passed"].clone()), (1, json!(false)), "{}", g.out);
    assert_eq!(said(&g, "tests"), json!({"gate": "tests", "result": "fail", "seconds": said(&g, "tests")["seconds"], "exit": 0}));
    let named = "its output holds \"Ran 0 tests\", which the blueprint's fails_on says is no pass";
    assert!(g.has("FAIL exit 0 in") && g.has(named), "{}", g.out);
    // The log keeps why a run that exited 0 failed, where its builder reads it.
    let entry = logged(&r, "g1", "tests");
    assert_eq!((&entry["result"], &entry["exit"]), (&json!("fail"), &json!(0)));
    assert!(entry["tail"].as_str().unwrap().ends_with(named), "{entry}");
    // Without the key the same output passes, as before.
    let r = Repo::with(&tests_run(none_ran, ""));
    green_built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    // And one that failed by its exit says nothing more.
    let r = Repo::with(&tests_run("sh -c 'echo Ran 0 tests; exit 5'", "    fails_on: ['Ran 0 tests']\n"));
    green_built(&r, "g1");
    let g = r.gdd(&["gates", "g1"]);
    assert!(g.code == 1 && !g.has("fails_on"), "{}", g.out);
}

#[test]
fn a_fails_on_that_is_no_list_of_strings_is_a_problem_and_fails_nothing() {
    for wrong in ["Ran 0 tests", "['Ran 0 tests', '']", "[3]", "{a: b}"] {
        let r = Repo::with(&tests_run("sh -c 'echo Ran 0 tests'", &format!("    fails_on: {wrong}\n")));
        let n = r.gdd(&["next"]);
        assert!(
            n.has("the blueprint: gate tests has a fails_on that is no list of strings with something in each: nothing in its output fails it"),
            "{wrong}: {}",
            n.out
        );
        green_built(&r, "g1");
        assert_eq!(r.gdd(&["gates", "g1"]).code, 0, "{wrong}");
    }
    assert!(!Repo::with(&tests_run("true", "    fails_on: ['Ran 0 tests']\n")).gdd(&["next"]).has("fails_on"));
}

/// The blueprint of a project that closes what promised nothing after seven days.
fn closing_in_seven_days() -> String {
    BLUEPRINT.replace("context: []", "closing:\n  days: 7\ncontext: []")
}

const PROMISE: [&str; 6] = [
    "--expected", "half the calls out of hours",
    "--signal", "the calls the switchboard logs after six",
    "--where", "the switchboard's weekly report",
];

/// The second review asked for the footer's hours to be corrected "to halve the calls out of
/// hours". Green took no brief file, so nothing kept the promise and it closed with nobody looking.
#[test]
fn a_change_with_no_brief_file_that_promises_something_waits_for_the_verdict() {
    let r = Repo::with(&closing_in_seven_days());
    let request = ["--request", "Correct the hours in the footer, to halve the calls out of hours"];
    let b = r.gdd(&[&["brief", "g1", "--paths", PAGE][..], &request, &PROMISE].concat());
    assert_eq!(b.code, 0, "{}", b.out);
    let step = r.log_lines("g1").pop().unwrap();
    let closing = json!({"expected": PROMISE[1], "signal": PROMISE[3], "where": PROMISE[5]});
    assert_eq!(step["closing"], closing, "as a brief file's `Closing it` is kept");
    // Its words are the person's: the journal keeps none of them.
    let journal = r.read("gdd/log/g1.engine.jsonl");
    assert!(!journal.contains("switchboard") && !journal.contains("half the calls"), "{journal}");
    // Shipped, it waits for the person's verdict however long, and closes by itself never.
    r.commit_on("work/g1", Some("main"), &[(PAGE, "open until six\n")], "Correct the hours");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    assert_eq!(r.gdd(&["ship", "g1", "--done", "main"]).code, 0);
    let later = gdd::time::format(gdd::time::now() + 8 * 86_400);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["next"]["step"], "in-use", "{}", n.out);
    assert!(n.has("expected: half the calls out of hours"), "{}", n.out);
    let look = r.gdd_env(&["close", "g1"], &[("GDD_NOW", &later)]);
    assert!(look.has("the calls the switchboard logs after six") && look.has("the switchboard's weekly report"), "{}", look.out);
}

#[test]
fn the_three_lines_of_a_promise_go_together_and_only_where_no_brief_file_says_them() {
    let r = Repo::with(&closing_in_seven_days());
    // Two of the three is a promise nobody can look at.
    let two = r.gdd(&[&["brief", "g1", "--paths", PAGE][..], &PROMISE[..4]].concat());
    assert_eq!(two.code, 2, "{}", two.out);
    assert!(two.has("--expected, --signal and --where go together: all three, or none for a change that promises nothing to whoever uses the product"), "{}", two.out);
    let blank = r.gdd(&["brief", "g1", "--paths", PAGE, "--expected", "<what changes for whoever uses it>", "--signal", "s", "--where", "w"]);
    assert_eq!(blank.code, 2, "{}", blank.out);
    assert!(!r.path("gdd/log/g1.jsonl").is_file());
    // A brief file says how it closes itself.
    r.write("gdd/briefs/y1.md", "---\ncontract: gdd/1\nid: y1\nversion: 1\n---\n\n# Y\n");
    r.write("features/y1.feature", &ok_feature("y1"));
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/y1.feature"]).code, 0);
    let both = r.gdd(&[&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/core/app.txt"][..], &PROMISE].concat());
    assert_eq!(both.code, 2, "{}", both.out);
    assert!(both.has("with a brief file, its `## Closing it` says how the change closes"), "{}", both.out);
    // Text maintenance finishes at ship when it has no goal of its own.
    let none = r.gdd_as_is(&["brief", "g1", "--nature", "text", "--paths", PAGE, "--request", "Fix the typo in the footer"]);
    assert_eq!(none.code, 0, "{}", none.out);
    assert!(
        none.has("This change has no goal of its own. Its work is done at ship."),
        "{}",
        none.out
    );
    assert!(r.log_lines("g1").pop().unwrap().get("closing").is_none());
    // Given later, they are kept, and a brief step after that keeps them.
    let later = r.gdd(&[&["brief", "g1", "--paths", PAGE][..], &PROMISE].concat());
    assert_eq!(later.code, 0, "{}", later.out);
    let again = r.gdd(&["brief", "g1", "--paths", PAGE, "--request", "Fix the typo in the footer"]);
    assert!(again.code == 0 && !again.has("it promises nothing to whoever uses the product"), "{}", again.out);
    assert_eq!(r.log_lines("g1").pop().unwrap()["closing"]["expected"], PROMISE[1]);
}

/// A commit on top of a branch that adds one path spelled exactly so, whatever the disk the tests
/// run on makes of case: through an index of its own, never a checkout.
fn commit_spelled(r: &Repo, branch: &str, path: &str) {
    let index = r.dir.path().join("spelled-index");
    let git = |args: &[&str]| {
        let mut c = std::process::Command::new("git");
        c.args(["-c", "core.ignorecase=false"]).args(args).current_dir(&r.root).env("GIT_INDEX_FILE", &index);
        let o = c.output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    };
    git(&["read-tree", branch]);
    let blob = git(&["rev-parse", &format!("{branch}:{PAGE}")]);
    git(&["update-index", "--add", "--cacheinfo", &format!("100644,{blob},{path}")]);
    let tree = git(&["write-tree"]);
    let commit = git(&["commit-tree", &tree, "-p", branch, "-m", "One more file"]);
    git(&["update-ref", &format!("refs/heads/{branch}"), &commit]);
}

/// The seal's command compares names as they are spelled, so a builder's branch could carry
/// `agents.md` past it to a disk that reads it as the protected file, or replace a sealed test
/// by its twin. A path under a folder that only looks like a protected root is the project's own.
#[test]
fn a_path_that_differs_only_by_case_from_a_file_the_seal_protects_fails_the_seal() {
    let built_with = |path: &str| {
        let r = Repo::new();
        r.write("gdd/briefs/g1.md", "# Fix the page\n");
        assert_eq!(r.gdd(&["seal", "g1", "gdd/briefs/g1.md"]).code, 0);
        assert_eq!(r.gdd(&["brief", "g1", "--paths", PAGE]).code, 0);
        r.commit_on("work/g1", Some("gdd-seal/g1"), &[(PAGE, "a better page\n")], "Fix the page");
        commit_spelled(&r, "work/g1", path);
        assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
        let g = r.gdd(&["gates", "g1"]);
        (r, g)
    };
    // A twin of a file the seal protects, and a path under one of the five roots that are never a
    // project's own, in another case and with no file there yet.
    let twins = [("agents.md", "AGENTS.md"), ("GDD/Blueprint.md", "gdd"), (".Claude/settings.json", ".claude"), ("claude.md", "CLAUDE.md"), (".Agents/skills/x/SKILL.md", ".agents")];
    for (path, twin) in twins {
        let (r, g) = built_with(path);
        assert_eq!((g.code, said(&g, "seal")["result"].clone()), (1, json!("fail")), "{path}: {}", g.out);
        let named = format!("the change touches {path}, which differs only by case from {twin}, which the seal protects");
        assert!(g.has(&named), "{}", g.out);
        assert!(logged(&r, "g1", "seal")["tail"].as_str().unwrap().contains(&named));
    }
    // The project's own folders and files, whatever a protected root is spelled like.
    for own in ["Features/Checkout/Handler.cs", "src/ui/Agents.md"] {
        let (_, g) = built_with(own);
        assert_eq!(said(&g, "seal")["result"], "pass", "{own}: {}", g.out);
    }
    // A sealed test replaced by its twin: `tests/Status.sh` was sealed, `tests/status.sh` built.
    let r = Repo::new();
    yellow_brief(&r, "y1", "src/core/app.txt");
    let yes = ["approve", "y1", "--of", "brief", "--who", "Person", "--where", "conversation", "features/y1.feature"];
    assert_eq!(r.gdd(&yes).code, 0);
    r.commit_on("gdd-seal/y1", None, &[("tests/Status.sh", "true\n")], "Seal its test");
    assert_eq!(r.report("y1", "checks", &fixture_proofs(&["tests"], Some(("y1-1", "tests/Status.sh:1"))), &[]).code, 0);
    let start = r.git(&["rev-parse", "gdd-seal/y1"]);
    r.commit_on("work/y1", Some(&start), &[("src/core/app.txt", "ok, built\n")], "Build");
    commit_spelled(&r, "work/y1", "tests/status.sh");
    assert_eq!(r.report("y1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(said(&g, "seal")["result"], "fail", "{}", g.out);
    assert!(g.has("the change touches tests/status.sh, which differs only by case from tests/Status.sh, which the seal protects"), "{}", g.out);
}

/// `timeout: 9223372036854775807` panicked the gates.
#[test]
fn a_timeout_longer_than_a_week_is_a_problem_and_counts_as_an_hour() {
    for wrong in ["9223372036854775807", "604801"] {
        let r = Repo::with(&tests_run("sh tests/run.sh", &format!("    timeout: {wrong}\n")));
        let n = r.gdd(&["next"]);
        assert!(
            n.has(&format!("the blueprint: gate tests has timeout {wrong}, which is not a whole number of seconds from 1 to 604800, a week: it is stopped after 3600")),
            "{}",
            n.out
        );
        green_built(&r, "g1");
        let g = r.gdd(&["gates", "g1"]);
        assert_eq!(g.code, 0, "{wrong}: {}", g.out);
    }
    let week = Repo::with(&tests_run("sh tests/run.sh", "    timeout: 604800\n"));
    assert!(!week.gdd(&["next"]).has("has timeout"));
}

/// The second review added a person's approval to the main branch's blueprint, approved: the
/// branch's gates read the earlier one, and `gdd next` already asked for the new approval. A
/// change in flight obeys one blueprint, the one its gates read, until it takes the main branch in.
#[test]
fn a_change_in_flight_obeys_the_blueprint_its_gates_read_until_it_takes_the_main_branch_in() {
    let roomy = BLUEPRINT.replacen("      runs_before_review: 1\n", "      runs_before_review: 3\n", 1);
    let r = Repo::with(&roomy);
    green_built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    // The main branch gets a blueprint where green asks for the person's review and one build round fewer.
    let stricter = roomy
        .replacen("    checks: [seal, tests, slow, review]\n", "    checks: [seal, tests, slow, review, person-review]\n", 1)
        .replacen("      rounds_per_change: 1\n", "      rounds_per_change: 0\n", 1);
    assert_ne!(stricter, roomy);
    r.write("gdd/blueprint.md", &stricter);
    r.commit("Green asks for the person's review");
    r.approve_fixture_plan();
    // Until it takes the main branch in, the order of its steps and its caps are the old one's.
    let n = r.gdd(&["next", "g1"]);
    assert!(!n.has("the person reviews the change"), "{}", n.out);
    assert!(r.gdd(&["limits", "g1"]).has("rounds 0 of 1"), "{}", r.gdd(&["limits", "g1"]).out);
    // Once it does, its gates, the order and the caps all read the new one.
    r.merge_into("work/g1", &["main"]);
    assert!(r.gdd(&["limits", "g1"]).has("rounds 0 of 0"), "{}", r.gdd(&["limits", "g1"]).out);
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let launch = r.gdd(&["launch", "g1", "review"]);
    assert_eq!(r.report("g1", "review", &launch.with_reviewed(&review_text("pass", "green", "")), &[]).code, 0);
    let n = r.gdd(&["next", "g1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ask", "{}", n.out);
    assert!(n.has("the person reviews the change"), "{}", n.out);
}

/// A check that printed Latin-1 read as empty: `fails_on` saw nothing in it and its tail was blank.
#[test]
fn output_that_is_not_utf8_is_still_read() {
    let latin1 = r#"'printf "Cat\341logo de pruebas\nRan 0 tests\nOK\n"'"#;
    let r = Repo::with(&tests_run(latin1, "    fails_on: ['Ran 0 tests']\n"));
    green_built(&r, "g1");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, g.facts["passed"].clone()), (1, json!(false)), "{}", g.out);
    let tail = logged(&r, "g1", "tests")["tail"].as_str().unwrap().to_string();
    assert!(tail.contains("logo de pruebas") && tail.contains("Ran 0 tests"), "{tail}");
    assert!(tail.ends_with("its output holds \"Ran 0 tests\", which the blueprint's fails_on says is no pass"), "{tail}");
}

/// Shipping ordinary work follows the approved plan on main while the copy holds a draft.
#[test]
fn an_unapproved_draft_leaves_ordinary_shipping_and_review_as_they_were() {
    let r = Repo::new();
    r.write(".gitignore", "");
    r.commit("Track the logs");
    green_built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    let before = r.gdd(&["next", "g1"]);
    assert_eq!(before.facts["state"]["next"]["step"], "ship", "{}", before.out);
    // Someone drafts a blueprint where green asks for the person's review, and commits nothing.
    let draft = BLUEPRINT.replacen("    checks: [seal, tests, slow, review]\n", "    checks: [seal, tests, slow, review, person-review]\n", 1);
    r.write("gdd/blueprint.md", &draft);
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["next"], before.facts["state"]["next"]);
    let d = r.gdd(&["ship", "g1", "--describe"]);
    assert_eq!(d.code, 0, "{}", d.out);
    let b = r.gdd(&["ship", "g1", "--bookkeeping"]);
    assert_eq!(b.code, 0, "{}", b.out);
}

/// `Índice` and `índice` are one file on a disk that folds case, and the comparison was ASCII only.
#[test]
fn a_twin_beyond_ascii_fails_the_seal() {
    let r = Repo::new();
    r.write("features/Índice.feature", "Feature: Index\n");
    r.commit("An index");
    r.write("gdd/briefs/g1.md", "# Fix the page\n");
    assert_eq!(r.gdd(&["seal", "g1", "gdd/briefs/g1.md"]).code, 0);
    assert_eq!(r.gdd(&["brief", "g1", "--paths", PAGE]).code, 0);
    r.commit_on("work/g1", Some("gdd-seal/g1"), &[(PAGE, "a better page\n")], "Fix the page");
    commit_spelled(&r, "work/g1", "features/índice.feature");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(said(&g, "seal")["result"], "fail", "{}", g.out);
    assert!(g.has("which differs only by case from features/Índice.feature, which the seal protects"), "{}", g.out);
}

/// A `fails_on` string with an accent didn't match output in Latin-1: the lossy reading puts a
/// mark where the accent was.
#[test]
fn a_fails_on_string_with_an_accent_matches_output_in_latin1() {
    let latin1 = r#"'printf "Cat\341logo: 0 pruebas\n"'"#;
    let r = Repo::with(&tests_run(latin1, "    fails_on: ['Catálogo: 0 pruebas']\n"));
    green_built(&r, "g1");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!((g.code, said(&g, "tests")["result"].clone()), (1, json!("fail")), "{}", g.out);
    assert!(g.has("its output holds \"Catálogo: 0 pruebas\""), "{}", g.out);
}

/// Ordinary gates and Close use the approved plan on main while an unreadable draft is open.
#[test]
fn an_unapproved_copy_cannot_change_ordinary_gates_or_when_a_change_is_in_use() {
    let r = Repo::new();
    green_built(&r, "g1");
    r.write("gdd/blueprint.md", "---\ncontract: gdd/1\nchecks: [half\n");
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["next"]["step"], "gates");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    // Close reads the blueprint the main branch holds.
    let from_release = BLUEPRINT.replace("context: []", "closing:\n  days: 7\n  from: release\ncontext: []");
    let r = Repo::with(&from_release);
    green_built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    assert_eq!(r.report("g1", "review", &r.review_pass("g1", "green", ""), &[]).code, 0);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    assert_eq!(r.gdd(&["ship", "g1", "--done", "main"]).code, 0);
    assert_eq!(r.gdd(&["next", "g1"]).facts["state"]["close"], "unreleased");
    r.write("gdd/blueprint.md", &from_release.replace("  from: release\n", ""));
    let later = gdd::time::format(gdd::time::now() + 9 * 86_400);
    let n = r.gdd_env(&["next", "g1"], &[("GDD_NOW", &later)]);
    assert_eq!(n.facts["state"]["close"], "unreleased", "{}", n.out);
    let close = r.gdd_env(&["close", "g1"], &[("GDD_NOW", &later)]);
    assert!(close.has("no release holds it yet"), "{}", close.out);
    r.git(&["restore", "gdd/blueprint.md"]);
    assert!(r.gdd_env(&["next"], &[("GDD_NOW", &later)]).has("no release holds it yet: g1"));
}

/// Setup follows the approved plan, too. Drafting a different plan stops that work.
#[test]
fn a_setup_log_reads_the_committed_blueprint_and_not_the_copys() {
    let r = Repo::new();
    let asked = |r: &Repo| {
        let l = r.gdd(&["launch", "gates-pay", "checks"]);
        assert_eq!(l.code, 0, "{}", l.out);
        // Without its last line, which names the file of this launch for the role's last message.
        let prompt = l.facts["prompt"].as_str().unwrap().rsplit_once('\n').unwrap().0.to_string();
        (prompt, l.facts["level"].clone(), r.gdd(&["color", "gates-pay"]).facts["color"].clone())
    };
    let committed = asked(&r);
    let greener = BLUEPRINT
        .replace("  - id: pay\n    color: red\n", "  - id: pay\n    color: green\n")
        .replace("    checks: [brief-approval, seal, tests, review, person-review]\n", "    checks: [seal]\n");
    assert_ne!(greener, BLUEPRINT);
    r.write("gdd/blueprint.md", &greener);
    let refused = r.gdd(&["launch", "gates-pay", "checks"]);
    assert_eq!(refused.facts["refused"], "needs-approval", "{}", refused.out);
    r.git(&["restore", "gdd/blueprint.md"]);
    assert_eq!(asked(&r), committed);
}

/// Two commands at once on one log each read it, checked and appended, with nothing between:
/// both could pass a check only one should. One question waits at a time, whoever asks.
#[test]
fn two_commands_at_once_on_one_log_write_one_after_the_other() {
    use std::process::{Command, Stdio};
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", PAGE]).code, 0);
    let before = r.log_lines("g1").len();
    let asking: Vec<_> = (0..12)
        .map(|n| {
            let mut ask = Command::new(BIN);
            ask.arg("--root").arg(&r.root).args(["ask", "g1", "--of", "decision"]).arg(format!("Question {n}?"));
            ask.env("GDD_RUNS_DIR", r.runs.path()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            own_config(&mut ask).spawn().unwrap()
        })
        .collect();
    let taken = asking.into_iter().map(|mut ask| ask.wait().unwrap().success()).filter(|ok| *ok).count();
    let asks = r.log_lines("g1").len() - before;
    assert_eq!((taken, asks), (1, 1), "one question was written, and the others were refused");
}

/// The overview needed the copy's blueprint to parse: where it doesn't, it reads the main
/// branch's and says that the copy's has a problem.
#[test]
fn the_overview_reads_the_main_branchs_blueprint_where_the_copys_does_not_parse() {
    let r = Repo::new();
    r.write("gdd/blueprint.md", "---\ncontract: gdd/1\nchecks: [half\n");
    let n = r.gdd(&["next"]);
    assert_eq!(n.code, 0, "{}", n.out);
    assert!(n.has("the copy's gdd/blueprint.md has a problem, and this reads the one the main branch holds"), "{}", n.out);
    assert_eq!(n.facts["backlog_next"], "g1", "{}", n.out);
}

/// What asks the orchestrator for an action survives an output cut with `tail`: it is printed
/// last, and kept in the final JSON.
#[test]
fn what_asks_for_an_action_is_in_the_last_lines_and_in_the_final_json() {
    let r = Repo::new();
    yellow_brief(&r, "y1", "docs/notes.txt");
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "docs/notes.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    let hint = "no zone covers docs/notes.txt: never green; propose its zone in the backlog";
    let last: Vec<&str> = b.out.lines().rev().take(6).collect();
    assert!(last.iter().any(|line| line.contains(hint)), "{}", b.out);
    assert!(b.facts["to_do"].as_array().unwrap().iter().any(|asked| asked == hint), "{}", b.out);
    // A command that asks for nothing says nothing of it.
    assert!(r.gdd(&["next"]).facts["to_do"].is_null());
}

/// A role the orchestrator starts itself writes its last message to a file the layer names, so
/// its report reaches the log as the role wrote it.
#[test]
fn a_role_started_by_hand_is_told_where_to_write_its_last_message() {
    let r = Repo::new();
    green_built(&r, "g1");
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let l = r.gdd(&["launch", "g1", "review"]);
    let command = l.facts["report"].as_str().unwrap().to_string();
    let file = command.strip_prefix("gdd report g1 review ").unwrap().to_string();
    assert!(std::path::Path::new(&file).is_absolute() && file.ends_with("last-message.md"), "{command}");
    let prompt = l.facts["prompt"].as_str().unwrap();
    assert!(prompt.ends_with(&format!("write your whole last message, exactly as it is, to the file {file}: the layer reads your report from there.")), "{prompt}");
    assert!(l.has(&format!("then: {command}")), "{}", l.out);
    // Where the role wrote none, the report says so, and the orchestrator's own file is taken.
    let none = r.gdd(&["report", "g1", "review", &file]);
    assert_eq!(none.code, 2, "{}", none.out);
    assert!(none.has("the role wrote no last message there") || none.has("No such file"), "{}", none.out);
    assert!(none.has("Report its last message from a file of your own, whole and as it came: gdd report g1 review <a file or ->"), "{}", none.out);
    // Written there by the role, it is the report.
    std::fs::write(&file, l.with_reviewed(&review_text("pass", "green", ""))).unwrap();
    let taken = r.gdd(&["report", "g1", "review", &file]);
    assert_eq!(taken.code, 0, "{}", taken.out);
}

/// A finding of a reading that cites the constitution goes into the brief: a rule that holds
/// everywhere is not one to dispute at the approval.
#[test]
fn a_finding_that_cites_the_constitution_goes_into_the_brief() {
    let r = Repo::new();
    r.write("gdd/briefs/y1.md", "---\nversion: 1\n---\n\n# Pay\n");
    r.write("features/y1.feature", "Feature: Pay\n");
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/y1.feature"]).code, 0);
    let b = r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/pay/pay.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    r.gdd(&["launch", "y1", "reading"]);
    let reading = review_text("fix", "red", "f1 it says nothing of dates | constitution: every date is shown in the reader's zone");
    for elsewhere in [&["--went", "f1=person"][..], &["--went", "f1=dropped"][..], &["--went", "f1=log"][..], &[][..]] {
        let went = r.report("y1", "reading", &reading, elsewhere);
        assert_eq!(went.facts["refused"], "constitution-cited", "{elsewhere:?}: {}", went.out);
        assert!(went.has("f1 cites a rule of the constitution, which holds for every change: it goes into the brief") && went.has("--went f1=brief"), "{}", went.out);
    }
    let brief = r.report("y1", "reading", &reading, &["--went", "f1=brief"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    // The next version gives the rule it cites a scenario: a brief that adds or changes none is refused.
    r.write("gdd/briefs/y1.md", "---\nversion: 2\n---\n\n# Pay, with dates in the reader's zone\n");
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md"]).code, 0);
    let again = ["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/pay/pay.txt"];
    let refused = r.gdd(&again);
    assert_eq!(refused.facts["refused"], "out-of-order", "{}", refused.out);
    assert!(refused.has("f1 cites the constitution (every date is shown in the reader's zone)"), "{}", refused.out);
    assert!(refused.has("gdd seal y1 gdd/briefs/y1.md features/y1.feature"), "{}", refused.out);
    r.write("features/y1.feature", "Feature: Pay\n  Rule: Every date is shown in the reader's zone\n    @id:y1-1\n    Scenario: A date\n      Given an order\n      When I read its date\n      Then it is in my zone\n");
    assert_eq!(r.gdd(&["seal", "y1", "features/y1.feature"]).code, 0);
    let taken = r.gdd(&again);
    assert_eq!(taken.code, 0, "{}", taken.out);
    // That version answered it: the one after it needs nothing more.
    r.write("gdd/briefs/y1.md", "---\nversion: 3\n---\n\n# Pay, dated\n");
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md"]).code, 0);
    assert_eq!(r.gdd(&again).code, 0);
}

/// Launched by the layer, a finding that cites the constitution is written as gone to the brief.
#[test]
fn a_reading_the_layer_ran_sends_a_finding_that_cites_the_constitution_to_the_brief() {
    let r = Repo::new();
    r.write("gdd/briefs/y1.md", "---\nversion: 1\n---\n\n# Pay\n");
    r.write("features/y1.feature", "Feature: Pay\n");
    assert_eq!(r.gdd(&["seal", "y1", "gdd/briefs/y1.md", "features/y1.feature"]).code, 0);
    assert_eq!(r.gdd(&["brief", "y1", "gdd/briefs/y1.md", "features/y1.feature", "--paths", "src/pay/pay.txt"]).code, 0);
    let said = r.dir.path().join("reading.txt");
    std::fs::write(&said, review_text("fix", "red", "f1 it says nothing of dates | constitution: every date is shown in the reader's zone\nf2 it says nothing of refunds")).unwrap();
    let script = r.dir.path().join("reader.sh");
    std::fs::write(&script, format!("#!/bin/sh\ncat '{}'\n", said.display())).unwrap();
    let cmd = format!("sh {} <model>", script.display());
    let run = r.gdd(&["launch", "y1", "reading", "--run", "--command", &cmd, "--start-wait", "5"]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(run.has("f1 cites a rule of the constitution: it went to the brief, which gives that rule its scenario"), "{}", run.out);
    let reading = r.log_lines("y1").into_iter().rfind(|l| l["step"] == "reading").unwrap();
    let went: Vec<_> = reading["findings"].as_array().unwrap().iter().map(|f| f["went"].clone()).collect();
    assert_eq!(went, vec![serde_json::json!("brief"), serde_json::json!("log")]);
}

/// Asking again for a brief's approval is a question too: the command that records it comes first.
#[test]
fn asking_again_for_a_briefs_approval_names_the_ask_that_records_it() {
    let r = Repo::new();
    yellow_brief(&r, "y1", "src/core/app.txt");
    assert_eq!(r.gdd(&["ask", "y1", "--of", "brief", "Approve what it has to do?"]).code, 0);
    let n = r.gdd(&["next", "y1"]);
    let command = n.facts["state"]["next"]["command"].as_str().unwrap();
    assert!(command.starts_with("gdd ask y1 --of brief \"<the question, in a line>\" --message .gdd/approval.txt; then, when they answer: gdd approve y1 --of brief"), "{}", n.out);
    assert!(n.has("To ask again, write the approval message to a file"), "{}", n.out);
    assert!(n.has("record the question with the first command, its whole message in that file (--message)"), "{}", n.out);
}
