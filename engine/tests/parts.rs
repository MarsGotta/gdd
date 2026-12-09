//! Before the first brief of a change above green, whether its request is one thing or parts is
//! decided in writing (decision 178): the person's answer to a question of parts in its log, why
//! it is one thing with `--one-thing`, or with `--part-of` the change whose log holds that answer.
//! Green, a fix and a later version of a brief need nothing, and a log written before reads as it
//! did.

mod common;
use common::*;
use serde_json::json;

const CORE: &str = "src/core/app.txt";
const PAY: &str = "src/pay/pay.txt";

fn brief(r: &Repo, id: &str, files: &[String; 2], path: &str, extra: &[&str]) -> Run {
    let mut args = vec!["brief", id, &files[0], &files[1], "--paths", path, "--goal", r.fixture_goal()];
    args.extend_from_slice(extra);
    r.gdd_as_is(&args)
}

fn last_brief(r: &Repo, id: &str) -> serde_json::Value {
    r.log_lines(id).into_iter().rfind(|l| l["step"] == "brief").expect("a brief step")
}

#[test]
fn a_first_brief_above_green_is_refused_until_its_parts_are_decided() {
    let r = Repo::new();
    // Red and the project's first change, only the person's answer will do (decision 368).
    let files = sealed_brief(&r, "r1");
    let red = brief(&r, "r1", &files, PAY, &[]);
    assert_eq!(red.facts["refused"], "parts-undecided", "{}", red.out);
    assert!(red.has("is the person's to say"), "{}", red.out);
    for (id, path) in [("y1", CORE)] {
        let files = sealed_brief(&r, id);
        let refused = brief(&r, id, &files, path, &[]);
        assert_eq!(refused.code, 1, "{}", refused.out);
        assert_eq!(refused.facts["refused"], "parts-undecided", "{}", refused.out);
        for form in [
            format!("gdd ask {id} --of parts \"<the proposal, in a line>\""),
            format!("gdd answer {id} \"<their words>\""),
            format!("gdd brief {id} {} {} --paths {path} --goal fixture-goal --one-thing \"<why it is one thing>\"", files[0], files[1]),
            format!("gdd brief {id} {} {} --paths {path} --goal fixture-goal --part-of <the change whose log holds their answer>", files[0], files[1]),
        ] {
            assert!(refused.has(&form), "{form}: {}", refused.out);
        }
        assert!(r.log_lines(id).iter().all(|l| l["step"] != "brief"), "{id}");
    }
}

#[test]
fn the_persons_answer_to_a_question_of_parts_is_enough_whatever_it_says() {
    let r = Repo::new();
    let files = sealed_brief(&r, "y1");
    let asked = r.gdd(&["ask", "y1", "--of", "parts", "First the search by name, then the filters?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    assert!(asked.has("when they answer: gdd answer y1 \"<their words>\""), "{}", asked.out);
    // While it waits, nothing is briefed, also with a reason of the agent's.
    for extra in [&[][..], &["--one-thing", "the person asked for it whole"][..]] {
        let waits = brief(&r, "y1", &files, CORE, extra);
        assert_eq!(waits.code, 1, "{}", waits.out);
        assert_eq!(waits.facts["refused"], "needs-person", "{}", waits.out);
        assert!(waits.has("the question of parts of line 2 waits for the person"), "{}", waits.out);
        assert!(waits.has("gdd answer y1 \"<their words>\""), "{}", waits.out);
    }
    assert_eq!(r.gdd(&["waiting"]).facts["waiting"].as_array().map(Vec::len), Some(1));
    assert_eq!(r.gdd(&["answer", "y1", "No, all of it at once"]).code, 0);
    let briefed = brief(&r, "y1", &files, CORE, &[]);
    assert_eq!(briefed.code, 0, "{}", briefed.out);
    assert_eq!(last_brief(&r, "y1")["parts"], json!({"asked": asked.facts["line"]}));
    let v = r.gdd(&["verify", "y1"]);
    assert_eq!((v.facts["errors"].clone(), v.facts["warnings"].clone()), (json!(0), json!(0)), "{}", v.out);
}

#[test]
fn a_question_of_parts_goes_in_a_change_and_is_asked_once_before_its_first_brief() {
    let r = Repo::new();
    for id in ["blueprint", "standing-checks"] {
        let refused = r.gdd(&["ask", id, "--of", "parts", "Two parts?"]);
        assert_eq!(refused.facts["refused"], "out-of-order", "{id}: {}", refused.out);
    }
    parts_answered(&r, "y1", "Yes, those two");
    let again = r.gdd(&["ask", "y1", "--of", "parts", "Three parts, then?"]);
    assert_eq!(again.facts["refused"], "already-answered", "{}", again.out);
    assert!(again.has("Yes, those two"), "{}", again.out);
}

#[test]
fn a_sealed_brief_can_keep_its_id_and_agree_to_one_new_part() {
    let r = Repo::new();
    let id = "search";
    let files = sealed_brief(&r, id);
    let original = format!("{}\n    @brief:{id} @id:{id}-2\n    Scenario: It also returns filters\n      Given the app\n      When I open search\n      Then filters appear\n", ok_feature(id));
    r.write(&files[1], &original);
    assert_eq!(r.gdd(&["seal", id, &files[1]]).code, 0);
    parts_answered(&r, id, "Keep it whole for now");
    assert_eq!(brief(&r, id, &files, CORE, &[]).code, 0);

    let asked = r.gdd(&["ask", id, "--of", "parts", "Keep search and deliver filters later?"]);
    assert_eq!(asked.code, 0, "{}", asked.out);
    let waiting = brief(&r, id, &files, CORE, &[]);
    assert_eq!(waiting.facts["refused"], "needs-person", "{}", waiting.out);
    let decided = r.gdd(&["answer", id, "Yes, search first", "--part", "filters"]);
    assert_eq!(decided.code, 0, "{}", decided.out);
    assert_eq!(r.log_lines(id).last().unwrap()["parts"], json!([id, "filters"]));
    assert_eq!(r.read(&files[1]), original);

    let next = r.gdd(&["next", id]);
    assert_eq!(next.facts["state"]["next"]["step"], "brief", "{}", next.out);
    assert!(next.has("gdd seal search") && next.has("gdd brief search"), "{}", next.out);
    assert!(!next.has("Propose parts"), "{}", next.out);
    let checks = r.gdd(&["launch", id, "checks"]);
    assert_eq!(checks.facts["refused"], "parts-revision", "{}", checks.out);

    r.write(&files[1], &ok_feature(id));
    assert_eq!(r.gdd(&["seal", id, &files[1]]).code, 0);
    let revised = brief(&r, id, &files, CORE, &[]);
    assert_eq!(revised.code, 0, "{}", revised.out);
    assert_eq!(last_brief(&r, id)["version"], 2);
    assert_eq!(last_brief(&r, id)["parts"], json!({"asked": asked.facts["line"]}));
    let again = r.gdd(&["ask", id, "--of", "parts", "Split again?"]);
    assert_eq!(again.facts["refused"], "already-answered", "{}", again.out);
    let child = [brief_md(&r, "filters"), "features/filters.feature".into()];
    r.write(&child[1], &format!("Feature: Filters\n  Rule: Search returns filters\n{}", original.strip_prefix(&ok_feature(id)).unwrap().trim_start_matches('\n').replace("@brief:search", "@brief:filters")));
    assert_eq!(r.gdd(&["seal", "filters", &child[0], &child[1]]).code, 0);
    assert_eq!(brief(&r, "filters", &child, CORE, &["--part-of", id]).code, 0);
    assert_eq!(r.gdd(&["verify", id, "filters"]).facts["errors"], 0);
}

#[test]
fn one_thing_says_why_in_a_line_of_three_words_or_more() {
    let r = Repo::new();
    let files = sealed_brief(&r, "y1");
    for why in ["one thing", "<why it is one thing>", "   "] {
        let refused = brief(&r, "y1", &files, CORE, &["--one-thing", why]);
        assert_eq!(refused.code, 1, "{why}: {}", refused.out);
        assert_eq!(refused.facts["refused"], "bad-reason", "{why}: {}", refused.out);
        assert!(refused.has("--one-thing \"<why it is one thing>\""), "{}", refused.out);
        assert!(!refused.has(&format!("--one-thing '{why}'")), "{}", refused.out);
    }
    let why = "a detail it can't be used without";
    let briefed = brief(&r, "y1", &files, CORE, &["--one-thing", why]);
    assert_eq!(briefed.code, 0, "{}", briefed.out);
    assert_eq!(last_brief(&r, "y1")["parts"], json!({"one_thing": why}));
    assert_eq!(r.gdd(&["verify", "y1"]).facts["errors"], 0);
}

#[test]
fn part_of_names_a_change_whose_question_of_parts_was_answered() {
    let r = Repo::new();
    let files = sealed_brief(&r, "y1");
    let unasked = brief(&r, "y1", &files, CORE, &["--part-of", "search"]);
    assert_eq!(unasked.facts["refused"], "parts-undecided", "{}", unasked.out);
    assert!(unasked.has("the log of search holds no answer to a question of parts"), "{}", unasked.out);
    assert!(unasked.has("gdd ask y1 --of parts"), "{}", unasked.out);
    assert_eq!(r.gdd(&["ask", "search", "--of", "parts", "Name first, then filters?"]).code, 0);
    let waits = brief(&r, "y1", &files, CORE, &["--part-of", "search"]);
    assert_eq!(waits.facts["refused"], "needs-person", "{}", waits.out);
    assert!(waits.has("gdd answer search \"<their words>\""), "{}", waits.out);
    assert_eq!(r.gdd(&["answer", "search", "Yes", "--part", "search", "--part", "y1"]).code, 0);
    for wrong in [&["--part-of", "Not an id"][..], &["--part-of", "search", "--one-thing", "the person asked for it whole"][..]] {
        assert_eq!(brief(&r, "y1", &files, CORE, wrong).code, 2, "{wrong:?}");
    }
    let briefed = brief(&r, "y1", &files, CORE, &["--part-of", "search"]);
    assert_eq!(briefed.code, 0, "{}", briefed.out);
    assert_eq!(last_brief(&r, "y1")["parts"], json!({"part_of": "search"}));
    assert_eq!(r.gdd(&["verify", "y1"]).facts["errors"], 0);
}

#[test]
fn green_a_fix_and_a_later_version_need_nothing() {
    let r = Repo::new();
    let green = r.gdd_as_is(&["brief", "g1", "--paths", "src/ui/page.txt", "--goal", r.fixture_goal()]);
    assert_eq!(green.code, 0, "{}", green.out);
    assert!(last_brief(&r, "g1").get("parts").is_none());

    // A shipped change, as its log says it, and a yellow fix of it.
    let base = r.git(&["rev-parse", "HEAD"]);
    let head = "{\"contract\":\"gdd/1\",\"brief\":\"g0\",";
    r.write("gdd/log/g0.jsonl", &format!(
        "{head}\"ts\":\"2026-11-01T09:00:00Z\",\"event\":\"step\",\"step\":\"brief\",\"version\":1,\"report\":{{\"skill\":\"gdd-brief\",\"result\":\"green\"}},\"color\":{{\"base\":\"{base}\",\"color\":\"green\"}},\"files\":{{}}}}\n{head}\"ts\":\"2026-11-01T10:00:00Z\",\"event\":\"step\",\"step\":\"ship\",\"where\":\"main\"}}\n"
    ));
    let files = sealed_brief(&r, "y2");
    let fix = brief(&r, "y2", &files, CORE, &["--fixes", "g0"]);
    assert_eq!(fix.code, 0, "{}", fix.out);
    assert!(last_brief(&r, "y2").get("parts").is_none());

    // A later version, of a change briefed before the layer asked, as of one briefed since.
    let files = sealed_brief(&r, "y1");
    assert_eq!(brief(&r, "y1", &files, CORE, &["--one-thing", ONE_THING]).code, 0);
    let next = r.gdd(&["next", "y1"]).facts["state"]["next"].clone();
    let log = r.read("gdd/log/y1.jsonl");
    r.write("gdd/log/y1.jsonl", &log.replace(&format!(",\"parts\":{{\"one_thing\":\"{ONE_THING}\"}}"), ""));
    assert!(!r.read("gdd/log/y1.jsonl").contains("parts"));
    assert_eq!(r.gdd(&["next", "y1"]).facts["state"]["next"], next);
    assert!(next["command"].as_str().is_some_and(|c| c.starts_with("gdd ask y1 --of brief")), "{next}");
    r.write(&files[0], "# y1, version 2\n");
    assert_eq!(r.gdd(&["seal", "y1", &files[0]]).code, 0);
    let again = brief(&r, "y1", &files, CORE, &[]);
    assert_eq!(again.code, 0, "{}", again.out);
    assert_eq!(last_brief(&r, "y1")["version"], 2);
    assert!(last_brief(&r, "y1").get("parts").is_none());
    // What a later version is given about it is said and left out.
    let told = brief(&r, "y1", &files, CORE, &["--one-thing", "the person asked for it whole"]);
    assert_eq!(told.code, 0, "{}", told.out);
    assert!(told.has("--one-thing and --part-of are for the first brief of a change"), "{}", told.out);
    assert!(last_brief(&r, "y1").get("parts").is_none());
    assert_eq!(r.gdd(&["verify", "y1"]).facts["errors"], 0);
}

#[test]
fn the_metrics_say_how_each_first_brief_took_its_request() {
    let r = Repo::new();
    assert_eq!(r.gdd(&["ask", "y1", "--of", "parts", "Two parts?"]).code, 0);
    assert_eq!(r.gdd(&["answer", "y1", "Yes", "--part", "y1", "--part", "y3"]).code, 0);
    for (id, extra) in [("y1", &[][..]), ("y2", &["--one-thing", ONE_THING][..]), ("y3", &["--part-of", "y1"][..])] {
        let files = sealed_brief(&r, id);
        assert_eq!(brief(&r, id, &files, CORE, extra).code, 0, "{id}");
    }
    assert_eq!(r.gdd_as_is(&["brief", "g1", "--paths", "src/ui/page.txt", "--goal", r.fixture_goal()]).code, 0);
    let m = r.gdd(&["metrics", "--all", "--format", "json"]);
    let all: serde_json::Value = serde_json::from_str(&m.out).unwrap();
    let rows = all["tables"]["changes"].as_array().unwrap();
    let of = |id: &str| rows.iter().find(|c| c["change"] == id).unwrap()["parts"].clone();
    assert_eq!([of("y1"), of("y2"), of("y3"), of("g1")], [json!("asked"), json!("one_thing"), json!("part_of"), json!(null)]);
    let asks = all["tables"]["asks"].as_array().unwrap();
    assert!(asks.iter().any(|a| a["change"] == "y1" && a["kind"] == "parts"), "{asks:?}");
}

#[test]
fn the_help_names_the_flags_and_the_kind() {
    let help = |args: &[&str]| {
        let o = std::process::Command::new(BIN).args(args).output().unwrap();
        String::from_utf8_lossy(&o.stdout).to_string()
    };
    let brief = help(&["brief", "--help"]);
    assert!(brief.contains("--one-thing") && brief.contains("--part-of"), "{brief}");
    let ask = help(&["ask", "--help"]);
    assert!(ask.contains("parts"), "{ask}");
}

/// `gdd color`, the first thing run for a change, says it before anything of its brief is written.
#[test]
fn the_color_of_a_change_says_to_decide_its_parts_before_its_brief_is_written() {
    let r = Repo::new();
    let c = r.gdd(&["color", "y1", "--paths", CORE]);
    assert_eq!(c.code, 0, "{}", c.out);
    assert!(c.has("to do: before you write its brief, decide whether the request is one thing or holds several things of value to whoever uses the product"), "{}", c.out);
    for way in ["gdd ask y1 --of parts \"<the proposal, in a line>\"", "gdd answer y1 \"<their words>\"", "--one-thing \"<why it is one thing>\"", "--part-of <the change whose log holds their answer>"] {
        assert!(c.has(way), "{way}: {}", c.out);
    }
    assert_eq!(c.facts["parts"], "undecided", "{}", c.out);
    assert_eq!(c.facts["to_do"].as_array().map(Vec::len), Some(1), "{}", c.out);
    // A question that waits is said as waiting.
    assert_eq!(r.gdd(&["ask", "y3", "--of", "parts", "Two parts?"]).code, 0);
    let waits = r.gdd(&["color", "y3", "--paths", CORE]);
    assert!(waits.has("to do: the question of parts of line 1 waits for the person: record their answer, whatever it is, before you write its brief: gdd answer y3 \"<their words>\""), "{}", waits.out);
    // Green, no change named, parts decided, and a change already briefed hear nothing of it.
    parts_answered(&r, "y2", "Yes");
    let files = sealed_brief(&r, "y4");
    assert_eq!(brief(&r, "y4", &files, CORE, &["--one-thing", ONE_THING]).code, 0);
    for args in [&["color", "g1", "--paths", "src/ui/page.txt"][..], &["color", "--paths", CORE][..], &["color", "y2", "--paths", CORE][..], &["color", "y4", "--paths", CORE][..]] {
        let quiet = r.gdd(args);
        assert_eq!(quiet.code, 0, "{args:?}: {}", quiet.out);
        assert!(!quiet.has("one thing or holds several") && quiet.facts.get("parts").is_none(), "{args:?}: {}", quiet.out);
    }
}

#[test]
fn only_the_parts_named_in_the_answer_can_be_briefed() {
    let r = Repo::new();
    let files = sealed_brief(&r, "footer");
    for (parent, words) in [("texts", "No. Quiero que ambos textos se entreguen juntos"), ("pages", "Ja, diese beiden")] {
        assert_eq!(r.gdd(&["ask", parent, "--of", "parts", "Two parts?"]).code, 0);
        let mut args = vec!["answer", parent, words];
        if parent == "pages" {
            args.extend(["--part", "header", "--part", "footer"]);
        }
        assert_eq!(r.gdd(&args).code, 0);
        let result = brief(&r, "footer", &files, CORE, &["--part-of", parent]);
        if parent == "texts" {
            assert_eq!(result.facts["refused"], "part-not-agreed", "{}", result.out);
            assert!(r.log_lines("footer").iter().all(|line| line["step"] != "brief"));
            let whole = sealed_brief(&r, parent);
            assert_eq!(brief(&r, parent, &whole, CORE, &[]).code, 0);
        } else {
            assert_eq!(result.code, 0, "{}", result.out);
            let extra = sealed_brief(&r, "extra");
            let denied = brief(&r, "extra", &extra, CORE, &["--part-of", parent]);
            assert_eq!(denied.facts["refused"], "part-not-agreed", "{}", denied.out);
        }
    }
}

#[test]
fn correcting_the_split_to_whole_reopens_the_parent_only() {
    let r = Repo::new();
    let files = sealed_brief(&r, "texts");
    assert_eq!(r.gdd(&["ask", "texts", "--of", "parts", "Two parts?"]).code, 0);
    let answer = r.gdd(&["answer", "texts", "Those two", "--part", "header", "--part", "footer"]);
    assert_eq!(answer.code, 0, "{}", answer.out);
    assert_eq!(brief(&r, "texts", &files, CORE, &[]).facts["refused"], "part-not-agreed");
    let line = answer.facts["line"].to_string();
    assert_eq!(r.gdd(&["correct", "texts", "--void", "--line", &line, "--who", "P", "--why", "Keep the request whole"]).code, 0);
    assert_eq!(r.gdd(&["answer", "texts", "Both at once"]).code, 0);
    assert_eq!(brief(&r, "texts", &files, CORE, &[]).code, 0);
    let part = sealed_brief(&r, "footer");
    assert_eq!(brief(&r, "footer", &part, CORE, &["--part-of", "texts"]).facts["refused"], "part-not-agreed");
}

#[test]
fn a_legacy_parts_answer_names_its_correction_before_briefing_a_child() {
    let r = Repo::new();
    let words = "Yes, split them like that";
    assert_eq!(r.gdd(&["ask", "texts", "--of", "parts", "Header and footer?"]).code, 0);
    let reply = r.gdd(&["answer", "texts", words]);
    let line = reply.facts["line"].as_u64().unwrap().to_string();
    let path = "gdd/log/texts.jsonl";
    let log = r.read(path);
    assert!(log.contains("\"parts\":[]"));
    r.write(path, &log.replace(",\"parts\":[]", ""));
    let files = sealed_brief(&r, "footer");
    let child = || brief(&r, "footer", &files, CORE, &["--part-of", "texts"]);
    let refused = child();
    assert_eq!(refused.facts["refused"], "part-not-agreed");
    assert!(refused.has(&format!("gdd correct texts --line {line} --void")), "{}", refused.out);
    assert!(refused.has("gdd answer texts") && refused.has("--part"), "{}", refused.out);
    assert_eq!(r.gdd(&["correct", "texts", "--line", &line, "--void", "--who", "P", "--why", "Name the parts agreed in this answer"]).code, 0);
    assert_eq!(r.gdd(&["answer", "texts", words, "--part", "header", "--part", "footer"]).code, 0);
    assert_eq!(child().code, 0);
}

#[test]
fn on_red_the_projects_first_change_goes_whole_only_on_the_persons_word() {
    // Decision 368: before the project ships a new change, a red first brief needs the person's
    // answer, asked with how many scenarios it holds; a reason of the orchestrator's is not enough.
    let r = Repo::new();
    let files = sealed_brief(&r, "r1");
    let refused = brief(&r, "r1", &files, PAY, &["--one-thing", "the person asked for it whole"]);
    assert_eq!(refused.code, 1, "{}", refused.out);
    assert_eq!(refused.facts["refused"], "parts-undecided", "{}", refused.out);
    assert!(refused.has("r1 is red with 1 scenario and the project's first change"), "{}", refused.out);
    assert!(refused.has("gdd ask r1 --of parts \"1 scenario, red: <the proposal, in a line>\""), "{}", refused.out);
    assert!(r.log_lines("r1").iter().all(|l| l["step"] != "brief"));
    // So does red work of another nature, and yellow.
    let tidy = sealed_brief(&r, "t1");
    let other = brief(&r, "t1", &tidy, PAY, &["--nature", "tidy", "--one-thing", "the person asked for it whole"]);
    assert_ne!(other.facts["refused"], "parts-undecided", "{}", other.out);
    let yellow = sealed_brief(&r, "y1");
    let kept = brief(&r, "y1", &yellow, CORE, &["--one-thing", "the person asked for it whole"]);
    assert_eq!(kept.code, 0, "{}", kept.out);
    // Their answer, whatever it says, lets the red one go.
    let asked = parts_answered(&r, "r1", "No, all of it at once");
    let briefed = brief(&r, "r1", &files, PAY, &[]);
    assert_eq!(briefed.code, 0, "{}", briefed.out);
    assert_eq!(last_brief(&r, "r1")["parts"], json!({"asked": asked.facts["line"]}));
}

#[test]
fn past_the_plans_scenarios_per_change_a_new_change_goes_whole_only_on_the_persons_word() {
    // Decision 373: past the cap, the person hears how many scenarios it holds; under it, the
    // orchestrator's reason still holds.
    let r = Repo::new();
    let plan = r.read("gdd/blueprint.md");
    let capped = plan.replacen("limits:\n", "limits:\n  scenarios_per_change: 1\n", 1);
    assert_ne!(plan, capped, "the fixture plan has limits");
    r.write("gdd/blueprint.md", &capped);
    r.commit("Cap the scenarios of a change");
    r.approve_fixture_plan();
    let files = sealed_brief(&r, "y1");
    r.write(&files[1], &format!("{}\n    @brief:y1 @id:y1-2\n    Scenario: It says ok again\n      Given the app\n      When I read its status again\n      Then it says ok\n", ok_feature("y1")));
    assert_eq!(r.gdd(&["seal", "y1", &files[0], &files[1]]).code, 0);
    let refused = brief(&r, "y1", &files, CORE, &["--one-thing", "the person asked for it whole"]);
    assert_eq!(refused.facts["refused"], "parts-undecided", "{}", refused.out);
    assert!(refused.has("y1 is yellow with 2 scenarios, past the plan's 1 scenarios per change"), "{}", refused.out);
    assert!(refused.has("gdd ask y1 --of parts \"2 scenarios, yellow: <the proposal, in a line>\""), "{}", refused.out);
    parts_answered(&r, "y1", "Keep it whole");
    let briefed = brief(&r, "y1", &files, CORE, &[]);
    assert_eq!(briefed.code, 0, "{}", briefed.out);
}
