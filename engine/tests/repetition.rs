mod common;

use common::{BLUEPRINT, Repo, report_text, yellow_brief};
use gdd::{blueprint::Blueprint, log, report};
use serde_json::Value;

#[test]
fn a_third_stop_on_the_same_file_warns_in_the_report_and_json() {
    let repo = Repo::new();
    let id = "fonts";
    yellow_brief(&repo, id, "src/core/app.txt");
    let approval = repo.gdd(&[
        "approve",
        id,
        "--of",
        "brief",
        "--who",
        "P",
        "--where",
        "conversation",
        "features/fonts.feature",
    ]);
    assert_eq!(approval.code, 0, "{}", approval.out);

    for (round, line) in [(1, 13), (2, 19), (3, 20)] {
        let report = report_text(
            "gdd-checks",
            "stopped",
            &format!(
                "CANNOT: `src/lib/fonts.ts:{line}` needs a fixture.\nSee src/lib/fonts.ts:{line}."
            ),
        );
        let run = repo.report(id, "checks", &report, &[]);
        assert_eq!(run.code, 0, "{}", run.out);
        if round < 3 {
            assert_eq!(run.facts["repeats"], Value::Null, "{}", run.out);
            assert!(!run.has("Something is repeating"), "{}", run.out);
        } else {
            let warning = run.facts["repeats"].as_str().expect(&run.out);
            assert!(warning.contains("third stop naming src/lib/fonts.ts, from 1 role (checks r1, checks r2, checks r3)"), "{warning}");
            assert!(run.has(warning), "{}", run.out);
        }
        if round == 2 {
            let asked = repo.gdd(&["ask", id, "--of", "decision", "Can we use a test font?"]);
            assert_eq!(asked.code, 0, "{}", asked.out);
            let answered = repo.gdd(&["answer", id, "Use a test font."]);
            assert_eq!(answered.code, 0, "{}", answered.out);
        }
    }
    let before = repo.gdd(&["waiting"]);
    assert!(before.has("third stop naming"), "{}", before.out);
    let dropped = repo.gdd(&["brief", id, "--stop", "Leave this for another day"]);
    assert_eq!(dropped.code, 0, "{}", dropped.out);
    let waiting = repo.gdd(&["waiting"]);
    assert!(!waiting.has("third stop naming"), "{}", waiting.out);
}

#[test]
fn a_check_repeats_across_roles_even_if_one_stop_was_voided() {
    let entries = log::parse(
        r#"{"brief":"fonts","event":"step","step":"build","report":{"result":"stopped","round":13},"stop":{"reason":"check tests needs a fixture"}}
{"brief":"fonts","event":"correction","line":1,"void":true}
{"brief":"other","event":"step","step":"build","report":{"result":"stopped","round":15},"stop":{"reason":"check tests needs a fixture"}}
{"brief":"fonts","event":"step","step":"review","report":{"result":"stop","round":19},"verdict":"stop","findings":[{"what":"The fixture is missing | check tests"}]}
{"brief":"fonts","event":"step","step":"checks","report":{"result":"stopped","round":20},"stop":{"reason":"check `tests` needs a fixture"}}"#,
    );
    let bp = Blueprint::parse(BLUEPRINT).unwrap();
    assert!(report::repeats("fonts", &entries[..4], None, &bp).is_none());
    let warning = report::repeats("fonts", &entries, None, &bp).unwrap();
    assert!(
        warning
            .contains("third stop naming tests, from 3 roles (build r13, review r19, checks r20)"),
        "{warning}"
    );
    assert!(warning.contains("gdd launch fonts checks --fresh --why \"<the repetition>\""), "{warning}");
}
