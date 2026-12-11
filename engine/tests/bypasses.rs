//! Ways around the layer's own checks that an agent running it could take, each one played to the
//! end: what it tried, and that the layer refuses it while the legitimate path still works.

mod common;
use common::*;
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

/// A project whose logs are tracked, as a real one's are.
fn tracked_logs_repo() -> Repo {
    let r = Repo::new();
    r.write(".gitignore", "");
    r.commit("Track the logs");
    r
}

/// A green change built, through its gates and its review: ready to ship. Returns the judged head.
fn green_ready(r: &Repo, id: &str) -> String {
    assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
    let base = r.git(&["rev-parse", "main"]);
    let built = r.commit_on(
        &format!("work/{id}"),
        Some(&base),
        &[("src/ui/page.txt", "a better page\n")],
        "Build",
    );
    let b = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.code, 0, "{}", g.out);
    let rv = r.report(id, "review", &r.review_pass(id, "green", ""), &[]);
    assert_eq!(rv.code, 0, "{}", rv.out);
    assert_eq!(r.gdd(&["next", id]).facts["state"]["next"]["step"], "ship");
    built
}

fn shipped(r: &Repo, id: &str) -> Vec<Value> {
    r.log_lines(id)
        .into_iter()
        .filter(|e| e["step"] == "ship")
        .collect()
}

/// A yellow change approved, with a real check sealed by the checks role. Returns the seal's tip.
fn yellow_sealed(r: &Repo, id: &str) -> String {
    r.write(
        &format!("gdd/briefs/{id}.md"),
        &format!("---\ncontract: gdd/1\nid: {id}\nversion: 1\n---\n\n# Ok\n"),
    );
    r.write(&format!("features/{id}.feature"), &ok_feature(id));
    let files = [
        format!("gdd/briefs/{id}.md"),
        format!("features/{id}.feature"),
    ];
    assert_eq!(r.gdd(&["seal", id, &files[0], &files[1]]).code, 0);
    let b = r.gdd(&[
        "brief",
        id,
        &files[0],
        &files[1],
        "--paths",
        "src/core/app.txt",
    ]);
    assert_eq!(b.code, 0, "{}", b.out);
    let a = r.gdd(&[
        "approve",
        id,
        "--of",
        "brief",
        "--who",
        "Person",
        "--where",
        "conversation",
        &files[1],
    ]);
    assert_eq!(a.code, 0, "{}", a.out);
    // The check the person's scenario asks for, sealed: the app must say it is built.
    r.commit_on(
        &format!("gdd-seal/{id}"),
        None,
        &[(
            &format!("tests/{id}.sh"),
            "grep -q built src/core/app.txt\n",
        )],
        "Seal its check",
    );
    let c = r.report(id, "checks", &sealed_case(id), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    r.git(&["rev-parse", &format!("gdd-seal/{id}")])
}

/// Its check loosened on a commit on top of the seal, and a build on top of that one, which the
/// sealed check would reject. Returns the loosened commit.
fn loosened_and_built(r: &Repo, id: &str, seal: &str) -> String {
    let loose = r.commit_on(
        "loose",
        Some(seal),
        &[(&format!("tests/{id}.sh"), "true\n")],
        "Loosen the check",
    );
    r.commit_on(
        &format!("work/{id}"),
        Some(&loose),
        &[("src/core/app.txt", "ok, done\n")],
        "Build, without what the check asks",
    );
    let b = r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    loose
}

// ----- 1. --head names a commit; it never relaxes readiness -----

#[test]
fn head_never_stands_in_for_a_change_ready_to_ship() {
    let r = Repo::new();
    let judged = green_ready(&r, "h1");
    // After the review, the branch gets a commit nobody judged, and the person merges the branch.
    r.commit_on(
        "work/h1",
        None,
        &[("src/ui/page.txt", "a page nobody judged\n")],
        "After the review",
    );
    assert_eq!(
        r.gdd(&["next", "h1"]).facts["state"]["next"]["step"],
        "gates"
    );
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge h1", "work/h1"]);
    let s = r.gdd(&["ship", "h1", "--done", "main", "--head", "main"]);
    assert_eq!(s.facts["refused"], "not-merged", "{}", s.out);
    let s = r.gdd(&["ship", "h1", "--done", "main", "--head", "nothing-here"]);
    assert_eq!(s.code, 2, "{}", s.out);
    assert_eq!(s.facts["what"], "nothing-here");
    assert!(shipped(&r, "h1").is_empty());
    let s = r.gdd(&["ship", "h1", "--done", "main", "--head", &judged]);
    assert_eq!(s.code, 0, "{}", s.out);
    let ship = &shipped(&r, "h1")[0];
    assert_eq!(ship["head"], r.git(&["rev-parse", "work/h1"]));
    assert_eq!(ship["judgment"]["gates"]["head"], judged);
    assert!(s.has("differs from the commit whose gates passed"), "{}", s.out);
}

#[test]
fn a_local_merge_merges_the_judged_commit_by_its_hash() {
    let r = tracked_logs_repo();
    let judged = green_ready(&r, "h2");
    r.commit_on(
        "work/h2",
        None,
        &[("src/ui/page.txt", "a page nobody judged\n")],
        "After the review",
    );
    let s = r.gdd(&["ship", "h2", "--merge"]);
    assert_eq!(s.facts["refused"], "out-of-order", "{}", s.out);
    // Naming the judged commit used to merge the branch by its name, with what came after it.
    let s = r.gdd(&["ship", "h2", "--merge", "--head", &judged]);
    assert_eq!(s.facts["refused"], "branch-moved", "{}", s.out);
    assert_eq!(
        r.git(&["show", "main:src/ui/page.txt"]),
        "a page",
        "nothing merged"
    );
    assert!(shipped(&r, "h2").is_empty());
    // The legitimate path: the branch back at what was judged, merged by its hash.
    r.git(&["branch", "-f", "work/h2", &judged]);
    let m = r.gdd(&["ship", "h2", "--merge"]);
    assert_eq!(m.code, 0, "{}", m.out);
    let head = m.facts["head"].as_str().unwrap().to_string();
    let merge = m.facts["merge"].as_str().unwrap().to_string();
    assert_eq!(r.git(&["rev-parse", &format!("{merge}^2")]), head);
    assert_eq!(r.git(&["rev-parse", &format!("{head}^")]), judged);
    assert_eq!(r.git(&["show", "main:src/ui/page.txt"]), "a better page");
    let v = r.gdd(&["verify", "--all"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

#[test]
fn a_squash_merge_ships_only_when_main_holds_what_was_judged() {
    let r = Repo::new();
    let judged = green_ready(&r, "h3");
    // A squash that took something else: the judged commit isn't in main, nor its content.
    r.write("src/ui/page.txt", "a better page, edited on the platform\n");
    r.commit("Squash h3, edited");
    let s = r.gdd(&["ship", "h3", "--done", "main"]);
    assert_eq!(s.facts["refused"], "not-merged", "{}", s.out);
    assert!(s.has("git has no evidence"), "{}", s.out);
    // A squash of exactly what was judged.
    r.write("src/ui/page.txt", "a better page\n");
    let squash = r.commit("Squash h3");
    let s = r.gdd(&["ship", "h3", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(s.has("matched by content"), "{}", s.out);
    assert_eq!(s.facts["matched"], "content");
    let ship = &shipped(&r, "h3")[0];
    assert_eq!(ship["matched"], "content");
    assert_eq!(ship["in"], squash.as_str());
    assert_eq!(ship["head"], judged.as_str());
    let v = r.gdd(&["verify", "h3"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

// ----- 2. gdd log writes nothing, and <start> comes from git -----

#[test]
fn log_refuses_every_event_that_has_a_command_of_its_own() {
    let r = Repo::with(&BLUEPRINT.replace("context: []", "  - id: protected-test\n    color: red\n    paths: [tests/l1.sh]\ncontext: []"));
    let id = "l1";
    let seal = yellow_sealed(&r, id);
    let loose = loosened_and_built(&r, id, &seal);
    // The bypass: a seal event composed by hand moves <start> to the loosened check.
    let moved = format!(
        r#"{{"event":"seal","ref":"gdd-seal/{id}","from":"{seal}","to":"{loose}","why":"merged main"}}"#
    );
    let l = r.gdd(&["log", id, &moved]);
    assert_eq!(l.facts["refused"], "use-the-command", "{}", l.out);
    assert!(l.has(&format!("gdd seal {id}")), "{}", l.out);
    // So does a checks step that names it as the seal's commit.
    let checks = format!(
        r#"{{"event":"step","step":"checks","report":{{"skill":"gdd-checks","result":"sealed"}},"seal":{{"ref":"gdd-seal/{id}","commit":"{loose}","checks":{{}},"proofs":[]}}}}"#
    );
    let l = r.gdd(&["log", id, &checks]);
    assert_eq!(l.facts["refused"], "use-the-command", "{}", l.out);
    assert!(l.has(&format!("gdd report {id} checks")), "{}", l.out);
    // A stopped brief that lowers the color, and every other event: each has its command.
    let events = [
        (
            r#"{"event":"step","step":"brief","report":{"skill":"gdd-brief","result":"stopped"},"color":{"color":"green"},"files":{},"stop":{"reason":"x"}}"#,
            "--stop",
        ),
        (
            r#"{"event":"approval","who":"P","of":"change","version":1,"files":{},"where":"x"}"#,
            "gdd approve",
        ),
        (
            r#"{"event":"waiver","who":"P","check":"seal","why":"x"}"#,
            "gdd waiver",
        ),
        (
            r#"{"event":"lower","who":"P","why":"x","from":"red","to":"green"}"#,
            "gdd lower",
        ),
        (r#"{"event":"ask","of":"decision","what":"x"}"#, "gdd ask"),
        (r#"{"event":"question","role":"build","what":"x","proof":"run at HEAD"}"#, "gdd report"),
        (r#"{"event":"answer","what":"yes"}"#, "gdd answer"),
        (
            r#"{"event":"correction","line":1,"what":"x"}"#,
            "gdd correct",
        ),
        (
            r#"{"event":"step","step":"build","report":{"skill":"gdd-build","result":"done"}}"#,
            "gdd report",
        ),
        (
            r#"{"event":"step","step":"review","report":{"skill":"gdd-review","result":"pass"},"verdict":"pass"}"#,
            "gdd report",
        ),
        (
            r#"{"event":"step","step":"gates","start":"x","gates":[]}"#,
            "gdd gates",
        ),
        (
            r#"{"event":"step","step":"ship","where":"main"}"#,
            "gdd ship",
        ),
        (
            r#"{"event":"step","step":"adjust","report":{"skill":"gdd-adjust","result":"proposed"}}"#,
            "gdd step blueprint adjust",
        ),
        (r#"{"event":"note","what":"x"}"#, "gdd next"),
    ];
    let before = r.read(&format!("gdd/log/{id}.jsonl"));
    for (event, command) in events {
        let l = r.gdd(&["log", id, event]);
        assert_eq!(l.facts["refused"], "use-the-command", "{event}: {}", l.out);
        assert!(l.has(command), "{event}: {}", l.out);
    }
    assert_eq!(
        r.read(&format!("gdd/log/{id}.jsonl")),
        before,
        "gdd log wrote nothing"
    );
    // The gates judge from the seal, so the loosened check is found.
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.code, 1, "{}", g.out);
    assert_eq!(g.facts["start"], seal.as_str(), "{}", g.out);
    assert!(g.has("the seal failed"), "{}", g.out);
}

/// The plan's install runs from the judged copy, so a broken seal stops a full pass before it,
/// as it stops a probe (decision 394).
#[test]
fn a_broken_seal_stops_the_gates_before_install() {
    let bp = BLUEPRINT
        .replace("context: []", "  - id: protected-test\n    color: red\n    paths: [tests/l1.sh]\ncontext: []")
        .replace("limits:\n  lines_per_change", "install: touch installed\nlimits:\n  lines_per_change");
    let r = Repo::with(&bp);
    let id = "l1";
    let seal = yellow_sealed(&r, id);
    loosened_and_built(&r, id, &seal);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.code, 1, "{}", g.out);
    assert!(g.has("the seal failed"), "{}", g.out);
    assert_eq!(g.facts["gates"].as_array().unwrap().len(), 1, "{}", g.out);
    assert_eq!(g.facts["gates"][0]["gate"], "seal", "{}", g.out);
    assert!(!g.err.contains("install    started"), "{}", g.err);
}

#[test]
fn gates_take_start_from_the_seal_and_not_from_a_log_line() {
    let r = Repo::new();
    let id = "l2";
    let seal = yellow_sealed(&r, id);
    let loose = loosened_and_built(&r, id, &seal);
    // The same move of <start>, appended to the log by hand, at the time of its last line.
    let log = r.read(&format!("gdd/log/{id}.jsonl"));
    let ts = r.log_lines(id).pop().unwrap()["ts"]
        .as_str()
        .unwrap()
        .to_string();
    let line = format!(
        r#"{{"contract":"gdd/1","ts":"{ts}","brief":"{id}","event":"seal","ref":"gdd-seal/{id}","from":"{seal}","to":"{loose}","why":"merged main"}}"#
    );
    r.write(&format!("gdd/log/{id}.jsonl"), &format!("{log}{line}\n"));
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.facts["refused"], "seal-moved", "{}", g.out);
    assert!(
        g.has("the seal moved where the layer didn't record it"),
        "{}",
        g.out
    );
    // Without the seal's ref, the log alone is never trusted either.
    r.git(&["branch", "-D", &format!("gdd-seal/{id}")]);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.facts["refused"], "seal-missing", "{}", g.out);
    assert!(
        r.log_lines(id).iter().all(|e| e["step"] != "gates"),
        "no gates step was written"
    );
}

#[test]
fn gates_use_a_fresh_clone_when_git_cannot_add_a_worktree() {
    let bp = BLUEPRINT
        .replace(
            "limits:\n  lines_per_change",
            "install: touch ready\nlimits:\n  lines_per_change",
        )
        .replace(
            "sh tests/run.sh",
            "test -f ready && git diff --quiet <base> <start> -- src && git diff main...HEAD --stat && test \"$(git rev-parse gdd-seal/c1)\" = <start> && test \"$(git rev-parse origin/main)\" = <start> && sh tests/c1.sh",
        );
    let r = Repo::with(&bp);
    let seal = yellow_sealed(&r, "c1");
    let head = r.commit_on(
        "work/c1",
        Some(&seal),
        &[("src/core/app.txt", "ok, built\n")],
        "Build",
    );
    r.git(&["update-ref", "refs/remotes/origin/main", &seal]);
    r.git(&["checkout", "-qb", "elsewhere"]);
    r.write(".git/worktrees", "git cannot add a worktree here\n");
    let built = r.report("c1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(built.code, 0, "{}", built.out);
    let blocked = r.gdd_env(&["gates", "c1"], &[("GIT_ALLOW_PROTOCOL", "")]);
    assert_eq!(blocked.facts["reason"], "missing", "{}", blocked.out);
    assert!(blocked.has("git worktree add") && blocked.has("git clone"));
    assert_eq!(r.log_lines("c1").last().unwrap()["step"], "build");
    let g = r.gdd(&["gates", "c1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    let step = r.log_lines("c1").pop().unwrap();
    assert_eq!(step["where"], "a fresh clone");
    assert_eq!(step["start"], seal);
    assert_eq!(step["head"], head);
    assert_eq!(step["install"]["exit"], 0);
    assert_eq!(step["gates"][0]["gate"], "seal");
    assert_eq!(step["gates"][1]["gate"], "tests");
    assert!(!r.path("ready").exists());
}

#[test]
fn gates_in_ci_take_the_seal_its_remote_holds() {
    let r = Repo::new();
    let id = "c1";
    let seal = yellow_sealed(&r, id);
    r.commit_on(
        &format!("work/{id}"),
        Some(&seal),
        &[("src/core/app.txt", "ok, built\n")],
        "Build",
    );
    assert_eq!(
        r.report(id, "build", &report_block("gdd-build", "done"), &[])
            .code,
        0
    );
    // As a CI checkout has it: no local gdd-seal/<id>, only the platform's.
    r.git(&[
        "update-ref",
        &format!("refs/remotes/origin/gdd-seal/{id}"),
        &seal,
    ]);
    r.git(&["branch", "-D", &format!("gdd-seal/{id}")]);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.code, 0, "{}", g.out);
    assert_eq!(g.facts["start"], seal.as_str());
    // A remote's seal that moved where the log doesn't say is refused like a local one.
    let other = r.commit_on(
        "elsewhere",
        Some(&seal),
        &[(&format!("tests/{id}.sh"), "true\n")],
        "Loosen",
    );
    r.git(&[
        "update-ref",
        &format!("refs/remotes/origin/gdd-seal/{id}"),
        &other,
    ]);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.facts["refused"], "seal-moved", "{}", g.out);
    assert!(g.has(&format!("origin/gdd-seal/{id} is at")), "{}", g.out);
    // No seal anywhere: the log alone is never enough.
    r.git(&[
        "update-ref",
        "-d",
        &format!("refs/remotes/origin/gdd-seal/{id}"),
    ]);
    let g = r.gdd(&["gates", id]);
    assert_eq!(g.facts["refused"], "seal-missing", "{}", g.out);
}

#[test]
fn a_dropped_change_has_a_command_of_its_own() {
    let r = Repo::new();
    assert_eq!(
        r.gdd(&["brief", "d1", "--paths", "src/ui/page.txt"]).code,
        0
    );
    let wrong = r.gdd(&["brief", "d1", "--paths", "src/ui/page.txt", "--stop", "no"]);
    assert_eq!(wrong.code, 2, "{}", wrong.out);
    let s = r.gdd(&["brief", "d1", "--stop", "the person dropped it"]);
    assert_eq!(s.code, 0, "{}", s.out);
    let last = r.log_lines("d1").pop().unwrap();
    assert_eq!(last["step"], "brief");
    assert_eq!(last["report"]["result"], "stopped");
    assert_eq!(last["stop"]["reason"], "the person dropped it");
    assert!(last.get("color").is_none(), "it moves no color");
    let n = r.gdd(&["next", "d1"]);
    assert_eq!(n.facts["state"]["next"]["blocked"], "cannot", "{}", n.out);
    assert!(
        n.has("the brief stopped: the person dropped it"),
        "{}",
        n.out
    );
    // Its words stay out of the journal.
    assert!(!r.read("gdd/log/d1.engine.jsonl").contains("dropped it"));
    let v = r.gdd(&["verify", "d1"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

// ----- 3. the runs folder is private -----

/// Run the layer with its own temporary folder, and no GDD_RUNS_DIR unless given.
fn gdd_in_tmp(root: &Path, tmp: &Path, args: &[&str], runs: Option<&Path>) -> (i32, String) {
    let mut c = Command::new(BIN);
    c.arg("--root")
        .arg(root)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .env("TMPDIR", tmp)
        .env_remove("GDD_RUNS_DIR")
        .env_remove("GDD_NOW")
        .env_remove("GDD_MAIN")
        .env_remove("CI");
    if let Some(d) = runs {
        c.env("GDD_RUNS_DIR", d);
    }
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string(),
    )
}

fn files_under(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    if let Ok(d) = std::fs::read_dir(dir) {
        for e in d.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_under(&p));
            } else {
                out.push(p.display().to_string());
            }
        }
    }
    out
}

#[cfg(unix)]
#[test]
fn the_runs_folder_is_private_and_a_planted_link_is_never_followed() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let r = Repo::new();
    let base = r.git(&["rev-parse", "main"]);
    for id in ["p1", "p2"] {
        assert_eq!(r.gdd(&["brief", id, "--paths", "src/ui/page.txt"]).code, 0);
        r.commit_on(
            &format!("work/{id}"),
            Some(&base),
            &[("src/ui/page.txt", "p\n")],
            "Page",
        );
        r.report(id, "build", &report_block("gdd-build", "done"), &[]);
    }
    // Someone else's temporary folder: the usual names of the runs folder are links to theirs.
    let tmp = tempfile::tempdir().unwrap();
    let victim = tempfile::tempdir().unwrap();
    let uid = std::fs::metadata(&r.root).unwrap().uid();
    for name in ["gdd-runs".to_string(), format!("gdd-runs-{uid}")] {
        std::os::unix::fs::symlink(victim.path(), tmp.path().join(name)).unwrap();
    }
    let (code, out) = gdd_in_tmp(&r.root, tmp.path(), &["gates", "p1"], None);
    assert_eq!(code, 0, "{out}");
    assert!(
        files_under(victim.path()).is_empty(),
        "nothing went through the link: {out}"
    );
    assert!(out.contains("is a link"), "{out}");
    // Where the outputs went: a folder of this user's only, with files of this user's only.
    let at = out
        .lines()
        .find_map(|l| l.split("outputs in ").nth(1))
        .unwrap()
        .trim()
        .to_string();
    let m = std::fs::metadata(&at).unwrap();
    assert_eq!(m.uid(), uid);
    assert_eq!(m.permissions().mode() & 0o777, 0o700, "{at}");
    let outputs = files_under(Path::new(&at));
    assert!(!outputs.is_empty());
    for f in outputs {
        assert_eq!(
            std::fs::metadata(&f).unwrap().permissions().mode() & 0o077,
            0,
            "{f}"
        );
    }
    // GDD_RUNS_DIR gets the same checks: a folder others can write is never used.
    let open = tempfile::tempdir().unwrap();
    std::fs::set_permissions(open.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
    let (code, out) = gdd_in_tmp(&r.root, tmp.path(), &["gates", "p2"], Some(open.path()));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("others can write"), "{out}");
    assert!(files_under(open.path()).is_empty(), "{out}");
}

// ----- 4. the bookkeeping exemption covers only the layer's bookkeeping -----

#[test]
fn what_a_builder_puts_under_gdd_log_is_judged_like_any_other_file() {
    let r = tracked_logs_repo();
    let judged = green_ready(&r, "b1");
    let copy = r.read("gdd/log/b1.jsonl");
    for (path, text) in [
        ("gdd/log/payload.sh", "echo unjudged\n"),
        ("gdd/log/sub/b1.jsonl", "{}\n"),
        ("gdd/log/b1.jsonl", "{\"forged\":true}\n"),
        ("gdd/log/b1.jsonl", &format!("{copy}{{\"forged\":true}}\n")),
    ] {
        r.git(&["branch", "-f", "work/b1", &judged]);
        r.commit_on("work/b1", None, &[(path, text)], "After the review");
        let n = r.gdd(&["next", "b1"]);
        assert_eq!(
            n.facts["state"]["next"]["step"], "gates",
            "{path}: {}",
            n.out
        );
        let s = r.gdd(&["ship", "b1", "--merge"]);
        assert_eq!(s.facts["refused"], "out-of-order", "{path}: {}", s.out);
    }
    assert!(
        !git_ok(&r.root, &["cat-file", "-e", "main:gdd/log/payload.sh"]),
        "nothing a builder put under gdd/log reached main"
    );
    assert!(shipped(&r, "b1").is_empty());
    // The layer's own bookkeeping still stands for what was judged, after the copy moves on.
    r.git(&["branch", "-f", "work/b1", &judged]);
    let bk = r.gdd(&["ship", "b1", "--bookkeeping"]);
    assert_eq!(bk.code, 0, "{}", bk.out);
    let add = r.gdd(&[
        "backlog",
        "add",
        "b1-later",
        "--what",
        "Something for later",
        "--color",
        "green",
    ]);
    assert_eq!(add.code, 0, "{}", add.out);
    let n = r.gdd(&["next", "b1"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ship", "{}", n.out);
    let m = r.gdd(&["ship", "b1", "--merge"]);
    assert_eq!(m.code, 0, "{}", m.out);
    assert_eq!(r.git(&["status", "--porcelain"]), "", "{}", m.out);
    let v = r.gdd(&["verify", "--all"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

// ----- 5. what --done finds in the main branch is what was judged -----

/// Merge a branch into main the way a platform does, while the copy's untracked logs, which the
/// branch's bookkeeping also holds, are set aside and then put back.
fn merge_as_the_platform(r: &Repo, branch: &str) {
    let aside = r
        .dir
        .path()
        .join(format!("aside-{}", branch.replace('/', "-")));
    std::fs::rename(r.path("gdd/log"), &aside).unwrap();
    r.git(&["merge", "-q", "--no-ff", "--no-edit", branch]);
    for e in std::fs::read_dir(&aside).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), r.path("gdd/log").join(e.file_name())).unwrap();
    }
}

#[test]
fn the_revert_of_a_squash_is_the_change_undone() {
    let r = Repo::new();
    green_ready(&r, "h3");
    r.write("src/ui/page.txt", "a better page\n");
    let squash = r.commit("Squash h3");
    assert_eq!(r.gdd(&["ship", "h3", "--done", "main"]).code, 0);
    let undone = |r: &Repo| r.gdd(&["metrics", "h3"]).out.replace(": ", ":");
    assert!(undone(&r).contains("\"undone\":false"), "{}", undone(&r));
    // The log names the judged head, and the revert names the squash that holds its content.
    r.git(&["revert", "--no-edit", &squash]);
    let revert = r.git(&["rev-parse", "HEAD"]);
    assert!(
        undone(&r).contains(&format!("\"undone\":\"{revert}\"")),
        "{}",
        undone(&r)
    );
}

#[test]
fn a_squash_that_brings_more_than_was_judged_is_recorded() {
    let r = Repo::new();
    green_ready(&r, "q1");
    // The squash holds the judged page, and a change to the core that nobody judged.
    r.write("src/ui/page.txt", "a better page\n");
    r.write("src/core/app.txt", "ok, and something nobody judged\n");
    r.commit("Squash q1");
    let s = r.gdd(&["ship", "q1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(s.has("src/core/app.txt"), "{}", s.out);
    assert!(shipped(&r, "q1")[0]["judgment"]["warnings"].is_array());
}

#[test]
fn a_ship_line_nobody_wrote_through_the_layer_does_not_verify() {
    let r = Repo::new();
    green_ready(&r, "q9");
    r.write("src/ui/page.txt", "a better page\n");
    r.commit("Squash q9");
    assert_eq!(r.gdd(&["ship", "q9", "--done", "main"]).code, 0);
    assert_eq!(r.gdd(&["verify", "q9"]).facts["errors"], 0);
    // The same line with another time is a line the layer's journal never saw written.
    let ts = shipped(&r, "q9")[0]["ts"].as_str().unwrap().to_string();
    let log = "gdd/log/q9.jsonl";
    r.write_as_it_is(log, &r.read(log).replace(&ts, "2026-01-01T00:00:00Z"));
    let v = r.gdd(&["verify", "q9"]);
    assert!(v.facts["errors"].as_u64().unwrap() > 0, "{}", v.out);
}

#[test]
fn a_squash_among_other_peoples_commits_still_ships() {
    let r = Repo::new();
    let judged = green_ready(&r, "q2");
    r.write("src/pay/pay.txt", "pay, by someone else\n");
    r.commit("Someone else's change");
    r.write("src/ui/page.txt", "a better page\n");
    let squash = r.commit("Squash q2");
    r.write("src/core/other.txt", "later\n");
    r.commit("Someone else's, later");
    let s = r.gdd(&["ship", "q2", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(s.has("matched by content"), "{}", s.out);
    let ship = &shipped(&r, "q2")[0];
    assert_eq!(ship["in"], squash.as_str(), "where it landed");
    assert_eq!(ship["head"], judged.as_str());
    let v = r.gdd(&["verify", "q2"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

#[test]
fn a_squash_while_the_branch_holds_more_is_refused() {
    let r = Repo::new();
    let judged = green_ready(&r, "q3");
    r.commit_on(
        "work/q3",
        None,
        &[("src/core/app.txt", "ok, and more\n")],
        "After the review",
    );
    r.write("src/ui/page.txt", "a better page\n");
    r.commit("Squash q3");
    let s = r.gdd(&["ship", "q3", "--done", "main", "--head", &judged]);
    assert_eq!(s.facts["refused"], "not-merged", "{}", s.out);
    assert!(shipped(&r, "q3").is_empty());
}

#[test]
fn a_merged_branch_that_held_more_is_recorded_even_after_it_is_deleted() {
    let r = tracked_logs_repo();
    green_ready(&r, "m1");
    let head = r.commit_on(
        "work/m1",
        None,
        &[("src/ui/page.txt", "a page nobody judged\n")],
        "After the review",
    );
    r.git(&["merge", "-q", "--no-ff", "--no-edit", "work/m1"]);
    r.git(&["branch", "-D", "work/m1"]);
    // With no branch left, the judged commit is in main, and so is what came on top of it.
    let s = r.gdd(&["ship", "m1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert_eq!(shipped(&r, "m1")[0]["head"], head);
    assert!(s.has("differs from the commit whose gates passed"), "{}", s.out);
    // The bookkeeping receipt survives deletion of the platform's merged branch.
    let r = tracked_logs_repo();
    green_ready(&r, "m2");
    let bk = r.gdd(&["ship", "m2", "--bookkeeping"]);
    assert_eq!(bk.code, 0, "{}", bk.out);
    merge_as_the_platform(&r, "work/m2");
    r.git(&["branch", "-D", "work/m2"]);
    let s = r.gdd(&["ship", "m2", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert_eq!(shipped(&r, "m2")[0]["head"], bk.facts["commit"]);
    let v = r.gdd(&["verify", "m2"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

#[test]
fn a_fast_forward_is_bounded_by_what_comes_after_it() {
    let r = Repo::new();
    green_ready(&r, "f1");
    r.commit_on(
        "work/f1",
        None,
        &[("src/ui/page.txt", "a page nobody judged\n")],
        "After the review",
    );
    r.git(&["merge", "-q", "--ff-only", "work/f1"]);
    r.git(&["branch", "-D", "work/f1"]);
    let s = r.gdd(&["ship", "f1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    let record = &shipped(&r, "f1")[0];
    assert_eq!(record["head"], record["judgment"]["gates"]["head"]);
    // A fast-forward whose branch says where it ended, with someone else's commit after it.
    let judged = green_ready(&r, "f2");
    r.git(&["merge", "-q", "--ff-only", "work/f2"]);
    r.write("src/pay/pay.txt", "someone else\n");
    r.commit("Someone else's change");
    let s = r.gdd(&["ship", "f2", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert_eq!(shipped(&r, "f2")[0]["head"], judged.as_str());
    // After the review the builder merges the main branch into its own, the main branch takes
    // it by a fast-forward, and the branch is deleted: that merge is the change's, unjudged.
    r.write("src/ui/page.txt", "the page again\n");
    r.commit("The page again");
    green_ready(&r, "f3");
    r.write("src/pay/pay.txt", "someone else, again\n");
    r.commit("Someone else's other change");
    let wt = r.dir.path().join("wt-f3");
    let w = wt.to_string_lossy().to_string();
    r.git(&["worktree", "add", "-q", &w, "work/f3"]);
    git(&wt, &["merge", "-q", "--no-edit", "main"]);
    r.git(&["worktree", "remove", "--force", &w]);
    r.git(&["merge", "-q", "--ff-only", "work/f3"]);
    r.git(&["branch", "-D", "work/f3"]);
    let s = r.gdd(&["ship", "f3", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    let record = &shipped(&r, "f3")[0];
    assert_eq!(record["head"], record["judgment"]["gates"]["head"]);
}

// ----- 6. a ref is never taken for an option of git -----

#[test]
fn a_head_or_branch_that_starts_with_a_dash_is_refused() {
    let r = Repo::new();
    assert_eq!(
        r.gdd(&["brief", "d2", "--paths", "src/ui/page.txt"]).code,
        0
    );
    for args in [
        ["next", "d2", "--head=-x"],
        ["next", "d2", "--branch=--output=pwned"],
        ["limits", "d2", "--head=--all"],
        ["gates", "d2", "--branch=-b"],
    ] {
        let o = r.gdd(&args);
        assert_eq!(o.code, 2, "{args:?}: {}", o.out);
        assert_eq!(o.facts["reason"], "usage", "{args:?}: {}", o.out);
    }
    assert!(!r.path("pwned").exists());
}

// ----- 7. what sent a change back, and a spent cap, hold whatever command comes next -----

fn report_at(r: &Repo, id: &str, step: &str, text: &str, now: &str) -> Run {
    let f = r.dir.path().join(format!("report-{id}-{step}-at.txt"));
    std::fs::write(&f, text).unwrap();
    r.gdd_env(
        &["report", id, step, &f.to_string_lossy()],
        &[("GDD_NOW", now)],
    )
}

/// The reviewer sent the change back, and the orchestrator tried everything but what that asks
/// for: another review, the gates again, a void of the line, a fix nobody told the person about.
/// These rules were only in what `gdd next` names, so a step written without asking it went
/// around them: a second review that said pass made a stopped change ready to ship.
#[test]
fn what_the_reviewer_sent_back_is_not_judged_again_or_voided() {
    let r = Repo::new();
    let seal = yellow_sealed(&r, "y7");
    let built = report_block("gdd-build", "done");
    let page = |text: &str, msg: &str| {
        r.commit_on("work/y7", None, &[("src/core/app.txt", text)], msg);
    };
    r.commit_on(
        "work/y7",
        Some(&seal),
        &[("src/core/app.txt", "ok, built\n")],
        "Build",
    );
    assert_eq!(r.report("y7", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y7"]).code, 0);
    let refused = |what: &str, run: &Run, code: &str, way: &str| {
        // A role's report that arrives out of order is kept and pointed at the way on, not refused.
        let said = if run.code == 1 { &run.facts["refused"] } else { &run.facts["blocked"] };
        assert_eq!(said, code, "{what}: {}", run.out);
        assert!(run.has(way), "{what} names no way on: {}", run.out);
    };

    // A fix: no second opinion, and its line stays.
    let fix = r.report(
        "y7",
        "review",
        &review_text(
            "fix",
            "yellow",
            "f1 src/core/app.txt:1 the app says more than ok | @id:y7-1",
        ),
        &[],
    );
    assert_eq!(fix.code, 0, "{}", fix.out);
    let line = r.log_lines("y7").len().to_string();
    let way = "gdd launch y7 build";
    refused(
        "another review",
        &r.gdd(&["launch", "y7", "review"]),
        "out-of-order",
        way,
    );
    refused(
        "a second verdict",
        &r.report("y7", "review", &review_text("pass", "yellow", ""), &[]),
        "out-of-order",
        way,
    );
    refused(
        "a void of the fix",
        &r.gdd(&["correct", "y7", "--line", &line, "--void", "--who", "P", "--why", "it was wrong"]),
        "never-voided",
        way,
    );
    page("ok, built better\n", "The fix round");
    assert_eq!(r.report("y7", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y7"]).code, 0);

    // A stop: the same, and the person is told before anyone builds again.
    let stop = r.report("y7", "review", &review_text("stop", "yellow", ""), &[]);
    assert_eq!(stop.code, 0, "{}", stop.out);
    let lines = r.log_lines("y7").len();
    let way = "gdd ask y7 --of stop";
    refused(
        "another review",
        &r.gdd(&["launch", "y7", "review"]),
        "out-of-order",
        way,
    );
    refused(
        "a second verdict",
        &r.report("y7", "review", &review_text("pass", "yellow", ""), &[]),
        "out-of-order",
        way,
    );
    refused(
        "a void of the stop",
        &r.gdd(&[
            "correct",
            "y7",
            "--line",
            &lines.to_string(),
            "--void",
            "--who", "P", "--why",
            "the reviewer was wrong",
        ]),
        "never-voided",
        way,
    );
    // Commits on the branch change nothing: the stop isn't forgotten for the gates of a new head.
    page("ok, built again\n", "A fix nobody told the person about");
    let n = r.gdd(&["next", "y7"]);
    assert_eq!(
        n.facts["state"]["next"]["blocked"], "review-stop",
        "{}",
        n.out
    );
    refused("the gates", &r.gdd(&["gates", "y7"]), "out-of-order", way);
    refused(
        "a build",
        &r.report("y7", "build", &built, &[]),
        "out-of-order",
        way,
    );
    // New checks or a new brief would take the stop out of the state: they wait for the person too.
    refused(
        "new checks",
        &r.gdd(&["launch", "y7", "checks"]),
        "out-of-order",
        way,
    );
    refused(
        "checks reported",
        &r.report("y7", "checks", &sealed_case("y7"), &[]),
        "out-of-order",
        way,
    );
    refused(
        "a new brief",
        &r.gdd(&[
            "brief",
            "y7",
            "gdd/briefs/y7.md",
            "features/y7.feature",
            "--paths",
            "src/core/app.txt",
        ]),
        "out-of-order",
        way,
    );
    assert_eq!(r.log_lines("y7").len(), lines, "nothing was written");

    // What it asks for still works: the person is told and answers, then a fix round and a review.
    assert_eq!(
        r.gdd(&["ask", "y7", "--of", "stop", "It stopped: fix it?"])
            .code,
        0
    );
    let early = r.report("y7", "build", &built, &[]);
    assert_eq!(early.facts["refused"], "needs-person", "{}", early.out);
    assert_eq!(r.gdd(&["answer", "y7", "yes"]).code, 0);
    assert_eq!(r.report("y7", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y7"]).code, 0);
    let pass = r.report("y7", "review", &r.review_pass("y7", "yellow", ""), &["--closed", "f1=fixed"]);
    assert_eq!(pass.code, 0, "{}", pass.out);
    let n = r.gdd(&["next", "y7"]);
    assert_eq!(n.facts["state"]["next"]["step"], "ship", "{}\n{}", pass.out, n.out);
    let v = r.gdd(&["verify", "y7"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

/// A cap stops the next round, launched through the layer or not. What counts is how the caps
/// stood when the round began, at the log's last line, so a build that ended after its time ran
/// out is still written and judged.
#[test]
fn a_round_nobody_launched_is_not_written_past_a_spent_cap() {
    let r = Repo::new();
    let seal = yellow_sealed(&r, "y8");
    let built = report_block("gdd-build", "done");
    r.commit_on(
        "work/y8",
        Some(&seal),
        &[("src/core/app.txt", "bad\n")],
        "Round 1",
    );
    assert_eq!(r.report("y8", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y8"]).code, 1);
    // Its fix round ends long after the change's minutes ran out. It began with room.
    r.commit_on(
        "work/y8",
        None,
        &[("src/core/app.txt", "still bad\n")],
        "Round 2",
    );
    let late = report_at(&r, "y8", "build", &built, "2099-01-01T00:00:00Z");
    assert_eq!(late.code, 0, "{}", late.out);
    let g = r.gdd_env(&["gates", "y8"], &[("GDD_NOW", "2099-01-01T00:01:00Z")]);
    assert_eq!(g.code, 1, "it fails, but it was judged: {}", g.out);
    // The next one began with no room: launched or not, it isn't written.
    r.commit_on("work/y8", None, &[("src/core/app.txt", "ok\n")], "Round 3");
    let lines = r.log_lines("y8").len();
    let now = [("GDD_NOW", "2099-01-01T00:02:00Z")];
    let l = r.gdd_env(&["launch", "y8", "build"], &now);
    assert_eq!(l.facts["blocked"], "cap-spent", "{}", l.out);
    let past = report_at(&r, "y8", "build", &built, "2099-01-01T00:02:00Z");
    assert_eq!(past.facts["blocked"], "cap-spent", "{}", past.out);
    assert!(past.has("gdd ask y8 --of"), "{}", past.out);
    assert_eq!(r.log_lines("y8").len(), lines, "nothing was written");
    // With the room only the person gives, it is.
    let w = r.gdd_env(
        &[
            "waiver",
            "y8",
            "--who",
            "Person",
            "--gate",
            "minutes_per_change",
            "--why",
            "one more try",
            "--backlog",
            "y8-minutes",
            "--limit",
            "minutes_per_change",
            "--to",
            "99999999",
        ],
        &now,
    );
    assert_eq!(w.code, 0, "{}", w.out);
    let given = report_at(&r, "y8", "build", &built, "2099-01-01T00:03:00Z");
    assert_eq!(given.code, 0, "{}", given.out);
}

/// Voiding a round doesn't give it back. A voided line decides nothing, but what it used was used:
/// before this, voiding the failed gates and the second build brought the counter back to zero.
#[test]
fn a_voided_round_is_still_a_round() {
    let one = BLUEPRINT.replace(
        "      rounds_per_change: 3\n      fix_rounds_per_gate: 2\n      runs_before_review: 2\n  red:",
        "      rounds_per_change: 1\n      fix_rounds_per_gate: 2\n      runs_before_review: 2\n  red:",
    );
    let r = Repo::with(&one);
    let seal = yellow_sealed(&r, "y9");
    let built = report_block("gdd-build", "done");
    r.commit_on(
        "work/y9",
        Some(&seal),
        &[("src/core/app.txt", "bad\n")],
        "Round 1",
    );
    assert_eq!(r.report("y9", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y9"]).code, 1);
    r.commit_on(
        "work/y9",
        None,
        &[("src/core/app.txt", "still bad\n")],
        "Round 2",
    );
    assert_eq!(r.report("y9", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y9"]).code, 1);
    assert_eq!(
        r.gdd(&["launch", "y9", "build"]).facts["blocked"],
        "cap-spent"
    );
    // The failed gates and the second build, voided: lines a correction may take out.
    let mut builds = 0;
    for (n, e) in r.log_lines("y9").iter().enumerate() {
        builds += usize::from(e["step"] == "build");
        if e["step"] == "gates" || e["step"] == "build" && builds > 1 {
            let line = (n + 1).to_string();
            let c = r.gdd(&["correct", "y9", "--line", &line, "--void", "--who", "P", "--why", "noise"]);
            assert_eq!(c.code, 0, "{}", c.out);
        }
    }
    let lim = r.gdd(&["limits", "y9"]);
    assert!(lim.has("rounds 1 of 1, no room left"), "{}", lim.out);
    // The first build waits for its gates again; after them, there is still no room.
    assert_eq!(r.gdd(&["gates", "y9"]).code, 1);
    let l = r.gdd(&["launch", "y9", "build"]);
    assert_eq!(l.facts["blocked"], "cap-spent", "{}", l.out);
    r.commit_on("work/y9", None, &[("src/core/app.txt", "ok\n")], "Round 3");
    let past = r.report("y9", "build", &built, &[]);
    assert_eq!(past.facts["blocked"], "cap-spent", "{}", past.out);
    // And whoever reads the log is told which lines that judged the change were voided.
    let v = r.gdd(&["verify", "y9"]);
    let voids = v.facts["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["code"] == "void" && f["level"] == "warning")
        .count();
    assert_eq!(
        (v.facts["errors"].as_i64(), voids),
        (Some(0), 2),
        "{}",
        v.out
    );
}

/// Gates that failed are answered by a round, and a round has a build step. A fix committed with
/// none, and the gates again, was a round the cap on rounds never counted.
#[test]
fn gates_that_failed_dont_run_again_on_a_fix_nobody_reported() {
    let r = Repo::new();
    let seal = yellow_sealed(&r, "y6");
    let built = report_block("gdd-build", "done");
    r.commit_on(
        "work/y6",
        Some(&seal),
        &[("src/core/app.txt", "bad\n")],
        "Round 1",
    );
    assert_eq!(r.report("y6", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y6"]).code, 1);
    // On the same commit they may run again: a check can fail for reasons of its own.
    let again = r.gdd(&["gates", "y6"]);
    assert!(again.facts["refused"].is_null(), "{}", again.out);
    // A fix lands on the branch, and nobody reports the round.
    r.commit_on("work/y6", None, &[("src/core/app.txt", "ok\n")], "A fix");
    let n = r.gdd(&["next", "y6"]);
    let command = n.facts["state"]["next"]["command"].as_str().unwrap_or("");
    assert!(command.starts_with("gdd report y6 build"), "{}", n.out);
    let lines = r.log_lines("y6").len();
    let g = r.gdd(&["gates", "y6"]);
    assert_eq!(g.facts["refused"], "out-of-order", "{}", g.out);
    assert!(g.has("gdd report y6 build"), "{}", g.out);
    assert_eq!(r.log_lines("y6").len(), lines, "nothing was written");
    // Reported, it is a round, and its gates run.
    assert_eq!(r.report("y6", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y6"]).code, 0);
    let lim = r.gdd(&["limits", "y6"]);
    assert!(lim.has("rounds 1 of 3"), "{}", lim.out);

    // A branch that only took the main branch in, through its seal, has no round to report.
    let seal = yellow_sealed(&r, "y5");
    r.commit_on(
        "work/y5",
        Some(&seal),
        &[("src/core/app.txt", "bad\n")],
        "Round 1",
    );
    assert_eq!(r.report("y5", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y5"]).code, 1);
    r.write("src/ui/page.txt", "another page\n");
    r.commit("Something else shipped");
    assert_eq!(r.gdd(&["seal", "y5", "--merge-main"]).code, 0);
    let tree = r.git(&["merge-tree", "--write-tree", "work/y5", "gdd-seal/y5"]);
    let merge = r.git(&[
        "commit-tree",
        &tree,
        "-p",
        "work/y5",
        "-p",
        "gdd-seal/y5",
        "-m",
        "Take the seal in",
    ]);
    r.git(&["branch", "-f", "work/y5", &merge]);
    let g = r.gdd(&["gates", "y5"]);
    assert!(g.facts["refused"].is_null(), "{}", g.out);
    assert_eq!(g.code, 1, "judged, and it still fails: {}", g.out);
    let v = r.gdd(&["verify", "--all"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
}

/// A zone's gates file that isn't there is no way to drop the zone's own checks: the gates ran
/// without them and never said so. Once the file reaches the change's start, they run.
#[test]
fn a_zone_whose_gates_file_is_missing_is_never_left_out_without_a_word() {
    let bp = BLUEPRINT
        .replace(
            "  - id: core\n    color: yellow\n",
            "  - id: core\n    color: yellow\n    gates: gdd/gates/core.feature\n",
        )
        .replace(
            "  - id: review\n",
            "  - id: zone-only\n    type: machine\n    command: sh -c 'echo the zone check ran; exit 1'\n    runs: each round\n  - id: review\n",
        );
    assert_ne!(bp, BLUEPRINT, "the blueprint of the tests changed shape");
    let r = Repo::with(&bp);
    let seal = yellow_sealed(&r, "y1");
    r.commit_on(
        "work/y1",
        Some(&seal),
        &[("src/core/app.txt", "built\n")],
        "Build",
    );
    let b = r.report("y1", "build", &report_block("gdd-build", "done"), &[]);
    assert_eq!(b.code, 0, "{}", b.out);
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(g.facts["refused"], "bad-blueprint", "{}", g.out);
    assert!(
        g.has("core") && g.has("gdd/gates/core.feature"),
        "{}",
        g.out
    );
    assert!(!g.has("--merge-main"), "the file is nowhere: {}", g.out);
    assert!(
        r.log_lines("y1").iter().all(|e| e["step"] != "gates"),
        "no gates step was written"
    );

    // The file lands on the main branch after the change started: it reaches the seal.
    r.write(
        "gdd/gates/core.feature",
        "@check:zone-only\nFeature: Core\n",
    );
    r.commit("The core's own gate");
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(g.facts["refused"], "bad-blueprint", "{}", g.out);
    assert!(g.has("gdd seal y1 --merge-main"), "{}", g.out);
    let m = r.gdd(&["seal", "y1", "--merge-main"]);
    assert_eq!(m.code, 0, "{}", m.out);
    let tree = r.git(&["merge-tree", "--write-tree", "work/y1", "gdd-seal/y1"]);
    let merge = r.git(&[
        "commit-tree",
        &tree,
        "-p",
        "work/y1",
        "-p",
        "gdd-seal/y1",
        "-m",
        "Take the seal in",
    ]);
    r.git(&["branch", "-f", "work/y1", &merge]);
    let g = r.gdd(&["gates", "y1"]);
    assert!(g.facts["refused"].is_null(), "{}", g.out);
    assert_eq!(g.code, 1, "the zone's own check ran and failed: {}", g.out);
    let failed: Vec<&str> = g.facts["gates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["result"] == "fail")
        .map(|c| c["gate"].as_str().unwrap())
        .collect();
    assert!(failed.contains(&"zone-only"), "{}", g.out);
}

/// A change with no seal takes the main branch in on its own branch, and then its zone's checks run.
#[test]
fn a_change_with_no_seal_is_told_to_take_the_main_branch_in() {
    let bp = BLUEPRINT.replace(
        "  - id: ui\n    color: green\n",
        "  - id: ui\n    color: green\n    gates: gdd/gates/ui.feature\n",
    );
    let r = Repo::with(&bp);
    let base = r.git(&["rev-parse", "main"]);
    assert_eq!(
        r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code,
        0
    );
    r.commit_on(
        "work/g1",
        Some(&base),
        &[("src/ui/page.txt", "a new page\n")],
        "Build",
    );
    r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    r.write("gdd/gates/ui.feature", "Feature: UI\n");
    r.commit("The UI's own gate");
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "bad-blueprint", "{}", g.out);
    assert!(g.has("merge main into the change's branch"), "{}", g.out);
    assert!(!g.has("gdd seal"), "{}", g.out);
    let tree = r.git(&["merge-tree", "--write-tree", "work/g1", "main"]);
    let merge = r.git(&[
        "commit-tree",
        &tree,
        "-p",
        "work/g1",
        "-p",
        "main",
        "-m",
        "Take main in",
    ]);
    r.git(&["branch", "-f", "work/g1", &merge]);
    let g = r.gdd(&["gates", "g1"]);
    assert!(g.facts["refused"].is_null(), "{}", g.out);
}

/// A slip of the pen in the blueprint is no way to drop a check: one whose `runs` was neither
/// tier was planned, never run and never named, and the gates passed without it.
#[test]
fn a_check_whose_tier_is_misspelled_is_never_left_out_without_a_word() {
    let slip = BLUEPRINT.replace(
        "    command: sh tests/run.sh\n    runs: each round\n",
        "    command: sh tests/run.sh\n    runs: each-round\n",
    );
    assert_ne!(slip, BLUEPRINT, "the blueprint of the tests changed shape");
    let r = Repo::with(&slip);
    let base = r.git(&["rev-parse", "main"]);
    assert_eq!(
        r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code,
        0
    );
    // A build the tests would reject: with the check left out, the gates passed.
    r.commit_on(
        "work/g1",
        Some(&base),
        &[
            ("src/ui/page.txt", "a page\n"),
            ("src/core/app.txt", "broken\n"),
        ],
        "Build",
    );
    r.report("g1", "build", &report_block("gdd-build", "done"), &[]);
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "bad-blueprint", "{}", g.out);
    assert!(g.has("tests") && g.has("each-round"), "{}", g.out);
    assert!(
        r.log_lines("g1").iter().all(|e| e["step"] != "gates"),
        "no gates step was written"
    );
}

// ----- 8. what judges every change reaches the main branch only with the person's approval -----

/// The blueprint with the tests' command taken out: what an agent in a hurry would write.
fn weaker_blueprint() -> String {
    let weaker = BLUEPRINT.replace("    command: sh tests/run.sh\n", "    command: 'true'\n");
    assert_ne!(weaker, BLUEPRINT, "the blueprint of the tests changed shape");
    weaker
}

#[test]
fn a_seal_never_carries_a_change_to_what_judges_every_change() {
    let r = Repo::new();
    r.write("gdd/briefs/y1.md", "---\ncontract: gdd/1\nid: y1\nversion: 1\n---\n\n# Ok\n");
    r.write("features/y1.feature", &ok_feature("y1"));
    let brief = ["gdd/briefs/y1.md", "features/y1.feature"];
    // The orchestrator's door: an edited blueprint named among the files to seal.
    r.write("gdd/blueprint.md", &weaker_blueprint());
    for judge in ["gdd/blueprint.md", "gdd/gates/core.feature", "gdd/limits.sh", "AGENTS.md", ".claude/settings.json"] {
        if !r.path(judge).is_file() {
            r.write(judge, "anything\n");
        }
        let s = r.gdd(&[&["seal", "y1"][..], &brief, &[judge]].concat());
        assert_eq!(s.facts["refused"], "needs-approval", "{judge}: {}", s.out);
        assert!(s.has(&format!("{judge} judges every change, and a seal carries none to it")), "{}", s.out);
        assert!(s.has("gdd seal y1 --merge-main"), "{}", s.out);
        assert!(!git_ok(&r.root, &["rev-parse", "--verify", "-q", "gdd-seal/y1"]), "nothing was sealed");
    }
    r.write("gdd/blueprint.md", BLUEPRINT);
    // Whatever its case: on a disk that doesn't tell case apart, `agents.md` is `AGENTS.md`, and
    // sealed as spelled it reached the main branch, where a checkout read it as the protected file.
    for twin in ["agents.md", "GDD/blueprint.md", ".Claude/settings.json", "Gdd/Gates/core.feature", "claude.MD"] {
        let s = r.gdd(&[&["seal", "y1"][..], &brief, &[twin]].concat());
        assert_eq!(s.facts["refused"], "needs-approval", "{twin}: {}", s.out);
        assert!(s.has(&format!("{twin} judges every change")), "{}", s.out);
    }
    // The legitimate path: the brief, its scenarios, a file the person handed over, and the debt
    // baseline, which a change lowers with no approval.
    r.write("docs/prices.csv", "item,price\n");
    r.write("gdd/debt.md", "# Known debt\n\n- one fewer\n");
    r.git(&["add", "gdd/debt.md"]);
    r.git(&["commit", "-qm", "Establish the debt baseline"]);
    let s = r.gdd(&[&["seal", "y1"][..], &brief, &["docs/prices.csv", "gdd/debt.md"]].concat());
    assert_eq!(s.code, 0, "{}", s.out);
    let b = r.gdd(&[&["brief", "y1"][..], &brief, &["--paths", "src/core/app.txt"]].concat());
    assert_eq!(b.code, 0, "{}", b.out);
    let yes = ["approve", "y1", "--of", "brief", "--who", "Person", "--where", "conversation", brief[1]];
    assert_eq!(r.gdd(&yes).code, 0);
    // The checks role's door: it commits on the seal with git, the blueprint with its tests.
    let test = ("tests/y1.sh", "grep -q built src/core/app.txt\n");
    r.commit_on("gdd-seal/y1", None, &[test, ("gdd/blueprint.md", &weaker_blueprint())], "Seal its check");
    let c = r.report("y1", "checks", &sealed_case("y1"), &[]);
    assert_eq!(c.facts["refused"], "needs-approval", "{}", c.out);
    assert!(c.has("gdd-seal/y1 changes gdd/blueprint.md"), "{}", c.out);
    // It says where what the checks need goes instead: a role told only to take a file off came
    // back with the same tools in the same protected folder.
    assert!(c.has("outside gdd/gates/"), "{}", c.out);
    assert!(r.log_lines("y1").iter().all(|e| e["step"] != "checks"), "no checks step was written");
    // Taken off the seal, its checks are sealed as before.
    r.commit_on("gdd-seal/y1", None, &[("gdd/blueprint.md", BLUEPRINT)], "Leave the blueprint as it was");
    let c = r.report("y1", "checks", &sealed_case("y1"), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
    let sealed = r.log_lines("y1").pop().unwrap()["seal"]["checks"].clone();
    assert_eq!(sealed.as_object().unwrap().keys().collect::<Vec<_>>(), vec!["tests/y1.sh"]);
}

#[test]
fn a_blueprint_the_person_approved_reaches_a_seal_from_the_main_branch() {
    let r = Repo::new();
    let seal = yellow_sealed(&r, "y1");
    // Their change to the blueprint lands on the main branch, as the constitution says.
    let slower = BLUEPRINT.replace("seconds_each_round: 120", "seconds_each_round: 240");
    r.write("gdd/blueprint.md", &slower);
    r.commit("The blueprint the person approved");
    r.approve_fixture_plan();
    let m = r.gdd(&["seal", "y1", "--merge-main"]);
    assert_eq!(m.code, 0, "{}", m.out);
    let tip = r.git(&["rev-parse", "gdd-seal/y1"]);
    assert_ne!(tip, seal);
    assert_eq!(r.git(&["show", "gdd-seal/y1:gdd/blueprint.md"]), slower.trim());
    // A check the role corrects after that is sealed with no word about the blueprint.
    r.commit_on("gdd-seal/y1", None, &[("tests/y1.sh", "grep -q 'built' src/core/app.txt\n")], "Correct its check");
    let c = r.report("y1", "checks", &sealed_case("y1"), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
}

#[test]
fn a_setup_log_seals_its_checks_and_never_the_blueprint() {
    let r = Repo::new();
    let check = ("gdd/checks/prices.sh", "grep -rn '[0-9]\\.[0-9]' src/pay && exit 1 || exit 0\n");
    r.commit_on("gdd-seal/gates-pay", Some("main"), &[check, ("gdd/blueprint.md", &weaker_blueprint())], "Set it up");
    let c = r.report("gates-pay", "checks", &sealed_report(&["prices"]), &[]);
    assert_eq!(c.facts["refused"], "needs-approval", "{}", c.out);
    assert!(c.has("gdd-seal/gates-pay changes gdd/blueprint.md"), "{}", c.out);
    r.commit_on("gdd-seal/gates-pay", None, &[("gdd/blueprint.md", BLUEPRINT)], "Leave the blueprint as it was");
    let c = r.report("gates-pay", "checks", &sealed_report(&["prices"]), &[]);
    assert_eq!(c.code, 0, "{}", c.out);
}

#[test]
fn an_edit_of_the_blueprint_nobody_committed_judges_nothing() {
    let r = Repo::new();
    let seal = yellow_sealed(&r, "y1");
    // A build the project's tests reject: the app no longer says ok.
    r.commit_on("work/y1", Some(&seal), &[("src/core/app.txt", "built\n")], "Build");
    assert_eq!(r.report("y1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    // The bypass: the copy's blueprint edited so that they always pass, and committed nowhere.
    r.write("gdd/blueprint.md", &weaker_blueprint());
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(g.facts["refused"], "needs-approval", "{}", g.out);
    assert!(r.log_lines("y1").iter().all(|v| v["step"] != "gates"));
    r.write("gdd/blueprint.md", BLUEPRINT);
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(g.facts["gates"][1]["result"], "fail", "{}", g.out);
    // The legitimate path: the person's change to the blueprint lands on the main branch, the
    // change takes it in through its seal, and its next gates read it.
    let approved = BLUEPRINT.replace("    command: sh tests/run.sh\n", "    command: sh tests/run.sh || sh tests/y1.sh\n");
    r.write("gdd/blueprint.md", &approved);
    r.commit("The blueprint the person approved");
    r.approve_fixture_plan();
    assert_eq!(r.gdd(&["seal", "y1", "--merge-main"]).code, 0);
    r.merge_into("work/y1", &["gdd-seal/y1"]);
    assert_eq!(r.report("y1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    let g = r.gdd(&["gates", "y1"]);
    assert_eq!(g.code, 0, "{}", g.out);
    assert!(!g.has("the copy's differs"), "{}", g.out);
    let ran = r.log_lines("y1").pop().unwrap()["gates"][1].clone();
    assert_eq!(ran["command"], "sh tests/run.sh || sh tests/y1.sh");
}

// ----- 9. past gates that failed, only the seal moves a branch with no round to report -----

#[test]
fn a_branch_that_took_the_seal_in_with_a_fix_reports_its_round() {
    let r = Repo::new();
    let seal = yellow_sealed(&r, "y7");
    let built = report_block("gdd-build", "done");
    r.commit_on("work/y7", Some(&seal), &[("src/core/app.txt", "bad\n")], "Round 1");
    assert_eq!(r.report("y7", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y7"]).code, 1);
    r.write("src/ui/page.txt", "another page\n");
    r.commit("Something else shipped");
    assert_eq!(r.gdd(&["seal", "y7", "--merge-main"]).code, 0);
    // The bypass: the branch takes the seal in, and a fix of the product comes with it.
    r.merge_into("work/y7", &["gdd-seal/y7"]);
    r.commit_on("work/y7", None, &[("src/core/app.txt", "ok\n")], "A fix nobody reports");
    let n = r.gdd(&["next", "y7"]);
    let command = n.facts["state"]["next"]["command"].as_str().unwrap_or("");
    assert!(command.starts_with("gdd report y7 build"), "{}", n.out);
    let lines = r.log_lines("y7").len();
    let g = r.gdd(&["gates", "y7"]);
    assert_eq!(g.facts["refused"], "out-of-order", "{}", g.out);
    assert!(g.has("took the seal in and something else with it"), "{}", g.out);
    assert!(g.has("gdd report y7 build"), "{}", g.out);
    assert_eq!(r.log_lines("y7").len(), lines, "nothing was written");
    // Reported, it is a round, counted as one, and its gates run.
    assert_eq!(r.report("y7", "build", &built, &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "y7"]).code, 0);
    assert!(r.gdd(&["limits", "y7"]).has("rounds 1 of 3"));
}

// ----- 10. a change is judged against where it started, in the branch the repository shows -----

#[test]
fn a_branch_merged_by_hand_before_its_gates_is_never_judged_against_itself() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a page nobody judged\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    // The bypass: the branch goes into the main branch by hand, and only then its gates run.
    // Where its head meets the main branch is now the head itself, and nothing differs.
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it early", "work/g1"]);
    let lines = r.log_lines("g1").len();
    let g = r.gdd(&["gates", "g1"]);
    assert_eq!(g.facts["refused"], "unjudged", "{}", g.out);
    assert!(g.has("is already in main"), "{}", g.out);
    assert!(g.has("gdd ship g1 --done"), "{}", g.out);
    assert_eq!(r.log_lines("g1").len(), lines, "nothing was written");
    // A fast-forward leaves it in the same place.
    let r = Repo::new();
    assert_eq!(r.gdd(&["brief", "g1", "--paths", "src/ui/page.txt"]).code, 0);
    r.commit_on("work/g1", Some("main"), &[("src/ui/page.txt", "a page nobody judged\n")], "Build");
    assert_eq!(r.report("g1", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    r.git(&["merge", "-q", "--ff-only", "work/g1"]);
    assert_eq!(r.gdd(&["gates", "g1"]).facts["refused"], "unjudged");
}

#[test]
fn a_log_says_which_branch_was_taken_for_the_main_one_when_it_is_not_the_one_the_repository_shows() {
    let r = Repo::new();
    let judged = green_ready(&r, "g1");
    // Named as the main branch, the change's own branch holds what was judged: nothing merged.
    let own = [("GDD_MAIN", "work/g1")];
    let s = r.gdd_env(&["ship", "g1", "--done", "its own branch"], &own);
    assert_eq!(s.code, 0, "{}", s.out);
    let ship = shipped(&r, "g1").pop().unwrap();
    assert_eq!((ship["main"].as_str(), ship["head"].as_str()), (Some("work/g1"), Some(judged.as_str())));
    // Whoever verifies where the main branch is the repository's own is told, and the ship isn't there.
    let v = r.gdd(&["verify", "g1"]);
    let codes: Vec<&str> = v.facts["findings"].as_array().unwrap().iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&"main") && codes.contains(&"not-merged"), "{}", v.out);
    assert!(v.has("was written with work/g1 taken for the main branch, and here it is main"), "{}", v.out);
    // Naming the branch the repository shows changes nothing, and writes nothing more.
    let r = Repo::new();
    green_ready(&r, "g1");
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    assert_eq!(r.gdd_env(&["ship", "g1", "--done", "main"], &[("GDD_MAIN", "main")]).code, 0);
    assert!(shipped(&r, "g1").pop().unwrap().get("main").is_none());
    assert_eq!(r.gdd(&["verify", "g1"]).facts["errors"], 0);
}

// ----- 11. what a merge already made is recorded as it went in -----

#[test]
fn a_change_merged_behind_the_main_branch_ships_saying_so() {
    let r = Repo::new();
    green_ready(&r, "g1");
    // The main branch moved on, and the change never took it in: a local merge is refused.
    r.write("src/core/app.txt", "ok, by someone else\n");
    r.commit("Someone else's change");
    assert_eq!(r.gdd(&["ship", "g1", "--merge"]).facts["refused"], "behind-main");
    // A platform merged it all the same: the merge is made, and refusing would leave it nowhere.
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    let s = r.gdd(&["ship", "g1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(s.has("it shipped behind main, which had changed src/core/app.txt"), "{}", s.out);
    let ship = shipped(&r, "g1").pop().unwrap();
    assert_eq!(ship["behind"], serde_json::json!(["src/core/app.txt"]));
    // It stays in sight wherever the change is looked at.
    let n = r.gdd(&["next", "g1"]);
    assert!(n.has("behind the main branch, which had changed src/core/app.txt"), "{}", n.out);
    let v = r.gdd(&["verify", "g1"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    let behind: Vec<&Value> = v.facts["findings"].as_array().unwrap().iter().filter(|f| f["code"] == "behind-main").collect();
    assert_eq!(behind.len(), 1, "{}", v.out);
    assert!(v.has("it shipped behind the main branch, which had changed src/core/app.txt"), "{}", v.out);
    // One merged on the main branch it was judged with says nothing of the kind.
    let r = Repo::new();
    green_ready(&r, "g1");
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "work/g1"]);
    let s = r.gdd(&["ship", "g1", "--done", "main"]);
    assert_eq!(s.code, 0, "{}", s.out);
    assert!(shipped(&r, "g1").pop().unwrap().get("behind").is_none() && !s.has("behind"), "{}", s.out);
    assert_eq!(r.gdd(&["verify", "g1"]).facts["warnings"], 0);
}

#[test]
fn a_squashed_change_whose_branch_is_gone_still_verifies() {
    let r = Repo::new();
    let judged = green_ready(&r, "q5");
    r.write("src/ui/page.txt", "a better page\n");
    let squash = r.commit("Squash q5");
    assert_eq!(r.gdd(&["ship", "q5", "--done", "main"]).code, 0);
    assert_eq!(r.gdd(&["verify", "q5"]).facts["errors"], 0);
    // The platform deletes the branch, and git forgets the commits only it held.
    r.git(&["branch", "-q", "-D", "work/q5"]);
    r.git(&["reflog", "expire", "--expire=now", "--all"]);
    r.git(&["gc", "-q", "--prune=now"]);
    assert!(!git_ok(&r.root, &["cat-file", "-e", &format!("{judged}^{{commit}}")]), "the judged commit is gone");
    let v = r.gdd(&["verify", "q5"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    // Where it landed has to be in the main branch all the same.
    let ship = shipped(&r, "q5").pop().unwrap();
    assert_eq!(ship["in"], squash.as_str());
    r.git(&["branch", "elsewhere", "HEAD~1"]);
    let v = r.gdd_env(&["verify", "q5"], &[("GDD_MAIN", "elsewhere")]);
    assert_eq!(v.code, 1, "{}", v.out);
    assert!(v.has("(not-merged)"), "{}", v.out);
}

#[cfg(unix)]
fn assert_unsafe_write(run: &Run, path: &str) {
    assert_eq!(run.code, 1, "{}", run.out);
    assert_eq!(run.facts["refused"], "unsafe-path", "{}", run.out);
    assert!(run.facts["why"].as_str().unwrap().contains(path), "{}", run.out);
    assert!(run.facts["instead"].as_str().unwrap().contains("regular"), "{}", run.out);
}

#[cfg(unix)]
#[test]
fn log_and_journal_writes_refuse_linked_directories_and_files() {
    use std::{fs, os::unix::fs::symlink};
    for linked in ["gdd/log", "gdd/log/blueprint.jsonl", "gdd/log/blueprint.engine.jsonl"] {
        let r = Repo::new();
        r.approve_fixture_plan();
        // An in-project target is still a link. For a file, keep its original contents.
        let at = r.path(linked);
        let target = r.path("moved");
        fs::rename(&at, &target).unwrap();
        symlink(&target, &at).unwrap();
        let log = r.path("gdd/log/blueprint.jsonl");
        let before = fs::read(&log).unwrap();
        let journal = r.path("gdd/log/blueprint.engine.jsonl");
        let receipts = fs::read(&journal).unwrap();
        let run = r.gdd(&["goal", "extra", "Record a goal", "--know", "It worked", "--where", "A pilot"]);
        assert_unsafe_write(&run, linked);
        assert!(fs::read(&log).unwrap() == before, "the log changed through {linked}");
        if linked != "gdd/log/blueprint.jsonl" {
            assert!(fs::read(&journal).unwrap() == receipts, "the journal changed through {linked}");
        }
        if linked == "gdd/log/blueprint.engine.jsonl" {
            assert_unsafe_write(&r.gdd(&["next"]), linked);
            assert_eq!(fs::read(&journal).unwrap(), receipts);
        }
    }
}

#[cfg(unix)]
#[test]
fn usage_refuses_links_in_one_quiet_receipt() {
    use std::{fs, os::unix::fs::symlink};
    for linked in ["gdd", "gdd/log", "gdd/log/blueprint.engine.jsonl"] {
        let r = Repo::new();
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("elsewhere");
        let at = r.path(linked);
        let expected = if at.is_dir() {
            fs::rename(&at, &target).unwrap();
            target.join(if linked == "gdd" { "log/blueprint.engine.jsonl" } else { "blueprint.engine.jsonl" })
        } else {
            // A dangling link must not create its target.
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            target.clone()
        };
        let before = fs::read(&expected).ok();
        symlink(&target, &at).unwrap();
        let run = r.gdd(&["usage", "--environment", "hook", "--session", "sample",
            "--from", "2026-12-06T09:00:00Z", "--to", "2026-12-06T09:01:00Z", "--input", "5"]);
        assert_eq!(run.code, 0, "{} {}", run.out, run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        assert!(run.err.is_empty(), "{}", run.err);
        assert_eq!(run.facts["recorded"], false, "{}", run.out);
        assert!(run.facts["why"].as_str().unwrap().contains(linked), "{}", run.out);
        assert!(run.facts["instead"].as_str().unwrap().contains("regular"), "{}", run.out);
        assert_eq!(fs::read(expected).ok(), before);
    }
}

#[cfg(unix)]
#[test]
fn backlog_and_reports_do_not_write_through_links() {
    use std::{fs, os::unix::fs::symlink};
    let r = Repo::new();
    r.approve_fixture_plan();
    let outside = tempfile::tempdir().unwrap();
    let saved = outside.path().join("backlog.md");
    let backlog = r.path("gdd/backlog.md");
    fs::rename(&backlog, &saved).unwrap();
    let original = fs::read(&saved).unwrap();
    symlink(&saved, &backlog).unwrap();
    let run = r.gdd(&["backlog", "add", "new-item", "--what", "Record a fixture item", "--color", "yellow"]);
    assert_unsafe_write(&run, "gdd/backlog.md");
    assert_eq!(fs::read(&saved).unwrap(), original);
    fs::remove_file(backlog).unwrap();
    r.write("gdd/backlog.md", &String::from_utf8(original).unwrap());

    symlink(outside.path(), r.path("exports")).unwrap();
    let out = r.path("exports/new/tables");
    assert_unsafe_write(&r.gdd(&["metrics", "--out", out.to_str().unwrap()]), "exports");
    assert!(!outside.path().join("new").exists());
    let brief = r.gdd(&["brief", "page", "--nature", "tidy", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let launch = run_gdd(&r.root, &["launch", "page", "build"], &[("GDD_RUNS_DIR", out.to_str().unwrap())]);
    assert_unsafe_write(&launch, "exports");
    assert!(!outside.path().join("new").exists());

    let reports = r.path("reports");
    fs::create_dir(&reports).unwrap();
    let first_table = gdd::metrics::TABLES[0];
    let victim = outside.path().join("table");
    fs::write(&victim, "keep this").unwrap();
    symlink(&victim, reports.join(format!("{first_table}.json"))).unwrap();
    assert_unsafe_write(
        &r.gdd(&["metrics", "--format", "json", "--out", reports.to_str().unwrap()]), first_table,
    );
    assert_eq!(fs::read_to_string(&victim).unwrap(), "keep this");
}

/// Taking the main branch into the seal answers no question: one that waits for the person goes
/// on waiting, and their answer still reaches it.
#[test]
fn merging_main_into_the_seal_leaves_a_question_waiting() {
    let r = Repo::new();
    yellow_sealed(&r, "y7");
    let asked = r.gdd(&["ask", "y7", "--of", "decision", "Keep the old label?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    r.write("src/ui/page.txt", "another page\n");
    r.commit("Something else shipped");
    let merged = r.gdd(&["seal", "y7", "--merge-main"]);
    assert_eq!(merged.code, 0, "{}", merged.out);
    let waiting = r.gdd(&["waiting"]);
    assert!(waiting.has("Keep the old label?"), "{}", waiting.out);
    let answered = r.gdd(&["answer", "y7", "Yes, keep it."]);
    assert_eq!(answered.code, 0, "{}", answered.out);
    let answer = r.log_lines("y7").into_iter().rfind(|e| e["event"] == "answer").unwrap();
    assert_eq!(answer["of"], "decision", "{answer}");
    assert_eq!(r.gdd(&["verify", "y7"]).facts["errors"], 0);
}
