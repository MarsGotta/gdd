//! Shipping: the description of the merge request, taken from the log and the brief, never from
//! memory; and what went into the main branch, from git, never from what an agent says merged.

use crate::git;
use crate::log::{step, str_of};
use crate::project::{says_nothing, section, title};
use crate::state::State;
use serde_json::{Value, json};
use std::path::Path;

pub(crate) fn has_shipped_new(project: &crate::project::Project, except: Option<&str>) -> bool {
    project.log_ids().iter().filter(|id| Some(id.as_str()) != except && crate::state::product_id(id))
        .any(|id| {
            let entries = project.read_log(id);
            let progress = crate::state::Progress::of(id, &entries);
            progress.nature() == "new" && progress.shipped.is_some()
        })
}

pub(crate) fn floor_gates(bp: &crate::blueprint::Blueprint) -> Vec<crate::blueprint::Check> {
    bp.checks().into_iter().filter(|gate| {
        crate::gates::product_touch_gate(bp, gate) && gate.why.as_deref() == Some("floor")
    }).collect()
}

pub(crate) fn floor_complete(gates: &[crate::blueprint::Check]) -> bool {
    use crate::blueprint::Scope;
    gates.iter().filter(|gate| gate.scope.iter().max() == Some(&Scope::Form)).any(|form| {
        gates.iter().any(|gate| gate.id != form.id && gate.scope.contains(&Scope::Whole))
    })
}

fn secs(v: &Value) -> String {
    match v.as_f64() {
        Some(s) => format!("{s} s"),
        None => "not timed".into(),
    }
}

/// The description of a change's merge request.
pub fn describe(
    state: &State,
    events: &[(usize, &Value)],
    brief: Option<&(Value, String)>,
) -> String {
    let p = &state.progress;
    let id = &state.id;
    let body = brief.map(|b| b.1.as_str()).unwrap_or("");
    let mut out = vec![];
    out.push(format!("## {}", title(body).unwrap_or_else(|| id.clone())));
    out.push(String::new());
    out.push("### What changes".into());
    out.push(
        section(body, "What changes")
            .or_else(|| section(body, "Request"))
            .unwrap_or_else(|| {
                let paths = if p.paths.is_empty() {
                    "the paths of its log".to_string()
                } else {
                    p.paths.join(", ")
                };
                if crate::state::log_kind(id) == crate::state::LogKind::Setup {
                    format!(
                        "It sets up the project's gates ({id}), tried before they ship: {paths}."
                    )
                } else if let Some(r) = &p.request {
                    format!("{r}\n\nA change with no brief, to {paths}.")
                } else {
                    format!("A change with no brief, to {paths}.")
                }
            }),
    );
    out.push(String::new());
    let color = p.color.clone().unwrap_or_else(|| "unknown".into());
    out.push(format!("### Color: {color}"));
    let mut why = vec![];
    if !p.zones.is_empty() {
        why.push(format!("zones {}", p.zones.join(", ")));
    }
    if !p.uncovered.is_empty() {
        why.push(format!("{} no zone covers", p.uncovered.join(", ")));
    }
    if !p.why.is_empty() {
        why.push(p.why.clone());
    }
    // A person's lowering that still holds: who, from what, and their words, quoted.
    let lowered = p.lowered.as_ref().and_then(|l| {
        let (_, v) = events.iter().find(|(n, _)| *n == l.line)?;
        let (who, from) = (str_of(v, "who"), str_of(v, "from"));
        let words = json!(l.why);
        Some((l.line, format!("{who} lowered it from {from}, in their words: {words}")))
    });
    // What the reviewer found, or the layer where it needed none, unless that lowering came after
    // it and took it down.
    if let Some(r) = &p.last_review
        && let Some(rc) = &r.color
        && lowered.as_ref().is_none_or(|(line, _)| *line < r.line)
    {
        let by_layer = events.iter().any(|(n, v)| *n == r.line && v["by"] == "layer");
        let who = if by_layer { "layer" } else { "reviewer" };
        why.push(format!("the {who} found {rc} on what was touched"));
    }
    why.extend(lowered.map(|(_, said)| said));
    out.push(if why.is_empty() {
        "As its paths gave it.".into()
    } else {
        why.join("; ") + "."
    });
    out.push(String::new());
    out.push("### Gates".into());
    match p
        .last_gates
        .as_ref()
        .and_then(|g| events.iter().find(|(l, _)| *l == g.line))
    {
        Some((_, g)) => {
            if let Some(h) = g["head"].as_str() {
                out.push(format!(
                    "On {}, from {}:",
                    git::short(h),
                    git::short(str_of(g, "start"))
                ));
            }
            for e in g["gates"].as_array().cloned().unwrap_or_default() {
                out.push(format!(
                    "- {}: {}, {} (`{}`, exit {})",
                    str_of(&e, "gate"),
                    str_of(&e, "result"),
                    secs(&e["seconds"]),
                    str_of(&e, "command"),
                    e["exit"]
                ));
            }
            // What an emergency left: who opened that gate and why, in their words, quoted.
            for check in g["left"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let by = match p.left_by(check) {
                    Some(l) => format!("{}, in their words: {}", l.who, json!(l.why)),
                    None => "nobody the log names".into(),
                };
                out.push(format!(
                    "- {check}: left for afterwards by {by}. The change ships owing it: `gdd gates {id}` runs it once it is in use."
                ));
            }
        }
        None => out.push("- none ran on this head".into()),
    }
    out.push(String::new());
    out.push("### Review".into());
    let mut later: Vec<String> = vec![];
    match p
        .last_review
        .as_ref()
        .and_then(|r| events.iter().find(|(l, _)| *l == r.line))
    {
        // The layer's own, where the blueprint asks for a reviewer only when one is needed.
        Some((_, r)) if r["by"] == "layer" => out.push(format!(
            "No reviewer was needed: {}. The layer wrote the review step itself.",
            str_of(r, "why")
        )),
        Some((_, r)) => {
            out.push(format!(
                "{}, round {}{}.",
                str_of(r, "verdict"),
                r["report"]["round"],
                match r["report"]["model"].as_str() {
                    Some(m) => format!(", on {m}"),
                    None => String::new(),
                }
            ));
            for ran in r["ran"].as_array().cloned().unwrap_or_default() {
                out.push(format!(
                    "- ran `{}`: exit {}",
                    str_of(&ran, "command"),
                    ran["exit"]
                ));
            }
            for f in r["findings"].as_array().cloned().unwrap_or_default() {
                out.push(format!(
                    "- {} {}: {}",
                    str_of(&f, "id"),
                    str_of(&f, "where"),
                    str_of(&f, "what")
                ));
            }
            for c in r["closed"].as_array().cloned().unwrap_or_default() {
                out.push(format!(
                    "- {} closed: {}",
                    str_of(&c, "id"),
                    str_of(&c, "outcome")
                ));
                if str_of(&c, "outcome") == "minor" {
                    later.push(format!("finding {}", str_of(&c, "id")));
                }
            }
        }
        None => out.push("No review yet.".into()),
    }
    // What the reviewer listed under EVIDENCE:, bounded when read, in a fence so that nothing of it
    // renders as a link, an image or a heading.
    let evidence = p
        .last_review
        .as_ref()
        .map(|r| r.evidence.as_slice())
        .unwrap_or_default();
    if !evidence.is_empty() {
        let longest = evidence
            .iter()
            .flat_map(|e| e.split(|c| c != '`'))
            .map(str::len)
            .max()
            .unwrap_or(0);
        let fence = "`".repeat(longest.max(2) + 1);
        out.push(String::new());
        out.push("### Evidence".into());
        out.push(format!(
            "What the reviewer reported for the person who approves. Its files are in `.gdd/evidence/{id}/` of the copy of the project the review ran from, not in this repository."
        ));
        out.push(format!("{fence}text"));
        out.extend(evidence.iter().cloned());
        out.push(fence);
    }
    for (_, v) in events {
        if step(v) == "review" {
            for l in v["later"].as_array().cloned().unwrap_or_default() {
                if let Some(s) = l.as_str() {
                    later.push(s.to_string());
                }
            }
        }
    }
    out.push(String::new());
    out.push("### Left for later".into());
    // A brief that says it leaves nothing out says so only when nothing else was left for later.
    let wont =
        section(body, "What it won't do yet").filter(|w| !(says_nothing(w) && !later.is_empty()));
    if let Some(w) = &wont {
        out.push(w.clone());
    }
    for l in &later {
        out.push(format!("- {l}"));
    }
    if wont.is_none() && later.is_empty() {
        out.push("Nothing.".into());
    }
    out.push(String::new());
    out.push("### Undoing it".into());
    out.push(section(body, "Undoing it").unwrap_or_else(|| {
        if color == "red" {
            "No way to undo it was written: on red, the person decides knowing that.".into()
        } else {
            revert_merge("<merge>")
        }
    }));
    out.join("\n")
}

/// Reverse the product patch even when the merge included a log that has since grown.
pub(crate) fn revert_merge(commit: &str) -> String {
    format!("To git revert a merge while keeping its accounting, apply and stage the inverse with git diff --binary {commit} {commit}^1 -- . ':(exclude)gdd/log/**' ':(exclude)gdd/backlog.md' | git apply --3way --index. Commit it with a message body of This reverts commit {commit}.")
}

// ----- what went into the main branch -----

/// How a judged change is found in the main branch.
#[derive(Debug, Clone, PartialEq)]
pub enum WentIn {
    /// By the merge commit `merge`, whose other parent, `tip`, is the judged commit or stands for it.
    Merged { tip: String, merge: String },
    /// By a fast-forward: the main branch's own line holds the judged commit, and after it, up to
    /// `tip`, only the layer's bookkeeping.
    FastForward { tip: String },
    /// By squash or rebase: the commits of the main branch that brought the change's files, the
    /// last one `at`, hold exactly what was judged in each of its `files`, and nothing else.
    Content { files: usize, at: String, first: String },
}

/// Why what the main branch holds can't be said to be what was judged: a refusal's code and words,
/// and, when the change is in it with what nobody judged, the commit of the main branch it landed
/// in, which a person may keep. None where it wrote the layer's own logs: those nobody keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct NotIn {
    pub code: &'static str,
    pub why: String,
    pub at: Option<String>,
}

fn not_in(code: &'static str, why: String) -> NotIn {
    NotIn { code, why, at: None }
}

/// What the waiver of a person names when they keep what the main branch took with a change and
/// nobody judged: it is in the main branch either way (decision 212).
pub const UNJUDGED: &str = "unjudged";

/// The person's waiver that keeps what nobody judged at the commit `at`, written since the
/// change's last gates for that commit and no other.
pub fn kept_unjudged<'a>(p: &'a crate::state::Progress, at: &str) -> Option<&'a crate::state::Left> {
    let gates = p.last_gates.as_ref().map_or(0, |g| g.line);
    p.left_by(UNJUDGED).filter(|w| w.line > gates && w.at.as_deref() == Some(at))
}

/// What went in at `at`, taken for the main branch's tip, of a change judged at `judged` from
/// `start`: what `--done` finds there. A person keeps it only where this is `unjudged` with that
/// very `at`, which never wrote the layer's logs or backlog; a waiver and verify hold it to that.
pub fn went_in_at(root: &Path, id: &str, main: &str, start: &str, judged: &str, at: &str, review_open: bool) -> Result<WentIn, NotIn> {
    let stands = |c: &str| c == judged || crate::judged::only_bookkeeping(root, id, judged, c);
    let went = went_in(root, id, main, at, start, judged, review_open.then_some(at), &stands);
    if review_open { unreviewed_landing(root, id, main, start, went) } else { went }
}

/// A landing commit belongs to the main branch's first-parent line.
pub(crate) fn on_main_line(root: &Path, at: &str, tip: &str) -> bool {
    at == tip || git::is_ancestor(root, at, tip)
        && git::first_parents(root, at, tip).ok().and_then(|line| {
            git::parents(root, line.first()?).into_iter().next()
        }).as_deref() == Some(at)
}

/// A landed change with a fix or no review is also unjudged. A copy on main can already hold
/// the files the merge wrote, so only a bookkeeping receipt can vouch for a change to them.
pub(crate) fn unreviewed_landing(
    root: &Path, id: &str, main: &str, start: &str, went: Result<WentIn, NotIn>,
) -> Result<WentIn, NotIn> {
    let (at, from, extra) = match went {
        Ok(WentIn::Merged { merge, .. }) => {
            let from = format!("{merge}^1");
            (merge, Some(from), None)
        }
        Ok(WentIn::FastForward { tip }) => (tip, Some(start.to_owned()), None),
        Ok(WentIn::Content { at, first, .. }) => {
            let from = format!("{first}^1");
            (at, Some(from), None)
        }
        Err(NotIn { code: UNJUDGED, at: Some(at), why }) => {
            let from = if git::parents(root, &at).len() > 1 { Some(format!("{at}^1")) }
                else { git::merge_base(root, start, &at) };
            (at, from, Some(why))
        }
        Err(n) => return Err(n),
    };
    let commits = crate::judged::bookkeeping_commits(root, id);
    let wrote_logs = from.and_then(|from| git::diff_names(root, &from, &at).ok()).is_none_or(|paths| {
        paths.iter().filter(|p| crate::judged::is_bookkeeping(p)).any(|p| {
            !git::blob_at(root, &at, p).is_some_and(|blob| {
                commits.iter().any(|(_, files)| files.get(p) == Some(&blob))
            })
        })
    });
    let mut why = format!("{id} landed in {main} at {at} without a passing review");
    if let Some(extra) = extra {
        why.push_str(&format!(". {extra}"));
    }
    if wrote_logs {
        why.push_str(". The merge changed the layer's logs or backlog without a bookkeeping receipt");
    }
    Err(unjudged(&at, wrote_logs, why))
}

/// In the main branch at `at`, with what nobody judged; never to keep when it wrote the layer's
/// logs or the backlog, which the layer alone writes (decision 212).
fn unjudged(at: &str, wrote_logs: bool, why: String) -> NotIn {
    NotIn { code: "unjudged", why, at: (!wrote_logs).then(|| at.to_string()) }
}

/// Whether, from `from` to `to`, a log of the layer or the backlog came to hold what the layer
/// never wrote there.
fn wrote_logs(root: &Path, id: &str, from: &str, to: &str) -> bool {
    git::diff_names(root, from, to).map_or(true, |names| {
        names.iter().any(|p| {
            crate::judged::is_bookkeeping(p) && !crate::judged::bookkeeping_known(root, id, to, p)
        })
    })
}

/// Compare the entries of the change's paths after rewritten history, including their modes.
pub(crate) fn same_landed_files(root: &Path, work: &str, at: &str, paths: &[String]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let tree = |commit| {
        let mut args = vec!["--literal-pathspecs", "ls-tree", "-r", "-z", commit, "--"];
        args.extend(paths.iter().map(String::as_str));
        git::out(root, &args).ok()
    };
    tree(work).is_some_and(|expected| tree(at).as_ref() == Some(&expected))
}

/// What went into `main`, at `main_tip`, of a change judged at `judged` from `start`. `stands(c)`
/// says whether a commit is the judged one or stands for it by the layer's own rule (it differs
/// only in the layer's bookkeeping). `bound` is the tip that was merged, as the change's branch or
/// `--head` gives it, when there is one.
///
/// - The judged commit on the main branch's own line: a fast-forward. After it come the change's
///   bookkeeping commits, then whatever the main branch took next. When anything that is not
///   bookkeeping comes after them, only `bound` can say where the change ended: a plain commit, or
///   a merge (the builder's own merge of the main branch looks just like the next change's merge),
///   may be the change's as well as the next one's. Without a bound inside the bookkeeping run, it
///   can't be told.
/// - The judged commit in the main branch through a merge: the oldest commit of the main branch's
///   own line that holds it is the merge that brought it, and its other parent is what was merged.
///   A later merge whose other parent carries on from the judged commit without that merge brought
///   more of the change's own line, and must stand for it too.
/// - Not in it: a squash or a rebase. See [`by_content`].
#[allow(clippy::too_many_arguments)]
pub fn went_in(
    root: &Path,
    id: &str,
    main: &str,
    main_tip: &str,
    start: &str,
    judged: &str,
    bound: Option<&str>,
    stands: &dyn Fn(&str) -> bool,
) -> Result<WentIn, NotIn> {
    if !git::is_ancestor(root, judged, main_tip) {
        return by_content(root, id, main, main_tip, start, judged)
            .map(|(files, at, first)| WentIn::Content { files, at, first });
    }
    let base = (!start.is_empty())
        .then(|| git::merge_base(root, start, main_tip))
        .flatten()
        .ok_or_else(|| {
            not_in(
                "not-merged",
                format!("no <start> of the change that {main} holds: where it began can't be told"),
            )
        })?;
    let line = git::first_parents(root, &base, main_tip)
        .map_err(|e| not_in("not-merged", format!("{main}'s history can't be read: {e}")))?;
    if let Some(i) = line.iter().position(|c| c == judged) {
        let mut end = i;
        while end + 1 < line.len() && stands(&line[end + 1]) {
            end += 1;
        }
        let run = &line[i..=end];
        let bounded = bound.filter(|b| run.iter().any(|c| c == b));
        if let Some(next) = line.get(end + 1)
            && bounded.is_none()
        {
            return Err(not_in(
                "which-tip",
                format!(
                    "{} went into {main} by a fast-forward, and the commit after it, {}, isn't the layer's bookkeeping: whether it is the change's or the next one's can't be told",
                    git::short(&line[end]),
                    git::short(next)
                ),
            ));
        }
        return Ok(WentIn::FastForward {
            tip: bounded.unwrap_or(judged).to_string(),
        });
    }
    // The main branch's own line holds the judged commit from one commit on, and from then on
    // every commit of it does.
    let e = line.partition_point(|c| !git::is_ancestor(root, judged, c));
    let Some(merge) = line.get(e) else {
        return Err(not_in(
            "not-merged",
            format!(
                "{} is in {main}, but not on its own line",
                git::short(judged)
            ),
        ));
    };
    let Some(tip) = git::parents(root, merge)
        .into_iter()
        .skip(1)
        .find(|p| git::is_ancestor(root, judged, p))
    else {
        return Err(unjudged(
            merge,
            wrote_logs(root, id, judged, merge),
            format!(
                "{} brought {} into {main}, and it is not a merge of it: what came with it can't be told",
                git::short(merge),
                git::short(judged)
            ),
        ));
    };
    if !stands(&tip) {
        return Err(unjudged(
            merge,
            wrote_logs(root, id, judged, &tip),
            format!(
                "{main} took {} by the merge {}, and it differs from {}, the commit that was judged, in more than the layer's bookkeeping",
                git::short(&tip),
                git::short(merge),
                git::short(judged)
            ),
        ));
    }
    for later in &line[e + 1..] {
        for q in git::parents(root, later).iter().skip(1) {
            if git::is_ancestor(root, judged, q) && !git::is_ancestor(root, merge, q) && !stands(q)
            {
                return Err(unjudged(
                    later,
                    wrote_logs(root, id, judged, q),
                    format!(
                        "{main} took {} by the merge {}, which carries on from {} with what nobody judged",
                        git::short(q),
                        git::short(later),
                        git::short(judged)
                    ),
                ));
            }
        }
    }
    Ok(WentIn::Merged {
        tip,
        merge: merge.clone(),
    })
}

/// A change merged by squash or by rebase, whose commits aren't in `main`: the commits of the
/// main branch's own line since it met the change's `<start>` that touched the change's files, its
/// seal's among them, are what brought it. They, and any commit between them, must change nothing but the change's files
/// and the layer's bookkeeping, and the last of them must hold the judged blob of every file the
/// change touched. Commits before the first of them and after the last, which touch none of its
/// files, are taken for other changes; one between them can't be told from the change, and is
/// refused. Returns how many files matched and the last and first commits that brought them.
pub fn by_content(
    root: &Path,
    id: &str,
    main: &str,
    main_tip: &str,
    start: &str,
    judged: &str,
) -> Result<(usize, String, String), NotIn> {
    let missing = |why: String| {
        not_in(
            "not-merged",
            format!(
                "{} is not in {main} yet, and {main} doesn't hold what was judged ({why}): a ship is written once the change is in",
                git::short(judged)
            ),
        )
    };
    if start.is_empty() {
        return Err(missing("no <start> to compare from".into()));
    }
    let base = git::merge_base(root, start, main_tip)
        .ok_or_else(|| missing(format!("<start> shares no commit with {main}")))?;
    // From where it met the main branch, not from its seal: a squash brings the brief, the
    // scenarios and the sealed tests with the build, and the gates judged them too (decision 210).
    let touched = git::diff_names(root, &base, judged).map_err(&missing)?;
    if touched.is_empty() {
        return Err(missing("the change touched no file".into()));
    }
    let line = git::first_parents(root, &base, main_tip).map_err(&missing)?;
    let mut changed = vec![];
    for c in &line {
        changed.push(git::changed_by(root, c).map_err(&missing)?);
    }
    let brought: Vec<usize> = (0..line.len())
        .filter(|&k| changed[k].iter().any(|p| touched.contains(p)))
        .collect();
    let (Some(&first), Some(&last)) = (brought.first(), brought.last()) else {
        return Err(missing(format!(
            "no commit of {main} since {} touched its files",
            git::short(&base)
        )));
    };
    let files = crate::judged::holds_judged(root, &base, judged, &line[last]).map_err(&missing)?;
    for k in first..=last {
        let extra: Vec<&str> = changed[k]
            .iter()
            .filter(|p| {
                !touched.contains(p) && !crate::judged::bookkeeping_known(root, id, &line[k], p)
            })
            .map(String::as_str)
            .collect();
        if extra.is_empty() {
            continue;
        }
        return Err(unjudged(
            &line[last],
            extra.iter().any(|p| crate::judged::is_bookkeeping(p)),
            if brought.contains(&k) {
                format!(
                    "{} brought {} into {main} along with the change's files, and nobody judged them",
                    git::short(&line[k]),
                    extra.join(", ")
                )
            } else {
                format!(
                    "{} changed {} between the commits that brought the change into {main}: it can't be told from the change, and nobody judged it",
                    git::short(&line[k]),
                    extra.join(", ")
                )
            },
        ));
    }
    Ok((files, line[last].clone(), line[first].clone()))
}
