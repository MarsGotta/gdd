//! A project's files, where the contract puts them.

use crate::blueprint::Blueprint;
use crate::log::{self, Entry};
use crate::out::{Fail, R};
use crate::state::{Left, Progress};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub(crate) enum WaiverApproval<'a> {
    Confirmed(&'a str),
    Unconfirmed,
    UnconfirmedPosition,
    Unresolved(&'static str),
}

fn is_blueprint_approval(entry: &Entry) -> bool {
    entry.event().is_some_and(|v| log::kind(v) == "approval" && log::str_of(v, "of") == "blueprint")
}

fn approved_blob(entry: &Entry) -> Option<&str> {
    let files = entry.event()?["files"].as_object()?;
    files.iter().find(|(path, _)| path.trim_start_matches("./") == "gdd/blueprint.md")?.1.as_str()
}

#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
}

impl Project {
    pub fn open(root: &Path) -> Project {
        Project {
            root: root.to_path_buf(),
        }
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn has_blueprint(&self) -> bool {
        self.path("gdd/blueprint.md").is_file()
    }

    pub fn blueprint(&self) -> R<Blueprint> {
        let p = self.path("gdd/blueprint.md");
        let text = std::fs::read_to_string(&p).map_err(|_| {
            Fail::missing(
                "gdd/blueprint.md",
                "gdd/blueprint.md is missing: the next moment is Prepare",
            )
        })?;
        let bp = Blueprint::parse(&text).map_err(|e| {
            let why = format!("gdd/blueprint.md can't be read: {e}");
            Fail {
                exit: 2,
                reason: "unreadable".into(),
                lines: vec![why.clone()],
                what: Some("gdd/blueprint.md".into()),
                why: why.into(),
                instead: None,
            }
        })?;
        Self::checked_blueprint(bp, "gdd/blueprint.md")
    }

    /// The blueprint as a commit holds it, when it holds one that can be read.
    pub fn blueprint_at(&self, commit: &str) -> Option<Blueprint> {
        self.checked_blueprint_at(commit).ok().flatten()
    }

    /// A mixed blueprint must stop a command that would use it to judge a change.
    pub(crate) fn checked_blueprint_at(&self, commit: &str) -> R<Option<Blueprint>> {
        let bp = crate::git::show(&self.root, commit, "gdd/blueprint.md")
            .and_then(|text| Blueprint::parse(&text).ok());
        bp.map(|bp| Self::checked_blueprint(bp, &format!("gdd/blueprint.md at {commit}"))).transpose()
    }

    /// A blueprint by its blob, as a waiver of the emergency gate names the one it was opened on.
    pub fn blueprint_blob(&self, blob: &str) -> Option<Blueprint> {
        crate::git::blob_text(&self.root, blob).and_then(|text| Blueprint::parse(&text).ok())
            .and_then(|bp| Self::checked_blueprint(bp, "gdd/blueprint.md").ok())
    }

    fn checked_blueprint(bp: Blueprint, source: &str) -> R<Blueprint> {
        let problems = bp.mixed_gate_keys();
        if !problems.is_empty() {
            return Err(Fail::refuse(
                "bad-blueprint",
                format!("{source} mixes contract keys. {}", problems.join(". ")),
                "make the keys agree with the declared contract. To migrate a gdd/1 blueprint, restore its gdd/1 keys and run gdd upgrade-blueprint",
            ));
        }
        Ok(bp)
    }

    pub fn log_rel(id: &str) -> String {
        format!("gdd/log/{id}.jsonl")
    }

    pub fn log_path(&self, id: &str) -> PathBuf {
        self.path(&Self::log_rel(id))
    }

    pub fn has_log(&self, id: &str) -> bool {
        self.log_path(id).is_file()
    }

    /// The latest approval, even when it names no blob. Voiding it never reinstates its predecessor.
    pub(crate) fn last_blueprint_approval(&self) -> Option<(usize, Option<String>)> {
        let entries = self.read_log("blueprint");
        let last = entries.iter().rfind(|e| is_blueprint_approval(e))?;
        (!log::voided(&entries).contains(&last.line)).then(|| (last.line, approved_blob(last).map(str::to_string)))
    }

    /// A waiver pins its blueprint only if its approval and its place in the change log agree.
    pub(crate) fn waiver_approval<'a>(
        &self, waiver: &'a Left, progress: &Progress, change: &[Entry], journal: &[Value],
    ) -> WaiverApproval<'a> {
        use WaiverApproval::*;
        let (Some(ts), Some(blob)) = (waiver.ts, waiver.blueprint.as_deref()) else { return Unconfirmed };
        let entries = self.read_log("blueprint");
        let voided = log::voided(&entries);
        let mut before = None;
        let mut same_second = Vec::new();
        for e in entries.iter().filter(|e| is_blueprint_approval(e)) {
            let at = e.event().and_then(log::ts);
            if at.is_some_and(|t| t < ts) {
                before = Some(e);
                same_second.clear();
            } else if at == Some(ts) {
                same_second.push(e);
            }
        }
        let candidates: Vec<_> = before.into_iter().chain(same_second).collect();
        let matches = |e: &Entry| !voided.contains(&e.line) && approved_blob(e) == Some(blob);
        if let Some(line) = waiver.blueprint_approval {
            let Some(approval) = candidates.iter().find(|e| e.line == line && !voided.contains(&line)) else {
                return Unresolved("its recorded blueprint approval is missing, voided or does not apply at the time of the waiver");
            };
            if approved_blob(approval) != Some(blob) {
                return Unconfirmed;
            }
        } else {
            if !candidates.iter().any(|e| matches(e)) {
                return Unconfirmed;
            }
            // Without a recorded line, the judged commit can corroborate a same-second tie.
            if !candidates.iter().all(|e| matches(e)) {
                let judged = progress.last_gates.as_ref().and_then(|g| g.head.as_deref());
                if judged.and_then(|head| crate::git::blob_at(&self.root, head, "gdd/blueprint.md")).as_deref() != Some(blob) {
                    return Unresolved("different approvals coincide with this older waiver and its judged commit does not confirm which blueprint it names");
                }
            }
        }
        if crate::journal::lines_written(journal, change).contains(&waiver.line) {
            return Confirmed(blob);
        }
        // Without a receipt, the surrounding entries must place the waiver under one blueprint
        // all the way through shipping, even if an intervening approval was later undone.
        let Some((ship, _)) = progress.shipped.as_ref() else { return UnconfirmedPosition };
        let ship_time = change.iter().find(|e| e.line == *ship).and_then(Entry::event).and_then(log::ts);
        let ordered = waiver.line < *ship && change.iter().take_while(|e| e.line <= *ship).all(|e| {
            e.event().and_then(log::ts).is_some_and(|at| if e.line < waiver.line { at <= ts } else { ts <= at })
        });
        let uninterrupted = ship_time.is_some_and(|end| entries.iter().filter(|e| is_blueprint_approval(e)).all(|e| {
            approved_blob(e) == Some(blob) || e.event().and_then(log::ts).is_some_and(|at| at < ts || at > end)
        }));
        if ordered && uninterrupted { Confirmed(blob) } else { UnconfirmedPosition }
    }

    /// The entries of a change's log, or none when it has no log yet.
    pub fn read_log(&self, id: &str) -> Vec<Entry> {
        std::fs::read_to_string(self.log_path(id))
            .map(|t| crate::log::parse(&t))
            .unwrap_or_default()
    }

    pub fn journal_rel(id: &str) -> String {
        format!("gdd/log/{id}.engine.jsonl")
    }

    pub fn journal_path(&self, id: &str) -> PathBuf {
        self.path(&Self::journal_rel(id))
    }

    /// The names of the files directly in `gdd/log/`, sorted.
    fn log_files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.path("gdd/log"))
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// Every log of the project, without the layer's journals, by id.
    pub fn log_ids(&self) -> Vec<String> {
        self.log_files()
            .iter()
            .filter(|n| !n.ends_with(".engine.jsonl"))
            .filter_map(|n| n.strip_suffix(".jsonl").map(str::to_string))
            .collect()
    }

    /// Every journal of the layer, `gdd/log/<id>.engine.jsonl`, by id.
    pub fn journal_ids(&self) -> Vec<String> {
        self.log_files()
            .iter()
            .filter_map(|n| n.strip_suffix(".engine.jsonl").map(str::to_string))
            .collect()
    }

    /// The front matter of a change's brief in the working copy, and its body.
    pub fn brief(&self, id: &str) -> Option<(Value, String)> {
        let text = std::fs::read_to_string(self.path(&format!("gdd/briefs/{id}.md"))).ok()?;
        let (front, body) = crate::blueprint::split_front_matter(&text)?;
        Some((crate::blueprint::read_yaml(front).ok()?, body.to_string()))
    }
}

/// Whether a line opens or closes a fenced block.
fn fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// A Markdown section's text, from its `## <title>` to the next heading of the same level or above.
/// A heading inside a fenced block is text of the section that quotes it, and no section.
pub fn section(body: &str, title: &str) -> Option<String> {
    let mut out = vec![];
    let mut inside = false;
    let mut fenced = false;
    for line in body.lines() {
        fenced ^= fence(line);
        if fenced || fence(line) {
            if inside {
                out.push(line);
            }
            continue;
        }
        if let Some(t) = line.strip_prefix("## ") {
            if inside {
                break;
            }
            inside = t.trim().eq_ignore_ascii_case(title);
            continue;
        }
        if line.starts_with("# ") && inside {
            break;
        }
        if inside {
            out.push(line);
        }
    }
    Some(out.join("\n").trim().to_string()).filter(|t| !t.is_empty())
}

/// How many words of prose a section's text holds: what is left without its fenced blocks, its
/// comments, its headings and its `<placeholders>`. A section with `TBD`, a dash or the template's
/// phrase says nothing.
pub fn prose_words(text: &str) -> usize {
    let mut fenced = false;
    let unfenced = text.lines().filter(|line| {
        let mark = fence(line);
        fenced ^= mark;
        !fenced && !mark && !line.trim_start().starts_with('#')
    });
    let mut prose = unfenced.collect::<Vec<_>>().join("\n");
    for (open, close) in [("<!--", "-->"), ("<", ">")] {
        while let Some(from) = prose.find(open) {
            let Some(len) = prose[from..].find(close) else { break };
            prose.replace_range(from..from + len + close.len(), " ");
        }
    }
    prose.split_whitespace().filter(|word| word.chars().any(char::is_alphanumeric)).count()
}

/// Whether a section's text says only that there is nothing: `None`, `Nothing else.`, `N/A`.
pub fn says_nothing(text: &str) -> bool {
    let w = text.trim().trim_end_matches('.').to_lowercase();
    ["nothing", "none", "nothing else", "nothing yet", "n/a"].contains(&w.as_str())
}

/// What a section lists, an item a line: each list item with the lines that continue it, or each
/// paragraph where it has no list, without its fenced blocks, comments, headings and template
/// placeholders. An item that says only that there is nothing is none.
pub fn items(text: &str) -> Vec<String> {
    let mut text = text.to_string();
    while let Some(from) = text.find("<!--") {
        let end = text[from..].find("-->").map_or(text.len(), |n| from + n + 3);
        text.replace_range(from..end, " ");
    }
    let mut items: Vec<String> = vec![];
    let mut open = false;
    let mut fenced = false;
    for line in text.lines() {
        let mark = fence(line);
        fenced ^= mark;
        let line = line.trim();
        if fenced || mark || line.is_empty() || line.starts_with('#') {
            open = false;
            continue;
        }
        let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let listed = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m)).or_else(|| {
            (digits.len() < line.len()).then(|| digits.strip_prefix(". ").or(digits.strip_prefix(") "))).flatten()
        });
        match (listed, items.last_mut()) {
            (None, Some(item)) if open => item.push_str(&format!(" {line}")),
            (said, _) => items.push(said.unwrap_or(line).trim().to_string()),
        }
        open = true;
    }
    items.retain(|item| prose_words(item) > 0 && crate::gates::unfilled(item).is_none() && !says_nothing(item));
    items
}

/// What to add to a red brief that doesn't say how it is undone.
pub const UNDOING_FORM: &str = "## Undoing it\n\nUndo: <how it is undone if it goes wrong, and what its gates can't see>\n\nor, when it can't be undone, the single line:\n\nNo way back: <what can't be taken back, and why>";

/// What a red brief's `## Undoing it` says, in one of two lines the layer reads: how it is undone,
/// or why there is no way back, each with text that is no placeholder. Free text says either, and
/// "it can't be undone" read as a way back. A line inside a fenced block doesn't count.
pub fn read_undoing(body: &str) -> Result<serde_json::Value, String> {
    let section = section(body, "Undoing it").ok_or("it has no `## Undoing it` section, or the section is empty")?;
    let mut fenced = false;
    let lines: Vec<&str> = section.lines().filter(|line| {
        let mark = fence(line);
        fenced ^= mark;
        !fenced && !mark
    }).collect();
    let value = |label: &str| {
        // A list mark in front and any case are the same line: `- undo: ...`.
        let after = |line: &str| -> Option<String> {
            let line = line.trim().trim_start_matches(['-', '*', '+']).trim_start();
            let head = line.get(..label.len())?;
            head.eq_ignore_ascii_case(label).then(|| line[label.len()..].trim().to_string())
        };
        let said = lines.iter().find_map(|line| after(line));
        said.filter(|said| prose_words(said) >= 1 && crate::gates::unfilled(said).is_none())
    };
    match (value("Undo:"), value("No way back:")) {
        (Some(how), None) => Ok(serde_json::json!({"undo": how})),
        (None, Some(why)) => Ok(serde_json::json!({"no_way_back": why})),
        (Some(_), Some(_)) => Err("it gives both `Undo:` and `No way back:`: keep one of them".into()),
        (None, None) => Err("on red its `## Undoing it` needs one of two lines, filled in: `Undo: <how>`, or `No way back: <why>`".into()),
    }
}

/// The first `# ` heading of a Markdown body.
pub fn title(body: &str) -> Option<String> {
    body.lines()
        .find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_that_says_nothing_has_no_prose() {
        // What the second review shipped red with, each as a way to undo it.
        for nothing in ["TBD", "-", "- <how it is undone>", "<how it is undone>.", "### Steps", "<!-- how it is undone, in a line -->", "```\nRevert the merge commit.\n```", "N/A."] {
            assert!(prose_words(nothing) < 3, "{nothing:?}");
        }
        for says in ["Revert the merge.", "- Revert its merge commit\n- Run the migration down", "Turn the flag off: <the flag>, then revert."] {
            assert!(prose_words(says) >= 3, "{says:?}");
        }
    }

    #[test]
    fn the_items_of_a_section_are_what_it_lists_a_line_each() {
        let text = "<The technical decisions you took.>\n- Wrap at 80 characters.\n- Keep the case,\n  as typed.\n\n<!-- a comment,\nover two lines -->\n1. Round half up.\n2) Show cents.\n\nA paragraph of\ntwo lines.\n\n```text\n- quoted\n```\n### Notes\n- None.\n";
        assert_eq!(
            items(text),
            ["Wrap at 80 characters.", "Keep the case, as typed.", "Round half up.", "Show cents.", "A paragraph of two lines."]
        );
        for nothing in ["None.", "<Up to three things the person might expect.>", "- Nothing else.", "<!-- none -->"] {
            assert!(items(nothing).is_empty(), "{nothing:?}");
        }
    }

    #[test]
    fn sections() {
        let body = "\n# A title\n\n## Request\n\n\"Do it.\"\n\n## Undoing it\n\nRevert.\n";
        assert_eq!(title(body).as_deref(), Some("A title"));
        assert_eq!(section(body, "request").as_deref(), Some("\"Do it.\""));
        assert_eq!(section(body, "Undoing it").as_deref(), Some("Revert."));
        assert_eq!(section(body, "Color"), None);
        // A section quoted inside a fenced block is text of the one that quotes it.
        let quoted = "## What changes\n\n```\n## Undoing it\n\nRevert the merge.\n```\n\n## Closing it\n\nNothing to close: x\n";
        assert_eq!(section(quoted, "Undoing it"), None);
        assert!(section(quoted, "What changes").unwrap().contains("Revert the merge."));
        assert_eq!(section(quoted, "Closing it").as_deref(), Some("Nothing to close: x"));
    }
}
