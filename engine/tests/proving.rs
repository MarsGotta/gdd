//! The checks role's proofs: a refusal names every problem of the proofs at once.

mod common;
use common::*;
use serde_json::{Value, json};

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
