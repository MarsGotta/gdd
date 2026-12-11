//! Shipping: what goes in, the bookkeeping, the merge and the record of it.

use super::*;

pub fn ship_describe(ctx: &Ctx, id: &str) -> Out {
    run("ship", |out| {
        let l = load(ctx, id)?;
        if l.state.next.step != "ship" {
            return Err(Fail::refuse(
                "out-of-order",
                format!("{id} isn't ready to ship: {}", l.state.next.say),
                way_on(&l, id),
            ));
        }
        let events = log::events(&l.entries);
        let brief = l.project.brief(id);
        let mut text = crate::ship::describe(&l.state, &events, brief.as_ref());
        if let Some(size) = counting::size_warning(&l) {
            text.push_str(&format!("\n{size}\n"));
        }
        // Printed once, as the lines a pull request takes: the skills read it there (decision 213).
        for line in text.lines() {
            out.say(line.to_string());
        }
        Ok(())
    })
}

/// The head a change ships: the one the state was derived on (named with `--head`, else the tip
/// of its branch), else, with no branch, the commit that was judged.
fn ship_head(l: &Loaded, id: &str) -> R<String> {
    l.state
        .git
        .head
        .clone()
        .or_else(|| judged_commit(l).map(|(_, j)| j))
        .ok_or(Fail::missing(
            format!("the head of {id}"),
            format!("no head for {id}: no branch and no gates step names one; pass --head"),
        ))
}

/// The `<start>` and the commit the change was judged on: the head its last passing gates judged,
/// from the start they judged it from; for a setup log, the head its trial judged.
pub(super) fn judged_commit(l: &Loaded) -> Option<(String, String)> {
    let p = &l.state.progress;
    if p.kind == Some(LogKind::Setup) {
        let r = p.last_review.as_ref().filter(|r| r.verdict == "pass")?;
        Some((r.start.clone().unwrap_or_default(), r.head.clone()?))
    } else {
        let g = p.last_gates.as_ref().filter(|g| g.passed)?;
        Some((g.start.clone(), g.head.clone()?))
    }
}

/// The remote the main branch follows, else `origin`: one this repository has, by a plain name
/// that can't reach git as an option, a path or a URL (decision 212).
fn main_remote(root: &Path, main: &str) -> Option<String> {
    let follows = git::out(root, &["config", &format!("branch.{main}.remote")]).unwrap_or_default();
    let name = if follows.is_empty() { "origin".to_string() } else { follows };
    let plain = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let listed = git::out(root, &["remote"]).unwrap_or_default().lines().any(|r| r == name);
    (plain && listed).then_some(name)
}

/// The tip of `main` on `remote`, fetched now: a remote-tracking ref stored before may have been
/// written by anyone who can write to this repository.
fn fetch_main(root: &Path, remote: &str, main: &str) -> Result<String, String> {
    // The config may name what runs at the other end, or an `ext::` transport: neither does here.
    // `--upload-pack` and not `-c`: git takes the config's own value before one given by `-c`.
    let head = format!("refs/heads/{main}");
    let fetch = [
        "-c", "protocol.ext.allow=never", "fetch", "--quiet", "--no-tags", "--no-recurse-submodules", "--upload-pack=git-upload-pack",
        "--end-of-options", remote, &head,
    ];
    git::out_env(root, &git::guarded(&fetch), &[("GIT_TERMINAL_PROMPT", "0")])?;
    git::commit_of(root, "FETCH_HEAD").ok_or_else(|| format!("{remote} gave no {main}"))
}

pub(super) fn landed_on_main(root: &Path, main: &str, at: &str) -> bool {
    let Some(tip) = git::commit_of(root, &git::branch_ref(main)) else { return false };
    crate::ship::on_main_line(root, at, &tip)
        || main_remote(root, main).and_then(|remote| fetch_main(root, &remote, main).ok())
            .is_some_and(|fetched| git::is_ancestor(root, &tip, &fetched)
                && crate::ship::on_main_line(root, at, &fetched))
}

/// Bring this copy's main up to `tip`, fetched from `from`, when it only falls behind it: the
/// copy's logs and backlog, which hold more than any branch's, are set aside and put back as
/// `--merge` does. Then what comes next here sees the change shipped. Otherwise, what to do.
fn follow_main(ctx: &Ctx, id: &str, main: &str, from: &str, tip: &str, out: &mut Out) {
    let on = git::out(&ctx.root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).unwrap_or_default();
    let by_hand = format!(
        "with gdd/log and gdd/backlog.md moved out of the way, git merge --ff-only {tip} on {main}, then put them back: this copy's are the newer"
    );
    if on != main {
        let elsewhere = !matches!(git::checked_out_in(&ctx.root, main), Ok(None));
        let old = git::commit_of(&ctx.root, &git::branch_ref(main)).unwrap_or_default();
        let move_it = || git::out(&ctx.root, &git::guarded(&["update-ref", &git::branch_ref(main), tip, &old]));
        if elsewhere || move_it().is_err() {
            out.act(format!("this copy's {main} stays behind {from}, which holds the change: where it is checked out, {by_hand}"));
        }
        return;
    }
    let aside = match Aside::take(ctx, id, tip, out) {
        Ok(aside) => aside,
        Err(f) => {
            out.act(format!("this copy's {main} stays behind {from}, which holds the change: {}. Set that aside, then {by_hand}", f.why));
            return;
        }
    };
    let merged = git::out(&ctx.root, &git::guarded(&["merge", "--ff-only", "--quiet", tip]));
    aside.put_back(ctx, merged.is_err(), out);
    match merged {
        Ok(_) => out.say(format!("brought this copy's {main} up to {from}, keeping the copy's logs and backlog")),
        Err(e) => out.act(format!("this copy's {main} stays behind {from}: {}. Settle that, then {by_hand}", e.lines().last().unwrap_or(""))),
    }
}

/// What the waiver of a person names when they decide a red change ships with no way to undo it
/// written: no check of the blueprint, so nothing of the gates is left for it.
pub(super) const UNDOING: &str = "undoing-it";

pub(super) fn needs_undo_amendment(l: &Loaded) -> bool {
    let p = &l.state.progress;
    p.kind == Some(LogKind::Change)
        && p.color_now() == Some("red")
        && p.brief_line.is_some()
        && !p.has_brief()
        && p.undoing.is_none()
        && p.shipped.is_none()
}

pub(super) fn undo_amendment_command(l: &Loaded, id: &str) -> Option<String> {
    let line = l.state.progress.brief_line.filter(|_| needs_undo_amendment(l))?;
    Some(format!("gdd correct {id} --line {line} --undo \"<how to undo the change>\""))
}

/// Why a red change doesn't ship yet: its brief says there is no way back and no person decided
/// it ships knowing that, or its brief step is from before the layer read how it is undone.
pub(super) fn no_way_back(l: &Loaded, id: &str) -> Option<String> {
    let p = &l.state.progress;
    let red = p.kind == Some(LogKind::Change) && p.color_now() == Some("red");
    if !red || p.shipped.is_some() {
        return None;
    }
    // A person's decision is for the brief as it stood: a later version asks for it again.
    let path = format!("gdd/briefs/{id}.md");
    let same_brief = |w: &state::Left| w.files.contains_key(&path) && w.files.get(&path) == p.brief_files.get(&path);
    let decided = p.left_by(UNDOING).is_some_and(|w| w.version == p.version && same_brief(w));
    // What the brief step read of it decides: a way to undo it, or that there is none, which
    // waits for the person's decision. A step from before the layer read it has neither: on red
    // nothing ships until the layer has read one of the two lines, in a new version of the brief.
    match &p.undoing {
        Some(read) if decided || read["undo"].is_string() => None,
        Some(read) => Some(format!(
            "{id} is red and its brief says there is no way back ({}): it ships only with the person's decision for this brief",
            str_of(read, "no_way_back")
        )),
        None => Some(format!(
            "{id} is red and its brief step doesn't hold how it is undone, which the layer reads from one of two lines: nothing red ships before it has"
        )),
    }
}

/// What moves it. Where the brief writes no way back, that is writing one: shipping with none is
/// never the agent's to bring up, so it is told how a person's decision is recorded only for when
/// they ask for it themselves. Where the brief itself says there is none, which the person
/// approved, the ship waits for their decision, and theirs alone.
pub(super) fn way_back_or_decision(l: &Loaded, id: &str) -> String {
    if let Some(command) = undo_amendment_command(l, id) {
        return format!("have the orchestrator record how to undo the judged change: {command}");
    }
    let waiver = format!("gdd waiver {id} --who <person> --gate {UNDOING} --why \"<their words>\" --backlog <item>");
    if l.state.progress.undoing.is_some() {
        return format!("it waits for the person's decision that it ships knowing that, for this brief and no other: once they say so, {waiver}");
    }
    format!(
        "log a new version of its brief with one of the two lines under `## Undoing it` (load gdd-brief): `Undo: <how>`, or `No way back: <why>`, which then waits for the person's decision. gdd brief {id} <files> --paths <path>..."
    )
}

/// What the state must allow before anything ships: the ship step itself, and a next step that
/// is shipping, derived on the head that ships. `--head` only names that head: it never stands in
/// for the state being ready, so a head nobody judged never goes in.
fn ready_to_ship(l: &Loaded, id: &str) -> R<()> {
    allowed(l, id, "ship", None)?;
    ship_requirements(l, id)?;
    if l.state.next.step != "ship" {
        return Err(Fail::refuse(
            "out-of-order",
            format!("{id} isn't ready to ship: {}", l.state.next.say),
            way_on(l, id),
        ));
    }
    Ok(())
}

fn ship_requirements(l: &Loaded, id: &str) -> R<()> {
    // Nothing ships from a seal that moved where the layer didn't record it, as nothing is judged.
    if let Some((said, way)) = super::gating::seal_moved(l, id) {
        return Err(Fail::refuse("seal-moved", format!("{said}, so nothing ships from it"), way));
    }
    if let Some(why) = no_way_back(l, id) {
        // A brief the layer has still to read is the agent's to write; a decision is the person's.
        let code = if l.state.progress.undoing.is_some() { "needs-person" } else { "undoing-form" };
        return Err(Fail::refuse(code, why, way_back_or_decision(l, id)));
    }
    Ok(())
}

/// The commit the change was judged on, which `head` must be, or stand for by the layer's own
/// rule (it differs only in the layer's bookkeeping); and on a change, the review judged it too.
fn check_floor(l: &Loaded, id: &str, start: &str, judged: &str) -> R<bool> {
    if l.bp.gate_key() != "gates" || log_kind(id) != LogKind::Change
        || l.state.progress.nature() != "new" || crate::ship::has_shipped_new(&l.project, Some(id))
    {
        return Ok(false);
    }
    let no_floor = |why| Fail::refuse("missing-floor", why, format!(
        "have the checks role add the form and start gates in this change, then run them on the build: gdd launch {id} checks"
    ));
    let plan_at = if l.state.progress.checks_on_branch() {
        l.state.git.main_tip.as_deref().unwrap_or(start)
    } else {
        start
    };
    let plan = l.project.checked_blueprint_at(plan_at)?.ok_or_else(|| {
        no_floor("the first new change needs the form and start gates in the plan at its seal")
    })?;
    let mut floor = crate::ship::floor_gates(&plan);
    if !crate::ship::floor_complete(&floor) {
        return Err(no_floor("the first new change needs a form gate and a separate whole-product start gate marked why: floor at its seal"));
    }
    let run = gates::full_runs(&l.entries).next_back().filter(|run| run["start"] == start && run["head"] == judged);
    floor.retain(|gate| run.is_some_and(|run| gates::checks_in(run).any(|entry| {
        entry["gate"] == gate.id && (entry["result"] == "pass" || entry["debt_clear"] == true)
    })));
    if !crate::ship::floor_complete(&floor) {
        return Err(no_floor("the form and start gates must both pass on what the first new change ships, or compare with no new failure"));
    }
    Ok(true)
}

fn judged_for(ctx: &Ctx, l: &Loaded, id: &str, head: &str) -> R<(String, bool)> {
    let gv = &l.state.git;
    let unjudged = |why: String| Fail::refuse("unjudged", why, format!("gdd next {id}"));
    let Some((start, judged)) = judged_commit(l) else {
        return Err(unjudged(
            "no step the layer wrote names the commit that was judged".into(),
        ));
    };
    let stands = |a: &str, b: &str| {
        a == b || gv.stands_for(a, b) || crate::judged::only_bookkeeping(&ctx.root, id, a, b)
    };
    if !stands(&judged, head) {
        return Err(unjudged(format!(
            "{} is not {}, the commit that was judged, and differs from it in more than the layer's bookkeeping",
            git::short(head),
            git::short(&judged)
        )));
    }
    if l.state.progress.kind != Some(LogKind::Setup) {
        let reviewed = l
            .state
            .progress
            .last_review
            .as_ref()
            .and_then(|r| r.head.clone());
        if !reviewed.is_some_and(|r| stands(&r, &judged) || stands(&r, head)) {
            return Err(unjudged(format!(
                "the review didn't judge {}, the commit its gates judged",
                git::short(&judged)
            )));
        }
    }
    if l.state.progress.nature() == "undo" {
        super::sealing::check_undo(ctx, l, &start, &judged)?;
    }
    let first_with_floor = check_floor(l, id, &start, &judged)?;
    Ok((judged, first_with_floor))
}

/// The orchestrator's bookkeeping in the working copy that travels with a change: the backlog,
/// and of the logs directly in `gdd/log/` named for a valid id ([`crate::judged::is_bookkeeping`]),
/// the change's own, the blueprint's, and those of every change that is over, shipped or dropped.
/// A change still under way ships its log with itself. Their engine journals go with them, which
/// vouch for each bookkeeping commit, but not the blueprint's: the copy goes on writing it, and
/// two pull requests would carry it with different tails, which their merge can't hold as the
/// layer wrote it (decision 211).
fn bookkeeping_files(l: &Loaded, root: &Path, id: &str) -> Vec<String> {
    let travels = |x: &str| {
        if x == id || x == "blueprint" {
            return true;
        }
        let p = state::Progress::of(x, &l.project.read_log(x));
        p.shipped.is_some() || p.brief_stopped.is_some()
    };
    let mut out = vec![];
    if let Ok(d) = std::fs::read_dir(root.join("gdd/log")) {
        for e in d.flatten() {
            if e.file_type().is_ok_and(|t| t.is_file())
                && let Ok(n) = e.file_name().into_string()
                && crate::judged::is_bookkeeping(&format!("gdd/log/{n}"))
                && match n.strip_suffix(".engine.jsonl") {
                    Some(journal) => journal != "blueprint" && travels(journal),
                    None => n.strip_suffix(".jsonl").is_some_and(travels),
                }
            {
                out.push(format!("gdd/log/{n}"));
            }
        }
    }
    out.sort();
    if root.join("gdd/backlog.md").is_file() {
        out.push("gdd/backlog.md".into());
    }
    out
}

/// The change's branch and its tip, which must still be `head`, the commit the state was derived
/// on: a branch that moved since carries what nobody judged.
fn branch_at(ctx: &Ctx, l: &Loaded, id: &str, head: &str) -> R<(String, String)> {
    let branch = l.state.git.branch.clone().ok_or(Fail::missing(
        format!("the branch of {id}"),
        format!("no branch for {id} (work/{id}, gdd-build/{id}, build/{id}, or gdd-seal/{id} for a setup log): pass --branch"),
    ))?;
    let reference = format!("refs/heads/{branch}");
    let tip = git::commit_of(&ctx.root, &reference).ok_or(Fail::missing(
        reference.clone(),
        format!("{branch} is not a local branch"),
    ))?;
    if tip != head {
        return Err(branch_moved(&branch, &tip, head, id));
    }
    Ok((branch, tip))
}

fn branch_moved(branch: &str, tip: &str, head: &str, id: &str) -> Fail {
    Fail::refuse(
        "branch-moved",
        format!(
            "{branch} is at {}, and the commit that stands judged is {}: the branch moved, and what it holds now wasn't judged",
            git::short(tip),
            git::short(head)
        ),
        format!("gdd next {id}: it names what judges the branch as it is now"),
    )
}

/// Commit the bookkeeping on top of the change's branch, which must be at `head`, when its tip
/// doesn't hold it as it is. Returns the new tip, and whether it moved. The commit it makes goes
/// to the call's journal with the blob of each file it changed: that is how the layer knows later
/// that a head differs from the judged one only by its own bookkeeping.
fn commit_bookkeeping(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    head: &str,
    out: &mut Out,
) -> R<(String, bool)> {
    let (branch, tip) = branch_at(ctx, l, id, head)?;
    let reference = format!("refs/heads/{branch}");
    let files = bookkeeping_files(l, &ctx.root, id);
    if files.is_empty() {
        return Ok((tip, false));
    }
    let worktrees = git::out(&ctx.root, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    if worktrees
        .lines()
        .any(|w| w.trim() == format!("branch {reference}"))
    {
        out.say(format!(
            "note: {branch} is checked out in a worktree, which now trails it by the bookkeeping: remove it once the change is in"
        ));
    }
    let msg = format!("Bookkeeping of {id}: the logs, its journal and the backlog");
    let c = seal::commit_on(&ctx.root, &reference, &tip, &files, &msg)
        .map_err(|e| Fail::refuse("bookkeeping", e, format!("gdd next {id}")))?;
    if !c.unchanged {
        let changed = git::diff_names(&ctx.root, &tip, &c.commit).unwrap_or_default();
        let blobs: Map<String, Value> = c
            .files
            .iter()
            .filter(|(f, _)| changed.contains(f))
            .map(|(f, h)| (f.clone(), json!(h)))
            .collect();
        let mut journal = match out.journal.take() {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        };
        journal.insert(
            "bookkeeping".into(),
            json!({"commit": c.commit, "parent": tip, "files": blobs}),
        );
        out.journal = Some(Value::Object(journal));
    }
    Ok((c.commit, !c.unchanged))
}

pub fn ship_bookkeeping(ctx: &Ctx, id: &str) -> Out {
    run("ship", |out| {
        let l = load_attempt(ctx, id, "ship", out)?;
        need_repo(ctx, "the bookkeeping is committed with git")?;
        git_writes(ctx)?;
        git_commits(ctx)?;
        ready_to_ship(&l, id)?;
        let head = ship_head(&l, id)?;
        judged_for(ctx, &l, id, &head)?;
        let (commit, moved) = commit_bookkeeping(ctx, &l, id, &head, out)?;
        if moved {
            out.say(format!(
                "committed the logs, its journal and the backlog on {} as {commit}; the checkout and its index were not touched",
                l.state.git.branch.clone().unwrap_or_default()
            ));
        } else {
            out.say(format!(
                "{} already holds the bookkeeping as it is, at {}",
                l.state.git.branch.clone().unwrap_or_default(),
                git::short(&commit)
            ));
        }
        out.say(format!(
            "what the layer logs from now on travels with the next change; next: open the pull request, and once it is merged: gdd ship {id} --done <where>"
        ));
        out.fact("commit", json!(commit));
        out.fact("moved", moved);
        Ok(())
    })
}

/// One entry of `git status --porcelain=v1 -z`: its two status letters and its path.
fn status_entries(root: &Path) -> R<Vec<(char, char, String)>> {
    let o = git::run(
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )
    .map_err(|e| Fail::missing("the status of the checkout", e))?;
    let parts: Vec<String> = o
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect();
    let mut out = vec![];
    let mut i = 0;
    while i < parts.len() {
        let e = &parts[i];
        if e.len() < 4 {
            i += 1;
            continue;
        }
        let mut c = e.chars();
        let (x, y) = (c.next().unwrap_or(' '), c.next().unwrap_or(' '));
        out.push((x, y, e[3..].to_string()));
        i += if x == 'R' || x == 'C' { 2 } else { 1 };
    }
    Ok(out)
}

/// The checkout is on the main branch, and the change has a branch to merge.
fn branch_on_main(ctx: &Ctx, l: &Loaded, id: &str, main: &str) -> R<String> {
    let on =
        git::out(&ctx.root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).unwrap_or_default();
    if on != main {
        return Err(Fail::refuse(
            "not-on-main",
            format!(
                "the checkout is on {}, not on {main}",
                if on.is_empty() {
                    "a detached head".into()
                } else {
                    on
                }
            ),
            format!("check out {main} in the orchestrator's copy, then: gdd ship {id} --merge"),
        ));
    }
    l.state.git.branch.clone().ok_or(Fail::missing(
        format!("the branch of {id}"),
        format!("no branch for {id}: pass --branch"),
    ))
}

/// The bookkeeping first, so the branch holds the copy's logs and backlog as they are. The
/// branch must still be at the head that stands judged, and what merges is that commit, with
/// the bookkeeping on top, by its hash.
fn bookkeeping_on_branch(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    head: &str,
    judged: &str,
    branch: &str,
    out: &mut Out,
) -> R<String> {
    let (tip, moved) = commit_bookkeeping(ctx, l, id, head, out)?;
    if moved {
        out.say(format!(
            "committed the bookkeeping on {branch} as {}",
            git::short(&tip)
        ));
        if !crate::judged::only_bookkeeping(&ctx.root, id, judged, &tip) {
            return Err(Fail::refuse(
                "unjudged",
                format!(
                    "{} differs from {}, the commit that was judged, in more than the layer's bookkeeping",
                    git::short(&tip),
                    git::short(judged)
                ),
                format!("gdd next {id}"),
            ));
        }
    }
    Ok(tip)
}

/// What the checkout holds that the merge brings as it is, moved out of the merge's way.
struct Aside {
    files: Vec<String>,
    keep: PathBuf,
}

impl Aside {
    /// Nothing else may be pending: what the copy changed is either bookkeeping, or a file the
    /// branch holds as it is (such as the brief and its scenarios), or nothing the merge touches.
    fn take(ctx: &Ctx, id: &str, tip: &str, out: &mut Out) -> R<Aside> {
        let mut files: Vec<String> = vec![];
        let mut pending: Vec<String> = vec![];
        let in_tip = git::blobs_at(&ctx.root, tip)
            .map_err(|e| Fail::missing(format!("the files of {}", git::short(tip)), e))?;
        for (x, y, path) in status_entries(&ctx.root)? {
            let untracked = x == '?' && y == '?';
            if !untracked && x != ' ' {
                pending.push(format!("{path} (staged)"));
                continue;
            }
            if crate::judged::is_bookkeeping(&path) {
                if ctx.root.join(&path).is_file() {
                    files.push(path);
                }
                continue;
            }
            if untracked {
                match in_tip.get(&path) {
                    Some(b)
                        if git::hash_object(&ctx.root, &path).ok().as_deref()
                            == Some(b.as_str()) =>
                    {
                        files.push(path)
                    }
                    Some(_) => {
                        pending.push(format!("{path} (your copy differs from the change's)"))
                    }
                    None => {}
                }
                continue;
            }
            pending.push(format!("{path} (changed)"));
        }
        if !pending.is_empty() {
            return Err(Fail::refuse(
                "dirty-tree",
                format!(
                    "something else is pending in the checkout: {}",
                    pending.join(", ")
                ),
                "set other pending work aside. For a brief file, never commit it on main yourself: compare your copy with the seal, seal any correction as a new version, then git restore it if main has it (its index too if staged) or remove it if it is new",
            ));
        }
        for path in &files {
            let path = ctx.root.join(path);
            crate::project::write_path(&ctx.root, &path, false).map_err(|e| crate::out::io(&path, e))?;
        }
        let keep = runs_dir(&ctx.root, id, "merge", out)?.join("aside");
        for p in &files {
            let from = ctx.root.join(p);
            let to = keep.join(p);
            if let Some(d) = to.parent() {
                crate::runs::create_dirs(d).map_err(|e| crate::out::io(d, e))?;
            }
            crate::runs::copy_new(&from, &to).map_err(|e| crate::out::io(&to, e))?;
            let tracked = git::out(&ctx.root, &["ls-files", "--error-unmatch", "--", p]).is_ok();
            if tracked {
                git::out(&ctx.root, &["checkout", "--", p])
                    .map_err(|e| Fail::missing(p.clone(), e))?;
            } else {
                std::fs::remove_file(&from).map_err(|e| crate::out::io(&from, e))?;
            }
        }
        Ok(Aside { files, keep })
    }

    /// Put back what the merge didn't bring, or all of it when nothing merged.
    fn put_back(&self, ctx: &Ctx, all: bool, out: &mut Out) -> Vec<String> {
        let mut back = vec![];
        let head = git::commit_of(&ctx.root, "HEAD");
        for p in &self.files {
            let saved = self.keep.join(p);
            let brought = head
                .as_ref()
                .and_then(|h| git::blob_bytes(&ctx.root, h, p))
                .zip(std::fs::read(&saved).ok())
                .is_some_and(|(a, b)| a == b);
            if all || !brought {
                let to = ctx.root.join(p);
                let restore = || -> std::io::Result<()> {
                    let mut source = std::fs::File::open(&saved)?;
                    let options = &mut std::fs::OpenOptions::new();
                    options.write(true).create(true).truncate(false);
                    let mut dest = crate::project::open_write(&ctx.root, &to, options, true)?;
                    dest.set_len(0)?;
                    std::io::copy(&mut source, &mut dest)?;
                    dest.set_permissions(source.metadata()?.permissions())?;
                    Ok(())
                };
                match restore() {
                    Ok(()) => back.push(p.clone()),
                    Err(error) => {
                        let fail = crate::out::io(&to, error);
                        out.act(format!("{}. Restore the saved copy from {} to a regular project path",
                            fail.why, saved.display()));
                    }
                }
            }
        }
        back
    }
}

/// What merges is the commit that stands judged, by its hash, never the branch by its name: if
/// the branch moved meanwhile, nothing merges. A conflict in the bookkeeping alone takes the
/// copy's version, which is what the branch holds.
fn merge_judged(
    ctx: &Ctx,
    l: &Loaded,
    id: &str,
    branch: &str,
    tip: &str,
    aside: &Aside,
    out: &mut Out,
) -> R<()> {
    let main = &l.state.git.main;
    let now = git::commit_of(&ctx.root, &format!("refs/heads/{branch}"));
    if now.as_deref() != Some(tip) {
        aside.put_back(ctx, true, out);
        return Err(branch_moved(
            branch,
            now.as_deref().unwrap_or("nothing"),
            tip,
            id,
        ));
    }
    let msg = format!("Merge {branch}: {id}");
    let merged = git::run_env(
        &ctx.root,
        &["merge", "--no-ff", "--no-edit", "-m", &msg, tip],
        &[("GIT_MERGE_AUTOEDIT", "no")],
    )
    .map_err(|e| Fail::missing("git merge", e))?;
    if !merged.status.success() {
        let conflicts =
            git::out(&ctx.root, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default();
        let conflicts: Vec<&str> = conflicts.lines().filter(|l| !l.is_empty()).collect();
        if !conflicts.is_empty() && conflicts.iter().all(|p| crate::judged::is_bookkeeping(p)) {
            // The copy's bookkeeping is what reaches the main branch: the branch holds it.
            for p in &conflicts {
                git::out(&ctx.root, &["checkout", "--theirs", "--", p])
                    .map_err(|e| Fail::missing(p.to_string(), e))?;
                git::out(&ctx.root, &["add", "--", p])
                    .map_err(|e| Fail::missing(p.to_string(), e))?;
            }
            git::out_env(
                &ctx.root,
                &["commit", "--no-edit", "-m", &msg],
                &[("GIT_MERGE_AUTOEDIT", "no")],
            )
            .map_err(|e| Fail::missing("the merge commit", e))?;
            out.say(format!(
                "the bookkeeping conflicted in {}: the copy's version went in",
                conflicts.join(", ")
            ));
        } else {
            let _ = git::out(&ctx.root, &["merge", "--abort"]);
            aside.put_back(ctx, true, out);
            return Err(Fail::refuse(
                "conflict",
                format!(
                    "merging {branch} into {main} conflicts{}",
                    if conflicts.is_empty() {
                        format!(": {}", String::from_utf8_lossy(&merged.stderr).trim())
                    } else {
                        format!(" in {}", conflicts.join(", "))
                    }
                ),
                if l.state.progress.checks_on_branch() {
                    format!("on {branch}, run git merge {}, resolve the conflict, then run gdd gates {id}", gates::quote(main))
                } else {
                    format!("bring the change up to date with gdd seal {id} --merge-main, then follow gdd next {id}")
                },
            ));
        }
    }
    Ok(())
}

pub fn ship_merge(ctx: &Ctx, id: &str) -> Out {
    run_change(ctx, id, "ship", |out| {
        let l = load_attempt(ctx, id, "ship", out)?;
        need_repo(ctx, "a merge needs git")?;
        git_writes(ctx)?;
        git_commits(ctx)?;
        let main = git::main_branch(&ctx.root);
        ready_to_ship(&l, id)?;
        let head = ship_head(&l, id)?;
        let (judged, _) = judged_for(ctx, &l, id, &head)?;
        let branch = branch_on_main(ctx, &l, id, &main)?;
        // What merges is what its gates judged: not while the main branch holds changes it lacks.
        if let Some((why, way)) = l.state.git.behind(id) {
            return Err(Fail::refuse("behind-main", why, way));
        }
        let tip = bookkeeping_on_branch(ctx, &l, id, &head, &judged, &branch, out)?;
        let aside = Aside::take(ctx, id, &tip, out)?;
        merge_judged(ctx, &l, id, &branch, &tip, &aside, out)?;
        let back = aside.put_back(ctx, false, out);
        if !back.is_empty() {
            out.say(format!(
                "put back what the merge didn't bring: {}",
                back.join(", ")
            ));
        }
        let main_tip = git::commit_of(&ctx.root, &git::branch_ref(&main)).ok_or(Fail::missing(
            format!("refs/heads/{main}"),
            format!("there is no {main} branch"),
        ))?;
        if !git::is_ancestor(&ctx.root, &tip, &main_tip) {
            return Err(Fail::refuse(
                "not-merged",
                format!("{} is not in {main} after the merge", git::short(&tip)),
                format!(
                    "look at git log {main} and tell the person: the merge didn't take {}",
                    git::short(&tip)
                ),
            ));
        }
        out.say(format!(
            "merged {} ({branch}) into {main} as {}",
            git::short(&tip),
            git::short(&main_tip)
        ));
        let line = write_ship(&l, id, &main_tip, &tip, None, out)?;
        carry_plan_approval(ctx, &l, id, &main_tip, line, out);
        remove_copies(ctx, id, out);
        out.fact("line", line);
        out.fact("head", json!(tip));
        out.fact("merge", json!(main_tip));
        // Once this call is journaled, its ship line, its journal and the backlog go on the main
        // branch in a commit of their own, so the checkout holds nothing of the layer's.
        out.commit_log = Some(format!("Log the ship of {id}"));
        Ok(())
    })
}

fn carry_plan_approval(ctx: &Ctx, l: &Loaded, id: &str, landed: &str, ship: usize, out: &mut Out) {
    let p = &l.state.progress;
    let Some((file, hash)) = p.gate_plan() else { return };
    if crate::journal::disabled() {
        return;
    }
    let Some((source, approval)) = l.project.gate_approval(id, p, &l.entries) else { return };
    let plan = match load(ctx, "blueprint") {
        Ok(plan) => plan,
        Err(fail) => {
            out.act(format!("Could not record the shipped gate's plan approval ({}). {}", fail.why, l.project.approval_command()));
            return;
        }
    };
    let Some(base) = p.base.as_deref().and_then(|base| git::blob_at(&ctx.root, base, file)) else { return };
    let Some((identity, files, zones)) = l.project.shipped_gate_plan(&plan.entries, file, &base, hash, landed) else {
        return;
    };
    let mut event = new_event("blueprint", "approval", &time::now_string(), obj(vec![
        ("of", json!("blueprint")),
        ("version", json!(1)),
        ("who", approval["who"].clone()),
        ("where", approval["where"].clone()),
        ("files", json!(files)),
        ("plan", json!(identity)),
        ("head", json!(landed)),
        ("brief_approval", json!({"change": id, "line": source, "ship": ship})),
    ]));
    if zones.is_array() {
        event["approved_zones"] = zones;
    }
    if let Some(main) = git::main_taken(&ctx.root) {
        event["main"] = json!(main);
    }
    match write(&plan, "blueprint", &event) {
        Ok(line) => {
            let mut receipt = Out::new("ship");
            receipt.fact("line", line);
            receipt.journal = Some(json!({"plan_approval": event}));
            if let Err(fail) = crate::journal::record(&ctx.root, Some("blueprint"), "ship", &[id.into()], 0, &receipt) {
                out.act(format!("{}. {}", fail.why, fail.instead.as_deref().unwrap_or_default()));
            }
            out.say(format!("recorded the plan approval, line {line}, from {id}'s brief approval, line {source}"));
        }
        Err(fail) => out.act(format!("Could not record the shipped gate's plan approval ({}). {}", fail.why, l.project.approval_command())),
    }
}

/// Write the `ship` step and update its backlog item. `matched_in` is the commit of
/// the main branch that holds the judged content when the change's commits aren't in it.
fn write_ship(
    l: &Loaded,
    id: &str,
    place: &str,
    head: &str,
    observed: Option<(&Landing, &Value)>,
    out: &mut Out,
) -> R<usize> {
    let main = git::main_branch(&l.project.root);
    let color = l.state.progress.color.clone().unwrap_or_default();
    let mut m = obj(vec![
        ("step", json!("ship")),
        ("where", json!(place)),
        ("color", json!(color)),
        ("head", json!(head)),
    ]);
    let mut behind = &[][..];
    if let Some((landing, judgment)) = observed {
        m.insert("in".into(), json!(landing.at));
        m.insert("color".into(), judgment["color"].clone());
        m.insert("judgment".into(), judgment.clone());
        if landing.squashed {
            m.insert("matched".into(), json!("content"));
        }
        behind = &landing.behind;
        if !behind.is_empty() {
            m.insert("behind".into(), json!(behind));
        }
    }
    let board = l.project.path("gdd/backlog.md");
    let item_id = std::fs::read_to_string(&board).ok().and_then(|text| {
        let named = l.project.brief(id).and_then(|(f, _)| f["backlog"].as_str().map(str::to_string));
        let items = backlog::items(&text);
        items.iter().find(|i| Some(&i.id) == named.as_ref())
            .or_else(|| items.iter().find(|i| i.brief == id))
            .or_else(|| items.iter().find(|i| i.id == id))
            .map(|i| i.id.clone())
    });
    if let Some(item) = &item_id {
        m.insert("backlog".into(), json!(item));
    }
    let ev = new_event(id, "step", &time::now_string(), m);
    let line = write(l, id, &ev)?;
    out.say(format!(
        "{} is in {main}: wrote the ship step, line {line}",
        git::short(head)
    ));
    // The merge is made, so nothing is refused: it is written, and the person hears it.
    if let Some(first) = behind.first() {
        let rest = match behind.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        out.act(format!(
            "it shipped behind {main}, which had changed {first}{rest} since {id} last took it in: its gates never ran with that, and what {main} holds is a tree no gate judged. It is in the ship step, and gdd next {id} and gdd verify say it from here on: tell the person"
        ));
    }
    if board.is_file() {
        let own = l.project.blueprint_at(&git::branch_ref(&main)).unwrap_or_else(|| l.bp.clone());
        let mut item = None;
        let updated = change_backlog(&l.project.root, |text| {
            let items = backlog::items(text);
            let Some(i) = items.iter().find(|i| Some(&i.id) == item_id.as_ref()) else {
                return Ok(None);
            };
            let state = if log_kind(id) == LogKind::Change && own.closes_from_release() && !crate::closing::maintenance(&l.state.progress) {
                let entries = l.project.read_log(id);
                let reverts = git::Reverts::read(&l.project.root);
                let withdrawn = reverts.as_ref().and_then(|r| crate::closing::withdrawn(r, &entries));
                let held = released(&l.project.root, &own, &l.project.read_log("blueprint"), &entries, withdrawn.as_ref());
                if held.since.is_some() { "done" } else { "integrated" }
            } else {
                "done"
            };
            item = Some((i.id.clone(), state));
            let mut updated = backlog::set(text, &i.id, "state", state)
                .map_err(|e| Fail::missing("gdd/backlog.md", e))?;
            // A release finds a differently named item even after the working copy's brief moves.
            if i.brief != id && (i.id != id || !i.brief.is_empty()) {
                updated = backlog::set(&updated, &i.id, "brief", id)
                    .map_err(|e| Fail::missing("gdd/backlog.md", e))?;
            }
            Ok((updated != text).then_some(updated))
        });
        if let Err(fail) = updated {
            out.say(format!("couldn't mark the shipped item in the backlog: {}", fail.why));
        } else if let Some((item, state)) = item {
            out.say(format!("{item} is {state} in the backlog"));
            out.fact("backlog", json!(item));
        } else {
            out.say(format!("no backlog item names {id}"));
        }
    }
    let mut findings: Vec<_> = observed.into_iter().flat_map(|(_, judgment)| {
        judgment["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str)
    }).map(|warning| format!("{id} {warning}")).collect();
    // What is minor never holds the ship: a backlog that can't take it says so.
    if !findings.is_empty() || l.state.progress.kept_review()
        || observed.is_some() && l.state.progress.ship_without_review().is_some()
    {
        findings.extend(open_findings(l));
    }
    if (board.is_file() || !findings.is_empty()) && let Err(fail) = later_to_backlog(l, id, findings, out) {
        out.say(format!("what its reviews left for later didn't reach the backlog: {}. Add it with gdd backlog add", fail.why));
    }
    // A zone drawn before its code existed can name a path nobody wrote, and what was built
    // for it lands in another zone, or in none. What ships is when it shows.
    if let Ok(z) = color::zones(&l.project.root, &l.bp)
        && !z.empty.is_empty()
    {
        let mut names: Vec<String> = vec![];
        for (zone, _) in &z.empty {
            if !names.contains(zone) {
                names.push(zone.clone());
            }
        }
        out.say(format!(
            "note: pathspecs of these zones match no tracked file: {}. What was built for them may be judged in another zone, or in none: gdd zones shows it, and correcting a path is a change to the blueprint, for the person",
            names.join(", ")
        ));
        out.fact("empty_zones", json!(names));
    }
    if let Some(decisions) = &l.state.progress.decisions
        && !decisions.is_empty()
    {
        out.say("Tell the person which product choices the builder made:");
        for choice in decisions {
            out.say(format!("- {choice}"));
        }
        // What asks for an action is said last too: the list is in `decisions`.
        out.act("Tell the person which product choices the builder made, as listed above and in decisions");
        out.fact("decisions", json!(decisions));
    }
    // Once it shipped, what is in use and what Adjust is owed read the project's own blueprint.
    let own = l.project.blueprint();
    let own = own.as_ref().unwrap_or(&l.bp);
    super::next::say_in_use(&l.project, own, time::now(), out);
    super::thresholds::open(&l.project.root, own, out);
    Ok(line)
}

struct Landing {
    head: String,
    at: String,
    squashed: bool,
    behind: Vec<String>,
    copied_logs: Vec<String>,
    unknown_tail: bool,
    paths: Vec<String>,
}

/// Find the first commit on main that held the exact work of this branch. Ancestry identifies
/// merges and fast-forwards even if the merge itself changed files. For rewritten history,
/// every changed product file must match, and at least one must have arrived at that commit.
fn find_landing(root: &Path, id: &str, p: &state::Progress, git: &GitView, head: &str, main: &str) -> Option<Landing> {
    let start = p.base.as_deref().or(p.start.as_deref())
        .or_else(|| p.last_review.as_ref()?.start.as_deref())?;
    if head == start || !git::is_ancestor(root, start, head)
        || log_kind(id) == LogKind::Change && !p.checks_only() && p.start.as_deref() == Some(head)
    {
        return None;
    }
    let in_history = git::is_ancestor(root, head, main);
    let common = git::merge_base(root, if in_history { start } else { head }, main)?;
    if common == main {
        return None;
    }
    let mut paths: Vec<_> = git::diff_names(root, &common, head).ok()?.into_iter()
        .filter(|file| !crate::judged::is_bookkeeping(file)).collect();
    if paths.is_empty() {
        return None;
    }
    let line = git::first_parents(root, &common, main).ok()?;
    let (at, first) = if in_history {
        let i = line.partition_point(|commit| !git::is_ancestor(root, head, commit));
        let at = line.get(i)?;
        (at, at)
    } else {
        let mut touched = line.iter().filter(|commit| {
            git::changed_by(root, commit).is_ok_and(|changed| changed.iter().any(|file| paths.contains(file)))
        });
        let first = touched.next()?;
        let at = std::iter::once(first).chain(touched).find(|commit| {
            crate::ship::same_landed_files(root, head, commit, &paths)
        })?;
        (at, first)
    };
    let merged_head = (in_history && at != head).then(|| git::parents(root, at).into_iter()
        .skip(1).find(|parent| git::is_ancestor(root, head, parent))).flatten();
    let head = if let Some(parent) = merged_head.as_deref() {
        paths = git::diff_names(root, &common, parent).ok()?.into_iter()
            .filter(|file| !crate::judged::is_bookkeeping(file)).collect();
        parent
    } else {
        head
    };
    let before = format!("{first}^1");
    let from = if in_history && at == head { common.as_str() } else { &before };
    let changed = git::diff_names(root, from, at).ok()?;
    if !changed.iter().any(|file| paths.contains(file))
        && !crate::ship::same_landed_files(root, head, at, &paths)
    {
        return None;
    }
    let receipts = crate::judged::bookkeeping_commits(root, id);
    let copied_logs = changed.iter().filter(|file| crate::judged::is_bookkeeping(file))
        .filter(|file| {
            let hash = git::blob_at(root, at, file);
            !receipts.iter().any(|(_, files)| files.get(*file) == hash.as_ref() && hash.is_some())
        }).cloned().collect();
    let behind = git::diff_names(root, head, at).ok()?.into_iter()
        .filter(|file| !crate::judged::is_bookkeeping(file)).collect();
    let unknown_tail = git.branch.is_none() && in_history && head == at && at != main
        && !crate::judged::only_bookkeeping(root, id, at, main);
    Some(Landing { head: head.into(), at: at.clone(), squashed: !in_history, behind, copied_logs, unknown_tail, paths })
}

fn landing_head(ctx: &Ctx, entries: &[Entry], p: &state::Progress, git: &GitView) -> Option<String> {
    let branch = git.branch.as_deref();
    if ctx.branch.is_some() && branch.is_some_and(|branch| git::branch_ref(branch) == git::branch_ref(&git.main)) {
        return None;
    }
    let recorded = log::events(entries).into_iter().rev().filter_map(|(_, event)| {
        let head = match step(event) {
            "build" | "gates" => &event["head"],
            "review" => &event["color"]["head"],
            "checks" if p.checks_only() => &event["seal"]["commit"],
            _ => return None,
        }.as_str()?;
        log::is_hash(head).then_some(head)
    });
    let head = git.head.as_deref();
    if ctx.head.is_some() {
        let named = head?;
        let tip = branch.and_then(|branch| git::commit_of(&ctx.root, &git::branch_ref(branch)));
        return match tip {
            Some(tip) if git::is_ancestor(&ctx.root, named, &tip) => Some(tip),
            None if recorded.into_iter().any(|head| head == named) => Some(named.into()),
            _ => None,
        };
    }
    head.map(str::to_owned).or_else(|| recorded.into_iter().next().map(str::to_owned))
}

/// Whether a commit the layer's bookkeeping made (by its message) in the landing's history holds
/// the journal as it is: the journal that travels with the change, not one written by hand.
fn layer_bookkeeping_holds(root: &Path, id: &str, at: &str, journal: &str, blob: &str) -> bool {
    let grep = format!("--grep=Bookkeeping of {id}: the logs");
    git::out(root, &["log", "--format=%H", "--fixed-strings", "--no-merges", &grep, at]).unwrap_or_default().lines()
        .any(|commit| git::blob_at(root, commit, journal).as_deref() == Some(blob))
}

fn landing_judgment(l: &Loaded, landing: &Landing) -> Value {
    let p = &l.state.progress;
    let root = &l.project.root;
    let id = &l.state.id;
    let events = log::events(&l.entries);
    let copied_evidence = landing.copied_logs.iter().any(|file| {
        *file == Project::log_rel(id) || *file == Project::journal_rel(id)
    });
    // A journal the landing itself brought, now the one on disk, and no commit of the layer's
    // bookkeeping holds, could say anything about itself: none of its events counts.
    let journal_rel = Project::journal_rel(id);
    let brought = copied_evidence && git::blob_at(root, &landing.at, &journal_rel).is_some_and(|blob| {
        git::hash_object(root, &journal_rel).is_ok_and(|disk| disk == blob)
            && !layer_bookkeeping_holds(root, id, &landing.at, &journal_rel, &blob)
    });
    let receipts = copied_evidence.then(|| crate::journal::read(&l.project.journal_path(id)));
    let recorded = |line, event: &Value| !brought && receipts.as_ref().is_none_or(|calls| {
        calls.iter().any(|call| crate::journal::wrote(call, line, event))
    });
    let gates = events.iter().rev().find(|(line, event)| {
        recorded(*line, event) &&
        step(event) == "gates" && event["head"].is_string() && event["owed"] != true
            && event["gates"].is_array() && gates::checks_in(event).all(|gate| gate["result"] != "fail" || gate["reports"] == true)
    });
    let gates_head = gates.and_then(|(_, event)| event["head"].as_str());
    let review = events.iter().rev().find(|(line, event)| step(event) == "review" && recorded(*line, event));
    let review_head = review.and_then(|(_, event)| event["color"]["head"].as_str());
    let exact = |head: &str| head == landing.head
        || crate::judged::only_bookkeeping(root, id, head, &landing.head);
    let covers = |head: &str| exact(head) && landing.behind.is_empty();
    let mut warnings = Vec::new();
    let planned = p.color_now().unwrap_or("yellow");
    let color = color::color_of_at(root, &l.bp, &landing.paths, None, Some(planned), "", p.base.as_deref())
        .map_or_else(|_| planned.to_owned(), |c| c.color);
    let person_approved = p.judged_head().is_some_and(covers) && p.change_approved_by(|line| {
        l.entries.get(line - 1).and_then(Entry::event).is_some_and(|event| {
            log::kind(event) == "approval" && event["seat"].is_null() && recorded(line, event)
        })
    });
    if color == "red" && p.kind == Some(LogKind::Change) {
        if !person_approved {
            warnings.push("red work reached main without the person's approval of the landed change".into());
        }
        if let Some(why) = no_way_back(l, id) {
            warnings.push(why);
        }
    }
    if p.kind == Some(LogKind::Change) {
        if gates_head.is_none() {
            warnings.push("reached main without passing gates on record".into());
        } else if !gates_head.is_some_and(exact) {
            warnings.push("the work that reached main differs from the commit whose gates passed".into());
        }
    }
    match review {
        Some((_, event)) if event["verdict"] != "pass" =>
            warnings.push(format!("the review's verdict was {}", str_of(event, "verdict"))),
        Some((_, event)) if !review_head.is_some_and(|head| {
            exact(head) || crate::judged::review_carries(root, head, &landing.head, event["color"]["start"].as_str(), &l.state.git)
        }) =>
            warnings.push("the review saw a different commit".into()),
        None if p.kind == Some(LogKind::Setup) || l.bp.color_asks(&color, "review") || color != "green" =>
            warnings.push("reached main without a review on record".into()),
        _ => {}
    }
    if !landing.behind.is_empty() {
        warnings.push(format!("the landing also changed {} outside the judged tree", landing.behind.join(", ")));
    }
    if !landing.copied_logs.is_empty() {
        warnings.push(format!("the landing changed {} without a bookkeeping receipt", landing.copied_logs.join(", ")));
    }
    if landing.unknown_tail {
        warnings.push("the branch is gone and the later commits on main could not be attributed".into());
    }
    json!({
        "gates": gates.map(|(line, event)| json!({"line": line, "head": event["head"], "start": event["start"]})),
        "review": review.map(|(line, event)| json!({"line": line, "head": event["color"]["head"], "verdict": event["verdict"]})),
        "person_approved": person_approved,
        "color": color,
        "warnings": warnings,
    })
}

fn record_landing(ctx: &Ctx, l: &Loaded, id: &str, place: &str, landing: Landing, out: &mut Out) -> R<()> {
    let judgment = landing_judgment(l, &landing);
    for warning in judgment["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        out.say(format!("{id}: {warning}."));
        if warning.contains("without the person's approval") {
            out.act(format!("Show the person first: {id} {warning}."));
        }
    }
    if landing.squashed {
        out.say(format!("matched by content at {}", git::short(&landing.at)));
        out.fact("matched", "content");
    }
    let line = write_ship(l, id, place, &landing.head, Some((&landing, &judgment)), out)?;
    out.fact("line", line);
    out.fact("head", landing.head);
    out.fact("judgment", judgment);
    carry_plan_approval(ctx, l, id, &landing.at, line, out);
    remove_copies(ctx, id, out);
    Ok(())
}

pub fn ship_done(ctx: &Ctx, id: &str, place: &str) -> Out {
    run_change(ctx, id, "ship", |out| {
        need_repo(ctx, "shipping is checked against git")?;
        let l = load_state(ctx, id, true)?;
        if l.state.progress.shipped.is_some() {
            out.say(format!("{id} already has a ship record"));
            return Ok(());
        }
        let main = &l.state.git.main;
        let not_merged = || Fail::refuse("not-merged",
            format!("git has no evidence that the work of {id} reached {main}"),
            format!("merge the change into {main}, or name its landed head with gdd ship {id} --done --head <commit>"));
        let head = landing_head(ctx, &l.entries, &l.state.progress, &l.state.git).ok_or_else(not_merged)?;
        let main_tip = l.state.git.main_tip.as_deref().ok_or_else(not_merged)?;
        if let Some(landing) = find_landing(&ctx.root, id, &l.state.progress, &l.state.git, &head, main_tip) {
            return record_landing(ctx, &l, id, place, landing, out);
        }
        if let Some(remote) = main_remote(&ctx.root, main) {
            match fetch_main(&ctx.root, &remote, main) {
                Ok(tip) if tip != main_tip && git::is_ancestor(&ctx.root, main_tip, &tip) => {
                    if let Some(landing) = find_landing(&ctx.root, id, &l.state.progress, &l.state.git, &head, &tip) {
                        out.say(format!("read from {remote}/{main}, fetched now: this copy's {main} is behind it"));
                        record_landing(ctx, &l, id, place, landing, out)?;
                        follow_main(ctx, id, main, &format!("{remote}/{main}"), &tip, out);
                        return Ok(());
                    }
                }
                Ok(_) => {}
                Err(why) => out.say(format!("{} couldn't be fetched: {why}", gates::quote(&remote))),
            }
        }
        Err(not_merged())
    })
}

pub(super) fn record_seen_landing(ctx: &Ctx, id: &str, out: &mut Out) -> R<bool> {
    if !crate::valid_id(id) || log_kind(id) != LogKind::Change {
        return Ok(false);
    }
    let entries = Project::open(&ctx.root).read_log(id);
    let p = state::Progress::of(id, &entries);
    if p.brief_line.is_none() || p.shipped.is_some() {
        return Ok(false);
    }
    let gv = GitView::of(&ctx.root, id, ctx.branch.as_deref(), ctx.head.as_deref());
    let Some(main) = gv.main_tip.as_deref().filter(|tip| Some(*tip) != p.base.as_deref()) else {
        return Ok(false);
    };
    let Some(landing) = landing_head(ctx, &entries, &p, &gv)
        .and_then(|head| find_landing(&ctx.root, id, &p, &gv, &head, main))
    else { return Ok(false) };
    let l = load_state(ctx, id, true)?;
    if l.state.progress.shipped.is_some() || !l.state.git.main_tip.as_deref()
        .is_some_and(|tip| crate::ship::on_main_line(&ctx.root, &landing.at, tip))
    {
        return Ok(false);
    }
    let mut ship = Out::new("ship");
    record_landing(ctx, &l, id, &l.state.git.main, landing, &mut ship)?;
    crate::journal::record(&ctx.root, Some(id), "ship", &[id.into(), "--done".into()], 0, &ship)?;
    out.lines.extend(ship.lines);
    for task in ship.facts["to_do"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        out.act(task);
    }
    Ok(true)
}

/// Once a change is in, the copies its roles worked in are left over: the worktrees the launch
/// prompts put at `.gdd/copies/<id>-<role>-<round>` in the project. Those go, known by their place
/// alone, with a plain `git worktree remove`, which keeps one with uncommitted or untracked files;
/// what git ignores in it goes with it. One whose commits no branch holds stays too. Never another
/// worktree, the one running this, the one this process is in, nor a branch (decision 222).
fn remove_copies(ctx: &Ctx, id: &str, out: &mut Out) {
    super::proving::remove_prepared(ctx, id);
    let root = &ctx.root;
    let Ok(list) = git::run(root, &["worktree", "list", "--porcelain", "-z"]) else { return };
    let list = String::from_utf8_lossy(&list.stdout).into_owned();
    let field = |block: &str, key: &str| block.split('\0').find_map(|f| f.strip_prefix(key)).map(str::to_string);
    let real = |p: &str| std::fs::canonicalize(p).ok();
    let all: Vec<(String, String, Option<PathBuf>)> = list
        .split("\0\0")
        .filter_map(|b| {
            let path = field(b, "worktree ")?;
            Some((path.clone(), field(b, "HEAD ").unwrap_or_default(), real(&path)))
        })
        .collect();
    let Some(project) = all.first().and_then(|w| w.2.clone()) else { return };
    let Some(ours) = role_copies(root, &project, id) else { return };
    let here = git::out(root, &["rev-parse", "--show-toplevel"]).ok().and_then(|p| real(&p));
    let cwd = std::env::current_dir().ok().and_then(|d| real(&d.to_string_lossy()));
    let no_hooks = if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" };
    let (mut removed, mut kept) = (0, vec![]);
    for (path, head, dir) in &all[1..] {
        let Some(dir) = dir else { continue };
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let busy = here.as_ref() == Some(dir) || cwd.as_ref().is_some_and(|c| c.starts_with(dir));
        if !ours(dir) || busy {
            continue;
        }
        if all.iter().any(|(_, _, other)| other.as_ref().is_some_and(|o| o != dir && o.starts_with(dir))) {
            kept.push(format!("{name}: another worktree inside it"));
            continue;
        }
        let held = git::out(root, &["for-each-ref", "--count=1", "--contains", head, "refs/heads"]);
        if !held.is_ok_and(|h| !h.is_empty()) {
            kept.push(format!("{name}: commits no branch holds"));
            continue;
        }
        // Nothing the copy set for itself runs: no file monitor, no hook.
        let remove = ["-c", "core.fsmonitor=false", "-c", no_hooks, "worktree", "remove", "--", path];
        match git::out(root, &remove) {
            Ok(_) => removed += 1,
            Err(e) if e.contains("modified or untracked") => kept.push(format!("{name}: uncommitted files")),
            Err(e) => kept.push(format!("{name}: {}", e.lines().last().unwrap_or_default())),
        }
    }
    if removed + kept.len() > 0 {
        out.say(format!("removed {removed} cop{} of {id}'s roles from .gdd/copies", if removed == 1 { "y" } else { "ies" }));
    }
    for k in kept {
        out.say(format!("kept the copy {k}"));
    }
}

/// What tells a copy of `id`'s roles, by its resolved folder: the worktree the launch prompts put at
/// `.gdd/copies/<id>-<role>-<round>` in `project`, the project's own checkout, in a `.gdd/copies`
/// that resolves to itself, and registered with git under that very name (decision 222). None
/// where there is no such folder.
pub(super) fn role_copies<'a>(root: &Path, project: &Path, id: &'a str) -> Option<impl Fn(&Path) -> bool + 'a> {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    // Only the project's own `.gdd/copies`, not one a symlink takes elsewhere.
    let copies = project.join(".gdd/copies");
    if real(&copies).as_ref() != Some(&copies) {
        return None;
    }
    let common = git::out(root, &["rev-parse", "--git-common-dir"]).ok().and_then(|c| real(&root.join(c)));
    Some(move |dir: &Path| {
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        // `<id>-<role>-<round>`, read from its end: the id itself may have hyphens.
        let ours = name.strip_prefix(id).and_then(|r| r.strip_prefix('-')).and_then(|r| r.split_once('-'))
            .is_some_and(|(role, round)| ["checks", "build"].contains(&role) && !round.is_empty() && round.bytes().all(|b| b.is_ascii_digit()));
        // Git registered it under that very name: a worktree moved there keeps the name it had.
        let gitdir = common.as_ref().and_then(|c| std::fs::read_to_string(c.join("worktrees").join(name).join("gitdir")).ok());
        let registered = gitdir.and_then(|g| Path::new(g.trim()).parent().and_then(real)).as_deref() == Some(dir);
        dir.parent() == Some(copies.as_path()) && ours && registered
    })
}

/// What a command leaves for after its call is journaled: for `ship --merge`, committing the
/// bookkeeping the main branch doesn't hold yet (`gdd/log/**`, `gdd/backlog.md`), in one commit
/// that touches nothing else. A program that uses the library calls it after the journal.
pub fn finish(ctx: &Ctx, out: &mut Out) {
    let Some(msg) = out.commit_log.take() else {
        return;
    };
    let main = git::main_branch(&ctx.root);
    let not_done = |why: &str| {
        format!(
            "the ship's line and the journal stay uncommitted on {main} ({why}): that is bookkeeping, which travels with the next change, not something to report to the person"
        )
    };
    let on =
        git::out(&ctx.root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).unwrap_or_default();
    if on != main {
        out.say(not_done(&format!("the checkout is on {on}")));
        return;
    }
    let paths: Vec<&str> = ["gdd/log", "gdd/backlog.md"]
        .into_iter()
        .filter(|p| ctx.root.join(p).exists())
        .collect();
    let mut add = vec!["add", "-A", "--"];
    add.extend(&paths);
    if let Err(e) = git::out(&ctx.root, &add) {
        out.say(not_done(e.lines().last().unwrap_or("git add failed")));
        return;
    }
    let mut staged = vec!["diff", "--cached", "--quiet", "--"];
    staged.extend(&paths);
    if git::run(&ctx.root, &staged).is_ok_and(|o| o.status.success()) {
        return;
    }
    let mut commit = vec!["commit", "-q", "-m", msg.as_str(), "--"];
    commit.extend(&paths);
    match git::out(&ctx.root, &commit) {
        Ok(_) => {
            let sha = git::commit_of(&ctx.root, "HEAD").unwrap_or_default();
            out.say(format!(
                "committed the ship's bookkeeping on {main} as {}: {msg}; nothing of the layer's is left in the checkout",
                git::short(&sha)
            ));
            out.fact("logged", json!(sha));
        }
        Err(e) => out.say(not_done(e.lines().last().unwrap_or("git commit failed"))),
    }
}

fn open_findings(l: &Loaded) -> Vec<String> {
    let Some(review) = log::events(&l.entries).into_iter().rev().map(|(_, v)| v)
        .find(|v| step(v) == "review").filter(|v| v["verdict"] != "pass") else { return vec![] };
    let mut findings: Vec<_> = review["findings"].as_array().into_iter().flatten()
        .filter_map(|f| f["what"].as_str().map(|what| format!("{} {} {what}", str_of(f, "id"), str_of(f, "where"))))
        .collect();
    findings.extend(review["test_edits"].as_object().into_iter().flatten()
        .filter(|(_, result)| *result == "loosened").map(|(path, _)| format!("{path} loosened what the check requires")));
    if l.state.progress.kept_review() {
        for finding in &mut findings {
            *finding = format!("{finding} (review of {})", l.state.id);
        }
    }
    findings
}

/// When the change ships, its reviews' later items and any findings the person kept go to the
/// backlog, once each (decisions 374 and 388).
fn later_to_backlog(l: &Loaded, id: &str, findings: Vec<String>, out: &mut Out) -> R<()> {
    let noted = l.entries.iter().filter_map(Entry::event).filter(|v| step(v) == "review")
        .flat_map(|v| v["later"].as_array().into_iter().flatten().filter_map(Value::as_str));
    let mut later = Vec::new();
    for line in noted.chain(findings.iter().map(String::as_str)) {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "/");
        if !line.is_empty() && !later.contains(&line) {
            later.push(line);
        }
    }
    if later.is_empty() {
        return Ok(());
    }
    let color = l.state.progress.color.clone().unwrap_or_else(|| "yellow".into());
    const BACKLOG_HEADER: &str = "# Backlog\n\n| Id | What | Color | State |\n|---|---|---|---|\n";
    let board = l.project.path("gdd/backlog.md");
    if !board.exists() {
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        match crate::project::open_write(&l.project.root, &board, &mut options, false) {
            Ok(mut file) => file.write_all(BACKLOG_HEADER.as_bytes())
                .map_err(|why| crate::out::io(&board, why))?,
            Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(why) => return Err(crate::out::io(&board, why)),
        }
    }
    let mut added = vec![];
    change_backlog(&l.project.root, |text| {
        let mut text = text.to_owned();
        for what in &later {
            let items = backlog::items(&text);
            if items.iter().any(|i| i.what.split_whitespace().collect::<Vec<_>>().join(" ") == *what) {
                continue;
            }
            let item_id = (1..).map(|n| format!("{id}-later-{n}")).find(|c| !items.iter().any(|i| &i.id == c))
                .expect("an unused id");
            let item = backlog::Item { id: item_id.clone(), what: what.clone(), color: color.clone(), state: "todo".into(), ..backlog::Item::default() };
            text = backlog::add(&text, &item)
                .or_else(|_| backlog::add(&format!("{text}\n\n{BACKLOG_HEADER}"), &item))
                .map_err(|e| Fail::missing("gdd/backlog.md", e))?;
            added.push(item_id);
        }
        Ok((!added.is_empty()).then_some(text))
    })?;
    if !added.is_empty() {
        out.say(format!("what its reviews left for later is in the backlog: {}", added.join(", ")));
        out.fact("later_items", json!(added));
    }
    Ok(())
}
