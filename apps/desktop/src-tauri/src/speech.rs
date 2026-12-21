//! Streaming text → spoken sentences. Text deltas are cut at sentence ends and queued on the
//! helper's synthesizer as they arrive, so speech starts before the answer is complete.

use crate::{caramel::Tone, emit, AppState};
use pixie_core::Event;
use serde_json::json;
use tauri::{AppHandle, Manager};

/// Strip what shouldn't be read aloud.
pub fn speakable(s: &str) -> String {
    let s = &crate::session::strip_tool_note(s);
    let mut out = String::with_capacity(s.len());
    let mut in_code = false;
    for line in s.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || t.starts_with("::") || t.starts_with('|') {
            continue;
        }
        let t = t.trim_start_matches(['#', '>', '-', '*']).trim();
        out.push_str(t);
        out.push(' ');
    }
    out.replace("**", "").replace(['`', '*'], "").replace("  ", " ").trim().to_string()
}

/// Index just past the first sentence end at or after `min` chars.
pub fn sentence_end(buf: &str, min: usize) -> Option<usize> {
    let chars: Vec<(usize, char)> = buf.char_indices().collect();
    for (i, &(at, c)) in chars.iter().enumerate() {
        if at < min && c != '\n' {
            continue;
        }
        let next = chars.get(i + 1).map(|x| x.1);
        let end = match c {
            '\n' => true,
            '.' | '!' | '?' | '…' | ';' => matches!(next, Some(' ') | Some('\n')) && !abbreviation(&buf[..at]),
            _ => false,
        };
        if end {
            return Some(at + c.len_utf8());
        }
    }
    // Very long run without punctuation: break at a comma.
    if buf.len() > 220 {
        let cutoff = (197..=200).rev().find(|&i| buf.is_char_boundary(i)).unwrap_or(197);
        if let Some(p) = buf[..cutoff].rfind(", ") {
            return Some(p + 1);
        }
    }
    None
}

fn abbreviation(before: &str) -> bool {
    let w = before.rsplit(' ').next().unwrap_or("");
    matches!(w, "e.g" | "i.e" | "Mr" | "Mrs" | "Ms" | "Dr" | "St" | "vs" | "etc") || w.chars().all(|c| c.is_ascii_digit()) && !w.is_empty()
}

pub struct SpeechStream {
    app: AppHandle,
    turn: u64,
    buf: String,
    n: usize,
    enabled: bool,
    /// Marks written in the answer (`[[circle e12]]`), drawn as their sentence plays.
    marks: crate::narrate::Filter,
    tone: Tone,
}

impl SpeechStream {
    /// `speak`: false for an answer that's read, not heard (a typed question answered in text).
    pub fn new(app: &AppHandle, turn: u64, speak: bool) -> Self {
        let enabled = speak && app.state::<AppState>().settings.lock().map(|s| s.speak_answers).unwrap_or(true);
        Self { app: app.clone(), turn, buf: String::new(), n: 0, enabled, marks: Default::default(), tone: Tone::Normal }
    }

    /// Takes a text delta; returns it as it should be shown (marks cut out).
    pub fn push(&mut self, delta: &str) -> String {
        let t = self.marks.push(delta);
        let mut start = 0;
        for (index, marker) in t.char_indices() {
            let Some(tone) = Tone::from_marker(marker) else { continue };
            self.queue_sentences(&t[start..index]);
            // Start a fresh spoken phrase at an explicit tone change, including short points.
            let previous = std::mem::take(&mut self.buf);
            self.say(&previous);
            self.tone = tone;
            start = index + marker.len_utf8();
        }
        self.queue_sentences(&t[start..]);
        crate::narrate::clean(&t)
    }

    fn queue_sentences(&mut self, text: &str) {
        self.buf.push_str(text);
        loop {
            let min = if self.tone != Tone::Normal { 0 } else if self.n == 0 { 12 } else { 30 };
            let Some(end) = sentence_end(&self.buf, min) else { break };
            let sentence: String = self.buf.drain(..end).collect();
            self.say(&sentence);
        }
    }

    /// The end of a step or the answer: speak what's left. Returns any held-back text to show.
    pub fn flush(&mut self) -> String {
        let held = self.marks.finish();
        self.buf.push_str(&held);
        let rest = std::mem::take(&mut self.buf);
        self.say(&rest);
        held
    }

    fn say(&mut self, raw: &str) {
        let marks = crate::narrate::placed(raw, &self.marks.marks);
        let text = speakable(&crate::narrate::clean(raw));
        if text.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
            crate::narrate::run(&self.app, crate::narrate::marks_of(marks));
            return;
        }
        self.n += 1;
        let tone = std::mem::take(&mut self.tone);
        let id = format!("{}-{}", self.turn, self.n);
        emit(&self.app, Event::new("speech.segment", json!({ "id": id, "text": text, "turn": self.turn })));
        if self.enabled {
            crate::narrate::on_start_of(&id, &text, marks);
            speak_with_tone(&self.app, &id, &text, tone);
        } else {
            crate::narrate::run(&self.app, crate::narrate::marks_of(marks));
        }
    }

    pub fn spoke_anything(&self) -> bool {
        self.n > 0
    }
}

/// Queue a line: the natural local voice when it's installed, else the system voice.
pub fn speak(app: &AppHandle, id: &str, text: &str) {
    speak_with_tone(app, id, text, Tone::Normal);
}

pub fn speak_with_tone(app: &AppHandle, id: &str, text: &str, tone: Tone) {
    let state = app.state::<AppState>();
    let s = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    state.session.speaking_started(id);
    if s.voice_engine == "caramel" && crate::caramel::speak(app, id, text, &s.caramel_voice, s.voice_speed, &s.voice_loudness, tone) {
        return;
    }
    if !matches!(s.voice_engine.as_str(), "apple" | "caramel") && crate::kokoro::speak(app, id, text, s.kokoro_voice, s.voice_speed, &s.voice_loudness) {
        return;
    }
    system_voice(app, id, text);
}

pub fn system_voice(app: &AppHandle, id: &str, text: &str) {
    let state = app.state::<AppState>();
    let s = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    state.helper.send("speak", json!({ "text": text, "utterance": id, "voice": s.voice_id, "rate": s.speech_rate }));
}

pub fn stop(app: &AppHandle) {
    let state = app.state::<AppState>();
    crate::narrate::cancel_all();
    crate::kokoro::stop();
    crate::caramel::stop();
    state.helper.send("speak_stop", json!({}));
    state.session.speaking_cleared();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_split_at_ends_not_abbreviations() {
        let b = "It's 3.5 km away. Take the e.g. tram! Then walk";
        let e = sentence_end(b, 5).unwrap();
        assert_eq!(&b[..e], "It's 3.5 km away.");
        let rest = &b[e..];
        let e2 = sentence_end(rest, 5).unwrap();
        assert_eq!(rest[..e2].trim(), "Take the e.g. tram!");
        assert!(sentence_end("Then walk", 5).is_none());
    }

    #[test]
    fn speakable_strips_markdown() {
        assert_eq!(speakable("**Bold** and `code`\n```\nx\n```\n- item"), "Bold and code item");
        assert_eq!(speakable("::figure[a]{b=1}\nHi"), "Hi");
    }
}
