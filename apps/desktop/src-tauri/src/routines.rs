//! Routines: a job that starts on its own at set times ("every Monday at 9, check my downloads").
//!
//! They live in `<app_data>/routines.json`, made and changed through the `routine` tool (so by
//! voice or chat). A check every 30 s starts the job of any routine that is due: on one of its
//! days, past its time, and not yet run today. A Mac that was asleep at 9:00 runs it when it wakes
//! (up to 12 hours late; after that it waits for the next day). It starts a background job like
//! any other, so it shows in the notch and can be stopped there.

use crate::AppState;
use chrono::{Datelike, NaiveDateTime, Timelike};
use pixie_llm::ToolDef;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// How late (minutes) a missed run still goes ahead.
const LATE_MINUTES: i64 = 12 * 60;
const MAX_ROUTINES: usize = 30;

static FILE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Routine {
    pub id: String,
    pub title: String,
    pub instructions: String,
    /// 1 = Monday … 7 = Sunday.
    pub days: Vec<u32>,
    pub hour: u32,
    pub minute: u32,
    pub enabled: bool,
    /// `YYYY-MM-DD` of the last start.
    #[serde(default)]
    pub last_run: Option<String>,
}

fn path(data: &Path) -> PathBuf {
    data.join("routines.json")
}

fn load(data: &Path) -> Vec<Routine> {
    crate::heal::load_safely::<Vec<Routine>>(&path(data), "routines").unwrap_or_default()
}

fn save(data: &Path, list: &[Routine]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    crate::heal::save_safely(&path(data), &text).map_err(|e| e.to_string())
}

/// "daily", "weekdays", "weekends" or names like ["mon", "thursday"] to 1..=7, sorted, no repeats.
pub fn parse_days(v: &Value) -> Result<Vec<u32>, String> {
    let words: Vec<String> = match v {
        Value::String(s) => s.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect(),
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(|s| s.to_lowercase())).collect(),
        _ => vec![],
    };
    let mut out: Vec<u32> = vec![];
    for w in &words {
        match w.as_str() {
            "and" | "on" | "every" | "each" | "the" => {}
            "daily" | "everyday" => out.extend(1..=7),
            "weekdays" | "weekday" => out.extend(1..=5),
            "weekends" | "weekend" => out.extend([6, 7]),
            other => {
                let d = match other.get(..3) {
                    Some("mon") => 1,
                    Some("tue") => 2,
                    Some("wed") => 3,
                    Some("thu") => 4,
                    Some("fri") => 5,
                    Some("sat") => 6,
                    Some("sun") => 7,
                    _ => return Err(format!("I don't know the day \"{other}\". Use names like monday, or daily, weekdays, weekends.")),
                };
                out.push(d);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    if out.is_empty() {
        return Err("Which days? Say daily, weekdays, or names like monday and thursday.".into());
    }
    Ok(out)
}

/// "09:00", "9:30", "17:05" (24 hours) or "9am", "5:15 pm".
pub fn parse_time(s: &str) -> Result<(u32, u32), String> {
    let t = s.trim().to_lowercase();
    let (body, pm, am) = match (t.strip_suffix("pm"), t.strip_suffix("am")) {
        (Some(b), _) => (b.trim().to_string(), true, false),
        (_, Some(b)) => (b.trim().to_string(), false, true),
        _ => (t.clone(), false, false),
    };
    let (h, m) = match body.split_once(':') {
        Some((h, m)) => (h.trim().parse::<u32>(), m.trim().parse::<u32>()),
        None => (body.trim().parse::<u32>(), Ok(0)),
    };
    let (mut h, m) = match (h, m) {
        (Ok(h), Ok(m)) => (h, m),
        _ => return Err(format!("I couldn't read the time \"{s}\". Use something like 09:00 or 5pm.")),
    };
    if (pm || am) && !(1..=12).contains(&h) {
        return Err(format!("\"{s}\" isn't a time of day."));
    }
    if pm && h < 12 {
        h += 12;
    }
    if am && h == 12 {
        h = 0;
    }
    if h > 23 || m > 59 {
        return Err(format!("\"{s}\" isn't a time of day."));
    }
    Ok((h, m))
}

/// Whether `r` should start at `now`.
pub fn due(r: &Routine, now: NaiveDateTime) -> bool {
    if !r.enabled || !r.days.contains(&now.weekday().number_from_monday()) {
        return false;
    }
    if r.last_run.as_deref() == Some(&now.format("%Y-%m-%d").to_string()) {
        return false;
    }
    let late = (now.hour() * 60 + now.minute()) as i64 - (r.hour * 60 + r.minute) as i64;
    (0..=LATE_MINUTES).contains(&late)
}

fn describe(r: &Routine) -> String {
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let days = if r.days.len() == 7 {
        "every day".to_string()
    } else if r.days == [1, 2, 3, 4, 5] {
        "weekdays".to_string()
    } else {
        r.days.iter().map(|d| names[(*d as usize - 1) % 7]).collect::<Vec<_>>().join(", ")
    };
    format!("{} (id {}): {days} at {:02}:{:02}{}", r.title, r.id, r.hour, r.minute, if r.enabled { "" } else { ", paused" })
}

// ---- the `routine` tool ----

pub fn tool() -> ToolDef {
    ToolDef {
        name: "routine".into(),
        description: "Jobs that start by themselves at set times. add title=<2-4 words> instructions=<complete brief, as for start_job> days=<daily | weekdays | weekends | [\"monday\",\"thursday\"]> time=<\"09:00\" or \"5pm\">: when they say \"every Tuesday at 5, check my inbox\". list. remove id=<id or title>. pause / resume id=<id or title>. Say back the days and time you set.".into(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["add", "list", "remove", "pause", "resume"] },
                "title": { "type": "string" },
                "instructions": { "type": "string" },
                "days": { "description": "daily, weekdays, weekends, or a list of day names" },
                "time": { "type": "string" },
                "id": { "type": "string" }
            },
            "required": ["action"]
        }),
    }
}

fn find<'a>(list: &'a mut [Routine], key: &str) -> Option<&'a mut Routine> {
    let k = key.trim().to_lowercase();
    if k.is_empty() {
        return None;
    }
    let exact = list.iter().position(|r| r.id == k || r.title.to_lowercase() == k);
    let idx = exact.or_else(|| list.iter().position(|r| r.title.to_lowercase().contains(&k)));
    idx.map(move |i| &mut list[i])
}

pub async fn call(app: &AppHandle, input: &Value) -> Result<String, String> {
    let data = app.state::<AppState>().data_dir.clone();
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let _g = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = load(&data);
    match s("action").as_str() {
        "list" => Ok(if list.is_empty() { "No routines yet.".into() } else { list.iter().map(describe).collect::<Vec<_>>().join("\n") }),
        "add" => {
            if list.len() >= MAX_ROUTINES {
                return Err("That's a lot of routines; remove one first.".into());
            }
            let (title, instructions) = (s("title"), s("instructions"));
            if instructions.is_empty() {
                return Err("What should it do each time? I need the instructions.".into());
            }
            let days = parse_days(input.get("days").unwrap_or(&Value::Null))?;
            let (hour, minute) = parse_time(&s("time"))?;
            let id = format!("r{}", chrono::Utc::now().timestamp_millis() % 1_000_000_000);
            let r = Routine { id, title: if title.is_empty() { "Routine".into() } else { title }, instructions, days, hour, minute, enabled: true, last_run: None };
            let said = describe(&r);
            list.push(r);
            save(&data, &list)?;
            Ok(format!("Set: {said}"))
        }
        act @ ("remove" | "pause" | "resume") => {
            let key = if s("id").is_empty() { s("title") } else { s("id") };
            if act == "remove" {
                let id = find(&mut list, &key).map(|r| r.id.clone()).ok_or("I couldn't find that routine.")?;
                list.retain(|r| r.id != id);
                save(&data, &list)?;
                return Ok("Removed.".into());
            }
            let r = find(&mut list, &key).ok_or("I couldn't find that routine.")?;
            r.enabled = act == "resume";
            let said = describe(r);
            save(&data, &list)?;
            Ok(said)
        }
        other => Err(format!("Unknown action \"{other}\".")),
    }
}

// ---- for Settings ----

pub fn list(data: &Path) -> Vec<Routine> {
    let _g = FILE.lock().unwrap_or_else(|e| e.into_inner());
    load(data)
}

pub fn set_enabled(data: &Path, id: &str, enabled: bool) -> Result<(), String> {
    let _g = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut l = load(data);
    l.iter_mut().find(|r| r.id == id).ok_or("No such routine.")?.enabled = enabled;
    save(data, &l)
}

pub fn remove(data: &Path, id: &str) -> Result<(), String> {
    let _g = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut l = load(data);
    l.retain(|r| r.id != id);
    save(data, &l)
}

// ---- the clock ----

/// Check every 30 s and start what is due. Waits a minute after launch so start-up isn't crowded.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        loop {
            tick(&app);
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

fn tick(app: &AppHandle) {
    let st = app.state::<AppState>();
    let data = st.data_dir.clone();
    let _g = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = load(&data);
    if list.is_empty() || st.provider().is_none() {
        return;
    }
    let now = chrono::Local::now().naive_local();
    let today = now.format("%Y-%m-%d").to_string();
    let mut changed = false;
    for r in list.iter_mut().filter(|r| due(r, now)) {
        match crate::jobs::start(app, &r.title, &r.instructions, "background") {
            Ok(id) => {
                log::info!("routine {} started job {id}", r.id);
                r.last_run = Some(today.clone());
                changed = true;
            }
            Err(e) => log::warn!("routine {} couldn't start: {e}", r.id),
        }
    }
    if changed {
        let _ = save(&data, &list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()
    }

    fn mon9() -> Routine {
        Routine { id: "r1".into(), title: "Inbox".into(), instructions: "check".into(), days: vec![1], hour: 9, minute: 0, enabled: true, last_run: None }
    }

    #[test]
    fn days_parse() {
        assert_eq!(parse_days(&json!("daily")).unwrap(), vec![1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(parse_days(&json!("weekdays")).unwrap(), vec![1, 2, 3, 4, 5]);
        assert_eq!(parse_days(&json!(["Thursday", "monday", "mon"])).unwrap(), vec![1, 4]);
        assert_eq!(parse_days(&json!("tuesday and thursday")).unwrap(), vec![2, 4]);
        assert!(parse_days(&json!("someday")).is_err());
        assert!(parse_days(&json!([])).is_err());
        assert_eq!(parse_days(&json!("every tuesday")).unwrap(), vec![2], "'every' must not mean daily");
    }

    #[test]
    fn times_parse() {
        assert_eq!(parse_time("09:00").unwrap(), (9, 0));
        assert_eq!(parse_time("9:30").unwrap(), (9, 30));
        assert_eq!(parse_time("5pm").unwrap(), (17, 0));
        assert_eq!(parse_time("5:15 PM").unwrap(), (17, 15));
        assert_eq!(parse_time("12am").unwrap(), (0, 0));
        assert_eq!(parse_time("12pm").unwrap(), (12, 0));
        assert!(parse_time("25:00").is_err());
        assert!(parse_time("13pm").is_err());
        assert!(parse_time("soon").is_err());
    }

    #[test]
    fn due_rules() {
        let r = mon9();
        // 2026-12-14 is a Monday.
        assert!(!due(&r, at(2026, 12, 14, 8, 59)), "too early");
        assert!(due(&r, at(2026, 12, 14, 9, 0)));
        assert!(due(&r, at(2026, 12, 14, 11, 30)), "woke late, same day");
        assert!(!due(&r, at(2026, 12, 14, 21, 1)), "more than 12 h late");
        assert!(!due(&r, at(2026, 12, 15, 9, 0)), "wrong day");
        let mut ran = r.clone();
        ran.last_run = Some("2026-12-14".into());
        assert!(!due(&ran, at(2026, 12, 14, 9, 5)), "already ran today");
        assert!(due(&ran, at(2026, 12, 21, 9, 0)), "next week");
        let mut off = r;
        off.enabled = false;
        assert!(!due(&off, at(2026, 12, 14, 9, 0)));
    }

    #[test]
    fn describes() {
        assert!(describe(&mon9()).contains("Mon at 09:00"));
    }
}
