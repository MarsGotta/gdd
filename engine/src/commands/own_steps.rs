//! The orchestrator's own steps in the blueprint's log: research, prepare, adjust, exam and explore.

use super::*;

#[derive(Debug, Clone, Default, clap::Args)]
pub struct StepArgs {
    /// prepare: proposed or approved; adjust: proposed (the default).
    #[arg(long)]
    pub result: Option<String>,
    /// What it caught that others missed (prepare, adjust), or how many questions (exam).
    #[arg(long)]
    pub caught: Option<String>,
    /// The level it ran at (the reviewer's, for an exam); deep by default.
    #[arg(long)]
    pub level: Option<String>,
    /// The model it ran on (the reviewer's, for an exam).
    #[arg(long)]
    pub model: Option<String>,
    #[arg(long)]
    pub skill_version: Option<String>,
    #[arg(long)]
    pub seconds: Option<f64>,
    #[arg(long)]
    pub tokens: Option<i64>,
    /// prepare: a file it wrote; repeat it for each.
    #[arg(long = "file")]
    pub files: Vec<String>,
    /// prepare: the probe, a JSON list of {"try","command","exit","tail"}.
    #[arg(long)]
    pub probe: Option<String>,
    /// prepare: the levels tried, a JSON list of {"environment","level","launch","model"}.
    #[arg(long)]
    pub levels: Option<String>,
    /// adjust: the change that let it through, or none.
    #[arg(long)]
    pub change: Option<String>,
    /// adjust: where it got through, or what no longer adds anything.
    #[arg(long)]
    pub crack: Option<String>,
    /// adjust: strengthen, relax or retire a gate.
    #[arg(long, value_parser = ["strengthen", "relax", "retire"])]
    pub action: Option<String>,
    /// adjust: the gate that should catch the defect, or the gate under consideration.
    #[arg(long, alias = "expected-check")]
    pub expected_gate: Option<String>,
    /// adjust: who or what found the defect (none if there was no defect).
    #[arg(long)]
    pub caught_by: Option<String>,
    /// adjust: what the gate caught over the period reviewed.
    #[arg(long)]
    pub catches: Option<String>,
    /// adjust: what the gate cost over that period, including missing measurements.
    #[arg(long)]
    pub cost: Option<String>,
    /// adjust: the file and Rule of its scenario, or none.
    #[arg(long)]
    pub scenario: Option<String>,
    /// adjust: the blueprint change it proposes.
    #[arg(long)]
    pub proposal: Option<String>,
    /// exam: how many questions it was asked.
    #[arg(long)]
    pub asked: Option<i64>,
    /// exam: a question it missed, by its id; repeat it for each.
    #[arg(long)]
    pub missed: Vec<String>,
    /// explore: the zone it explored.
    #[arg(long)]
    pub zone: Option<String>,
    /// explore: its charter, what it set out to discover and with what.
    #[arg(long)]
    pub charter: Option<String>,
    /// explore: how many findings it brought back.
    #[arg(long)]
    pub found: Option<i64>,
    /// research: a copy under gdd/sources/ (or gdd/context/) of what was read, with its source:
    /// and date: filled; one --source takes several.
    #[arg(long = "source", num_args = 1..)]
    pub sources: Vec<String>,
    /// research: why nothing was looked up, in three words or more: nothing needed it, or no page
    /// would open.
    #[arg(long)]
    pub none: Option<String>,
}

/// How a copy of what was looked up starts, as gdd-prepare's `assets/context.md` has it.
const CONTEXT_FORM: &str = "keep each source as a copy under gdd/sources/ that starts as gdd-prepare's assets/context.md does, its front matter filled between two lines of ---: source: <the URL, or where it came from> and date: <the day it was read, YYYY-MM-DD>. Then record the step again";

/// What Prepare looked up before proposing the blueprint, each copy by its blob as the working
/// copy holds it, or why nothing was: one of the two.
fn research_fields(ctx: &Ctx, a: &StepArgs, ev: &mut Value) -> R<()> {
    match (a.sources.is_empty(), a.none.as_deref()) {
        (false, None) => {
            let sources = a.sources.iter().map(|p| context_copy(ctx, p)).collect::<R<Vec<_>>>()?;
            ev["sources"] = json!(sources);
        }
        (true, Some(why)) => ev["none"] = json!(nothing_looked_up(why)?),
        _ => {
            return Err(Fail::usage(format!(
                "a research step takes one of its two forms: {}",
                super::events::RESEARCH
            )));
        }
    }
    Ok(())
}

/// One source: a file under `gdd/sources/`, or `gdd/context/` where a gate reads it, whose front
/// matter says where it came from and the day it was read, neither left as the template has it.
fn context_copy(ctx: &Ctx, given: &str) -> R<Value> {
    let unfit = |lacks: &str| Fail::refuse("bad-source", format!("{given} {lacks}"), CONTEXT_FORM);
    let path = given.trim_start_matches("./");
    if !crate::verify::research_copy(path) {
        return Err(unfit("is not a copy under gdd/sources/ or gdd/context/, where what was looked up is kept"));
    }
    let text = std::fs::read_to_string(ctx.root.join(path))
        .map_err(|_| unfit("is not a file in the working copy"))?;
    let no_front = || unfit("has no front matter with its source: and its date:");
    let (front, _) = crate::blueprint::split_front_matter(&text).ok_or_else(no_front)?;
    // Read after a blank line, so that the reader counts the lines as the file does.
    let front = crate::blueprint::read_yaml(&format!("\n{front}")).map_err(|why| {
        let why = why.lines().next().unwrap_or_default().trim_start_matches("error: ");
        unfit(&format!("has a front matter that is not valid YAML: {why}. A value with a colon and a space in it, such as a second URL, goes in quotes"))
    })?;
    if !front.is_object() {
        return Err(no_front());
    }
    let filled = |key: &str| -> R<String> {
        let said = match &front[key] {
            Value::Null => String::new(),
            Value::String(s) => s.trim().to_string(),
            other => other.to_string(),
        };
        if said.is_empty() {
            return Err(unfit(&format!("has no {key}:")));
        }
        if crate::gates::unfilled(&said).is_some() {
            return Err(unfit(&format!("has {key}: {said}, which is still the template's placeholder")));
        }
        Ok(said)
    };
    let (source, date) = (filled("source")?, filled("date")?);
    // A day of the calendar, written as the template asks: it reads back the same.
    let day = time::parse(&format!("{date}T00:00:00Z")).map(time::format);
    if !day.is_some_and(|d| d.starts_with(&date)) {
        return Err(unfit(&format!("has date: {date}, which is not a date written YYYY-MM-DD")));
    }
    let blob = git::hash_object(&ctx.root, path).map_err(|_| unfit("is not a file in the working copy"))?;
    Ok(json!({"path": path, "blob": blob, "source": source, "date": date}))
}

/// Why nothing was looked up, in the person's words or the agent's: one line of three words or
/// more, which says whether nothing needed it or no page would open.
fn nothing_looked_up(why: &str) -> R<String> {
    let why = why.trim();
    let words = why.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
    if words >= 3 && !why.contains('\n') && crate::gates::unfilled(why).is_none() {
        return Ok(why.to_string());
    }
    Err(Fail::refuse(
        "bad-reason",
        format!("--none takes why nothing was looked up, one line of three words or more, and {why:?} isn't that"),
        "say which, in the person's words or yours: that nothing needed looking up (a person who knows the area and asked for nothing), or that no page would open (and what was tried): gdd step blueprint research --none \"<why nothing was looked up>\"",
    ))
}

fn json_list(text: &Option<String>, what: &str, keys: &[&str]) -> R<Value> {
    let Some(t) = text else { return Ok(json!([])) };
    let v: Value =
        serde_json::from_str(t).map_err(|e| Fail::usage(format!("{what} isn't JSON: {e}")))?;
    let ok = v.as_array().is_some_and(|a| {
        a.iter()
            .all(|x| x.is_object() && keys.iter().all(|k| x.get(*k).is_some()))
    });
    if !ok {
        return Err(Fail::usage(format!(
            "{what} is a JSON list of objects, each with {}",
            keys.join(", ")
        )));
    }
    Ok(v)
}

fn prepare_fields(ctx: &Ctx, a: &StepArgs, ev: &mut Value) -> R<()> {
    if !matches!(a.result.as_deref(), Some("proposed" | "approved")) {
        return Err(Fail::usage("--result is proposed or approved"));
    }
    for file in &a.files {
        if !ctx.root.join(file).exists() {
            return Err(Fail::missing(
                file,
                format!("{file} is not in the working copy"),
            ));
        }
    }
    ev["files"] = json!(a.files);
    ev["probe"] = json_list(&a.probe, "--probe", &["try", "command", "exit", "tail"])?;
    ev["levels"] = json_list(
        &a.levels,
        "--levels",
        &["environment", "level", "launch", "model"],
    )?;
    Ok(())
}

fn adjust_fields(a: &StepArgs, ev: &mut Value) -> R<()> {
    let (Some(crack), Some(proposal)) = (&a.crack, &a.proposal) else {
        return Err(Fail::usage("an adjust step takes --crack and --proposal"));
    };
    let change = a.change.as_deref().filter(|c| *c != "none");
    if let Some(id) = change {
        check_product_id(id)?;
    }
    ev["change"] = json!(change);
    ev["crack"] = json!(crack);
    ev["proposal"] = json!(proposal);
    ev["scenario"] = json!(a.scenario.as_deref().filter(|s| *s != "none"));
    ev["expected_gate"] = json!(a.expected_gate.as_deref().unwrap_or("unknown"));
    ev["caught_by"] = json!(a.caught_by.as_deref().unwrap_or("unknown"));
    for (key, value) in [
        ("action", &a.action),
        ("catches", &a.catches),
        ("cost", &a.cost),
    ] {
        if let Some(value) = value {
            ev[key] = json!(value);
        }
    }
    Ok(())
}

fn exam_fields(a: &StepArgs, ev: &mut Value) -> R<()> {
    let (Some(asked), Some(model)) = (a.asked, &a.model) else {
        return Err(Fail::usage(
            "an exam step takes --asked, --caught, --level and --model (the reviewer's)",
        ));
    };
    let caught: i64 = a
        .caught
        .as_deref()
        .unwrap_or("none")
        .parse()
        .map_err(|_| Fail::usage("--caught is how many questions it caught, a number"))?;
    if caught > asked || caught < 0 {
        return Err(Fail::usage("--caught is between 0 and --asked"));
    }
    ev["reviewer"] = json!({"level": a.level.as_deref().unwrap_or("deep"), "model": model});
    ev["asked"] = json!(asked);
    ev["caught"] = json!(caught);
    ev["missed"] = json!(a.missed);
    Ok(())
}

/// An exploration with a charter, of one zone of the product in use: what it found is findings,
/// never a pass or a fail (decision 147).
fn explore_fields(bp: &Blueprint, a: &StepArgs, ev: &mut Value) -> R<()> {
    let (Some(zone), Some(charter), Some(found)) = (&a.zone, &a.charter, a.found) else {
        return Err(Fail::usage("an explore step takes --zone, --charter and --found"));
    };
    if !bp.zones().iter().any(|z| &z.id == zone) {
        return Err(Fail::usage(format!("--zone names a zone of the blueprint, and {zone} is none")));
    }
    if found < 0 {
        return Err(Fail::usage("--found is how many findings it brought back, from 0 on"));
    }
    ev["zone"] = json!(zone);
    ev["charter"] = json!(charter);
    ev["found"] = json!(found);
    Ok(())
}

/// The orchestrator's own steps, `research`, `prepare`, `adjust`, `exam` and `explore`, in the shapes of the contract,
/// so nobody composes a whole report by hand. They go to the blueprint's log. The name older
/// layers gave `adjust` is still taken, and written as `adjust`.
pub fn step_cmd(ctx: &Ctx, id: &str, st: &str, a: &StepArgs) -> Out {
    let st = log::step_name(st);
    run_change(ctx, id, "step", |out| {
        if id != "blueprint" {
            return Err(Fail::usage(format!(
                "the {st} step goes to the blueprint's log: gdd step blueprint {st} ..."
            )));
        }
        let l = load(ctx, id)?;
        let round = 1 + log::events(&l.entries)
            .iter()
            .filter(|(_, v)| step(v) == st)
            .count() as i64;
        let level = a.level.as_deref().unwrap_or("deep");
        let caught = a.caught.as_deref().unwrap_or("none");
        let mut ev = new_event(
            id,
            "step",
            &time::now_string(),
            obj(vec![("step", json!(st))]),
        );
        match st {
            "research" => research_fields(ctx, a, &mut ev)?,
            "prepare" => {
                super::events::research_recorded(&l)?;
                super::events::plan_written(&l)?;
                prepare_fields(ctx, a, &mut ev)?
            }
            "adjust" => adjust_fields(a, &mut ev)?,
            "exam" => exam_fields(a, &mut ev)?,
            "explore" => explore_fields(&l.bp, a, &mut ev)?,
            _ => return Err(Fail::usage("the step is research, prepare, adjust, exam or explore")),
        }
        if !matches!(st, "exam" | "research") {
            let skill = if st == "explore" { "gdd-review".to_string() } else { format!("gdd-{st}") };
            ev["report"] = report_obj(
                &skill,
                a.skill_version
                    .as_deref()
                    .or(Some(env!("CARGO_PKG_VERSION"))),
                Some(level),
                a.model.as_deref(),
                round,
                a.result.as_deref().unwrap_or("proposed"),
                caught,
                a.seconds,
                a.tokens,
            );
        }
        let line = write(&l, id, &ev)?;
        out.say(format!(
            "wrote the {st} step to gdd/log/blueprint.jsonl, line {line}, round {round}"
        ));
        for s in ev["sources"].as_array().into_iter().flatten() {
            out.say(format!("  {} {}", str_of(s, "path"), str_of(s, "blob")));
        }
        if let Some(why) = ev["none"].as_str() {
            out.act(format!(
                "tell the person, in the message that asks for their approval, that nothing was looked up and why ({why}), and mark what you propose from memory as such"
            ));
        }
        out.fact("line", line);
        out.fact("round", round);
        Ok(())
    })
}

pub fn confirm(ctx: &Ctx, id: &str, scenario: &str, who: &str) -> Out {
    run_change(ctx, id, "confirm", |out| {
        check_product_id(id)?;
        check_id(scenario)?;
        if std::env::var_os(super::run::AUTOMATION).is_some() {
            return Err(super::run::automation_refusal("confirm"));
        }
        let who = super::closing::one_line("--who", Some(who))?.unwrap();
        let l = load(ctx, id)?;
        if l.state.progress.shipped.is_some() {
            return Err(Fail::refuse("out-of-order", format!("{id} has shipped"), "open a debt change to confirm the scenario"));
        }
        if l.state.progress.nature() != "debt" {
            return Err(Fail::refuse("observed", format!("{id} is not a debt change recording existing behavior"),
                super::brief::observed_order(id, scenario, false)));
        }
        super::thresholds::check_own_decision(&l, id, &who)?;
        if l.state.progress.seat.as_ref().is_some_and(|(_, agent, _)| log::same_name(agent, &who))
            || matches!(who.to_ascii_lowercase().trim_start_matches('@'), "orchestrator" | "gdd" | "gdd-build" | "gdd-checks" | "gdd-review" | "gdd-brief")
        {
            return Err(Fail::refuse("needs-person", "confirming observed behavior belongs to the person",
                format!("have the person run gdd confirm {id} {scenario} --who <person>")));
        }
        let listing = git::run(&ctx.root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ":(glob)**/*.feature"])
            .map_err(Fail::usage)?;
        if !listing.status.success() {
            return Err(Fail::missing("feature files", String::from_utf8_lossy(&listing.stderr)));
        }
        let root = ctx.root.canonicalize().map_err(|e| crate::out::io(&ctx.root, e))?;
        let listed = String::from_utf8_lossy(&listing.stdout);
        let files = listed.split('\0').filter(|file| file.ends_with(".feature") && !super::sealing::judges_every_change(file))
            .collect::<std::collections::BTreeSet<_>>();
        let mut found = Vec::new();
        for file in files {
            let path = ctx.root.join(file);
            let Ok(real) = path.canonicalize() else { continue };
            if real != root.join(file) || !real.is_file() {
                continue;
            }
            let text = std::fs::read_to_string(&real).map_err(|e| crate::out::io(&real, e))?;
            for (edit, snapshot) in super::brief::confirmed_texts(&text, id, scenario) {
                found.push((file, real.clone(), text.clone(), edit, snapshot));
            }
        }
        let [(file, path, original, confirmed, snapshot)] = found.as_slice() else {
            return Err(Fail::refuse(
                "observed",
                format!("expected one @observed scenario with @id:{scenario} for {id}, found {}", found.len()),
                format!("give the observed scenario a unique @id in its feature file, then run gdd confirm {id} {scenario} --who <person>"),
            ));
        };
        use std::io::Write;
        let io = |e| crate::out::io(path, e);
        let checked = crate::project::write_path(&ctx.root, path, false).map_err(io)?;
        let mut temp = tempfile::NamedTempFile::new_in(checked.parent().unwrap()).map_err(io)?;
        temp.write_all(confirmed.as_bytes()).map_err(io)?;
        temp.as_file().set_permissions(std::fs::metadata(path).map_err(io)?.permissions()).map_err(io)?;
        let event = new_event(id, "confirm", &time::now_string(), obj(vec![
            ("scenario", json!(scenario)), ("file", json!(file)), ("text", json!(snapshot)), ("who", json!(who)),
        ]));
        if std::fs::read_to_string(path).map_err(io)? != *original {
            return Err(Fail::refuse("file-moved", format!("{file} changed during confirmation"),
                format!("review its current text and run gdd confirm {id} {scenario} --who <person>")));
        }
        let line = write(&l, id, &event)?;
        temp.persist(crate::project::write_path(&ctx.root, path, false).map_err(io)?).map_err(|e| io(e.error))?;
        out.say(format!("Confirmed @id:{scenario} in {file}. The log records it at line {line}."));
        out.act(format!("Seal the confirmed scenario with gdd seal {id} {file} when its checks are ready."));
        out.fact("line", line);
        out.fact("scenario", scenario);
        Ok(())
    })
}

#[derive(Clone, Copy, Default)]
struct ZoneChange {
    at: i64,
    reviewed: bool,
    new_findings: usize,
    hidden_first_pass: bool,
}

fn cap_history(
    project: &Project,
    bp: &Blueprint,
    mut shipped: Vec<(i64, String)>,
    out: &mut Out,
) -> Vec<Value> {
    let Some(caps) = bp.front["limits"].as_object() else {
        out.fact("caps", Map::new());
        return Vec::new();
    };
    shipped.sort_by(|a, b| b.cmp(a));
    shipped.truncate(20);
    let mut usage = std::collections::BTreeMap::new();
    for (at, id) in &shipped {
        let entries = project.read_log(id);
        let journal = crate::journal::read(&project.journal_path(id));
        let limits = limits::count_entries(bp, id, &entries, &journal, *at);
        let mut used = std::collections::BTreeMap::new();
        for line in limits.lines {
            if bp.cap_own(&limits.color, line.key).is_some()
                || line.key == "tokens_per_change" && (limits.reports == 0 || limits.no_tokens > 0)
            {
                continue;
            }
            let value = used.entry(line.key).or_insert(0.0_f64);
            *value = value.max(line.used);
        }
        if bp.cap_all("lines_per_change").is_some() && bp.cap_own(&limits.color, "lines_per_change").is_none() {
            let p = state::Progress::of(id, &entries);
            let head = p.last_gates.as_ref().and_then(|run| run.head.clone())
                .or_else(|| crate::closing::shipped_in(&entries));
            if let (Some(start), Some(head)) = (p.start, head)
                && let Some(lines) = git::changed_lines(&project.root, &start, &head)
            {
                used.insert("lines_per_change", lines as f64);
            }
        }
        for (key, value) in used {
            usage.entry(key).or_insert_with(Vec::new).push(value);
        }
    }
    let mut rows = Map::new();
    let mut proposals = Vec::new();
    for key in caps.keys() {
        let Some(cap) = bp.cap_all(key) else { continue };
        let uses = usage.remove(key.as_str()).unwrap_or_default();
        let reached = uses.iter().filter(|&&used| used >= cap as f64).count();
        let measured = uses.len();
        let mut figures = json!({"cap": cap, "sample": shipped.len(), "measured": measured,
            "reached": reached, "median": null, "highest": null});
        if let Some(highest) = uses.iter().copied().reduce(f64::max) {
            let median = metrics::median(uses);
            figures["median"] = json!(median);
            figures["highest"] = json!(highest);
            out.say(format!("{key}. {reached} of {measured} measurements reached {cap} across {} shipped changes. Median {median:.2}, highest {highest:.2}.", shipped.len()));
            if measured >= 5 {
                let with_room = ((highest * 1.25).ceil() as i64).max(1);
                let proposed = if reached * 2 >= measured {
                    with_room.max(cap.saturating_add(1))
                } else if highest <= cap as f64 / 2.0 {
                    with_room
                } else {
                    cap
                };
                if proposed != cap {
                    out.say(format!("Consider setting {key} to {proposed} in Adjust."));
                    let mut proposal = figures.clone();
                    proposal["key"] = json!(key);
                    proposal["to"] = json!(proposed);
                    proposals.push(proposal);
                }
            }
        } else {
            out.say(format!("{key}. No measurements from the latest {} shipped changes.", shipped.len()));
        }
        rows.insert(key.clone(), figures);
    }
    out.fact("caps", rows);
    proposals
}

fn zone_change(entries: &[Entry], p: &state::Progress) -> ZoneChange {
    let events = log::events(entries);
    let mut new = std::collections::BTreeSet::new();
    let mut reviewed = false;
    let mut first_hidden = None;
    let mut failed = Vec::new();
    for (_, event) in events {
        match step(event) {
            "gates" => {
                for run in event["gates"].as_array().into_iter().flatten() {
                    let result = str_of(run, "result");
                    if run["gate"] == "hidden" && matches!(result, "pass" | "fail" | "reported") {
                        first_hidden.get_or_insert(result == "pass");
                    }
                    if matches!(result, "fail" | "reported") {
                        failed.push((&event["head"], run));
                    }
                }
            }
            "review" if event["by"] != "layer" => {
                reviewed = true;
                for finding in event["findings"].as_array().into_iter().flatten() {
                    let what = str_of(finding, "what");
                    let body = report::ran_of(what).map_or(what, |(rest, _)| rest);
                    let message = body.split('|').next().unwrap_or("").trim();
                    let head = &event["color"]["head"];
                    let caught = !message.is_empty() && head.is_string() && failed.iter().any(|(on, gate)| {
                        *on == head && str_of(gate, "tail").lines().any(|line| line.trim() == message)
                    });
                    if !caught {
                        new.insert((str_of(finding, "where"), message));
                    }
                }
            }
            _ => {}
        }
    }
    ZoneChange {
        at: p.shipped_at.unwrap_or_default(), reviewed, new_findings: new.len(),
        hidden_first_pass: first_hidden.unwrap_or(false),
    }
}

fn gate_folders(gate: &str, runs: &[metrics::Row], bp: &Blueprint, narrow: &mut Vec<Value>, out: &mut Out) -> Map<String, Value> {
    let mut counts = std::collections::BTreeMap::new();
    for row in runs.iter().filter(|row| row.get("change").and_then(Value::as_str).is_some_and(|id| log_kind(id) == LogKind::Change)) {
        let folders: std::collections::BTreeSet<_> = row["selected_by"].as_array().into_iter().flatten()
            .filter_map(Value::as_str).filter(|path| !path.is_empty() && !crate::judged::is_bookkeeping(path))
            .map(|path| path.split_once('/').map_or(".", |(folder, _)| folder)).collect();
        for folder in folders {
            let (runs, product, unresolved) = counts.entry(folder).or_insert((0, 0, 0));
            *runs += 1;
            *product += usize::from(row["failure_cause"] == "product");
            *unresolved += usize::from(row["result"] == "reported" || row["result"] == "fail"
                && (row["failure_cause"] == "open" || row["failure_cause"].is_null()));
        }
    }
    let threshold = bp.adjust_figure("silent_runs").unwrap_or(10);
    let touch_gate = gate != "seal" && bp.check(gate).is_some_and(|check| check.kind == "machine" && check.triggered_by("touch"));
    counts.into_iter().map(|(folder, (runs, product_failures, unresolved))| {
        out.say(format!("{gate} ran {runs} times for {folder}, with {product_failures} product failures."));
        if touch_gate && runs >= threshold && product_failures == 0 && unresolved == 0 {
            out.say(format!("Consider narrowing {gate}'s looks_at to leave out {folder}."));
            narrow.push(json!({"gate": gate, "folder": folder, "runs": runs, "product_failures": product_failures}));
        }
        (folder.into(), json!({"runs": runs, "product_failures": product_failures, "unresolved": unresolved}))
    }).collect()
}

pub fn sitting(ctx: &Ctx) -> Out {
    sitting_with(ctx, None, None)
}

pub(super) fn say_sitting_due(ctx: &Ctx, bp: &Blueprint, items: &[backlog::Item], out: &mut Out) {
    let goals = out.facts.get("open_goals");
    let sitting = sitting_with(ctx, Some(bp), goals);
    let proposals = sitting.facts.get("proposals").unwrap_or(&Value::Null);
    let adjustments: Vec<_> = items.iter()
        .filter(|item| (item.id.starts_with("adjust-") || item.id.starts_with("harden-"))
            && !matches!(item.state.as_str(), "done" | "dropped"))
        .map(|item| &item.id).collect();
    let mut reasons = Vec::new();
    if goals.and_then(Value::as_array).is_some_and(|rows| !rows.is_empty()) {
        reasons.push(("open_goals", "goals in use await a verdict"));
    }
    if !adjustments.is_empty() {
        reasons.push(("adjustment_items", "adjustment items are open"));
    }
    for (key, reason, what) in [
        ("trusted_zones", "trust", "zones could earn trust"),
        ("silent_gates", "retiring", "gates could retire"),
        ("narrow", "narrowing", "gate coverage could narrow"),
        ("caps", "caps", "caps could change"),
    ] {
        if proposals[key].as_array().is_some_and(|rows| !rows.is_empty()) {
            reasons.push((reason, what));
        }
    }
    if !reasons.is_empty() {
        let why: Vec<_> = reasons.iter().map(|(_, what)| *what).collect();
        out.say(format!("A sitting is due. {}. Run gdd sitting when the person is ready.", why.join(", ")));
        out.fact("sitting_due", json!({
            "reasons": reasons.iter().map(|(reason, _)| *reason).collect::<Vec<_>>(),
            "adjustment_items": adjustments,
            "command": "gdd sitting",
        }));
    }
}

fn sitting_with(ctx: &Ctx, blueprint: Option<&Blueprint>, open_goals: Option<&Value>) -> Out {
    run("sitting", |out| {
        use std::collections::BTreeMap;
        let project = Project::open(&ctx.root);
        let main = git::branch_ref(&git::main_branch(&ctx.root));
        let bp = blueprint.cloned().map_or_else(|| project.blueprint(), Ok)?;
        if let Some(goals) = open_goals {
            out.fact("open_goals", goals.clone());
        }
        let mut gates: BTreeMap<String, Vec<metrics::Row>> = bp.checks().into_iter().map(|g| (g.id, Vec::new())).collect();
        let mut changes: BTreeMap<String, Vec<(String, ZoneChange)>> = BTreeMap::new();
        let mut no_gate = BTreeMap::new();
        let mut landing_warnings = BTreeMap::new();
        let mut shipped = Vec::new();
        let mut zones: BTreeMap<_, _> = bp.zones().into_iter().map(|zone| {
            let state = bp.front["zones"].as_array().into_iter().flatten()
                .find(|row| row["id"] == zone.id).and_then(|row| row["state"].as_str());
            let provisional = zone.color != "red" && state.map_or(zone.color == "yellow", |s| s == "provisional");
            (zone.id, provisional)
        }).collect();
        for id in project.log_ids() {
            let entries = project.read_log(&id);
            for row in metrics::gate_history(&id, &entries, &ctx.root) {
                if let Some(gate) = row["gate"].as_str().filter(|gate| !gate.is_empty())
                    && matches!(row["result"].as_str(), Some("pass" | "fail" | "reported"))
                {
                    gates.entry(gate.into()).or_default().push(row);
                }
            }
            let reviews: Vec<_> = entries.iter().filter_map(|entry| {
                let event = entry.event()?;
                (log::is_step(event, "review") && event["by"] != "layer").then_some((entry.line, event))
            }).collect();
            for (_, review) in &reviews {
                gates.entry("review".into()).or_default().push(obj(vec![
                    ("ts", review["ts"].clone()), ("seconds", review["report"]["seconds"].clone()),
                ]));
            }
            for call in crate::journal::read(&project.journal_path(&id)) {
                if call["command"] != "launch" {
                    continue;
                }
                let reported = reviews.iter().any(|(line, event)| crate::journal::wrote(&call, *line, event));
                for (launch, recorded) in [(&call["resume_attempt"]["launch"], false), (&call["launch"], reported)] {
                    if launch["role"] == "review" && launch["started"] == true && !recorded
                    {
                        gates.entry("review".into()).or_default().push(obj(vec![
                            ("ts", call["ts"].clone()), ("seconds", launch["seconds"].clone()),
                        ]));
                    }
                }
            }
            if log_kind(&id) == LogKind::Change {
                for (_, approval) in log::events(&entries).into_iter().filter(|(_, event)| {
                    log::kind(event) == "approval" && event["of"] == "change"
                }) {
                    gates.entry("person-review".into()).or_default()
                        .push(obj(vec![("ts", approval["ts"].clone())]));
                }
                let (crossed, paths) = metrics::no_gate(&log::events(&entries));
                if crossed == Some(true) || !paths.is_empty() {
                    no_gate.insert(id.clone(), (crossed.unwrap_or(false), paths));
                }
                let p = state::Progress::of(&id, &entries);
                if p.shipped.is_some() {
                    if !p.landing_warnings.is_empty() {
                        landing_warnings.insert(id.clone(), p.landing_warnings.clone());
                    }
                    let mut hits = p.touched_zones().to_vec();
                    if bp.split() {
                        let paths = p.last_gates.as_ref().and_then(|run| {
                            touched(ctx, &run.start, run.head.as_deref()?).ok()
                        }).unwrap_or_else(|| p.paths.clone());
                        let (matched, provisional) = color::sort_paths(&ctx.root, &bp, &paths).map_err(Fail::usage)?;
                        hits = matched.into_keys().collect();
                        for path in provisional.into_iter().filter(|path| !crate::judged::is_bookkeeping(path)) {
                            if *zones.entry(path.clone()).or_insert(true) {
                                hits.push(path);
                            }
                        }
                    }
                    hits.sort();
                    hits.dedup();
                    let result = zone_change(&entries, &p);
                    for zone in hits {
                        changes.entry(zone).or_default().push((id.clone(), result));
                    }
                    if let Some(at) = p.shipped_at {
                        shipped.push((at, id));
                    }
                }
            }
        }
        for (id, warnings) in &landing_warnings {
            for warning in warnings {
                out.say(format!("{id}: {warning}."));
            }
        }
        if !landing_warnings.is_empty() {
            out.fact("landing_warnings", json!(landing_warnings));
        }
        for line in metrics::no_gate_lines(&no_gate) {
            out.say(line);
        }
        out.fact("crossed_no_gate", no_gate.values().filter(|(crossed, _)| *crossed).count());
        out.fact("unwatched", json!(no_gate.into_iter().map(|(id, (_, paths))| (id, paths)).collect::<BTreeMap<_, _>>()));
        let mut gate_rows = Map::new();
        let mut silent = Vec::new();
        let mut narrow = Vec::new();
        let silent_after = bp.adjust_figure("silent_runs");
        for (gate, mut runs) in gates {
            runs.sort_by_key(|row| row.get("ts").and_then(Value::as_str).and_then(time::parse));
            let mut causes = BTreeMap::from([("product", 0), ("gate", 0), ("environment", 0), ("open", 0)]);
            for row in runs.iter().filter(|row| row.get("result").is_some_and(|result| result == "fail")) {
                let cause = row["failure_cause"].as_str().unwrap_or("open");
                *causes.entry(cause).or_default() += 1;
            }
            let seconds: Vec<_> = runs.iter().filter_map(|row| row.get("seconds").and_then(Value::as_f64)).collect();
            let median = (!seconds.is_empty()).then(|| metrics::median(seconds));
            let last_product = runs.iter().rposition(|row| row.get("failure_cause").is_some_and(|cause| cause == "product"));
            let last_caught = last_product.and_then(|i| runs[i].get("ts")).and_then(Value::as_str);
            let since = &runs[last_product.map_or(0, |i| i + 1)..];
            if gate != "seal" && bp.check(&gate).is_some_and(|g| g.kind == "machine")
                && causes["open"] == 0 && silent_after.is_some_and(|n| since.len() >= n)
            {
                silent.push(gate.clone());
            }
            let median_said = median.map_or_else(|| "no times".into(), |seconds| format!("{seconds:.1} s median"));
            out.say(format!("{gate}. {} runs, {} product failures, {} gate failures, {} environment failures, {} open. {median_said}. Last product failure {}.",
                runs.len(), causes["product"], causes["gate"], causes["environment"], causes["open"], last_caught.unwrap_or("unrecorded")));
            let mut slow = Vec::new();
            for row in &runs {
                if let (Some(seconds), Some(median)) = (
                    row.get("seconds").and_then(Value::as_f64),
                    row.get("recent_median_seconds").and_then(Value::as_f64),
                ) {
                    let detail = metrics::slow_gate_line(&gate, seconds, median);
                    out.say(format!("{}:{} {detail}", row["change"].as_str().unwrap_or_default(), row["line"]));
                    slow.push(json!({"change": row["change"], "line": row["line"], "seconds": seconds, "median_seconds": median}));
                }
            }
            let folders = gate_folders(&gate, &runs, &bp, &mut narrow, out);
            gate_rows.insert(gate, json!({"runs": runs.len(), "failures": causes, "median_seconds": median,
                "last_caught": last_caught, "slow_runs": slow.len(), "slow": slow, "folders": folders}));
        }
        let mut zone_rows = Map::new();
        let mut trusted = Vec::new();
        let mut trust_rules = Vec::new();
        for (id, provisional) in zones {
            let mut touched = changes.remove(&id).unwrap_or_default();
            touched.sort_by(|(a, first), (b, second)| (first.at, a).cmp(&(second.at, b)));
            let findings: usize = touched.iter().map(|(_, r)| r.new_findings).sum();
            let hidden = touched.iter().filter(|(_, r)| r.hidden_first_pass).count();
            if provisional
                && let Some(n) = bp.adjust_figure("trust_after").filter(|&n| touched.len() >= n
                    && touched.iter().rev().take(n).all(|(_, r)| r.reviewed && r.new_findings == 0))
            {
                trusted.push(id.clone());
                if bp.split() {
                    let date = time::now_string();
                    let date = &date[..10];
                    let reason = format!("{n} reviewed changes with 0 new findings in the latest {n}. {hidden} first hidden-example passes across {} shipped changes.", touched.len());
                    let title = format!("Trust {}", id.escape_debug());
                    let pattern = json!(format!(":(top,literal){id}"));
                    out.say(format!("Consider adding this rule to gdd/trust.feature:\n  Rule: {title}\n    Reason: {date}. {reason}\n    Scenario: Changes to this path\n      Given a change that touches {pattern}\n      Then its color is green"));
                    trust_rules.push(json!({"rule": title, "paths": [id], "date": date, "reason": reason}));
                } else {
                    out.say(format!("Consider trusting zone {id}. Its last reviewed changes brought no new findings."));
                }
            }
            out.say(format!("{id}. {} shipped changes, {findings} findings missed by gates, {hidden} first hidden-example passes.", touched.len()));
            zone_rows.insert(id, json!({"changes": touched.len(), "new_findings": findings, "hidden_first_pass": hidden}));
        }
        for id in &silent {
            out.say(format!("Consider retiring {id}. It has caught no product failure in the last {} runs.", silent_after.unwrap()));
        }
        super::closing::say_open_goals(&project, &bp, time::now(), out);
        let debt: Vec<_> = backlog::debt(&project, &main).iter().map(backlog::Debt::record).collect();
        for row in &debt {
            out.say(format!("{} owes {}. {}", row["piece"], row["kind"], row["what"]));
        }
        out.fact("debt", json!(debt));
        out.fact("gates", gate_rows);
        out.fact("zones", zone_rows);
        let caps = cap_history(&project, &bp, shipped, out);
        let mut proposals = json!({
            "trusted_zones": trusted, "silent_gates": silent, "open_goals": out.facts["open_goals"],
            "caps": caps, "narrow": narrow,
        });
        if bp.split() {
            proposals["trust_rules"] = json!(trust_rules);
        }
        out.fact("proposals", proposals);
        Ok(())
    })
}
