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

/// A scenario test seen failing on a correct version made wrong, as red asks.
fn seen_failing(test: &str, scenario: &str, line: u32, failed: &str) -> Value {
    json!({"gate":"stock","check":"rejects","on":"wrong","failed":failed,"test":test,"scenario":scenario,
        "example":format!("tests/stock.sh:{line}"),"wrong":"stock stays unchanged","command":"sh tests/stock.sh",
        "exit":1,"tail":format!("{failed}\n1 failed")})
}

fn report_with(r: &Repo, proofs: Value, extra: &[&str]) -> Run {
    let text = report_text("gdd-checks", "sealed", &format!("```json\n{proofs}\n```"));
    r.report("stock", "checks", &text, extra)
}

/// `gdd prove` from the project, running its check in a copy.
fn prove(r: &Repo, copy: &Path, args: &[&str]) -> Run {
    let runs = r.runs.path().to_string_lossy().to_string();
    let copy = copy.to_string_lossy().to_string();
    let mut all = vec!["prove", "stock", "--in", &copy];
    all.extend_from_slice(args);
    run_gdd(&r.root, &all, &[("GDD_RUNS_DIR", &runs)])
}

/// A worktree of the change's seal outside the project, as the checks role works in.
fn seal_copy(r: &Repo, name: &str) -> std::path::PathBuf {
    let copy = r.dir.path().join(name);
    r.git(&["worktree", "add", "-q", "--detach", &copy.to_string_lossy(), "gdd-seal/stock"]);
    copy
}

/// The same copy with its product made wrong, outside what the seal brought.
fn made_wrong(r: &Repo, name: &str) -> std::path::PathBuf {
    let copy = seal_copy(r, name);
    std::fs::write(copy.join("src/pay/pay.txt"), "no stock taken\n").unwrap();
    copy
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
        "4 problems",
        "the rejects proof for stock cancelled sale needs the test name and the wrong solution it rejects",
        "the passes proof for stock needs the command's exit code",
        "missing the passes proof for stock last unit",
        "lists 2 scenarios but only 1 distinct scenario tests have a rejects proof",
    ] {
        assert!(refused.has(problem), "{problem}: {}", refused.out);
    }
    assert_eq!(r.log_lines("stock"), before, "a refused report writes nothing");
}

#[test]
fn a_passing_run_whose_output_names_each_test_covers_them_all() {
    let r = red_stock();
    let found = [
        seen_failing("last unit", "last-unit", 2, "expected none left"),
        seen_failing("cancelled sale", "cancelled", 4, "expected one left"),
    ];
    let by_folder = |tail: &str| {
        json!({"gate":"stock","check":"passes","test":"tests/","command":"sh tests/stock.sh","exit":0,"tail":tail})
    };
    let one_named = report_with(&r, json!([found[0], found[1], by_folder("ok last unit\n1 passed")]), &[]);
    assert_eq!(one_named.facts["refused"], "missing-proofs", "{}", one_named.out);
    assert!(one_named.has("missing the passes proof for stock cancelled sale"), "{}", one_named.out);
    assert!(!one_named.has("stock last unit"), "{}", one_named.out);
    let both = report_with(&r, json!([found[0], found[1], by_folder("ok last unit\nok cancelled sale\n2 passed")]), &[]);
    assert_eq!(both.facts["next"], "build", "{}", both.out);
}

#[test]
fn prove_records_a_rejecting_run_from_what_it_printed() {
    let r = red_stock();
    let copy = made_wrong(&r, "made-wrong");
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
        "--test", "last unit", "--wrong", "stock stays unchanged", "--on", "wrong", "--failed", "Expected: none left",
        "--", "sh", &script];
    let proved = prove(&r, &copy, &args);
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
    // Run again, it takes the place of its earlier run; a passing run goes beside it.
    assert_eq!(prove(&r, &copy, &args).code, 0);
    let passed = prove(&r, &copy, &["stock", "passes", "--to", &to, "--", "echo 'ok last unit'; echo '1 passed'"]);
    assert_eq!(passed.code, 0, "{}", passed.out);
    let proofs = proofs_in(&file);
    assert_eq!(proofs.len(), 2, "{proofs:?}");
    assert_eq!(proofs[1]["exit"], 0);
    assert_eq!(proofs[1]["command"], "echo 'ok last unit'; echo '1 passed'");
    assert!(proofs[1]["tail"].as_str().unwrap().contains("ok last unit"));
}

#[test]
fn prove_records_nothing_when_the_run_says_otherwise() {
    let r = red_stock();
    let copy = seal_copy(&r, "copy");
    let file = r.dir.path().join("proofs.json");
    let to = file.to_string_lossy().to_string();
    for (args, why) in [
        (vec!["stock", "rejects", "--to", &to, "--test", "last unit", "--", "true"], "passed"),
        (vec!["stock", "passes", "--to", &to, "--", "sh", "-c", "echo broken; exit 3"], "broken"),
        (vec!["stock", "rejects", "--to", &to, "--failed", "Expected: 2", "--", "sh", "-c", "echo Expected: 3; exit 1"], "Expected: 3"),
    ] {
        let refused = prove(&r, &copy, &args);
        assert_eq!(refused.facts["refused"], "not-proved", "{}", refused.out);
        assert!(refused.has(why), "{why}: {}", refused.out);
        assert!(!file.exists(), "{}", refused.out);
    }
    // The list never goes under gdd/, which only the layer writes.
    let under = r.path("gdd/log/proofs.json").to_string_lossy().to_string();
    assert_ne!(prove(&r, &copy, &["stock", "rejects", "--to", &under, "--", "exit 1"]).code, 0);
    assert!(!r.path("gdd/log/proofs.json").exists());
    // A commit in `on` is the full one git knows, and one git doesn't know is no proof.
    let base = r.git(&["rev-parse", "main"]);
    let on_base = prove(&r, &copy, &["stock", "rejects", "--to", &to, "--on", &base[..8], "--", "sh", "-c", "exit 1"]);
    assert_eq!(on_base.code, 0, "{}", on_base.out);
    assert_eq!(proofs_in(&file)[0]["on"], base.as_str());
    let unknown = prove(&r, &copy, &["stock", "rejects", "--to", &to, "--on", "no-such-commit", "--", "sh", "-c", "exit 1"]);
    assert_ne!(unknown.code, 0, "{}", unknown.out);
    assert_eq!(proofs_in(&file).len(), 1);
}

#[test]
fn a_proof_runs_on_the_seal_and_the_journal_keeps_what_it_ran() {
    let r = red_stock();
    let file = r.dir.path().join("proofs.json");
    let to = file.to_string_lossy().to_string();
    let fails = ["stock", "rejects", "--to", &to, "--", "echo 'expected none left'; exit 1"];
    // The project's own checkout is the main branch, not the seal.
    let on_main = prove(&r, &r.root, &fails);
    assert_eq!(on_main.facts["refused"], "not-on-seal", "{}", on_main.out);
    // A copy made wrong changes the product, never what the seal brought.
    let copy = made_wrong(&r, "checks-changed");
    std::fs::write(copy.join("tests/stock.sh"), "true\n").unwrap();
    let mut wrong = fails.to_vec();
    wrong.splice(4..4, ["--on", "wrong"]);
    let changed = prove(&r, &copy, &wrong);
    assert_eq!(changed.facts["refused"], "not-on-seal", "{}", changed.out);
    assert!(changed.has("tests/stock.sh"), "{}", changed.out);
    // A run on the seal as it is isn't one on a copy made wrong, nor the other way round.
    let clean = seal_copy(&r, "clean");
    assert_eq!(prove(&r, &clean, &wrong).facts["refused"], "not-proved");
    assert_eq!(prove(&r, &made_wrong(&r, "wrong"), &fails).facts["refused"], "not-proved");
    assert!(!file.exists());
    // What ran, where and how it ended is in the project's journal, and the copy stays as it was.
    let journal = r.read("gdd/log/stock.engine.jsonl");
    let proved = prove(&r, &clean, &fails);
    assert_eq!(proved.code, 0, "{}", proved.out);
    let calls = r.read("gdd/log/stock.engine.jsonl");
    let call: Value = serde_json::from_str(calls[journal.len()..].lines().last().unwrap()).unwrap();
    assert_eq!(call["command"], "prove", "{call}");
    assert_eq!(call["prove"]["command"], "echo 'expected none left'; exit 1", "{call}");
    assert_eq!(call["prove"]["exit"], 1, "{call}");
    assert_eq!(call["prove"]["head"], r.git(&["rev-parse", "gdd-seal/stock"]).as_str(), "{call}");
    assert_eq!(r.git(&["-C", &clean.to_string_lossy(), "status", "--porcelain"]), "");
    // Another proof from that run reads it again; an output it didn't journal, or one changed
    // since, is no run of it.
    let output = proved.facts["output"].as_str().unwrap().to_string();
    let again = prove(&r, &clean, &["stock", "rejects", "--to", &to, "--test", "cancelled sale", "--again", &output]);
    assert_eq!(again.code, 0, "{}", again.out);
    assert_eq!(proofs_in(&file)[1]["command"], "echo 'expected none left'; exit 1");
    let stranger = r.dir.path().join("made-up.txt");
    std::fs::write(&stranger, "expected none left\n").unwrap();
    let made_up = prove(&r, &clean, &["stock", "rejects", "--to", &to, "--again", &stranger.to_string_lossy()]);
    assert_eq!(made_up.facts["refused"], "not-proved", "{}", made_up.out);
    std::fs::write(&output, "expected one left\n").unwrap();
    let altered = prove(&r, &clean, &["stock", "rejects", "--to", &to, "--test", "other", "--again", &output]);
    assert_eq!(altered.facts["refused"], "not-proved", "{}", altered.out);
    assert_eq!(proofs_in(&file).len(), 2);
}

#[test]
fn a_report_takes_the_proofs_prove_wrote_and_a_check_of_it_writes_nothing() {
    let r = red_stock();
    let launch = r.gdd(&["launch", "stock", "checks"]);
    let prompt = launch.facts["prompt"].as_str().unwrap_or_default().to_string();
    for words in ["prove stock", "proofs.json", "proofs: ", "--again", "--check"] {
        assert!(prompt.contains(words), "{words}: {prompt}");
    }
    // The role proves in its worktree of the seal, made wrong as red asks.
    let wt = made_wrong(&r, "wt-checks");
    let file = r.dir.path().join("role-proofs.json");
    let to = file.to_string_lossy().to_string();
    // One run of the suite fails both scenario tests, and proves both: it runs once.
    let runs_made = r.dir.path().join("runs-made.txt");
    let suite = format!("echo run >> {}; echo 'expected none left'; echo 'expected one left'; echo '2 failed'; exit 1", runs_made.display());
    let mut output: Option<String> = None;
    for (test, scenario, line, failed) in [("last unit", "last-unit", "2", "expected none left"), ("cancelled sale", "cancelled", "4", "expected one left")] {
        let example = format!("tests/stock.sh:{line}");
        let mut args = vec!["stock", "rejects", "--to", &to, "--scenario", scenario, "--example", &example,
            "--test", test, "--wrong", "stock stays unchanged", "--on", "wrong", "--failed", failed];
        match &output {
            Some(made) => args.extend(["--again", made]),
            None => args.extend(["--", &suite]),
        }
        let proved = prove(&r, &wt, &args);
        assert_eq!(proved.code, 0, "{}", proved.out);
        output.get_or_insert_with(|| proved.facts["output"].as_str().unwrap().to_string());
    }
    assert_eq!(std::fs::read_to_string(&runs_made).unwrap(), "run\n", "the suite ran once");
    assert!(proofs_in(&file).iter().all(|proof| proof["command"] == suite.as_str()));
    let text = |proofs: &Path| {
        report_text("gdd-checks", "sealed", "").replace("caught: none", &format!("caught: none\nproofs: {}", proofs.display()))
    };
    let journal = r.read("gdd/log/stock.engine.jsonl");
    let before = r.log_lines("stock");
    // Without a passing run, the check names what is missing; the role, as a role, may run it.
    let checked = r.report("stock", "checks", &text(&file), &["--check"]);
    assert_eq!(checked.facts["refused"], "missing-proofs", "{}", checked.out);
    assert!(checked.has("missing the passes proof for stock"), "{}", checked.out);
    let runs = r.runs.path().to_string_lossy().to_string();
    let draft = r.dir.path().join("draft.md");
    std::fs::write(&draft, text(&file)).unwrap();
    let draft = draft.to_string_lossy().to_string();
    let as_role = |extra: &[&str]| {
        let mut args = vec!["report", "stock", "checks", draft.as_str()];
        args.extend_from_slice(extra);
        run_gdd(&r.root, &args, &[("GDD_RUNS_DIR", &runs), ("GDD_AUTOMATION", "role")])
    };
    assert_eq!(as_role(&["--check"]).facts["refused"], "missing-proofs");
    assert_eq!(as_role(&[]).facts["refused"], "automation-guard");
    assert_eq!(r.read("gdd/log/stock.engine.jsonl"), journal, "a check journals nothing");
    let passed = prove(&r, &wt, &["stock", "passes", "--to", &to, "--", "sh", "-c", "echo 'ok last unit'; echo 'ok cancelled sale'"]);
    assert_eq!(passed.code, 0, "{}", passed.out);
    let journal = r.read("gdd/log/stock.engine.jsonl");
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
    assert_eq!(step["seal"]["proofs"].as_array().unwrap().len(), 3, "{step}");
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
