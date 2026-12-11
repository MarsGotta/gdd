//! What waits for the person, across every log.

use super::*;

pub(super) fn role_questions(
    entries: &[Entry],
) -> impl Iterator<Item = (usize, &Value, Option<(usize, &Value)>)> {
    let events = log::events(entries);
    let brief = events.iter().rev().find(|(_, event)| step(event) == "brief").map(|(line, _)| *line);
    let answers: std::collections::BTreeMap<_, _> = events
        .iter()
        .filter_map(|(line, event)| {
            (log::kind(event) == "answer").then_some(())?;
            Some((event["question"].as_u64()? as usize, (*line, *event)))
        })
        .collect();
    events
        .into_iter()
        .filter_map(|(line, event)| {
            if log::kind(event) == "question" {
                Some((line, event))
            } else {
                event.get("role_question").map(|question| (line, question))
            }
        })
        .filter(move |(line, event)| event["brief_reading"] != true || brief.is_none_or(|brief| brief < *line))
        .map(move |(line, event)| (line, event, answers.get(&line).copied()))
}

pub(super) fn protected_question(l: &Loaded, words: &str) -> R<bool> {
    let p = &l.state.progress;
    let view = &l.state.git;
    let mut paths = p.paths.clone();
    if let Some(base) = view.main_tip.as_deref().or(p.base.as_deref()) {
        let root = &l.project.root;
        for head in [view.head.as_deref(), view.seal_tip.as_deref()]
            .into_iter()
            .flatten()
        {
            let from = git::merge_base(root, base, head).unwrap_or_else(|| base.to_owned());
            paths.extend(
                git::diff_names(root, &from, head)
                    .map_err(Fail::usage)?
                    .into_iter()
                    .filter(|file| {
                        !p.brief_files.contains_key(file) && !crate::judged::is_bookkeeping(file)
                    }),
            );
        }
    }
    paths.extend(
        report::blocker_words(words)
            .filter_map(report::blocker_file)
            .filter_map(|path| color::clean_path(path).ok()),
    );
    super::sealing::protected(l, &paths).map_err(Fail::usage)
}

fn person_owns_scenario(l: &Loaded, file: &str, blob: &str, case: Option<&str>) -> R<bool> {
    let p = &l.state.progress;
    if p.scenarios_confirmed || p.protected_scenarios() {
        return Ok(true);
    }
    let mut versions = std::collections::BTreeSet::from([blob]);
    for (_, event) in log::events(&l.entries).into_iter().rev() {
        match log::kind(event) {
            "approval" if event["of"] == "brief" => {
                if event["files"].as_object().and_then(|files| crate::project::approved_file(files, file))
                    .is_some_and(|approved| versions.contains(approved))
                {
                    return Ok(true);
                }
            }
            "confirm" if case.map_or_else(|| event["file"] == file, |case| event["scenario"] == case) => {
                return Ok(true);
            }
            "answer" if event["scenario"].is_object() => {
                let revision = &event["scenario"];
                if event["by"] == "person"
                    && case.map_or_else(|| revision["file"] == file, |case| revision["id"] == case)
                {
                    return Ok(true);
                }
                if revision["file"] == file && revision["blob"].as_str().is_some_and(|blob| versions.contains(blob))
                    && let Some(previous) = revision["before"].as_str()
                {
                    versions.insert(previous);
                }
            }
            _ => {}
        }
    }
    super::sealing::protected(l, &[file.into()]).map_err(Fail::usage)
}

pub(super) fn question_needs_person(l: &Loaded, q: &Value) -> R<bool> {
    let (what, proof) = (str_of(q, "what"), str_of(q, "proof"));
    // The command used to measure a result can name a gate tool without asking to change it.
    // Every other field is read, so a protected path can't hide in the output or an extra key.
    let evidence = serde_json::from_str::<Value>(proof).ok().and_then(|value| value.as_object().map(|fields| {
        fields.iter().filter(|(key, _)| key.as_str() != "command")
            .filter_map(|(_, value)| value.as_str()).collect::<Vec<_>>().join(" ")
    }));
    let proof = evidence.as_deref().unwrap_or(proof);
    if q["person_required"] == true || protected_question(l, what)? || protected_question(l, proof)? {
        return Ok(true);
    }
    let words: Vec<_> = report::blocker_words(what).chain(report::blocker_words(proof)).collect();
    for (file, blob) in l.state.progress.brief_files.iter().filter(|(file, _)| file.ends_with(".feature")) {
        let cites_file = words.iter().any(|word| {
            let path = report::blocker_file(word).unwrap_or(word);
            path.trim_start_matches("./") == file
        });
        if cites_file && person_owns_scenario(l, file, blob, None)? {
            return Ok(true);
        }
        let ids = brief::scenario_ids(&l.project.root, &[(file.clone(), blob.clone())].into());
        for word in &words {
            let case = word.strip_prefix("@id:").or_else(|| word.strip_prefix("gdd:")).unwrap_or(word);
            if ids.contains(case) && person_owns_scenario(l, file, blob, Some(case))? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(super) fn question_fields(
    l: &Loaded,
    id: &str,
    role: &str,
    r: &RoleReport,
    a: &ReportArgs,
    standalone: bool,
) -> R<Map<String, Value>> {
    let real = |text: &str| {
        !text.trim().is_empty() && !text.starts_with('<') && !text.eq_ignore_ascii_case("none")
    };
    let reading = role == "checks" && standalone && l.state.progress.reads_in_checks()
        && r.question_scope.as_deref() == Some("brief");
    let again = if reading {
        format!("have the checks role send one `question:` and cite the brief in `proof:`: gdd report {id} checks <file>")
    } else {
        format!("have the role resend one `question:` line and a `proof:` with the measurement, commit, result, repeat command and output path: gdd report {id} {role} <file>")
    };
    let what = r
        .question
        .as_deref()
        .filter(|text| real(text))
        .ok_or_else(|| Fail::refuse("empty-question", "the role gave no question", &again))?;
    let agile = log::agile(&l.entries);
    let proof = r.proof.as_deref().filter(|text| real(text));
    if !agile && proof.is_none() {
        return Err(Fail::refuse(
                "question-without-proof",
                "a role's question needs proof",
                if reading { again.clone() } else { format!("{again}. Use {}", super::measuring::PROOF) },
        ));
    }
    let red = l.state.progress.color_now() == Some("red");
    let (measurement, proof_warning) = if reading {
        (Value::Null, None)
    } else {
        super::measuring::measurement(l, proof, red, &again)?
    };
    let proof = proof.unwrap_or_default();
    let person = match r.question_scope.as_deref() {
        Some("brief") if reading => question_needs_person(l, &json!({"what": what, "proof": proof}))?,
        None => question_needs_person(l, &json!({"what": what, "proof": proof}))?,
        Some("goal" | "protected") => true,
        Some(_) if agile => true,
        Some(_) => {
            return Err(Fail::refuse(
                "question-scope",
                "question-scope must be goal or protected",
                &again,
            ));
        }
    };
    let mut fields = obj(vec![
        ("role", json!(role)),
        ("what", json!(what)),
        ("proof", json!(proof)),
        ("measurement", measurement),
        ("proof_warning", json!(proof_warning)),
        ("version", json!(l.state.progress.version)),
        ("head", json!(l.state.git.head)),
        ("person_required", json!(person)),
        ("agent", json!(r.agent)),
        ("seconds", json!(standalone.then_some(a.seconds).flatten())),
        ("tokens", json!(standalone.then_some(a.tokens).flatten())),
    ]);
    if reading {
        fields.insert("brief_reading".into(), json!(true));
    }
    Ok(fields)
}

pub(super) fn show_recorded_question(line: usize, question: &Value, out: &mut Out) {
    out.say(format!("recorded a question from {}, line {line}: {}", str_of(question, "role"), str_of(question, "what")));
    out.fact("question_line", line);
}

pub(super) fn show_role_questions(
    entries: &[Entry],
    id: &str,
    out: &mut Out,
    questions: &mut Vec<Value>,
) {
    for (line, q, _) in role_questions(entries).filter(|(_, _, answer)| answer.is_none()) {
        let by = if q["person_required"] == true || super::judging::answer_escalation(entries, line).is_some() {
            "person"
        } else {
            "orchestrator"
        };
        let (role, what, proof) = (str_of(q, "role"), str_of(q, "what"), str_of(q, "proof"));
        let command = format!("gdd answer {id} --question {line} \"<answer>\" --by {by}");
        out.say(format!(
            "Question {line} from {role} on {id}: {what}\nProof: {proof}\nAnswer with {command}"
        ));
        questions.push(json!({"id": id, "line": line, "role": role, "what": what, "proof": proof, "command": command}));
    }
}

pub(super) fn role_answers(entries: &[Entry], role: &str) -> Vec<String> {
    let since = log::events(entries)
        .into_iter()
        .rfind(|(_, v)| step(v) == role)
        .map_or(0, |(line, _)| line);
    role_questions(entries)
        .filter_map(|(line, q, answer)| {
            let (answered, answer) = answer?;
            (str_of(q, "role") == role && answered > since).then(|| {
                format!(
                    "Answer to question {line} from {}. Question: {}. Answer: {}",
                    str_of(answer, "by"),
                    json!(q["what"]),
                    json!(answer["what"])
                )
            })
        })
        .collect()
}

fn sealed_tests_in_question(l: &Loaded, line: usize, question: &Value) -> R<Vec<String>> {
    let p = &l.state.progress;
    if l.bp.gate_key() != "gates" || p.shipped.is_some() || question["role"] != "build"
        || p.brief_line.is_some_and(|brief| brief > line)
        || p.checks_line.is_some_and(|checks| checks > line)
    {
        return Ok(vec![]);
    }
    let named: std::collections::BTreeSet<_> = report::blocker_words(str_of(question, "what"))
        .filter_map(report::blocker_file)
        .filter(|file| p.checks_sealed.contains_key(*file))
        .map(str::to_owned)
        .collect();
    super::sealing::test_files(l, &l.bp, named.into_iter().collect())
}

pub fn answer_role(
    ctx: &Ctx,
    id: &str,
    line: usize,
    words: &str,
    by: Option<&str>,
    changes_goal: bool,
) -> Out {
    answer_with_correction(ctx, id, line, words, by, changes_goal, None)
}

pub(super) fn answer_with_correction(
    ctx: &Ctx, id: &str, line: usize, words: &str, by: Option<&str>, changes_goal: bool,
    correction: Option<&Value>,
) -> Out {
    run_change(ctx, id, "answer", |out| {
        let l = load(ctx, id)?;
        let command = |by| format!("gdd answer {id} --question {line} \"<answer>\" --by {by}");
        let Some(by @ ("orchestrator" | "person")) = by else {
            return Err(Fail::refuse(
                "answer-by",
                "say who answered the role's question",
                command("orchestrator|person"),
            ));
        };
        let (_, question, _) = role_questions(&l.entries)
            .find(|(n, _, answer)| *n == line && answer.is_none())
            .ok_or_else(|| {
                Fail::refuse(
                    "question-not-open",
                    format!("no open role question at line {line}"),
                    format!("gdd next {id}"),
                )
            })?;
        if words.trim().is_empty() || words.lines().count() > 1 {
            return Err(Fail::refuse(
                "empty-answer",
                "give the role an answer in one line",
                command(by),
            ));
        }
        if by == "orchestrator"
            && (changes_goal
                || question_needs_person(&l, question)?
                || super::judging::answer_escalation(&l.entries, line).is_some()
                || protected_question(&l, words)?
                || correction_needs_person(&l, correction.unwrap_or(&Value::Null))?)
        {
            return Err(Fail::refuse(
                "question-needs-person",
                "an answer about the goal, a protected zone or a scenario the person approved or confirmed needs the person",
                command("person"),
            ));
        }
        let mut event = new_event(
            id,
            "answer",
            &time::now_string(),
            obj(vec![
                ("question", json!(line)),
                ("what", json!(words.trim())),
                ("by", json!(by)),
            ]),
        );
        let revised = correction.map(|change| revise_scenario(ctx, &l, id, change, out)).transpose()?;
        if let Some((revision, _)) = &revised {
            event["scenario"] = revision.clone();
        }
        let tests = if revised.is_none() && by == "person" && !changes_goal && question["person_required"] == true {
            sealed_tests_in_question(&l, line, question)?
        } else {
            vec![]
        };
        if !tests.is_empty() {
            event["test_correction"] = json!(tests);
        }
        let written = write(&l, id, &event).inspect_err(|_| {
            if let Some((revision, _)) = &revised {
                let _ = git::out(&ctx.root, &["update-ref", &seal::seal_ref(id),
                    str_of(revision, "parent"), str_of(revision, "seal")]);
            }
        })?;
        if let Some((revision, text)) = revised {
            let file = str_of(&revision, "file");
            let path = ctx.root.join(file);
            let regular_copy = ctx.root.canonicalize().ok().is_some_and(|root| {
                path.canonicalize().is_ok_and(|actual| actual == root.join(file))
            });
            if regular_copy && std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file())
                && git::hash_object(&ctx.root, file).ok().as_deref() == revision["before"].as_str()
                && let Err(e) = judging::update_draft(&ctx.root, &path, &text) {
                    out.act(format!("the seal was corrected but {} could not be updated ({}). Read the sealed version before shipping", path.display(), e.why));
                }
            out.say(format!("sealed version {} of scenario {}", revision["version"], str_of(&revision, "id")));
        }
        let role = if tests.is_empty() { str_of(question, "role") } else { "checks" };
        out.say(format!("answered question {line} on line {written}. The next {role} round gets the answer."));
        out.fact("line", written);
        Ok(())
    })
}

pub(super) fn correction_needs_person(l: &Loaded, change: &Value) -> R<bool> {
    let name = str_of(change, "scenario");
    if name.is_empty() {
        return Ok(false);
    }
    for (file, blob) in l.state.progress.brief_files.iter().filter(|(file, _)| file.starts_with("features/")) {
        let ids = brief::scenario_ids(&l.project.root, &[(file.clone(), blob.clone())].into());
        if ids.contains(name) && person_owns_scenario(l, file, blob, Some(name))?
        {
            return Ok(true);
        }
    }
    protected_question(l, str_of(change, "to"))
}

pub(super) fn scenario_edit<'a>(l: &'a Loaded, id: &str, change: &Value) -> R<(&'a str, &'a str, &'a str, String)> {
    let root = &l.project.root;
    let scenario = str_of(change, "scenario");
    let p = &l.state.progress;
    let retry = |why: String| Fail::refuse("scenario-correction", why,
        format!("check the scenario and its value, then gdd judge {id} answer"));
    let files = p.brief_files.iter().filter(|(file, _)| file.starts_with("features/"));
    let mut matched = vec![];
    for (file, before) in files {
        if let Some(text) = git::blob_text(root, before)
            && let Some(text) = brief::correct_value(&text, id, scenario, str_of(change, "from"), str_of(change, "to")).map_err(&retry)?
        {
            matched.push((file, before, text));
        }
    }
    if matched.len() != 1 {
        return Err(retry(format!("expected one sealed scenario named {scenario}")));
    }
    let (file, before, text) = matched.pop().expect("one scenario");
    let parent = l.state.git.seal_tip.as_deref().ok_or_else(|| retry("the change has no seal".into()))?;
    if git::blob_at(root, parent, file).as_deref() != Some(before) || p.start.as_deref() != Some(parent) {
        return Err(retry(format!("the seal moved since {file} was recorded")));
    }
    Ok((file, before, parent, text))
}

fn revise_scenario(ctx: &Ctx, l: &Loaded, id: &str, change: &Value, out: &mut Out) -> R<(Value, String)> {
    let (file, before, parent, text) = scenario_edit(l, id, change)?;
    let scenario = str_of(change, "scenario");
    let p = &l.state.progress;
    git_writes(ctx)?;
    git_commits(ctx)?;
    super::sealing::seal_not_checked_out(ctx, id, &format!("gdd judge {id} answer"), out)?;
    let (commit, blob) = seal::replace_file(&ctx.root, id, parent, file, &text)
        .map_err(|why| Fail::refuse("scenario-correction", why, format!("check the seal, then gdd judge {id} answer")))?;
    let version = 2 + log::events(&l.entries).iter().filter(|(_, v)| {
        v["scenario"]["id"] == scenario && v["scenario"]["file"] == file
            && v["scenario"]["brief_version"].as_i64() == p.version
    }).count();
    Ok((json!({"id": scenario, "version": version, "brief_version": p.version,
        "file": file, "before": before, "blob": blob, "parent": parent, "seal": commit}), text))
}

/// Each log whose last event is a question with no answer yet, with that question.
pub(super) fn open_questions(project: &Project) -> Vec<(String, state::Ask)> {
    let mut open = vec![];
    let blueprint = project.read_log("blueprint");
    for id in project.log_ids() {
        let mut p = state::Progress::of(&id, &project.read_log(&id));
        crate::closing::resolve_goal_ask(&mut p, &id, &blueprint);
        if let Some(a) = p.open_ask() {
            open.push((id, a.clone()));
        }
    }
    open
}

pub fn waiting(ctx: &Ctx) -> Out {
    run("waiting", |out| {
        let project = Project::open(&ctx.root);
        let now = time::now();
        let mut open: Vec<_> = open_questions(&project)
            .into_iter()
            .map(|(id, a)| (a.ts.unwrap_or(now), id, a.line, a.of, a.what))
            .collect();
        open.sort();
        for (t, id, line, of, what) in &open {
            out.say(format!(
                "{} {id}:{line} {of}: {what}",
                time::waited(now - t)
            ));
        }
        let bp = project.blueprint().ok().or_else(|| project.blueprint_at(&git::branch_ref(&git::main_branch(&ctx.root))));
        let goals = bp.as_ref().map_or(0, |bp| super::closing::say_open_goals(&project, bp, now, out));
        let mut pending = Vec::new();
        let mut errors = Vec::new();
        let mut repetitions = Vec::new();
        let mut cap_times = Vec::new();
        for id in project.log_ids() {
            match super::next::load_next(ctx, &id).and_then(|l| {
                if let Some(minutes) = super::counting::cap_minutes(&l) {
                    let minutes = json!(minutes);
                    out.say(format!("{id}. {}", super::counting::minutes_line(&minutes)));
                    cap_times.push(json!({"id": id, "step_minutes": minutes}));
                }
                if l.state.progress.shipped.is_none()
                    && l.state.progress.brief_stopped.is_none()
                    && let Some(warning) = &l.state.limits.repetition_notice
                {
                    out.say(format!("{id}: warning: {warning}"));
                    repetitions.push(json!({"id": id, "warning": warning}));
                }
                super::run::pending(&l, &id)
            }) {
                Ok(Some(mut event)) => {
                    event["id"] = json!(id);
                    if !open.iter().any(|(_, logged, _, _, _)| logged == &id) {
                        out.say(format!("{id}: {}", str_of(&event, "what")));
                        if let Some(ask) = event["ask"].as_str() {
                            out.say(format!("Record the question with {ask}"));
                        }
                    }
                    out.say(format!("Answer with {}", str_of(&event, "answer")));
                    pending.push(event);
                }
                Ok(None) => {}
                Err(fail) => {
                    let instead = fail.instead.map(String::from)
                        .unwrap_or_else(|| format!("fix the error and retry gdd next {id}"));
                    out.say(format!("{id}: {}\ninstead: {instead}", fail.why));
                    errors.push(json!({"id": id, "reason": fail.reason, "why": &*fail.why, "instead": instead}));
                }
            }
        }
        if open.is_empty() && goals == 0 && pending.is_empty() && errors.is_empty() {
            out.say("nothing waits for the person");
        }
        if let Some(bp) = &bp {
            let items = backlog::read(&std::fs::read_to_string(project.path("gdd/backlog.md")).unwrap_or_default()).items;
            super::own_steps::say_sitting_due(ctx, bp, &items, out);
        }
        out.fact("errors", json!(errors));
        if !cap_times.is_empty() {
            out.fact("cap_times", json!(cap_times));
        }
        if !repetitions.is_empty() {
            out.fact("repeats", json!(repetitions));
        }
        out.fact("pending", json!(pending));
        out.fact(
            "waiting",
            json!(open.iter().map(|(t, id, line, of, what)| json!({"id": id, "line": line, "of": of, "what": what, "since": time::format(*t), "seconds": now - t})).collect::<Vec<_>>()),
        );
        Ok(())
    })
}
