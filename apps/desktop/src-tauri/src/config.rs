//! Settings (`<app_data>/settings.json`) and secrets from `.env` files.
//!
//! Keys are looked up in: the process environment → `<app_data>/.env` → the repo's `.env`
//! (dev builds) → keys typed into Settings. Keys never go into the repo or the bundle.

use pixie_llm::ProviderConfig;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Typed into Settings; stored locally.
    pub deepseek_key: String,
    pub anthropic_key: String,
    pub openai_key: String,
    /// Chosen models per provider id ("claude", "openai", "deepseek").
    pub models: std::collections::BTreeMap<String, ModelChoice>,
    /// Price per million tokens by model id (overrides the built-in table).
    pub prices: std::collections::BTreeMap<String, Price>,
    /// Settings → Coding.
    pub coding: pixie_tools::coders::Prefs,
    /// "", "deepseek" or "claude".
    pub provider: String,
    pub voice_id: String,
    pub speech_rate: f64,
    /// "kokoro", "caramel", or "apple" (system voice).
    pub voice_engine: String,
    pub kokoro_voice: i32,
    pub caramel_voice: String,
    pub voice_speed: f64,
    /// Natural voice level: "quiet", "normal" or "loud" (leveled to speech loudness in the voice server).
    pub voice_loudness: String,
    pub speak_answers: bool,
    /// How a typed question is answered: "spoken" (out loud, like a voice question) or "text".
    pub typed_answers: String,
    /// The dictate shortcut: "hold" to talk, or "toggle" (press to start, press again to stop).
    pub dictate_mode: String,
    /// Where the notch appears: "follow" (rests on the notch, opens on the screen you're using),
    /// "builtin", or a screen's name.
    pub notch_screen: String,
    /// Text answers to typed questions drop down in the notch to read (else only in Chat).
    pub show_typed_text: bool,
    pub share_screen: bool,
    pub master_volume: f32,
    /// Per-sound volume, mute and custom file (Settings → Sounds).
    pub sounds: BTreeMap<String, pixie_voice::SlotPref>,
    pub muted: bool,
    pub onboarded: bool,
    /// Show the buddy pointer next to the cursor (legacy switch; see `buddy_mode`).
    pub buddy: bool,
    /// Hold-to-talk and dictation chords, e.g. "ctrl+option", "fn+ctrl".
    pub shortcut_talk: String,
    pub shortcut_dictate: String,
    /// One backup model, "provider:model" (e.g. "claude:claude-haiku-5-5"); used when the main
    /// model fails before answering. Empty = none.
    pub fallback: String,
    /// "always" (rides with the cursor), "idle" (only while Pixie is listening, thinking,
    /// talking or doing something) or "off".
    pub buddy_mode: String,
    /// Let Pixie click/drag for you (otherwise it only points).
    pub can_click: bool,
    pub user_name: String,
    pub locale: String,
    /// Speech to text: "auto" (Pixie's own engine for dictation once it's downloaded, and for
    /// talking where the system has none), "pixie" (always, once downloaded) or "system".
    pub stt_engine: String,
    /// With Pixie's engine, dictated words go into the text field as they're spoken.
    pub dictate_live: bool,
    /// Settings → Apps: "calendar", "reminders", "contacts", "mail" switched on.
    pub apps: BTreeMap<String, bool>,
    /// Check GitHub for new versions and install them when Pixie is idle.
    pub auto_update: bool,
    /// Settings → Experimental: features that are switched on early ("excalidraw").
    pub experimental: BTreeMap<String, bool>,
    /// Long-term memory: "auto" (also learns from chats), "manual" (only "remember…"), "off".
    pub memory: String,
    /// When today's chat ends and a new one starts: hour of the day, 0–23 (0 = midnight).
    pub chat_reset_hour: u32,
    /// Personality: "pix" (default), "inos", "xtrem", "eon".
    pub persona: String,
    /// Xtrem may swear a little.
    pub spicy: bool,
    /// How readily Pixie draws on the canvas: "asked", "helps", "often".
    pub canvas_use: String,
    /// The user's own Google OAuth client ("Desktop app") for Gmail + Google Calendar.
    pub google_client_id: String,
    pub google_client_secret: String,
    /// Keys for the ready-made providers (OpenRouter, NVIDIA, Qwen…), by provider id.
    pub extra_keys: BTreeMap<String, String>,
    /// The address for the "Other (OpenAI-compatible)" provider.
    pub custom_url: String,
    /// Keep read-only copies of the chat, memory and jobs in `~/.pixie` for coding agents.
    pub share_context: bool,
    /// Agents added by hand that speak ACP (Settings → Models → Coding agents).
    pub acp_agents: Vec<crate::acp::AcpAgent>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ModelChoice {
    /// Voice turns (fast).
    pub fast: String,
    /// Background jobs (deep).
    pub deep: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Price {
    /// USD per million input tokens.
    pub input: f64,
    /// USD per million output tokens.
    pub output: f64,
    /// USD per million input tokens read from the prompt cache (unset: a tenth of input).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<f64>,
    /// USD per million input tokens written to the cache (unset: 1.25× input on Claude, else input).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<f64>,
}

impl Price {
    pub fn read_rate(&self) -> f64 {
        self.cache_read.unwrap_or(self.input * 0.1)
    }
    pub fn write_rate(&self, model: &str) -> f64 {
        self.cache_write.unwrap_or(if model.starts_with("claude") { self.input * 1.25 } else { self.input })
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            deepseek_key: String::new(),
            anthropic_key: String::new(),
            openai_key: String::new(),
            models: Default::default(),
            prices: Default::default(),
            coding: Default::default(),
            provider: String::new(),
            voice_id: String::new(),
            speech_rate: 0.52,
            voice_engine: "kokoro".into(),
            kokoro_voice: 3,
            caramel_voice: crate::caramel::FEMALE.into(),
            voice_speed: 1.0,
            voice_loudness: "normal".into(),
            speak_answers: true,
            typed_answers: "spoken".into(),
            dictate_mode: "hold".into(),
            notch_screen: "follow".into(),
            show_typed_text: true,
            share_screen: true,
            master_volume: 1.0,
            sounds: BTreeMap::new(),
            muted: false,
            onboarded: false,
            buddy: true,
            buddy_mode: "always".into(),
            fallback: String::new(),
            shortcut_talk: "ctrl+option".into(),
            shortcut_dictate: "fn+ctrl".into(),
            can_click: true,
            user_name: String::new(),
            locale: String::new(),
            stt_engine: "auto".into(),
            dictate_live: true,
            apps: BTreeMap::new(),
            auto_update: true,
            experimental: BTreeMap::new(),
            memory: "auto".into(),
            chat_reset_hour: 0,
            persona: "pix".into(),
            spicy: false,
            canvas_use: "helps".into(),
            google_client_id: String::new(),
            google_client_secret: String::new(),
            extra_keys: Default::default(),
            custom_url: String::new(),
            share_context: true,
            acp_agents: Vec::new(),
        }
    }
}

impl Settings {
    /// Is an experimental feature switched on?
    pub fn experiment(&self, flag: &str) -> bool {
        self.experimental.get(flag).copied().unwrap_or(false)
    }

    /// A damaged file falls back to its last-good copy (and they're told).
    pub fn load(dir: &Path) -> Self {
        crate::heal::load_safely(&dir.join("settings.json"), "settings").unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = crate::heal::save_safely(&dir.join("settings.json"), &s);
        }
    }
}

/// Minimal `.env` parser: `KEY=value`, optional quotes, `#` comments, `export ` prefix.
pub fn parse_dotenv(src: &str) -> HashMap<String, String> {
    src.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let l = l.strip_prefix("export ").unwrap_or(l);
            let (k, v) = l.split_once('=')?;
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| v.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(v);
            Some((k.trim().to_string(), v.to_string()))
        })
        .collect()
}

fn env_files(app_data: &Path) -> Vec<PathBuf> {
    #[allow(unused_mut)]
    let mut files = vec![app_data.join(".env")];
    // The repo's `.env` is for `npm run dev` only. A release build would otherwise look in the
    // build machine's path, which is baked into the binary.
    #[cfg(debug_assertions)]
    {
        let repo = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
        files.push(repo.join(".env"));
        files.push(repo.join(".env.local"));
    }
    files
}

/// All variables, earlier sources winning.
pub fn vars(app_data: &Path, settings: &Settings) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    for f in env_files(app_data).iter().rev() {
        if let Ok(src) = std::fs::read_to_string(f) {
            out.extend(parse_dotenv(&src));
        }
    }
    out.extend(std::env::vars());
    // Settings typed by the user win over files.
    for (key, val) in [
        ("DEEPSEEK", &settings.deepseek_key),
        ("ANTHROPIC_API_KEY", &settings.anthropic_key),
        ("OPENAI_API_KEY", &settings.openai_key),
        ("PIXIE_PROVIDER", &settings.provider),
    ] {
        if !val.trim().is_empty() {
            out.insert(key.into(), val.trim().to_string());
        }
    }
    for (provider, choice) in &settings.models {
        let prefix = match provider.as_str() {
            "claude" => "ANTHROPIC",
            "openai" => "OPENAI",
            "deepseek" => "DEEPSEEK",
            _ => continue,
        };
        if !choice.fast.trim().is_empty() {
            out.insert(format!("{prefix}_FAST_MODEL"), choice.fast.trim().into());
        }
        if !choice.deep.trim().is_empty() {
            out.insert(format!("{prefix}_DEEP_MODEL"), choice.deep.trim().into());
        }
    }
    out
}

/// The API key for one provider, wherever it came from.
pub fn key_for(app_data: &Path, settings: &Settings, provider: &str) -> Option<String> {
    let v = vars(app_data, settings);
    let get = |k: &str| v.get(k).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    match provider {
        "claude" => get("ANTHROPIC_API_KEY"),
        "openai" => get("OPENAI_API_KEY"),
        "deepseek" => get("DEEPSEEK").or_else(|| get("DEEPSEEK_API_KEY")),
        other => {
            let p = pixie_llm::presets::find(other)?;
            let typed = settings.extra_keys.get(other).map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
            // A local server needs no key; the OpenAI dialect still wants something in the header.
            typed.or_else(|| get(&format!("{}_API_KEY", other.to_uppercase()))).or_else(|| p.local.then(|| "local".to_string()))
        }
    }
}

/// A ready-made provider's address: the preset's own, or what was typed for "custom" (or
/// `<ID>_BASE_URL` in the environment).
pub fn preset_url(app_data: &Path, settings: &Settings, id: &str) -> Option<String> {
    let p = pixie_llm::presets::find(id)?;
    let v = vars(app_data, settings);
    let typed = v.get(&format!("{}_BASE_URL", id.to_uppercase())).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let url = if id == "custom" { Some(settings.custom_url.trim().to_string()).filter(|s| !s.is_empty()).or(typed) } else { typed.or(Some(p.base_url.to_string())) };
    url.filter(|u| u.starts_with("http://") || u.starts_with("https://"))
}

/// The config for a ready-made provider with `fast`/`deep` models; None without a key (local
/// servers excepted), an address, or a model.
fn preset_config(app_data: &Path, settings: &Settings, id: &str, fast: &str, deep: &str) -> Option<ProviderConfig> {
    let key = key_for(app_data, settings, id)?;
    let url = preset_url(app_data, settings, id)?;
    let (fast, deep) = (fast.trim(), deep.trim());
    let (fast, deep) = match (fast.is_empty(), deep.is_empty()) {
        (true, true) => return None,
        (false, true) => (fast, fast),
        (true, false) => (deep, deep),
        _ => (fast, deep),
    };
    Some(ProviderConfig::preset(id, &url, key, fast, deep))
}

/// Apply sound settings (master volume, mute, per-sound choices) to the bus.
pub fn apply_audio<O: pixie_voice::AudioOutput>(bus: &mut pixie_voice::AudioBus<O>, s: &Settings) {
    let mut g = bus.gains();
    g.master = s.master_volume.clamp(0.0, 1.5);
    bus.set_gains(g);
    bus.set_prefs(s.sounds.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    bus.set_muted(s.muted);
}

pub fn provider_config(app_data: &Path, settings: &Settings) -> Option<ProviderConfig> {
    if pixie_llm::presets::find(&settings.provider).is_some() {
        let m = settings.models.get(&settings.provider).cloned().unwrap_or_default();
        return preset_config(app_data, settings, &settings.provider, &m.fast, &m.deep);
    }
    ProviderConfig::from_vars(&vars(app_data, settings))
}

/// For each provider, the voice ("fast") and agent ("deep") models it would use right now.
pub fn effective_models(app_data: &Path, settings: &Settings) -> BTreeMap<String, ModelChoice> {
    let mut presets: BTreeMap<String, ModelChoice> = BTreeMap::new();
    for p in pixie_llm::presets::PRESETS {
        let m = settings.models.get(p.id).cloned().unwrap_or_default();
        if let Some(c) = preset_config(app_data, settings, p.id, &m.fast, &m.deep) {
            presets.insert(p.id.to_string(), ModelChoice { fast: c.fast_model, deep: c.deep_model });
        }
    }
    let base = vars(app_data, settings);
    let mut built: BTreeMap<String, ModelChoice> = [("claude", "ANTHROPIC_API_KEY"), ("openai", "OPENAI_API_KEY"), ("deepseek", "DEEPSEEK")]
        .into_iter()
        .filter_map(|(p, key)| {
            let mut v = base.clone();
            v.insert("PIXIE_PROVIDER".into(), p.into());
            v.entry(key.into()).or_insert_with(|| "x".into());
            let c = ProviderConfig::from_vars(&v)?;
            Some((p.to_string(), ModelChoice { fast: c.fast_model, deep: c.deep_model }))
        })
        .collect();
    built.extend(presets);
    built
}

/// The backup model's config, when one is set and has a key.
pub fn fallback_config(app_data: &Path, settings: &Settings) -> Option<ProviderConfig> {
    let (provider, model) = settings.fallback.split_once(':')?;
    if pixie_llm::presets::find(provider).is_some() {
        return preset_config(app_data, settings, provider, model, model);
    }
    let mut v = vars(app_data, settings);
    v.insert("PIXIE_PROVIDER".into(), provider.to_string());
    let prefix = match provider {
        "claude" => "ANTHROPIC",
        "openai" => "OPENAI",
        "deepseek" => "DEEPSEEK",
        _ => return None,
    };
    for k in ["MODEL", "FAST_MODEL", "DEEP_MODEL"] {
        v.insert(format!("{prefix}_{k}"), model.to_string());
    }
    let c = ProviderConfig::from_vars(&v)?;
    (c.id() == provider).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotenv() {
        let m = parse_dotenv("# c\nDEEPSEEK=sk-1\nexport A=\"b c\"\nB='x'\n\nbad line\n");
        assert_eq!(m["DEEPSEEK"], "sk-1");
        assert_eq!(m["A"], "b c");
        assert_eq!(m["B"], "x");
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn ready_made_providers() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Settings { provider: "openrouter".into(), ..Settings::default() };
        // No key, no model: nothing.
        assert!(provider_config(dir.path(), &s).is_none());
        // A key but no model yet: still nothing (the screen asks them to pick one).
        s.extra_keys.insert("openrouter".into(), "sk-or-1".into());
        assert!(provider_config(dir.path(), &s).is_none());
        // With a model for talk only, agents use it too.
        s.models.insert("openrouter".into(), ModelChoice { fast: "qwen/qwen3".into(), deep: String::new() });
        let c = provider_config(dir.path(), &s).unwrap();
        assert_eq!((c.id(), c.base_url.as_str(), c.deep_model.as_str()), ("openrouter", "https://openrouter.ai/api/v1", "qwen/qwen3"));
        // A local server needs no key.
        s.provider = "ollama".into();
        s.models.insert("ollama".into(), ModelChoice { fast: "llama3".into(), deep: "llama3".into() });
        assert_eq!(provider_config(dir.path(), &s).unwrap().base_url, "http://localhost:11434/v1");
        // "Other" needs an address that is a web address.
        s.provider = "custom".into();
        s.extra_keys.insert("custom".into(), "k".into());
        s.models.insert("custom".into(), ModelChoice { fast: "m".into(), deep: "m".into() });
        assert!(provider_config(dir.path(), &s).is_none());
        s.custom_url = "https://llm.example.com/v1/".into();
        assert_eq!(provider_config(dir.path(), &s).unwrap().base_url, "https://llm.example.com/v1");
        s.custom_url = "javascript:alert(1)".into();
        assert!(provider_config(dir.path(), &s).is_none());
        // Built-in providers are untouched.
        s.provider = String::new();
        s.deepseek_key = "sk-1".into();
        assert_eq!(provider_config(dir.path(), &s).unwrap().id(), "deepseek");
    }
}
