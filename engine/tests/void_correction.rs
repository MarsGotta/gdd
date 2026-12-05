mod common;

use common::{Repo, report_text, yellow_brief};
use serde_json::Value;

#[test]
fn voiding_a_stop_needs_the_persons_name_and_words() {
    let repo = Repo::new();
    let id = "fonts";
    yellow_brief(&repo, id, "src/core/app.txt");
    let approved = repo.gdd(&[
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
    assert_eq!(approved.code, 0, "{}", approved.out);
    let stop = report_text(
        "gdd-checks",
        "stopped",
        "CANNOT: src/lib/fonts.ts:20 needs a fixture.",
    );
    let written = repo.report(id, "checks", &stop, &[]);
    assert_eq!(written.code, 0, "{}", written.out);
    let line = written.facts["line"].as_u64().unwrap().to_string();
    let void = ["correct", id, "--line", &line, "--void"];
    let before = repo.log_lines(id);

    for (flag, value, missing) in [
        ("--why", "That report was for another change.", "--who"),
        ("--who", "Ada", "--why"),
    ] {
        let run = repo.gdd(&[&void[..], &[flag, value, "wrong change"]].concat());
        assert_eq!(run.facts["refused"], "needs-person", "{}", run.out);
        assert!(
            run.facts["why"].as_str().unwrap().contains(missing),
            "{}",
            run.out
        );
        let instead = run.facts["instead"].as_str().unwrap();
        assert!(
            instead.contains("--who") && instead.contains("--why"),
            "{}",
            run.out
        );
        assert_eq!(repo.log_lines(id), before);
    }

    let reason = "That report was for another change.";
    let run = repo.gdd(&[&void[..], &["--who", "Ada", "--why", reason]].concat());
    assert_eq!(run.code, 0, "{}", run.out);
    let log = repo.log_lines(id);
    let correction = log.last().unwrap();
    assert_eq!(correction["event"], "correction");
    assert_eq!(correction["line"], written.facts["line"]);
    assert_eq!(correction["void"], true);
    assert_eq!(correction["who"], "Ada");
    assert_eq!(correction["why"], reason);

    let note = repo.gdd(&["correct", id, "--line", &line, "More details for the log."]);
    assert_eq!(note.code, 0, "{}", note.out);
    let log = repo.log_lines(id);
    let correction = log.last().unwrap();
    assert_eq!(correction["what"], "More details for the log.");
    assert_eq!(correction["void"], Value::Null);
    assert_eq!(correction["who"], Value::Null);
}
