//! What an outside review reproduced with the binary, each case played again: two items added to
//! the backlog at the same moment, a check whose command holds an HTML tag, an approval nobody
//! gave counted as given, a check that only reports taken for a silent one, a spend of tokens
//! nobody reported shown as zero, and a check that waits for ever.

mod common;
use common::*;

/// A green change that touches the pages, built and reported: its gates come next.
fn green_built(r: &Repo, id: &str, files: &[(&str, &str)]) {
    let b = r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]);
    assert_eq!(b.code, 0, "{}", b.out);
    r.commit_on(&format!("work/{id}"), Some("main"), files, "Build");
    let built = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
}

/// The blueprint of the fixtures with another command for `slow`, the check of the pages.
fn slow_runs(command: &str) -> String {
    BLUEPRINT.replace("sh -c 'echo the slow check ran'", command)
}

#[test]
fn a_tag_in_a_command_is_the_commands_own_and_no_placeholder() {
    // A tag with an attribute too: the second review ran `<input disabled>` and was refused.
    let tags = "grep -Fq '<main>' src/ui/index.html && grep -Fq '<div>' src/ui/index.html && grep -Fq '</main>' src/ui/index.html && grep -Fq '<input disabled>' src/ui/index.html";
    let r = Repo::with(&slow_runs(tags));
    let page = "<main><div>Home</div><input disabled></main>\n";
    green_built(&r, "g1", &[("src/ui/index.html", page)]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let slow = &r.log_lines("g1").pop().unwrap()["gates"][2];
    assert_eq!((slow["check"].as_str(), slow["result"].as_str()), (Some("slow"), Some("pass")));
    assert_eq!(slow["command"], tags, "the command runs as the blueprint wrote it");
    // A phrase of the template nobody filled is still refused, before anything runs.
    let r = Repo::with(&slow_runs("grep -Fq '<the text the page must hold>' src/ui/index.html"));
    green_built(&r, "g1", &[("src/ui/index.html", page)]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "unfilled", "{}", g.out);
    assert!(g.has("the check slow holds <the text the page must hold>"), "{}", g.out);
}

/// The same change through its gates, its review and a merge, with its ship recorded.
fn green_shipped(r: &Repo, id: &str) -> Run {
    green_built(r, id, &[("src/ui/page.txt", &format!("a better page, by {id}\n"))]);
    assert_eq!(r.gdd(&["gates", id]).code, 0);
    let rv = r.report(id, "review", &r.review_pass(id, "green", ""), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", &format!("work/{id}")]);
    let s = r.gdd(&["ship", id, "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    s
}

/// The blueprint of the fixtures with figures of `adjust`.
fn with_figures(blueprint: &str, figures: &str) -> String {
    blueprint.replace("context: []", &format!("adjust:\n  {figures}\ncontext: []"))
}

fn approve_brief(r: &Repo, id: &str, at: &str) -> Run {
    let feature = format!("features/{id}.feature");
    let args = ["approve", id, "--of", "brief", "--who", "Person", "--where", "conversation", &feature];
    r.gdd_env(&args, &[("GDD_NOW", at)])
}

/// The clock, this many days from now.
fn in_days(days: i64) -> String {
    gdd::time::format(gdd::time::now() + days * 86_400)
}

#[test]
fn an_approval_still_waited_for_is_no_approval_with_no_correction() {
    let r = Repo::with(&with_figures(BLUEPRINT, "approved_unchanged: 1"));
    yellow_brief(&r, "y1", "src/core/app.txt");
    let asked = r.gdd(&["ask", "y1", "--of", "brief", "Approve the yellow change?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    // The question waits: nobody approved anything, so no figure of approvals is crossed.
    let s = green_shipped(&r, "g1");
    assert!(!s.has("adjust-approval-yellow"), "{}", s.out);
    assert!(!r.read("gdd/backlog.md").contains("adjust-approval-yellow"));
    assert!(r.gdd(&["waiting"]).has("y1"));
    // Their yes, given: now it is one brief approved with no correction.
    let yes = approve_brief(&r, "y1", &in_days(1));
    assert_eq!(yes.code, 0, "{}", yes.out);
    let s = green_shipped(&r, "g2");
    assert!(
        s.has("added adjust-approval-yellow to the backlog. the last 1 yellow briefs were approved with no correction, against a figure of 1"),
        "{}",
        s.out
    );
}

#[test]
fn approvals_count_in_the_order_they_were_given() {
    let r = Repo::with(&with_figures(BLUEPRINT, "approved_unchanged: 1"));
    let ask = |id: &str| {
        let asked = r.gdd(&["ask", id, "--of", "brief", "Approve the yellow change?"]);
        assert_eq!(asked.code, 0, "{}", asked.out);
    };
    // The first brief came back with a correction, and got its yes after the second one did.
    yellow_brief(&r, "y1", "src/core/app.txt");
    ask("y1");
    assert_eq!(r.gdd(&["answer", "y1", "say fine, not ok"]).code, 0);
    yellow_brief(&r, "y2", "src/core/app.txt");
    ask("y2");
    assert_eq!(approve_brief(&r, "y2", &in_days(1)).code, 0);
    ask("y1");
    assert_eq!(approve_brief(&r, "y1", &in_days(2)).code, 0);
    // The latest approval is the corrected one: no brief in a row was approved as it came.
    let s = green_shipped(&r, "g1");
    assert!(!s.has("adjust-approval-yellow"), "{}", s.out);
}

#[test]
fn a_check_that_only_reports_is_never_taken_for_a_silent_one() {
    let reports = BLUEPRINT.replace("    runs: before review\n", "    runs: before review\n    state: reports\n");
    let r = Repo::with(&with_figures(&reports, "silent_runs: 2"));
    green_shipped(&r, "g1");
    let s = green_shipped(&r, "g2");
    // Both ran twice and rejected nothing: tests blocks, and slow passes once its report is made.
    assert!(s.has("added adjust-silent-tests"), "{}", s.out);
    assert!(!s.has("adjust-silent-slow"), "{}", s.out);
    assert!(!r.read("gdd/backlog.md").contains("adjust-silent-slow"));
}

#[test]
fn what_the_backlog_was_told_at_the_same_moment_is_all_in_it() {
    let r = Repo::new();
    // A backlog some months long: reading it whole and writing it back takes a while.
    let mut rows = r.read("gdd/backlog.md");
    for n in 0..300 {
        rows.push_str(&format!("| old-{n} | An older item | green | 1 | | todo |\n"));
    }
    r.write("gdd/backlog.md", &rows);
    // Sixteen calls at once: the first eight add an item, the rest set one to briefed.
    let together = std::sync::Barrier::new(16);
    let call = |n: usize| {
        together.wait();
        if n < 8 {
            r.gdd(&["backlog", "add", &format!("new-{n}"), "--what", "A new item", "--color", "green"])
        } else {
            r.gdd(&["backlog", "briefed", &format!("old-{n}"), "--brief", &format!("old-{n}")])
        }
    };
    let said: Vec<Run> = std::thread::scope(|s| {
        let calls: Vec<_> = (0..16).map(|n| s.spawn(move || call(n))).collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    let listed = r.gdd(&["backlog", "list"]);
    let state_of = |id: &str| {
        let items = listed.facts["items"].as_array().unwrap();
        items.iter().find(|i| i["id"] == id).map(|i| i["state"].as_str().unwrap().to_string())
    };
    for (n, run) in said.iter().enumerate() {
        assert_eq!(run.code, 0, "{}", run.out);
        // What a call said it did is in the file.
        if n < 8 {
            assert!(run.has(&format!("added new-{n} to the backlog")), "{}", run.out);
            assert_eq!(state_of(&format!("new-{n}")).as_deref(), Some("todo"), "new-{n} was lost");
        } else {
            assert_eq!(state_of(&format!("old-{n}")).as_deref(), Some("briefed"), "old-{n} went back to todo");
        }
    }
    assert_eq!(listed.facts["items"].as_array().unwrap().len(), 4 + 300 + 8);
}

#[test]
fn tokens_nobody_reported_are_unknown_and_never_zero() {
    let capped = BLUEPRINT.replace("  lines_per_change: 400", "  tokens_per_change: 500\n  lines_per_change: 400");
    let r = Repo::with(&capped);
    // Its builder was launched by hand and reported no tokens.
    green_built(&r, "g1", &[("src/ui/page.txt", "a better page\n")]);
    let l = r.gdd(&["limits", "g1"]);
    assert!(l.has("tokens 0 of 500\n"), "{}", l.out);
    assert!(
        l.has("1 of 1 role reports gave no tokens: the real spend is unknown, and the cap counts only what was reported"),
        "{}",
        l.out
    );
    assert_eq!(l.facts["tokens_unreported"], serde_json::json!({"reports": 1, "of": 1}));
    // The count stops and lets through what it did.
    assert_eq!((l.code, l.facts["stop"].clone()), (0, serde_json::json!([])), "{}", l.out);
    // A report that gives its tokens is counted, and the other one stays unknown.
    assert_eq!(r.gdd(&["gates", "g1"]).code, 0);
    let rv = r.report("g1", "review", &r.review_pass("g1", "green", ""), &["--tokens", "120"]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    let l = r.gdd(&["limits", "g1"]);
    assert!(l.has("tokens 120 of 500\n"), "{}", l.out);
    assert!(l.has("1 of 2 role reports gave no tokens"), "{}", l.out);
    // Where every report gave them, the count is the spend and nothing is added.
    assert_eq!(r.gdd(&["brief", "g2", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g2", Some("main"), &[("src/ui/page.txt", "another page\n")], "Build");
    let built = r.report("g2", "build", &report_block("gdd-build", "done"), &["--tokens", "10"]);
    assert_eq!(built.code, 0, "{}", built.out);
    let l = r.gdd(&["limits", "g2"]);
    assert!(l.has("tokens 10 of 500\n") && !l.has("gave no tokens"), "{}", l.out);
    assert!(l.facts["tokens_unreported"].is_null(), "{}", l.out);
}

#[test]
fn a_check_that_waits_for_ever_is_stopped_at_its_timeout() {
    // It starts something of its own and waits, as a check that hangs on the network does.
    let dir = tempfile::tempdir().unwrap();
    let pid = dir.path().join("pid");
    let waits = format!("sh -c 'sleep 60 & echo $! > {}; wait'\n    timeout: 2", pid.display());
    let r = Repo::with(&slow_runs(&waits));
    assert_eq!(r.gdd(&["next"]).code, 0);
    assert!(!r.gdd(&["next"]).has("timeout"), "the key is the blueprint's, and no problem");
    green_built(&r, "g1", &[("src/ui/page.txt", "a better page\n")]);
    let started = std::time::Instant::now();
    let g = r.gdd(&["gates", "g1"]);
    assert!(started.elapsed().as_secs() < 30, "the gates waited for it");
    assert_eq!(g.code, 1, "{}", g.out);
    // Written as a failed check, whose output says what stopped it and names the key.
    let slow = &r.log_lines("g1").pop().unwrap()["gates"][2];
    assert_eq!((slow["check"].as_str(), slow["result"].as_str()), (Some("slow"), Some("fail")));
    assert!(slow["exit"].is_null(), "{slow}");
    let tail = slow["tail"].as_str().unwrap();
    assert!(tail.contains("stopped after 2 seconds") && tail.contains("timeout"), "{tail}");
    assert!(g.has("slow       FAIL exit none") && g.has("stopped after 2 seconds"), "{}", g.out);
    // What it started was stopped with it.
    let child = std::fs::read_to_string(&pid).unwrap();
    let alive = std::process::Command::new("kill").args(["-0", child.trim()]).output().unwrap();
    assert!(!alive.status.success(), "the sleep it started still runs");
}

#[test]
fn a_timeout_that_is_no_number_of_seconds_is_a_problem_of_the_blueprint() {
    for wrong in ["0", "-5", "1.5", "soon"] {
        let r = Repo::with(&slow_runs(&format!("sh -c 'echo the slow check ran'\n    timeout: {wrong}")));
        let n = r.gdd(&["next"]);
        assert!(
            n.has("the blueprint: check slow has timeout") && n.has("it is stopped after 3600"),
            "{wrong}: {}",
            n.out
        );
    }
}

#[test]
fn a_check_stops_with_the_layer_when_the_layer_is_told_to_stop() {
    use std::process::{Command, Stdio};
    let dir = tempfile::tempdir().unwrap();
    let pid = dir.path().join("pid");
    let waits = format!("sh -c 'sleep 60 & echo $! > {}; wait'", pid.display());
    let r = Repo::with(&slow_runs(&waits));
    green_built(&r, "g1", &[("src/ui/page.txt", "a better page\n")]);
    let alive = |process: &str| {
        let asked = Command::new("kill").args(["-0", process]).output().unwrap();
        asked.status.success()
    };
    let within = |seconds: u64, what: &str, done: &dyn Fn() -> bool| {
        let started = std::time::Instant::now();
        while !done() {
            assert!(started.elapsed().as_secs() < seconds, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    // What a tool does when its time runs out, a key pressed, and a terminal that went away.
    for signal in ["-TERM", "-INT", "-HUP", "-QUIT"] {
        let _ = std::fs::remove_file(&pid);
        let mut gates = Command::new(BIN);
        gates.arg("--root").arg(&r.root).args(["gates", "g1"]);
        gates.env("GDD_RUNS_DIR", r.runs.path()).stdin(Stdio::null()).stdout(Stdio::null());
        let mut gates = own_config(&mut gates).spawn().unwrap();
        let started = || std::fs::read_to_string(&pid).is_ok_and(|p| !p.trim().is_empty());
        within(30, "the check never started", &started);
        let child = std::fs::read_to_string(&pid).unwrap().trim().to_string();
        assert!(alive(&child), "the check's own process runs");
        let told = Command::new("kill").args([signal, &gates.id().to_string()]).status().unwrap();
        assert!(told.success());
        assert!(!gates.wait().unwrap().success(), "{signal}: the layer went on");
        // The check went with it, and what it started too: nothing is left behind.
        within(5, &format!("{signal}: the check's own process still runs"), &|| !alive(&child));
        assert!(r.log_lines("g1").iter().all(|e| e["step"] != "gates"), "nothing was judged");
    }
}

/// A launched role is stopped when the layer is told to stop, as a check is.
#[test]
fn a_launched_role_stops_with_the_layer_when_the_layer_is_told_to_stop() {
    use std::process::{Command, Stdio};
    let dir = tempfile::tempdir().unwrap();
    let pid = dir.path().join("pid");
    let role = format!("sh -c 'echo started; sleep 60 & echo $! > {}; wait'", pid.display());
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    let mut launch = Command::new(BIN);
    launch.arg("--root").arg(&r.root).args(["launch", "g1", "build", "--run", "--command", &role]);
    launch.env("GDD_RUNS_DIR", r.runs.path()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut launch = own_config(&mut launch).spawn().unwrap();
    let within = |seconds: u64, what: &str, done: &dyn Fn() -> bool| {
        let started = std::time::Instant::now();
        while !done() {
            assert!(started.elapsed().as_secs() < seconds, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    within(30, "the role never started", &|| std::fs::read_to_string(&pid).is_ok_and(|p| !p.trim().is_empty()));
    let child = std::fs::read_to_string(&pid).unwrap().trim().to_string();
    let alive = |process: &str| Command::new("kill").args(["-0", process]).output().unwrap().status.success();
    assert!(alive(&child), "the role's own process runs");
    assert!(Command::new("kill").args(["-TERM", &launch.id().to_string()]).status().unwrap().success());
    assert!(!launch.wait().unwrap().success(), "the layer went on");
    within(5, "the role's own process still runs", &|| !alive(&child));
}
