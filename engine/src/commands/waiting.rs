//! What waits for the person, across every log.

use super::*;

pub(super) fn role_questions(
    entries: &[Entry],
) -> impl Iterator<Item = (usize, &Value, Option<(usize, &Value)>)> {
    let events = log::events(entries);
    let answers: std::collections::BTreeMap<_, _> = events
        .iter()
        .filter_map(|(line, event)| {
            (log::kind(event) == "answer").then_some(())?;
            Some((event["question"].as_u64()? as usize, (*line, *event)))
        })
        .collect();
    events
        .into_iter()
        .filter(|(_, event)| log::kind(event) == "question")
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

pub(super) fn cites_seal(l: &Loaded, what: &str, proof: &str) -> bool {
    let files = &l.state.progress.brief_files;
    if files.is_empty() {
        return false;
    }
    let words = || report::blocker_words(what).chain(report::blocker_words(proof));
    if words().any(|word| {
        let path = report::blocker_file(word).unwrap_or(word);
        path.ends_with(".feature")
            && color::clean_path(path).is_ok_and(|path| files.contains_key(&path))
    }) {
        return true;
    }
    let ids = brief::scenario_ids(&l.project.root, files);
    words().any(|word| {
        let id = word.strip_prefix("@id:").or_else(|| word.strip_prefix("gdd:")).unwrap_or(word);
        ids.contains(id)
    })
}

pub(super) fn record_question(
    l: &Loaded,
    id: &str,
    role: &str,
    r: &RoleReport,
    a: &ReportArgs,
    out: &mut Out,
) -> R<usize> {
    let real = |text: &str| {
        !text.trim().is_empty() && !text.starts_with('<') && !text.eq_ignore_ascii_case("none")
    };
    let again = format!(
        "have the role resend one `question:` line and a `proof:` with what it measured, the version, the result and how to repeat it: gdd report {id} {role} <file>"
    );
    let what = r
        .question
        .as_deref()
        .filter(|text| real(text))
        .ok_or_else(|| Fail::refuse("empty-question", "the role gave no question", &again))?;
    let proof = r
        .proof
        .as_deref()
        .filter(|text| real(text))
        .ok_or_else(|| {
            Fail::refuse(
                "question-without-proof",
                "a role's question needs proof",
                &again,
            )
        })?;
    let person = match r.question_scope.as_deref() {
        None => cites_seal(l, what, proof) || protected_question(l, what)?,
        Some("goal" | "protected") => true,
        Some(_) => {
            return Err(Fail::refuse(
                "question-scope",
                "question-scope must be goal or protected",
                &again,
            ));
        }
    };
    let event = new_event(
        id,
        "question",
        &time::now_string(),
        obj(vec![
            ("role", json!(role)),
            ("what", json!(what)),
            ("proof", json!(proof)),
            ("version", json!(l.state.progress.version)),
            ("head", json!(l.state.git.head)),
            ("person_required", json!(person)),
            ("seconds", json!(a.seconds)),
            ("tokens", json!(a.tokens)),
            ("agent", json!(r.agent)),
        ]),
    );
    let line = write(l, id, &event)?;
    out.say(format!(
        "recorded a question from {role}, line {line}: {what}"
    ));
    out.fact("result", "question");
    Ok(line)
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

pub fn answer_role(
    ctx: &Ctx,
    id: &str,
    line: usize,
    words: &str,
    by: Option<&str>,
    changes_goal: bool,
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
                || question["person_required"] == true
                || cites_seal(&l, str_of(question, "what"), str_of(question, "proof"))
                || super::judging::answer_escalation(&l.entries, line).is_some()
                || protected_question(&l, words)?)
        {
            return Err(Fail::refuse(
                "question-needs-person",
                "an answer about the goal, a sealed scenario or a protected zone needs the person",
                command("person"),
            ));
        }
        let event = new_event(
            id,
            "answer",
            &time::now_string(),
            obj(vec![
                ("question", json!(line)),
                ("what", json!(words.trim())),
                ("by", json!(by)),
            ]),
        );
        let written = write(&l, id, &event)?;
        out.say(format!(
            "answered question {line} on line {written}. The next {} round gets the answer.",
            str_of(question, "role")
        ));
        out.fact("line", written);
        Ok(())
    })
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
        let goals = project.blueprint().ok().or_else(|| project.blueprint_at(&git::branch_ref(&git::main_branch(&ctx.root))))
            .map_or(0, |bp| super::closing::say_open_goals(&project, &bp, now, out));
        let mut pending = Vec::new();
        let mut errors = Vec::new();
        let mut repetitions = Vec::new();
        for id in project.log_ids() {
            match super::next::load_next(ctx, &id).and_then(|l| {
                if l.state.progress.shipped.is_none()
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
        out.fact("errors", json!(errors));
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
