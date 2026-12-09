//! The checks role's proofs: the layer runs a check and records its proof from what the run
//! printed, the role checks its report before it hands it in, and a refusal names every problem
//! of the proofs at once.

mod common;
use common::*;
use serde_json::{Value, json};
use std::path::Path;

/// The red stock change of the fixtures, on a plan whose case gate is `stock`: its checks step is next.
fn red_stock() -> Repo {
    let bp = BLUEPRINT.replace("id: tests", "id: stock").replace("seal, tests", "seal, stock");
    let r = Repo::with(&bp);
    stock_checks_ready(&r, "stock", "red", "src/pay/pay.txt", "");
    r
}

/// A scenario test seen failing on the base, without the product, on the expectation it names.
fn seen_failing(test: &str, scenario: &str, line: u32, failed: &str) -> Value {
    json!({"gate":"stock","check":"rejects","failed":failed,"test":test,"scenario":scenario,
        "example":format!("tests/stock.sh:{line}"),"wrong":"stock stays unchanged","command":"sh tests/stock.sh",
        "exit":1,"tail":format!("{failed}\n1 failed")})
}

fn report_with(r: &Repo, proofs: Value, extra: &[&str]) -> Run {
    let text = report_text("gdd-checks", "sealed", &format!("```json\n{proofs}\n```"));
    r.report("stock", "checks", &text, extra)
}

/// `gdd prove` from the project: the layer runs the check in its own copy of the seal.
fn prove(r: &Repo, args: &[&str]) -> Run {
    let runs = r.runs.path().to_string_lossy().to_string();
    let mut all = vec!["prove", "stock"];
    all.extend_from_slice(args);
    run_gdd(&r.root, &all, &[("GDD_RUNS_DIR", &runs)])
}

/// A patch that makes the product wrong, as git diff writes it.
fn made_wrong(r: &Repo) -> String {
    let patch = r.dir.path().join("made-wrong.patch");
    std::fs::write(&patch, "--- a/src/pay/pay.txt\n+++ b/src/pay/pay.txt\n@@ -1 +1 @@\n-pay\n+no stock taken\n").unwrap();
    patch.to_string_lossy().to_string()
}

fn proofs_in(file: &Path) -> Vec<Value> {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn a_refused_checks_report_names_every_problem_of_its_proofs_at_once() {
    let r = red_stock();
    let before = r.log_lines("stock");
    let mut unexplained = seen_failing("cancelled sale", "cancelled", 4, "expected one left");
    unexplained["wrong"] = json!(" ");
    let no_exit = json!({"gate":"stock","check":"passes","command":"sh tests/stock.sh","tail":"2 passed"});
    let by_folder = json!({"gate":"stock","check":"passes","test":"tests/","command":"sh tests/stock.sh","exit":0,"tail":"2 passed"});
    let proofs = json!([seen_failing("last unit", "last-unit", 2, "expected none left"), unexplained, no_exit, by_folder]);
    let refused = report_with(&r, proofs, &[]);
    assert_eq!(refused.facts["refused"], "bad-proofs", "{}", refused.out);
    for problem in [
        "3 problems",
        "the rejects proof for stock cancelled sale needs the test name and the wrong solution it rejects",
        "the passes proof for stock needs the command's exit code",
        "lists 2 scenarios but only 1 distinct scenario tests have a rejects proof",
    ] {
        assert!(refused.has(problem), "{problem}: {}", refused.out);
    }
    assert_eq!(r.log_lines("stock"), before, "a refused report writes nothing");
}

#[test]
fn on_red_a_rejection_runs_on_the_base_and_the_review_plants_each_fault_in_the_real_build() {
    let r = red_stock();
    let launch = r.gdd(&["launch", "stock", "checks"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default().to_string();
    assert!(prompt.contains("On red the layer takes as a rejecting entry the test's failing run on <base>, without the product"), "{prompt}");
    assert!(!prompt.contains("throwaway version"), "{prompt}");
    // A run on the base that names the expectation it failed on is the proof; no passing run.
    let mut never_started = seen_failing("cancelled sale", "cancelled", 4, "expected one left");
    never_started["tail"] = json!("ModuleNotFoundError: No module named 'stock'");
    let refused = report_with(&r, json!([seen_failing("last unit", "last-unit", 2, "expected none left"), never_started]), &[]);
    assert_eq!(refused.facts["refused"], "missing-proofs", "{}", refused.out);
    assert!(refused.has("the one for stock cancelled sale has none"), "{}", refused.out);
    let found = [
        seen_failing("last unit", "last-unit", 2, "expected none left"),
        seen_failing("cancelled sale", "cancelled", 4, "expected one left"),
    ];
    let checks = report_with(&r, json!(found), &[]);
    assert_eq!(checks.facts["next"], "build", "{}", checks.out);
    let seal = r.git(&["rev-parse", "gdd-seal/stock"]);
    let build = r.commit_on("work/stock", Some(&seal), &[("src/pay/pay.txt", "stock taken\n")], "Take stock");
    assert_eq!(r.report("stock", "build", &report_block("gdd-build", "done"), &[]).code, 0);
    assert_eq!(r.gdd(&["gates", "stock"]).code, 0);
    // The reviewer is told to break the real build for each test, and a pass without it goes back.
    let launch = r.gdd(&["launch", "stock", "review"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default().to_string();
    for words in ["last unit", "cancelled sale", "stock stays unchanged", "--build", "--deviation", "Your list of proofs is"] {
        assert!(prompt.contains(words), "{words}: {prompt}");
    }
    let ran = "```json\n[{\"command\":\"sh tests/run.sh\",\"exit\":0,\"tail\":\"ok\"}]\n```";
    let pass = |extra: &str| launch.with_reviewed(&review_text("pass", "red", ran)).replace("caught: none", &format!("caught: none{extra}"));
    let unproved = r.report("stock", "review", &pass(""), &[]);
    assert_eq!(unproved.facts["refused"], "unbacked-pass", "{}", unproved.out);
    for test in ["last unit", "cancelled sale"] {
        assert!(unproved.has(test), "{test}: {}", unproved.out);
    }
    // One run on the judged build, made wrong outside the sealed checks, proves both.
    let patch = r.dir.path().join("build-wrong.patch");
    std::fs::write(&patch, "--- a/src/pay/pay.txt\n+++ b/src/pay/pay.txt\n@@ -1 +1 @@\n-stock taken\n+stock unchanged\n").unwrap();
    let file = r.dir.path().join("planted.json");
    let to = file.to_string_lossy().to_string();
    let run = "grep -q 'stock taken' src/pay/pay.txt || { echo 'expected none left'; echo 'expected one left'; exit 1; }";
    let first = prove(&r, &["stock", "rejects", "--build", "--to", &to, "--test", "last unit", "--wrong", "stock stays unchanged",
        "--failed", "expected none left", "--deviation", &patch.to_string_lossy(), "--", run]);
    assert_eq!(first.code, 0, "{}", first.out);
    let output = first.facts["output"].as_str().unwrap().to_string();
    let second = prove(&r, &["stock", "rejects", "--build", "--to", &to, "--test", "cancelled sale", "--wrong", "stock stays unchanged",
        "--failed", "expected one left", "--again", &output]);
    assert_eq!(second.code, 0, "{}", second.out);
    let journal = r.read("gdd/log/stock.engine.jsonl");
    let call: Value = journal.lines().rev().map(|l| serde_json::from_str::<Value>(l).unwrap()).find(|c| c["prove"].is_object()).unwrap();
    assert_eq!(call["prove"]["head"], build.as_str(), "{call}");
    let passed = r.report("stock", "review", &pass(&format!("\nproofs: {}", file.display())), &[]);
    assert_eq!(passed.code, 0, "{}", passed.out);
    let step = r.log_lines("stock").into_iter().rfind(|e| e["step"] == "review").unwrap();
    assert_eq!(step["planted"].as_array().map(Vec::len), Some(2), "{step}");
}

#[test]
fn prove_records_a_rejecting_run_from_what_it_printed() {
    let r = red_stock();
    let wrong = made_wrong(&r);
    // The runner prints the expectation that failed well above its summary, as Playwright does.
    let summary: Vec<String> = (1..=30).map(|n| format!("echo '  at step {n}'")).collect();
    let script = r.dir.path().join("check.sh");
    std::fs::write(&script, format!(
        "echo running 2 tests\necho '  Expected: none left'\necho '  Received: 1 left'\n{}\necho '1 failed'\nexit 1\n",
        summary.join("\n"),
    ))
    .unwrap();
    let script = script.to_string_lossy().to_string();
    let file = r.dir.path().join("proofs.json");
    let to = file.to_string_lossy().to_string();
    let args = ["stock", "rejects", "--to", &to, "--scenario", "last-unit", "--example", "tests/stock.sh:2",
        "--test", "last unit", "--wrong", "stock stays unchanged", "--deviation", &wrong, "--failed", "Expected: none left",
        "--", "sh", &script];
    let proved = prove(&r, &args);
    assert_eq!(proved.code, 0, "{}", proved.out);
    assert!(proved.has(&format!("proofs: {}", file.canonicalize().unwrap().display())), "{}", proved.out);
    let proofs = proofs_in(&file);
    assert_eq!(proofs.len(), 1, "{proofs:?}");
    let proof = &proofs[0];
    for (key, value) in [("gate", "stock"), ("check", "rejects"), ("scenario", "last-unit"), ("test", "last unit"),
        ("on", "wrong"), ("failed", "Expected: none left"), ("command", format!("sh {script}").as_str())]
    {
        assert_eq!(proof[key], value, "{key}: {proof}");
    }
    assert_eq!(proof["exit"], 1);
    let tail = proof["tail"].as_str().unwrap();
    assert!(tail.starts_with("  Expected: none left") && tail.ends_with("1 failed"), "{tail}");
    assert!(!tail.contains("running 2 tests"), "{tail}");
    // Run again, it takes the place of its earlier run; a passing run goes beside it, and on a
    // version with a deviation it is no run on a copy made wrong.
    assert_eq!(prove(&r, &args).code, 0);
    let passed = prove(&r, &["stock", "passes", "--to", &to, "--deviation", &wrong, "--", "echo 'ok last unit'; echo '1 passed'"]);
    assert_eq!(passed.code, 0, "{}", passed.out);
    let proofs = proofs_in(&file);
    assert_eq!(proofs.len(), 2, "{proofs:?}");
    assert_eq!(proofs[1]["exit"], 0);
    assert!(proofs[1].get("on").is_none(), "{}", proofs[1]);
    assert_eq!(proofs[1]["command"], "echo 'ok last unit'; echo '1 passed'");
    assert!(proofs[1]["tail"].as_str().unwrap().contains("ok last unit"));
}

#[test]
fn prove_records_nothing_when_the_run_says_otherwise() {
    let r = red_stock();
    let file = r.dir.path().join("proofs.json");
    let to = file.to_string_lossy().to_string();
    for (args, why) in [
        (vec!["stock", "rejects", "--to", &to, "--test", "last unit", "--", "true"], "passed"),
        (vec!["stock", "passes", "--to", &to, "--", "sh", "-c", "echo broken; exit 3"], "broken"),
        (vec!["stock", "rejects", "--to", &to, "--failed", "Expected: 2", "--", "sh", "-c", "echo Expected: 3; exit 1"], "Expected: 3"),
    ] {
        let refused = prove(&r, &args);
        assert_eq!(refused.facts["refused"], "not-proved", "{}", refused.out);
        assert!(refused.has(why), "{why}: {}", refused.out);
        assert!(!file.exists(), "{}", refused.out);
    }
    // A commit in `on` is the full one git knows, and one git doesn't know is no proof.
    let base = r.git(&["rev-parse", "main"]);
    let on_base = prove(&r, &["stock", "rejects", "--to", &to, "--on", &base[..8], "--", "exit 1"]);
    assert_eq!(on_base.code, 0, "{}", on_base.out);
    assert_eq!(proofs_in(&file)[0]["on"], base.as_str());
    let unknown = prove(&r, &["stock", "rejects", "--to", &to, "--on", "no-such-commit", "--", "exit 1"]);
    assert_ne!(unknown.code, 0, "{}", unknown.out);
    assert_eq!(proofs_in(&file).len(), 1);
}

#[test]
fn a_proof_runs_in_the_layers_own_copy_of_the_seal_and_the_journal_keeps_it() {
    let r = red_stock();
    let file = r.dir.path().join("proofs.json");
    let to = file.to_string_lossy().to_string();
    // The project's checkout holds main and a file of its own, untracked: the copy holds the seal.
    std::fs::write(r.path("src/pay/extra.txt"), "only here\n").unwrap();
    let run = "cat tests/stock.sh; test ! -e src/pay/extra.txt && exit 1";
    let journal = r.read("gdd/log/stock.engine.jsonl");
    let proved = prove(&r, &["stock", "rejects", "--to", &to, "--failed", "gdd:last-unit", "--", run]);
    assert_eq!(proved.code, 0, "{}", proved.out);
    let worktrees = r.git(&["worktree", "list"]);
    assert_eq!(worktrees.lines().count(), 2, "{worktrees}");
    assert!(worktrees.contains("/stock/prove "), "the layer's own copy, kept for the next run: {worktrees}");
    assert!(!r.path(".gdd").exists(), "kept outside the project");
    let calls = r.read("gdd/log/stock.engine.jsonl");
    let call: Value = serde_json::from_str(calls[journal.len()..].lines().last().unwrap()).unwrap();
    assert_eq!(call["command"], "prove", "{call}");
    assert_eq!(call["prove"]["command"], run, "{call}");
    assert_eq!(call["prove"]["exit"], 1, "{call}");
    assert_eq!(call["prove"]["head"], r.git(&["rev-parse", "gdd-seal/stock"]).as_str(), "{call}");
    // A deviation changes the product, never what the seal brought; `wrong` comes as a patch.
    let checks = r.dir.path().join("checks.patch");
    std::fs::write(&checks, "--- a/tests/stock.sh\n+++ b/tests/stock.sh\n@@ -1,4 +1 @@\n-# gdd:last-unit\n-true\n-# gdd:cancelled\n true\n").unwrap();
    let changed = prove(&r, &["stock", "rejects", "--to", &to, "--deviation", &checks.to_string_lossy(), "--", "exit 1"]);
    assert_eq!(changed.facts["refused"], "not-on-seal", "{}", changed.out);
    assert!(changed.has("tests/stock.sh"), "{}", changed.out);
    assert_ne!(prove(&r, &["stock", "rejects", "--to", &to, "--on", "wrong", "--", "exit 1"]).code, 0);
    assert_eq!(proofs_in(&file).len(), 1);
    // Another proof from that run reads it again; an output it didn't journal, or one changed
    // since, is no run of it.
    let output = proved.facts["output"].as_str().unwrap().to_string();
    let again = prove(&r, &["stock", "rejects", "--to", &to, "--test", "cancelled sale", "--again", &output]);
    assert_eq!(again.code, 0, "{}", again.out);
    assert_eq!(proofs_in(&file)[1]["command"], run);
    let stranger = r.dir.path().join("made-up.txt");
    std::fs::write(&stranger, "expected none left\n").unwrap();
    let made_up = prove(&r, &["stock", "rejects", "--to", &to, "--again", &stranger.to_string_lossy()]);
    assert_eq!(made_up.facts["refused"], "not-proved", "{}", made_up.out);
    std::fs::write(&output, "expected one left\n").unwrap();
    let altered = prove(&r, &["stock", "rejects", "--to", &to, "--test", "other", "--again", &output]);
    assert_eq!(altered.facts["refused"], "not-proved", "{}", altered.out);
    assert_eq!(proofs_in(&file).len(), 2);
}

#[test]
fn a_deviation_never_reaches_a_sealed_check_and_an_old_run_counts_as_one() {
    let r = red_stock();
    // A sealed check whose name git quotes when it lists it, whatever core.quotePath says.
    r.commit_on("gdd-seal/stock", None, &[("tests/say \"no\".sh", "exit 1\n")], "Seal one more check");
    let file = r.dir.path().join("proofs.json");
    let to = file.to_string_lossy().to_string();
    let patch = r.dir.path().join("quoted.patch");
    std::fs::write(&patch, "--- \"a/tests/say \\\"no\\\".sh\"\n+++ \"b/tests/say \\\"no\\\".sh\"\n@@ -1 +1 @@\n-exit 1\n+exit 0\n").unwrap();
    let quoted = prove(&r, &["stock", "rejects", "--to", &to, "--deviation", &patch.to_string_lossy(), "--", "exit 1"]);
    assert_eq!(quoted.facts["refused"], "not-on-seal", "{}", quoted.out);
    assert!(quoted.has("which the seal brought"), "{}", quoted.out);
    assert!(!file.exists());
    // A run the journal keeps without saying it was on the seal as it is took a deviation.
    let seal = r.git(&["rev-parse", "gdd-seal/stock"]);
    let output = r.dir.path().join("old-output.txt");
    std::fs::write(&output, "expected none left\n").unwrap();
    let output = output.canonicalize().unwrap().to_string_lossy().to_string();
    let blob = r.git(&["hash-object", &output]);
    let old = json!({"schema":"gdd-engine/1","brief":"stock","command":"prove","exit":0,
        "prove":{"gate":"stock","head":seal,"command":"exit 1","exit":1,"output":output,"output_blob":blob}});
    let journal = r.path("gdd/log/stock.engine.jsonl");
    let mut calls = std::fs::read_to_string(&journal).unwrap_or_default();
    calls.push_str(&format!("{old}\n"));
    std::fs::write(&journal, calls).unwrap();
    let base = r.git(&["rev-parse", "main"]);
    let on_base = prove(&r, &["stock", "rejects", "--to", &to, "--on", &base, "--again", &output]);
    assert_ne!(on_base.code, 0, "{}", on_base.out);
    let read = prove(&r, &["stock", "rejects", "--to", &to, "--again", &output]);
    assert_eq!(read.code, 0, "{}", read.out);
    assert_eq!(proofs_in(&file)[0]["on"], "wrong");
}

#[test]
fn a_proof_keeps_one_copy_installs_it_again_only_for_what_the_install_reads_and_resets_it_each_run() {
    let installs = tempfile::tempdir().unwrap();
    let counter = installs.path().join("installs.txt");
    let bp = BLUEPRINT.replace("id: tests", "id: stock").replace("seal, tests", "seal, stock")
        .replace("context: []", &format!("install: 'echo installed >> {}'\ncontext: []", counter.display()));
    let r = Repo::with(&bp);
    stock_checks_ready(&r, "stock", "red", "src/pay/pay.txt", "");
    let to = r.dir.path().join("proofs.json").to_string_lossy().to_string();
    let installed = || std::fs::read_to_string(&counter).unwrap_or_default().lines().count();
    let fails = |test: &str, run: &str| prove(&r, &["stock", "rejects", "--to", &to, "--test", test, "--failed", "expected", "--", run]);
    let first = fails("one", "echo expected; exit 1");
    assert_eq!(first.code, 0, "{}", first.out);
    assert_eq!(fails("two", "echo expected; exit 1").code, 0);
    assert_eq!(installed(), 1, "two runs on one seal install once");
    // A deviation goes after its run: the next one sees the seal as it is.
    let wrong = made_wrong(&r);
    let deviated = prove(&r, &["stock", "rejects", "--to", &to, "--test", "three", "--deviation", &wrong, "--failed", "expected",
        "--", "grep -q 'no stock taken' src/pay/pay.txt && echo expected && exit 1"]);
    assert_eq!(deviated.code, 0, "{}", deviated.out);
    assert_eq!(fails("four", "grep -qx pay src/pay/pay.txt && echo expected && exit 1").code, 0, "the deviation was undone");
    // Whatever was done to what git tracks in the copy between runs, a run sees the seal.
    let copy = std::path::PathBuf::from(first.facts["copy"].as_str().unwrap());
    assert!(!copy.starts_with(&r.root), "outside the project: {}", copy.display());
    std::fs::write(copy.join("tests/stock.sh"), "exit 0\n").unwrap();
    git(&copy, &["update-index", "--assume-unchanged", "tests/stock.sh"]);
    std::fs::write(copy.join("stray.txt"), "left behind\n").unwrap();
    let sealed = fails("five", "grep -q gdd:last-unit tests/stock.sh && test ! -e stray.txt && echo expected && exit 1");
    assert_eq!(sealed.code, 0, "{}", sealed.out);
    // A new tip of the seal that changes nothing the install reads keeps the copy as installed;
    // one that changes a lockfile installs again.
    r.commit_on("gdd-seal/stock", None, &[("tests/more.sh", "true\n")], "One more check");
    assert_eq!(fails("six", "test -e tests/more.sh && echo expected && exit 1").code, 0);
    assert_eq!(installed(), 1);
    r.commit_on("gdd-seal/stock", None, &[("tests/Cargo.lock", "# a dependency of the checks\n")], "Lock the checks' tools");
    assert_eq!(fails("seven", "echo expected; exit 1").code, 0);
    assert_eq!(installed(), 2, "a changed lockfile installs again");
}

#[test]
fn a_proof_runs_with_the_plans_env_and_installs_again_when_it_changes() {
    let installs = tempfile::tempdir().unwrap();
    let counter = installs.path().join("installs.txt");
    let plan = |greeting: &str| BLUEPRINT.replace("id: tests", "id: stock").replace("seal, tests", "seal, stock")
        .replace("context: []", &format!("install: 'echo installed >> {}'\nenv:\n  GREETING: {greeting}\ncontext: []", counter.display()));
    let r = Repo::with(&plan("one"));
    stock_checks_ready(&r, "stock", "red", "src/pay/pay.txt", "");
    let to = r.dir.path().join("proofs.json").to_string_lossy().to_string();
    let installed = || std::fs::read_to_string(&counter).unwrap_or_default().lines().count();
    let greets = |word: &str| prove(&r, &["stock", "rejects", "--to", &to, "--test", word, "--failed", &format!("hello {word}"),
        "--", "echo \"hello $GREETING\"; exit 1"]);
    let first = greets("one");
    assert_eq!(first.code, 0, "{}", first.out);
    assert_eq!(installed(), 1);
    // The plan the seal holds changes its env: the copy installs again, and the run has it.
    r.commit_on("gdd-seal/stock", None, &[("gdd/blueprint.md", &plan("two"))], "Another greeting");
    let second = greets("two");
    assert_eq!(second.code, 0, "{}", second.out);
    assert_eq!(installed(), 2, "a changed env installs again");
}

#[test]
fn a_copy_that_is_no_worktree_of_this_repository_is_made_again() {
    let r = red_stock();
    let to = r.dir.path().join("proofs.json").to_string_lossy().to_string();
    let sealed = ["stock", "rejects", "--to", &to, "--failed", "gdd:last-unit", "--", "cat tests/stock.sh; exit 1"];
    let first = prove(&r, &sealed);
    assert_eq!(first.code, 0, "{}", first.out);
    let copy = std::path::PathBuf::from(first.facts["copy"].as_str().unwrap());
    // Another repository planted where the copy was: its own .git file names it.
    let other = r.dir.path().join("other");
    std::fs::create_dir_all(other.join("tests")).unwrap();
    git(&other, &["init", "-q"]);
    std::fs::write(other.join("tests/stock.sh"), "planted\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "Planted"]);
    std::fs::write(other.join("tests/stock.sh"), "left as it was\n").unwrap();
    r.git(&["worktree", "remove", "--force", &copy.to_string_lossy()]);
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join(".git"), format!("gitdir: {}\n", other.join(".git").display())).unwrap();
    std::fs::write(copy.join("tests.txt"), "not the seal\n").unwrap();
    let again = prove(&r, &sealed);
    assert_eq!(again.code, 0, "{}", again.out);
    assert_eq!(std::fs::read_to_string(other.join("tests/stock.sh")).unwrap(), "left as it was\n", "the other repository is untouched");
    assert!(r.git(&["worktree", "list"]).contains(&copy.to_string_lossy().to_string()), "made again as this repository's");
    assert!(!copy.join("tests.txt").exists());
}

#[test]
fn a_deviation_into_what_git_ignores_is_refused() {
    let r = red_stock();
    let to = r.dir.path().join("proofs.json").to_string_lossy().to_string();
    // What git ignores stays in the copy between proofs: a deviation may not write there.
    let patch = r.dir.path().join("ignored.patch");
    std::fs::write(&patch, "--- /dev/null\n+++ b/gdd/log/cache.txt\n@@ -0,0 +1 @@\n+planted\n").unwrap();
    let refused = prove(&r, &["stock", "rejects", "--to", &to, "--deviation", &patch.to_string_lossy(), "--", "exit 1"]);
    assert_eq!(refused.facts["refused"], "not-on-seal", "{}", refused.out);
    assert!(refused.has("gdd/log/cache.txt"), "{}", refused.out);
    // Refused before it was applied: it left nothing in the copy.
    let copy = std::path::PathBuf::from(refused.facts["copy"].as_str().unwrap());
    assert!(!copy.join("gdd/log/cache.txt").exists());
    // Nor can it stop ignoring the path it writes to: a deviation of what git ignores is refused.
    std::fs::write(&patch, "--- a/.gitignore\n+++ b/.gitignore\n@@ -1 +0,0 @@\n-gdd/log/\n--- /dev/null\n+++ b/gdd/log/cache.txt\n@@ -0,0 +1 @@\n+planted\n").unwrap();
    let unignoring = prove(&r, &["stock", "rejects", "--to", &to, "--deviation", &patch.to_string_lossy(), "--", "exit 1"]);
    assert_eq!(unignoring.facts["refused"], "not-on-seal", "{}", unignoring.out);
    assert!(unignoring.has(".gitignore"), "{}", unignoring.out);
    assert!(!copy.join("gdd/log/cache.txt").exists());
    assert_eq!(std::fs::read_to_string(copy.join(".gitignore")).unwrap(), "gdd/log/\n");
    // In any case of its name, which a filesystem that ignores case takes as the same file.
    for name in ["src/.GitIgnore", "src/.gitattributes"] {
        std::fs::write(&patch, format!("--- /dev/null\n+++ b/{name}\n@@ -0,0 +1 @@\n+*.txt\n")).unwrap();
        let named = prove(&r, &["stock", "rejects", "--to", &to, "--deviation", &patch.to_string_lossy(), "--", "exit 1"]);
        assert_eq!(named.facts["refused"], "not-on-seal", "{name}: {}", named.out);
        assert!(!copy.join(name).exists(), "{name}");
    }
}

#[cfg(unix)]
#[test]
fn the_list_of_proofs_never_reaches_the_layers_files() {
    let r = red_stock();
    let log = r.path("gdd/log/stock.jsonl");
    let before = std::fs::read_to_string(&log).unwrap();
    let outside = r.dir.path();
    let link = outside.join("link.json");
    std::os::unix::fs::symlink(&log, &link).unwrap();
    let folder = outside.join("logs");
    std::os::unix::fs::symlink(r.path("gdd/log"), &folder).unwrap();
    let hard = outside.join("hard.json");
    std::fs::write(outside.join("list.json"), "[]").unwrap();
    std::fs::hard_link(outside.join("list.json"), &hard).unwrap();
    for to in [r.path("gdd/log/proofs.json"), link, folder.join("proofs.json"), hard] {
        let refused = prove(&r, &["stock", "rejects", "--to", &to.to_string_lossy(), "--", "exit 1"]);
        assert_eq!(refused.code, 2, "{}: {}", to.display(), refused.out);
    }
    assert_eq!(std::fs::read_to_string(&log).unwrap(), before);
    assert!(!r.path("gdd/log/proofs.json").exists());
    assert_eq!(std::fs::read_to_string(outside.join("list.json")).unwrap(), "[]");
}

#[test]
fn a_report_takes_the_proofs_prove_wrote_and_a_check_of_it_writes_nothing() {
    let r = red_stock();
    let launch = r.gdd(&["launch", "stock", "checks"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default().to_string();
    for words in ["prove stock", "Your list of proofs is", "proofs.json", "proofs: ", "--again", "--deviation", "--check"] {
        assert!(prompt.contains(words), "{words}: {prompt}");
    }
    let file = r.dir.path().join("role-proofs.json");
    let to = file.to_string_lossy().to_string();
    // One run of the suite on the seal fails both scenario tests, and proves both: it runs once.
    let runs_made = r.dir.path().join("runs-made.txt");
    let suite = format!("echo run >> {}; echo 'expected none left'; echo 'expected one left'; echo '2 failed'; exit 1", runs_made.display());
    let mut output: Option<String> = None;
    for (test, scenario, line, failed) in [("last unit", "last-unit", "2", "expected none left"), ("cancelled sale", "cancelled", "4", "expected one left")] {
        let example = format!("tests/stock.sh:{line}");
        let mut args = vec!["stock", "rejects", "--to", &to, "--scenario", scenario, "--example", &example,
            "--test", test, "--wrong", "stock stays unchanged", "--failed", failed];
        match &output {
            Some(made) => args.extend(["--again", made]),
            None => args.extend(["--", &suite]),
        }
        let proved = prove(&r, &args);
        assert_eq!(proved.code, 0, "{}", proved.out);
        output.get_or_insert_with(|| proved.facts["output"].as_str().unwrap().to_string());
    }
    assert_eq!(std::fs::read_to_string(&runs_made).unwrap(), "run\n", "the suite ran once");
    assert!(proofs_in(&file).iter().all(|proof| proof["command"] == suite.as_str() && proof.get("on").is_none()));
    let text = |proofs: &Path| {
        report_text("gdd-checks", "sealed", "").replace("caught: none", &format!("caught: none\nproofs: {}", proofs.display()))
    };
    let journal = r.read("gdd/log/stock.engine.jsonl");
    let before = r.log_lines("stock");
    // With one scenario short, the check names what is missing; the role, as a role, may run it.
    let short = r.dir.path().join("short.json");
    std::fs::write(&short, json!([proofs_in(&file)[0]]).to_string()).unwrap();
    let checked = r.report("stock", "checks", &text(&short), &["--check"]);
    assert_eq!(checked.facts["refused"], "missing-proofs", "{}", checked.out);
    assert!(checked.has("give `scenario` cancelled a rejects run"), "{}", checked.out);
    let runs = r.runs.path().to_string_lossy().to_string();
    let draft = r.dir.path().join("draft.md");
    std::fs::write(&draft, text(&short)).unwrap();
    let draft = draft.to_string_lossy().to_string();
    let as_role = |extra: &[&str]| {
        let mut args = vec!["report", "stock", "checks", draft.as_str()];
        args.extend_from_slice(extra);
        run_gdd(&r.root, &args, &[("GDD_RUNS_DIR", &runs), ("GDD_AUTOMATION", "role")])
    };
    assert_eq!(as_role(&["--check"]).facts["refused"], "missing-proofs");
    assert_eq!(as_role(&[]).facts["refused"], "automation-guard");
    assert_eq!(r.read("gdd/log/stock.engine.jsonl"), journal, "a check journals nothing");
    let ready = r.report("stock", "checks", &text(&file), &["--check"]);
    assert_eq!(ready.code, 0, "{}", ready.out);
    assert_eq!(r.log_lines("stock"), before, "a check writes nothing to the log");
    assert_eq!(r.read("gdd/log/stock.engine.jsonl"), journal, "nor to the journal");
    // A path the orchestrator can't place is refused, as an unreadable list is.
    let relative = r.report("stock", "checks", &text(Path::new("role-proofs.json")), &["--check"]);
    assert_eq!(relative.facts["refused"], "bad-proofs", "{}", relative.out);
    let written = r.report("stock", "checks", &text(&file), &[]);
    assert_eq!(written.facts["next"], "build", "{}", written.out);
    let step = r.log_lines("stock").into_iter().rfind(|e| e["step"] == "checks").unwrap();
    assert_eq!(step["seal"]["proofs"].as_array().unwrap().len(), 2, "{step}");
}

#[test]
fn a_check_of_a_report_fetches_nothing_from_a_clone() {
    let r = red_stock();
    let seal = r.git(&["rev-parse", "gdd-seal/stock"]);
    // A role that worked in a clone sealed one more commit there.
    let clone = r.dir.path().join("clone");
    r.git(&["clone", "-q", &r.root.to_string_lossy(), &clone.to_string_lossy()]);
    git(&clone, &["switch", "-q", "gdd-seal/stock"]);
    std::fs::write(clone.join("tests/more.sh"), "true\n").unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-q", "-m", "One more check"]);
    let journal = r.read("gdd/log/stock.engine.jsonl");
    let named = report_text("gdd-checks", "sealed", "").replace("caught: none", &format!("caught: none\nclone: {}", clone.display()));
    let plain = report_text("gdd-checks", "sealed", "");
    let from = clone.to_string_lossy().to_string();
    let runs = r.runs.path().to_string_lossy().to_string();
    for (text, extra) in [(&named, vec!["--check"]), (&plain, vec!["--check", "--from", &from])] {
        let draft = r.dir.path().join("draft.md");
        std::fs::write(&draft, text).unwrap();
        let mut args = vec!["report", "stock", "checks", draft.to_str().unwrap()];
        args.extend(extra);
        for env in [vec![("GDD_RUNS_DIR", runs.as_str())], vec![("GDD_RUNS_DIR", runs.as_str()), ("GDD_AUTOMATION", "role")]] {
            let checked = run_gdd(&r.root, &args, &env);
            assert_eq!(checked.facts["refused"], "check-clone", "{}", checked.out);
            assert_eq!(r.git(&["rev-parse", "gdd-seal/stock"]), seal, "a check brings nothing back");
        }
    }
    assert_eq!(r.read("gdd/log/stock.engine.jsonl"), journal);
}
