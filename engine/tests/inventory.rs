mod common;

use common::Repo;

#[test]
fn inventory_measures_two_commands_without_changing_the_blueprint() {
    let repo = Repo::new();
    let before = repo.read("gdd/blueprint.md");
    let head = repo.git(&["rev-parse", "HEAD"]);
    let run = repo.gdd(&[
        "inventory",
        "--command",
        "good=test -f gdd/blueprint.md",
        "--command",
        "bad=echo 'old assertion'; exit 1",
    ]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert_eq!(run.facts["head"], head);
    assert_eq!(run.facts["gates"].as_array().unwrap().len(), 2);
    assert_eq!(run.facts["gates"][0]["passes"], true);
    assert_eq!(run.facts["gates"][1]["same_twice"], true);
    assert_eq!(run.facts["gates"][1]["state"], "reports");
    assert!(run.facts["gates"][0]["seconds"].is_number());
    assert_eq!(run.facts["debt"].as_array().unwrap().len(), 1);
    assert_eq!(run.facts["debt"][0]["what"], "old assertion");
    assert_eq!(repo.read("gdd/blueprint.md"), before);
    let log = repo.log_lines("blueprint");
    assert_eq!(log.last().unwrap()["step"], "inventory");
    assert_eq!(log.last().unwrap()["debt"], run.facts["debt"]);
    let verified = repo.gdd(&["verify", "blueprint"]);
    assert_eq!(verified.code, 0, "{}", verified.out);
}
