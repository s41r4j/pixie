//! `~/.pixie`: what Pixie knows, as plain files any coding agent can read.
//!
//! Pixie's own data (settings, keys, chats, jobs) stays in the app's support folder. This folder
//! holds read-only copies of the useful, non-secret part, rewritten after each answer and when a
//! job starts or ends:
//!
//! - `README.md`: what is here and how to use it.
//! - `context/chat-today.md`: today's conversation, newest last.
//! - `context/memory.md`: what Pixie remembers about the user.
//! - `context/jobs.md`: recent jobs, who did them, and where their files are.
//!
//! Keys, settings and the app's own files are never copied. Settings → Coding → "Share context
//! with coding agents" switches it off (and the files are removed).

use crate::{jobs::JobView, session::ChatEntry, AppState};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const CHAT_ENTRIES: usize = 40;
const ANSWER_CHARS: usize = 900;

pub fn dir() -> PathBuf {
    pixie_tools::guard::home().join(".pixie")
}

const README: &str = "# Pixie's context for you

This folder is written by Pixie (a voice assistant on this computer) so that coding agents and
other tools can see what it knows. Read it; do not edit it, because Pixie rewrites it.

- `context/chat-today.md`: today's conversation with Pixie, newest last.
- `context/memory.md`: what Pixie remembers about the user. Treat it as private.
- `context/jobs.md`: recent jobs Pixie ran, who did them and where their files are.

Pixie's own settings and keys are not here and are not shared.
";

fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    format!("{}…", s.chars().take(max).collect::<String>().trim_end())
}

/// Today's chat as Markdown.
pub fn chat_md(log: &[ChatEntry]) -> String {
    let mut out = String::from("# Today's chat with Pixie\n\n");
    if log.is_empty() {
        out.push_str("Nothing said yet today.\n");
        return out;
    }
    let skip = log.len().saturating_sub(CHAT_ENTRIES);
    if skip > 0 {
        out.push_str(&format!("(Earlier {skip} exchanges left out.)\n\n"));
    }
    for e in log.iter().skip(skip) {
        let when = chrono::DateTime::from_timestamp_millis(e.at).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default();
        out.push_str(&format!("**{when} They:** {}\n\n**Pixie:** {}\n\n", clip(&e.q, 600), clip(&e.a, ANSWER_CHARS)));
    }
    out
}

pub fn memory_md(notes: &[crate::memory::Note]) -> String {
    let mut out = String::from("# What Pixie remembers about the user\n\nPrivate. Use it to help them; don't repeat it elsewhere.\n\n");
    if notes.is_empty() {
        out.push_str("Nothing yet.\n");
    }
    for n in notes {
        out.push_str(&format!("- ({}) {}\n", n.kind, clip(&n.text, 300)));
    }
    out
}

pub fn jobs_md(jobs: &[JobView]) -> String {
    let mut out = String::from("# Recent jobs\n\n");
    if jobs.is_empty() {
        out.push_str("None yet.\n");
    }
    for j in jobs.iter().take(20) {
        let by = if j.coders.is_empty() { String::new() } else { format!(" · coded by {}", j.coders.join(", ")) };
        out.push_str(&format!("- **{}**: {}{by}\n  Files: `{}`\n", j.title, j.line(), j.cwd.join("output").display()));
    }
    out
}

fn write(path: &Path, text: &str) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    // Same text: leave the file alone (no pointless writes, and tools watching it stay quiet).
    if std::fs::read_to_string(path).map(|old| old == text).unwrap_or(false) {
        return;
    }
    let tmp = path.with_extension("tmp-write");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Rewrite the shared files from what Pixie knows now. Cheap; safe to call often.
pub fn refresh(app: &AppHandle) {
    let st = app.state::<AppState>();
    let (share, mode) = st.settings.lock().map(|s| (s.share_context, s.memory.clone())).unwrap_or((false, String::new()));
    if !share {
        return;
    }
    let chat = chat_md(&st.session.log_snapshot());
    let notes = if mode == "off" { vec![] } else { crate::memory::load(&st.data_dir) };
    let (memory, jobs) = (memory_md(&notes), jobs_md(&st.jobs.list()));
    let root = dir();
    write(&root.join("README.md"), README);
    write(&root.join("context/chat-today.md"), &chat);
    write(&root.join("context/memory.md"), &memory);
    write(&root.join("context/jobs.md"), &jobs);
}

/// Switched off: take the copies away.
pub fn remove() {
    let _ = std::fs::remove_dir_all(dir());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_is_markdown_and_trimmed() {
        assert!(chat_md(&[]).contains("Nothing said yet"));
        let log: Vec<ChatEntry> = (0..50).map(|i| ChatEntry { q: format!("q{i}"), a: "a".repeat(2000), at: 1_700_000_000_000 + i, tools: vec![] }).collect();
        let md = chat_md(&log);
        assert!(md.contains("Earlier 10 exchanges left out"));
        assert!(md.contains("q49"));
        assert!(!md.contains("q0\n"), "the oldest are dropped");
        assert!(md.contains('…'), "long answers are clipped");
    }

    #[test]
    fn memory_lists_notes() {
        assert!(memory_md(&[]).contains("Nothing yet"));
    }

    #[test]
    fn write_skips_unchanged_text() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a/b.md");
        write(&p, "one");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "one");
        let t = std::fs::metadata(&p).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(&p, "one");
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), t);
        write(&p, "two");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two");
    }
}
