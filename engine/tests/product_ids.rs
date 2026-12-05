//! Product work cannot get the project log or one of the logs where checks are set up.
mod common;
use common::*;

#[test]
fn product_ids_leave_the_project_and_setup_logs_alone() {
    let r = Repo::new();
    for id in ["blueprint", "standing-checks-title", "gates-title"] {
        let add = r.gdd(&["backlog", "add", id, "--what", "Rename the page title", "--color", "green"]);
        assert_ne!(add.code, 0, "{id}: {}", add.out);
        let brief = r.gdd_as_is(&["brief", id, "--paths", "src/ui/page.txt", "--request", "Correct the title"]);
        assert_ne!(brief.code, 0, "{id}: {}", brief.out);
        assert!(r.log_lines(id).iter().all(|line| line["step"] != "brief"));
    }
    let setup = r.gdd(&["backlog", "add", "gates-title", "--setup", "--what", "Try the gate", "--color", "green"]);
    assert_eq!(setup.code, 0, "{}", setup.out);
}

#[test]
fn verify_identifies_a_product_brief_already_written_to_the_blueprint_log() {
    let r = Repo::new();
    let brief = r.gdd_as_is(&["brief", "title", "--nature", "tidy", "--paths", "src/ui/page.txt"]);
    assert_eq!(brief.code, 0, "{}", brief.out);
    let log = r.read("gdd/log/title.jsonl").replace("\"brief\":\"title\"", "\"brief\":\"blueprint\"");
    r.write("gdd/log/blueprint.jsonl", &log);
    let verify = r.gdd(&["verify", "blueprint"]);
    assert_eq!(verify.code, 1, "{}", verify.out);
    assert!(verify.has("brief") && verify.has("project"), "{}", verify.out);
}

#[test]
fn a_backlog_item_cannot_link_to_a_reserved_brief() {
    let r = Repo::new();
    let before = r.read("gdd/backlog.md");
    for id in ["blueprint", "standing-checks", "gates-core", "adjust-tests-yellow", "explore-ui", "harden-ui"] {
        let result = r.gdd(&["backlog", "briefed", "y1", "--brief", id]);
        assert_eq!(result.facts["refused"], "reserved-id", "{id}: {}", result.out);
    }
    assert_eq!(r.read("gdd/backlog.md"), before);
    assert_eq!(r.gdd(&["backlog", "briefed", "y1", "--brief", "new-title"]).code, 0);
}
