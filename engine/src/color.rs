//! The color of a change: git sets the floor from the zones its paths fall in, and it only rises.

use crate::blueprint::Blueprint;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Colored {
    pub paths: Vec<String>,
    /// Each zone hit, with the paths that fall in it.
    pub zones: BTreeMap<String, Vec<String>>,
    pub uncovered: Vec<String>,
    pub floor: String,
    pub color: String,
    pub why: String,
}

const DEFAULT_PROTECTED: &[&str] = &[
    "gdd/blueprint.md", "gdd/gates.yaml", "gdd/protected", "gdd/trust.feature",
    "gdd/constitution.md", "gdd/decisions.md", "gdd/check.sh", "gdd/limits.sh", "gdd/debt.md", "gdd/exam.md", "gdd/gates/**",
    "AGENTS.md", "CLAUDE.md", ".agents/**", ".claude/**",
    ".github/CODEOWNERS", ".github/workflows/**", ".gitlab-ci.yml", ".circleci/**",
    "Jenkinsfile", "**/migrations/**", "**/deploy/**", "**/secrets/**",
];

pub(crate) fn uses_default_protection(bp: &Blueprint) -> bool {
    bp.default_protection || bp.gate_key() == "gates" && !bp.split()
        && !bp.zones().iter().any(|zone| zone.color == "red" && !zone.paths.is_empty())
}

pub(crate) const GATE_JUDGES: &str = "judges a gate";

/// The floor a set of zone hits gives: the highest color among them, and never green for a path
/// no zone covers (yellow, or red where the blueprint says so).
pub fn floor(
    bp: &Blueprint,
    zones: &BTreeMap<String, Vec<String>>,
    uncovered: &[String],
) -> String {
    let protected = zones.contains_key(GATE_JUDGES)
        || uses_default_protection(bp) && zones.contains_key("default protection");
    let mut f = if protected { "red" } else { "green" }.to_owned();
    for z in bp.zones() {
        if zones.contains_key(&z.id) {
            f = crate::higher(&f, &z.color).to_string();
        }
    }
    if !uncovered.is_empty() {
        let at_least = if bp.uncovered_is_red() {
            "red"
        } else {
            "yellow"
        };
        f = crate::higher(&f, at_least).to_string();
    }
    f
}

/// Each zone hit, with its paths, and the paths no zone covers.
pub type Sorted = (BTreeMap<String, Vec<String>>, Vec<String>);

/// A path as the log keeps it: relative to the project's root, with no `./` in front and no `/`
/// at the end. A path outside the project is refused: an agent's `./src/x` and `src/x/` used to
/// reach git as they were, match no pathspec, and come back as paths no zone covers.
pub fn clean_path(path: &str) -> Result<String, String> {
    let mut q = path.trim().replace('\\', "/");
    while let Some(r) = q.strip_prefix("./") {
        q = r.to_string();
    }
    let q = q.trim_end_matches('/').to_string();
    if q.is_empty() || q == "." {
        return Err("a path can't be the whole project: name its files or its folders".into());
    }
    if q.starts_with('/') || q.split('/').any(|c| c == "..") {
        return Err(format!(
            "{path}: a path is relative to the project's root, with no .."
        ));
    }
    Ok(q)
}

/// The files a path stands for: itself, or, for a folder, the tracked files under it, and one
/// made-up file inside it when it holds none yet, so a new folder is still matched by its zone.
fn stands_for(root: &Path, given: &str, clean: &str) -> Result<Vec<String>, String> {
    if !(given.trim().ends_with('/') || root.join(clean).is_dir()) {
        return Ok(vec![clean.to_string()]);
    }
    let tracked = crate::git::ls_files(root, &[format!(":(literal){clean}")])?;
    if tracked.is_empty() {
        Ok(vec![format!("{clean}/_")])
    } else {
        Ok(tracked)
    }
}

/// Resolve planned files and folders the same way for zone colors and a check's path conditions.
pub(crate) fn planned_paths(
    root: &Path,
    paths: &[String],
) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut stands: Vec<(String, Vec<String>)> = vec![];
    for p in paths {
        let clean = clean_path(p)?;
        let files = stands_for(root, p, &clean)?;
        stands.push((clean, files));
    }
    Ok(stands)
}

/// What each zone holds of some files, each zone matched on its own: a zone's exclusions take a
/// file out of that zone, never out of another one that holds it. The classifier and `gdd zones`
/// both read it, so the two agree on what no zone covers.
fn zone_hits(
    bp: &Blueprint,
    files: &[String],
    matching: impl Fn(&[String]) -> Result<Vec<String>, String>,
) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut hits = vec![];
    let mut protected = BTreeMap::new();
    // A zone with no paths holds nothing: given no pathspec, git would match every file.
    for z in bp.zones().into_iter().filter(|z| !z.paths.is_empty()) {
        if bp.split() && z.color == "red" {
            let specs = codeowners_pathspecs(&z.paths[0]);
            let hit = if z.paths[0].contains('\\') {
                matching(&specs)?
            } else {
                files.iter().filter(|path| codeowners_matches(&specs, path)).cloned().collect()
            };
            for path in hit {
                protected.insert(path, (!z.owners.is_empty()).then(|| z.id.clone()));
            }
            continue;
        }
        let hit = matching(&z.paths)?;
        if !hit.is_empty() {
            hits.push((z.id, hit));
        }
    }
    let mut owned: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, zone) in protected {
        if let Some(zone) = zone {
            owned.entry(zone).or_default().push(path);
        }
    }
    hits.extend(owned);
    if uses_default_protection(bp) {
        let patterns: Vec<_> = DEFAULT_PROTECTED.iter().map(|pattern| format!(":(top,glob){pattern}")).collect();
        let files = matching(&patterns)?;
        if !files.is_empty() {
            hits.push(("default protection".into(), files));
        }
    }
    Ok(hits)
}

/// Match CODEOWNERS' root anchoring, basename patterns and directory descendants with Git.
pub(crate) fn codeowners_pathspecs(pattern: &str) -> Vec<String> {
    let anchored = pattern.starts_with('/') || pattern.trim_end_matches('/').contains('/');
    let file = pattern.trim_matches('/');
    let prefix = if anchored { "" } else { "**/" };
    let path = format!(":(top,glob){prefix}{file}");
    if pattern.ends_with('/') {
        return vec![format!("{path}/**")];
    }
    if file.rsplit('/').next().is_some_and(|last| !last.contains(['*', '?'])) {
        return vec![format!("{path}/**"), path];
    }
    vec![path]
}

fn codeowners_components(pathspec: &str) -> Vec<&str> {
    let mut parts: Vec<_> = pathspec.trim_start_matches(":(top,glob)").split('/')
        .map(|part| {
            if part.len() > 1 && part.bytes().all(|byte| byte == b'*') { "**" } else { part }
        })
        .collect();
    // Git's trailing /** matches descendants, so it must consume at least one component.
    if parts.len() > 1 && parts.last() == Some(&"**") {
        parts.insert(parts.len() - 1, "*");
    }
    parts
}

fn codeowners_matches(specs: &[String], file: &str) -> bool {
    let path: Vec<_> = file.split('/').collect();
    specs.iter().any(|spec| {
        wildcard_overlap(&codeowners_components(spec), &path, "**", false, |pattern, name| {
            pattern == name || pattern.contains(['*', '?'])
                && wildcard_overlap(pattern.as_bytes(), name.as_bytes(), b'*', false, |a, b| a == b || *a == b'?')
        })
    })
}

/// Compare the split rules even when the repository has no matching file yet.
pub(crate) fn protected_patterns_overlap(left: &str, right: &str) -> bool {
    let right = codeowners_pathspecs(right);
    codeowners_pathspecs(left).iter().any(|a| {
        let a = codeowners_components(a);
        right.iter().any(|b| {
            wildcard_overlap(&a, &codeowners_components(b), "**", true, |a, b| {
                wildcard_overlap(a.as_bytes(), b.as_bytes(), b'*', true, |a, b| {
                    a == b || *a == b'?' || *b == b'?'
                })
            })
        })
    })
}

/// Walk both patterns one item at a time. A star can be skipped or consume an item and repeat.
fn wildcard_overlap<T: PartialEq>(
    left: &[T],
    right: &[T],
    star: T,
    right_has_wildcards: bool,
    matches: impl Fn(&T, &T) -> bool,
) -> bool {
    let mut pending = vec![(0, 0)];
    let mut seen = std::collections::BTreeSet::new();
    while let Some((i, j)) = pending.pop() {
        if !seen.insert((i, j)) {
            continue;
        }
        if i == left.len() && j == right.len() {
            return true;
        }
        let (a, b) = (left.get(i), right.get(j));
        let (a_star, b_star) = (a == Some(&star), right_has_wildcards && b == Some(&star));
        if a_star {
            pending.push((i + 1, j));
        }
        if b_star {
            pending.push((i, j + 1));
        }
        if let (Some(a), Some(b)) = (a, b)
            && (a_star || b_star || matches(a, b))
        {
            pending.push((i + usize::from(!a_star), j + usize::from(!b_star)));
        }
    }
    false
}

pub(crate) fn irreversible_path(root: &Path, bp: &Blueprint, paths: &[String]) -> Result<Option<String>, String> {
    let mut files: Vec<_> = planned_paths(root, paths)?.into_iter().flat_map(|(_, files)| files).collect();
    files.sort();
    files.dedup();
    irreversible_file(root, bp, &files)
}

pub(crate) fn irreversible_file(root: &Path, bp: &Blueprint, files: &[String]) -> Result<Option<String>, String> {
    for zone in bp.zones().into_iter().filter(|z| z.irreversible && z.color == "red") {
        let hit = if bp.split() {
            let specs = codeowners_pathspecs(&zone.paths[0]);
            if zone.paths[0].contains('\\') {
                crate::git::match_paths(root, files, &specs)?.into_iter().next()
            } else {
                files.iter().find(|file| codeowners_matches(&specs, file)).cloned()
            }
        } else {
            crate::git::match_paths(root, files, &zone.paths)?.into_iter().next()
        };
        if hit.is_some() {
            return Ok(hit);
        }
    }
    Ok(None)
}

/// Put each path in the zones whose pathspecs git matches it to, and list what no zone covers.
/// A folder is in every zone that holds one of its files, and it is covered only when all of them
/// are.
pub fn sort_paths(root: &Path, bp: &Blueprint, paths: &[String]) -> Result<Sorted, String> {
    sort_paths_at(root, bp, paths, None)
}

pub(crate) fn sort_paths_at(root: &Path, bp: &Blueprint, paths: &[String], start: Option<&str>) -> Result<Sorted, String> {
    let stands = planned_paths(root, paths)?;
    let mut all: Vec<String> = stands.iter().flat_map(|(_, f)| f.iter().cloned()).collect();
    all.sort();
    all.dedup();
    let mut zones: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut covered: Vec<String> = vec![];
    let mut hits = zone_hits(bp, &all, |specs| crate::git::match_paths(root, &all, specs))?;
    if !all.is_empty() {
        let judges = crate::gates::judge_paths(root, bp, start)?;
        let protected = all.into_iter().filter(|path| judges.iter().any(|judge| path.eq_ignore_ascii_case(judge))
            || bp.gate_key() == "gates" && (crate::gates::ci_path(path) || crate::commands::sealing::judges_every_change(path)))
            .collect::<Vec<_>>();
        if !protected.is_empty() {
            hits.push((GATE_JUDGES.into(), protected));
        }
    }
    for (zone, hit) in hits {
        let given: Vec<String> = stands
            .iter()
            .filter(|(_, files)| files.iter().any(|f| hit.contains(f)))
            .map(|(p, _)| p.clone())
            .collect();
        covered.extend(hit);
        zones.entry(zone).or_default().extend(given);
    }
    let uncovered = stands
        .iter()
        .filter(|(_, files)| files.iter().any(|f| !covered.contains(f)))
        .map(|(p, _)| p.clone())
        .collect();
    Ok((zones, uncovered))
}

/// Classify historical diffs in one pass over the zones. A historical file can also be
/// a directory in another commit, so keep it out of the temporary index of its descendants.
pub(crate) fn history_colors(root: &Path, bp: &Blueprint, commits: &[Vec<String>]) -> Result<[u64; 3], String> {
    let files: Vec<_> = commits.iter().flatten().cloned()
        .collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let (leaves, parents): (Vec<_>, Vec<_>) = files.iter().cloned().partition(|path| {
        let prefix = format!("{path}/");
        let next = files.partition_point(|file| file < &prefix);
        files.get(next).is_none_or(|file| !file.starts_with(&prefix))
    });
    let hits = zone_hits(bp, &files, |specs| {
        let mut matched = crate::git::match_paths(root, &leaves, specs)?;
        for parent in &parents {
            matched.extend(crate::git::match_paths(root, std::slice::from_ref(parent), specs)?);
        }
        Ok(matched)
    })?;
    let zones: BTreeMap<_, _> = bp.zones().into_iter().map(|zone| (zone.id, zone.color)).collect();
    let mut ranked = BTreeMap::<String, u8>::new();
    for (zone, paths) in hits {
        let color = match zones.get(&zone).map(String::as_str) {
            Some("red") => 2,
            Some("green") => 0,
            _ if zone == "default protection" => 2,
            _ => 1,
        };
        for path in paths {
            ranked.entry(path).and_modify(|rank| *rank = (*rank).max(color)).or_insert(color);
        }
    }
    let judges = crate::gates::judge_paths(root, bp, None)?;
    let mut counts = [0; 3];
    for commit in commits {
        let highest = commit.iter().map(|path| {
            if crate::gates::ci_path(path) || crate::commands::sealing::judges_every_change(path)
                || judges.iter().any(|judge| path.eq_ignore_ascii_case(judge))
            {
                return 2;
            }
            ranked.get(path).copied().unwrap_or(if bp.uncovered_is_red() { 2 } else { 1 })
        }).max().unwrap_or(1);
        counts[2 - usize::from(highest)] += 1;
    }
    Ok(counts)
}

/// Which dated rules covered the shipped paths. With no readable diff, every rule loses trust.
pub(crate) fn trust_lost(root: &Path, bp: &Blueprint, paths: Option<&[String]>) -> Result<Vec<serde_json::Value>, String> {
    let mut lost = vec![];
    for zone in bp.zones().into_iter().filter(|z| z.trusted_on.is_some()) {
        if let Some(paths) = paths && crate::git::match_paths(root, paths, &zone.paths)?.is_empty() {
            continue;
        }
        lost.push(serde_json::json!({"rule": zone.id, "date": zone.trusted_on, "color": "yellow"}));
    }
    Ok(lost)
}

pub(crate) fn remove_lost_trust<'a>(bp: &mut Blueprint, losses: impl Iterator<Item = &'a serde_json::Value>) {
    if let Some(zones) = &mut bp.split_zones {
        let mut dates = BTreeMap::new();
        for loss in losses {
            if let (Some(rule), Some(date)) = (loss["rule"].as_str(), loss["date"].as_str()) {
                let last = dates.entry(rule).or_insert(date);
                *last = (*last).max(date);
            }
        }
        zones.retain(|zone| {
            zone.trusted_on.as_deref().is_none_or(|date| dates.get(zone.id.as_str()).is_none_or(|lost| date > *lost))
        });
    }
}

/// The color of some paths, raised by judgment or by the color already logged, never lowered.
pub fn color_of(
    root: &Path,
    bp: &Blueprint,
    paths: &[String],
    raise: Option<&str>,
    logged: Option<&str>,
    why: &str,
) -> Result<Colored, String> {
    color_of_at(root, bp, paths, raise, logged, why, None)
}

pub(crate) fn color_of_at(
    root: &Path, bp: &Blueprint, paths: &[String], raise: Option<&str>, logged: Option<&str>,
    why: &str, start: Option<&str>,
) -> Result<Colored, String> {
    let (zones, uncovered) = sort_paths_at(root, bp, paths, start)?;
    let paths: Vec<String> = paths
        .iter()
        .map(|p| clean_path(p))
        .collect::<Result<_, _>>()?;
    let paths = &paths[..];
    let fl = floor(bp, &zones, &uncovered);
    let mut color = if bp.gate_key() == "gates" && paths.is_empty() && logged.is_none() {
        "yellow".to_owned()
    } else {
        fl.clone()
    };
    let mut reasons = vec![];
    if !uncovered.is_empty() {
        reasons.push(if bp.gate_key() == "gates" && !bp.uncovered_is_red() {
            format!("{}: provisional (yellow)", uncovered.join(", "))
        } else {
            format!("{} no zone covers, never green", uncovered.join(", "))
        });
    }
    if let Some(r) = raise {
        if crate::color_rank(r).is_none() {
            return Err(format!("{r:?} is not a color"));
        }
        if crate::color_rank(r) > crate::color_rank(&color) {
            color = r.to_string();
            reasons.push(if why.is_empty() {
                "judgment raised it".into()
            } else {
                why.to_string()
            });
        }
    }
    if let Some(l) = logged
        && crate::color_rank(l) > crate::color_rank(&color)
    {
        color = l.to_string();
        reasons.push(format!("it was logged as {l}, and a color only rises"));
    }
    Ok(Colored {
        paths: paths.to_vec(),
        zones,
        uncovered,
        floor: fl,
        color,
        why: reasons.join("; "),
    })
}

/// What `gdd zones` finds: each pathspec that matches no tracked file, and each tracked file no
/// zone covers. `counts` gives, for a pathspec that takes files in, the tracked files it matches,
/// and for one that leaves them out, the files it takes out of its zone (`excludes`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ZoneReport {
    pub empty: Vec<(String, String)>,
    pub uncovered: Vec<String>,
    pub counts: Vec<(String, String, usize)>,
}

/// Whether a pathspec leaves files out rather than taking them in: `:!`, `:^` or the `exclude`
/// magic word.
pub fn excludes(spec: &str) -> bool {
    let magic = spec.strip_prefix(":(").and_then(|s| s.split_once(')')).map(|(m, _)| m);
    spec.starts_with(":!")
        || spec.starts_with(":^")
        || magic.is_some_and(|m| m.split(',').any(|w| w.trim() == "exclude"))
}

pub fn zones(root: &Path, bp: &Blueprint) -> Result<ZoneReport, String> {
    let mut r = ZoneReport::default();
    for z in bp.zones() {
        if bp.split() && z.color == "red" {
            let spec = &z.paths[0];
            let hit = crate::git::ls_files(root, &codeowners_pathspecs(spec))?.len();
            if hit == 0 {
                r.empty.push((z.id.clone(), spec.clone()));
            }
            r.counts.push((z.id, spec.clone(), hit));
            continue;
        }
        let taken: Vec<String> = z.paths.iter().filter(|s| !excludes(s)).cloned().collect();
        let held = match z.paths.iter().any(|s| excludes(s)) {
            true => crate::git::ls_files(root, &taken)?.len(),
            false => 0,
        };
        for spec in &z.paths {
            let count = if excludes(spec) {
                let with = [taken.clone(), vec![spec.clone()]].concat();
                held.saturating_sub(crate::git::ls_files(root, &with)?.len())
            } else {
                let hit = crate::git::ls_files(root, std::slice::from_ref(spec))?.len();
                if hit == 0 {
                    r.empty.push((z.id.clone(), spec.clone()));
                }
                hit
            };
            r.counts.push((z.id.clone(), spec.clone(), count));
        }
    }
    let tracked = crate::git::ls_files(root, &[])?;
    let covered: Vec<String> = zone_hits(bp, &tracked, |specs| crate::git::ls_files(root, specs))?
        .into_iter()
        .flat_map(|(_, hit)| hit)
        .collect();
    r.uncovered = tracked
        .into_iter()
        .filter(|f| !covered.contains(f))
        .collect();
    Ok(r)
}
