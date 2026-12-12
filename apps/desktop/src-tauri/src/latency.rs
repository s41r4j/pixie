//! How long an answer takes, stage by stage, kept on this computer.
//!
//! Each turn gets a start (the key coming up, or a typed question sent) and marks along the way:
//! `transcript` (words ready), `asked` (model call begins), `first_words` (first text back),
//! `done` (model finished). One line per turn goes to `<app_data>/latency.jsonl`, trimmed to the
//! last [`KEEP`], so slow turns can be found and a change can be compared with the one before.
//! Nothing here leaves the computer, and no text of the question or answer is stored.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::{json, Value};

const KEEP: usize = 500;
/// Stages in the order they happen.
pub const STAGES: [&str; 4] = ["transcript", "asked", "first_words", "done"];

struct Rec {
    t0: Instant,
    marks: Vec<(&'static str, u64)>,
}

static OPEN: Mutex<Option<HashMap<u64, Rec>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut HashMap<u64, Rec>) -> R) -> R {
    let mut g = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

/// Turn `n` starts now.
pub fn begin(n: u64) {
    with(|m| {
        // A turn that never finished (cancelled) must not pile up.
        if m.len() > 16 {
            m.clear();
        }
        m.insert(n, Rec { t0: Instant::now(), marks: Vec::new() });
    });
}

/// `stage` reached for turn `n`; only the first time counts.
pub fn mark(n: u64, stage: &'static str) {
    with(|m| {
        if let Some(r) = m.get_mut(&n) {
            if !r.marks.iter().any(|(s, _)| *s == stage) {
                let ms = r.t0.elapsed().as_millis() as u64;
                r.marks.push((stage, ms));
            }
        }
    });
}

/// Turn `n` is over: write its line.
pub fn finish(dir: &Path, n: u64, ok: bool) {
    let Some(r) = with(|m| m.remove(&n)) else { return };
    let mut line = json!({ "at": chrono::Utc::now().timestamp(), "ok": ok, "total": r.t0.elapsed().as_millis() as u64 });
    for (s, ms) in r.marks {
        line[s] = json!(ms);
    }
    let path = dir.join("latency.jsonl");
    let mut lines: Vec<String> = std::fs::read_to_string(&path).map(|s| s.lines().map(str::to_owned).collect()).unwrap_or_default();
    lines.push(line.to_string());
    let excess = lines.len().saturating_sub(KEEP);
    lines.drain(..excess);
    let _ = std::fs::write(&path, lines.join("\n") + "\n");
}

/// The value at `p` (0 to 1) of `v`, which must be sorted.
fn percentile(v: &[u64], p: f64) -> u64 {
    if v.is_empty() {
        return 0;
    }
    v[((v.len() - 1) as f64 * p).round() as usize]
}

/// Median and 90th percentile per stage over the saved turns, as `{turns, stages: {name: {p50, p90}}}`.
pub fn summary(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join("latency.jsonl")).unwrap_or_default();
    let rows: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let mut stages = serde_json::Map::new();
    for s in STAGES.iter().chain(["total"].iter()) {
        let mut v: Vec<u64> = rows.iter().filter_map(|r| r[*s].as_u64()).collect();
        v.sort_unstable();
        if !v.is_empty() {
            stages.insert((*s).into(), json!({ "p50": percentile(&v, 0.5), "p90": percentile(&v, 0.9), "n": v.len() }));
        }
    }
    json!({ "turns": rows.len(), "stages": stages })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles() {
        assert_eq!(percentile(&[], 0.5), 0);
        assert_eq!(percentile(&[5], 0.9), 5);
        let v: Vec<u64> = (1..=10).collect();
        assert_eq!(percentile(&v, 0.5), 6);
        assert_eq!(percentile(&v, 0.9), 9);
    }

    #[test]
    fn turn_is_written_and_summarised() {
        let d = tempfile::tempdir().unwrap();
        begin(900);
        mark(900, "asked");
        mark(900, "asked"); // second time ignored
        mark(900, "first_words");
        finish(d.path(), 900, true);
        let s = summary(d.path());
        assert_eq!(s["turns"], 1);
        assert_eq!(s["stages"]["asked"]["n"], 1);
        assert!(s["stages"]["total"]["p50"].is_u64());
        // an unknown turn writes nothing
        finish(d.path(), 901, true);
        assert_eq!(summary(d.path())["turns"], 1);
    }
}
