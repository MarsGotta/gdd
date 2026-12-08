//! Before the blueprint is first proposed or approved, Prepare records what it looked up, each copy
//! in `gdd/context/` with its source and its date, or why nothing was: proposing from memory is
//! said, never left for the person to guess. Once the blueprint was approved, nothing more is asked.

mod common;
use common::*;
use serde_json::json;

const PREPARE: [&str; 7] = ["step", "blueprint", "prepare", "--result", "proposed", "--file", "gdd/blueprint.md"];
const ASK: [&str; 7] = ["ask", "blueprint", "--of", "blueprint", "Approve the blueprint?", "--message", "/dev/null"];
const APPROVE: [&str; 9] = ["approve", "blueprint", "--of", "blueprint", "--who", "Person", "--where", "conversation", "gdd/blueprint.md"];

/// The person said what the gates should read, and nothing of what Prepare looked up is logged.
fn asked() -> Repo {
    let r = Repo::new();
    assert_eq!(r.gdd(&["ask", "blueprint", "--of", "context", "Is there a design to follow?"]).code, 0);
    assert_eq!(r.gdd(&["answer", "blueprint", "No, nothing"]).code, 0);
    r
}

fn copy(r: &Repo, name: &str, front: &str) -> String {
    let path = format!("gdd/context/{name}");
    r.write(&path, &format!("---\n{front}---\n\nWhat the page said, copied.\n"));
    path
}

fn research(r: &Repo, args: &[&str]) -> Run {
    r.gdd(&[&["step", "blueprint", "research"], args].concat())
}

#[test]
fn proposing_and_approving_wait_for_what_was_looked_up() {
    let r = asked();
    let n = r.gdd(&["next"]);
    assert_eq!(n.facts["research"], "unrecorded", "{}", n.out);
    assert!(n.has("gdd step blueprint research --source"), "{}", n.out);
    for args in [&PREPARE[..], &ASK[..], &APPROVE[..]] {
        let refused = r.gdd(args);
        assert_eq!(refused.code, 1, "{args:?}: {}", refused.out);
        assert_eq!(refused.facts["refused"], "research-unrecorded", "{args:?}: {}", refused.out);
        assert!(refused.has("gdd step blueprint research --source gdd/sources/"), "{}", refused.out);
        assert!(refused.has("gdd step blueprint research --none \""), "{}", refused.out);
    }
    let path = copy(&r, "payments.md", "source: https://example.org/rules\ndate: 2026-11-28\n");
    let step = research(&r, &["--source", &path]);
    assert_eq!(step.code, 0, "{}", step.out);
    assert!(step.facts["to_do"].is_null(), "{}", step.out);
    let line = r.log_lines("blueprint").pop().unwrap();
    let blob = r.git(&["hash-object", &path]);
    assert_eq!(line["event"], "step");
    assert_eq!(line["step"], "research");
    assert_eq!(
        line["sources"],
        json!([{"path": path, "blob": blob, "source": "https://example.org/rules", "date": "2026-11-28"}])
    );
    assert!(line.get("none").is_none() && line.get("report").is_none(), "{line}");
    let n = r.gdd(&["next"]);
    assert!(n.facts.get("research").is_none() && !n.has("step blueprint research"), "{}", n.out);
    for args in [&PREPARE[..], &ASK[..], &APPROVE[..]] {
        let taken = r.gdd(args);
        assert_eq!(taken.code, 0, "{args:?}: {}", taken.out);
    }
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    assert_eq!(v.facts["warnings"], v.facts["blueprint_warnings"].as_array().unwrap().len(), "{}", v.out);
}

#[test]
fn several_sources_go_with_one_flag_or_one_each() {
    let r = asked();
    let a = copy(&r, "a.md", "source: https://example.org/a\ndate: 2026-11-28\n");
    let b = copy(&r, "law/b.md", "source: \"The regulator's guide, page 4\"\ndate: '2026-11-27'\n");
    let c = copy(&r, "c.md", "source: https://example.org/c\ndate: 2026-11-26\n");
    assert_eq!(research(&r, &["--source", &a, &format!("./{b}"), "--source", &c]).code, 0);
    let line = r.log_lines("blueprint").pop().unwrap();
    let paths: Vec<_> = line["sources"].as_array().unwrap().iter().map(|s| s["path"].clone()).collect();
    assert_eq!(paths, vec![json!(a), json!(b), json!(c)]);
    assert_eq!(line["sources"][1]["source"], "The regulator's guide, page 4");
    assert_eq!(line["sources"][1]["date"], "2026-11-27");
}

#[test]
fn nothing_looked_up_says_why_and_is_told_to_the_person() {
    let r = asked();
    let short = research(&r, &["--none", "not needed"]);
    assert_eq!(short.code, 1, "{}", short.out);
    assert_eq!(short.facts["refused"], "bad-reason", "{}", short.out);
    assert!(short.has("--none \"<why nothing was looked up>\""), "{}", short.out);
    let placeholder = research(&r, &["--none", "<why nothing was looked up>"]);
    assert_eq!(placeholder.facts["refused"], "bad-reason", "{}", placeholder.out);
    // One of the two forms, never both and never neither.
    let path = copy(&r, "a.md", "source: https://example.org/a\ndate: 2026-11-28\n");
    assert_eq!(research(&r, &["--source", &path, "--none", "no page would open here"]).code, 2);
    assert_eq!(research(&r, &[]).code, 2);
    assert!(r.log_lines("blueprint").iter().all(|l| l["step"] != "research"));

    let why = "the person knows the area and asked for nothing";
    let none = research(&r, &["--none", why]);
    assert_eq!(none.code, 0, "{}", none.out);
    assert!(none.has(&format!("to do: tell the person, in the message that asks for their approval, that nothing was looked up and why ({why})")), "{}", none.out);
    assert_eq!(none.facts["to_do"].as_array().map(Vec::len), Some(1), "{}", none.out);
    let line = r.log_lines("blueprint").pop().unwrap();
    assert_eq!(line["none"], why);
    assert!(line.get("sources").is_none(), "{line}");
    assert_eq!(r.gdd(&PREPARE).code, 0);
    assert_eq!(r.gdd(&ASK).code, 0);
}

#[test]
fn a_source_is_a_dated_copy_in_gdd_context() {
    let r = asked();
    r.write("notes.md", "---\nsource: https://example.org\ndate: 2026-11-28\n---\n");
    r.write("gdd/context/bare.md", "What the page said, with no front matter.\n");
    let cases = [
        ("notes.md".to_string(), "is not a copy under gdd/sources/ or gdd/context/"),
        ("gdd/context/../notes.md".to_string(), "is not a copy under gdd/sources/ or gdd/context/"),
        ("gdd/sources/../notes.md".to_string(), "is not a copy under gdd/sources/ or gdd/context/"),
        ("gdd/context/missing.md".to_string(), "is not a file in the working copy"),
        ("gdd/context/bare.md".to_string(), "has no front matter"),
        (copy(&r, "no-source.md", "date: 2026-11-28\n"), "has no source:"),
        (copy(&r, "empty-source.md", "source: \"\"\ndate: 2026-11-28\n"), "has no source:"),
        (copy(&r, "template.md", "source: <URL, or where it came from>\ndate: 2026-11-28\n"), "has source: <URL, or where it came from>, which is still the template's"),
        (copy(&r, "no-date.md", "source: https://example.org\n"), "has no date:"),
        (copy(&r, "undated.md", "source: https://example.org\ndate: <YYYY-MM-DD>\n"), "has date: <YYYY-MM-DD>, which is still the template's"),
        (copy(&r, "no-day.md", "source: https://example.org\ndate: 2026-02-30\n"), "which is not a date written YYYY-MM-DD"),
        (copy(&r, "spanish-date.md", "source: https://example.org\ndate: 28/11/2026\n"), "which is not a date written YYYY-MM-DD"),
    ];
    for (path, lacks) in cases {
        let refused = research(&r, &["--source", &path]);
        assert_eq!(refused.code, 1, "{path}: {}", refused.out);
        assert_eq!(refused.facts["refused"], "bad-source", "{path}: {}", refused.out);
        assert!(refused.has(&format!("refused: {path} ")) && refused.has(lacks), "{path}: {}", refused.out);
        assert!(refused.has("assets/context.md"), "{}", refused.out);
    }
    assert!(r.log_lines("blueprint").iter().all(|l| l["step"] != "research"));
}

/// A front matter that YAML can't read says so, with its line, instead of saying that the copy has
/// no source: a value with `: ` in it needs quotes.
#[test]
fn a_source_whose_front_matter_is_not_yaml_names_the_line() {
    let r = asked();
    let path = copy(&r, "raw.md", "source: https://example.org/page (raw: https://raw.example.org/page)\ndate: 2026-11-28\n");
    let refused = research(&r, &["--source", &path]);
    assert_eq!(refused.facts["refused"], "bad-source", "{}", refused.out);
    assert!(refused.has("front matter that is not valid YAML") && refused.has("line 2"), "{}", refused.out);
    assert!(!refused.has("has no source:"), "{}", refused.out);
    assert!(refused.has("in quotes"), "{}", refused.out);
}

/// A blueprint the person approved asks for nothing more: an Adjust or a later Prepare goes as
/// before. An approval a correction voided was never given.
#[test]
fn an_approved_blueprint_needs_no_research() {
    let r = Repo::new();
    let head = "{\"contract\":\"gdd/1\",\"brief\":\"blueprint\",";
    let log = [
        format!("{head}\"ts\":\"2026-11-01T08:50:00Z\",\"event\":\"ask\",\"of\":\"context\",\"what\":\"Anything to read?\"}}"),
        format!("{head}\"ts\":\"2026-11-01T08:55:00Z\",\"event\":\"answer\",\"of\":\"context\",\"what\":\"No\",\"ask\":1}}"),
        format!("{head}\"ts\":\"2026-11-01T09:30:00Z\",\"event\":\"approval\",\"who\":\"Mar\",\"of\":\"blueprint\",\"version\":1,\"files\":{{}},\"where\":\"commit\"}}"),
    ];
    r.write("gdd/log/blueprint.jsonl", &(log.join("\n") + "\n"));
    let n = r.gdd(&["next"]);
    assert!(n.facts.get("research").is_none() && !n.has("step blueprint research"), "{}", n.out);
    for args in [&PREPARE[..], &ASK[..], &APPROVE[..]] {
        let taken = r.gdd(args);
        assert_eq!(taken.code, 0, "{args:?}: {}", taken.out);
    }
    assert_eq!(r.gdd(&["verify", "blueprint"]).facts["errors"], 0);

    let voided = format!("{head}\"ts\":\"2026-11-01T09:40:00Z\",\"event\":\"correction\",\"line\":3,\"what\":\"written by mistake\",\"void\":true}}");
    r.write("gdd/log/blueprint.jsonl", &(log.join("\n") + "\n" + &voided + "\n"));
    assert_eq!(r.gdd(&ASK).facts["refused"], "research-unrecorded");
    assert_eq!(r.gdd(&["next"]).facts["research"], "unrecorded");
}

/// A log with the question of its approval asked before this rule, and still waiting: the
/// approval waits for the research step, which ends no question.
#[test]
fn a_waiting_question_of_approval_waits_for_the_research() {
    let r = asked();
    r.write(
        "gdd/log/blueprint.jsonl",
        &(r.read("gdd/log/blueprint.jsonl")
            + "{\"contract\":\"gdd/1\",\"ts\":\"2026-11-01T09:00:00Z\",\"brief\":\"blueprint\",\"event\":\"ask\",\"of\":\"blueprint\",\"what\":\"Do you approve it?\"}\n"),
    );
    assert_eq!(r.gdd(&APPROVE).facts["refused"], "research-unrecorded");
    let none = research(&r, &["--none", "no page would open from this machine"]);
    assert_eq!(none.code, 0, "{}", none.out);
    assert_eq!(r.gdd(&["waiting"]).facts["waiting"].as_array().map(Vec::len), Some(1));
    let yes = r.gdd(&APPROVE);
    assert_eq!(yes.code, 0, "{}", yes.out);
}

/// A copy that changed after the step recorded it is said, and the log is still right.
#[test]
fn verify_warns_of_a_copy_changed_after_it_was_recorded() {
    let r = asked();
    let path = copy(&r, "a.md", "source: https://example.org/a\ndate: 2026-11-28\n");
    assert_eq!(research(&r, &["--source", &path]).code, 0);
    r.write(&path, "---\nsource: https://example.org/a\ndate: 2026-11-29\n---\n\nRead again.\n");
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!(v.code, 0, "{}", v.out);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    let found = v.facts["findings"].as_array().unwrap();
    assert!(found.iter().any(|f| f["code"] == "research-source" && f["level"] == "warning"), "{}", v.out);
    assert!(v.has(&format!("{path} is no longer the copy the research step recorded")), "{}", v.out);
    // A copy taken away is said the same way.
    std::fs::remove_file(r.path(&path)).unwrap();
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    assert!(v.has("research-source"), "{}", v.out);
}

/// What Prepare read for the plan has a folder of its own, which no judgment loads: the sector's
/// rules and the tools' pages would fill the prompt of the goals judgment.
#[test]
fn a_source_can_be_kept_in_gdd_sources() {
    let r = asked();
    let path = "gdd/sources/law/rules.md";
    r.write(path, "---\nsource: https://example.org/rules\ndate: 2026-11-28\n---\n\nWhat the regulation says.\n");
    let step = research(&r, &["--source", path]);
    assert_eq!(step.code, 0, "{}", step.out);
    assert_eq!(r.log_lines("blueprint").pop().unwrap()["sources"][0]["path"], path);
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    assert!(!v.has("research-source"), "{}", v.out);
}

/// Copies recorded in gdd/context/ and moved since to gdd/sources/ as they were are still the
/// copies the step recorded.
#[test]
fn copies_moved_to_gdd_sources_are_still_the_recorded_ones() {
    let r = asked();
    let path = copy(&r, "law/rules.md", "source: https://example.org/rules\ndate: 2026-11-28\n");
    assert_eq!(research(&r, &["--source", &path]).code, 0);
    std::fs::create_dir_all(r.path("gdd/sources/law")).unwrap();
    std::fs::rename(r.path(&path), r.path("gdd/sources/law/rules.md")).unwrap();
    let v = r.gdd(&["verify", "blueprint"]);
    assert_eq!(v.facts["errors"], 0, "{}", v.out);
    assert!(!v.has("research-source"), "{}", v.out);
}

/// A new project's context question and research come before its plan, as gdd-prepare orders
/// them: both are recorded before gdd/gates.yaml exists, and what needs the plan still waits for it.
#[test]
fn the_context_and_the_research_are_recorded_before_the_plan_exists() {
    let r = Repo::new();
    std::fs::remove_file(r.path("gdd/blueprint.md")).unwrap();
    r.commit("Start with the idea alone");
    assert_eq!(r.gdd(&["next"]).facts["research"], "unrecorded");
    let ask = r.gdd(&["ask", "blueprint", "--of", "context", "Is there a design to follow?"]);
    assert_eq!(ask.code, 0, "{}", ask.out);
    let answer = r.gdd(&["answer", "blueprint", "No, nothing"]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    let path = "gdd/sources/tools.md";
    r.write(path, "---\nsource: https://example.org/tools\ndate: 2026-11-28\n---\n\nThe area's tools.\n");
    let step = research(&r, &["--source", path]);
    assert_eq!(step.code, 0, "{}", step.out);
    let n = r.gdd(&["next"]);
    assert!(n.facts.get("research").is_none() && !n.has("step blueprint research"), "{}", n.out);
    let prepare = r.gdd(&["step", "blueprint", "prepare", "--result", "proposed", "--file", "AGENTS.md"]);
    assert_eq!(prepare.code, 2, "{}", prepare.out);
    assert!(prepare.has("gdd/gates.yaml"), "{}", prepare.out);
    assert!(r.log_lines("blueprint").iter().all(|l| l["step"] != "prepare"));
}

#[test]
fn the_help_of_step_names_research() {
    let o = std::process::Command::new(BIN).args(["step", "--help"]).output().unwrap();
    let help = String::from_utf8_lossy(&o.stdout);
    assert!(help.contains("research, prepare, adjust, exam or explore"), "{help}");
    assert!(help.contains("--source") && help.contains("--none"), "{help}");
}

/// The message that asks for the first approval of the blueprint is counted before it is sent:
/// one past 250 words is approved without being read.
#[test]
fn the_first_approval_of_the_blueprint_is_asked_in_250_words_at_most() {
    let r = asked();
    assert_eq!(research(&r, &["--none", "the person knows the area"]).code, 0);
    assert_eq!(r.gdd(&PREPARE).code, 0);
    let uncounted = r.gdd(&["ask", "blueprint", "--of", "blueprint", "Approve the blueprint?"]);
    assert_eq!(uncounted.facts["refused"], "message-uncounted", "{}", uncounted.out);
    let long = r.approval_message(251);
    let too_long = r.gdd(&["ask", "blueprint", "--of", "blueprint", "Approve the blueprint?", "--message", &long]);
    assert_eq!(too_long.facts["refused"], "too-long", "{}", too_long.out);
    assert!(too_long.has("has 251 words"), "{}", too_long.out);
    let short = r.approval_message(250);
    let asked = r.gdd(&["ask", "blueprint", "--of", "blueprint", "Approve the blueprint?", "--message", &short]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(asked.has("to do: send the person") && asked.has("250 words, with nothing before it or after it"), "{}", asked.out);
    let ask = r.log_lines("blueprint").into_iter().rfind(|e| e["event"] == "ask").unwrap();
    assert_eq!(ask["words"], json!(250));
    // Once a blueprint was approved, a later question about it isn't counted.
    assert_eq!(r.gdd(&APPROVE).code, 0, "approved");
    let later = r.gdd(&["ask", "blueprint", "--of", "blueprint", "Approve the change to the blueprint?"]);
    assert_eq!(later.code, 0, "{}", later.out);
}
