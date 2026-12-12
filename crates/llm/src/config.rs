//! Which provider to use, from environment / settings.
//!
//! Order: explicit `PIXIE_PROVIDER` → Claude when `ANTHROPIC_API_KEY` is set (the default
//! provider) → DeepSeek when `DEEPSEEK` / `DEEPSEEK_API_KEY` is set.

use crate::{AnthropicProvider, Effort, Provider};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Claude,
    #[serde(rename = "openai")]
    OpenAi,
    DeepSeek,
}

impl ProviderKind {
    /// Can this model see screenshots? Checked 2026-11-09: Claude and OpenAI's current models
    /// do; on DeepSeek the Flash models do (tested with an image) and V4-Pro and the older chat /
    /// reasoner models are text-only.
    pub fn sees_images(self, model: &str) -> bool {
        let m = model.to_ascii_lowercase();
        match self {
            ProviderKind::DeepSeek => !(m.contains("v4-pro") || m.contains("deepseek-chat") || m.contains("reasoner")),
            ProviderKind::OpenAi => !(m.starts_with("gpt-3.5") || m.starts_with("o1-mini")),
            ProviderKind::Claude => true,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ProviderKind::Claude => "claude",
            ProviderKind::OpenAi => "openai",
            ProviderKind::DeepSeek => "deepseek",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub kind: ProviderKind,
    /// A ready-made provider's id ("openrouter", "nvidia", …); empty for Claude, OpenAI and DeepSeek.
    #[serde(default)]
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    /// Model for voice turns (fast) and jobs (deep).
    pub fast_model: String,
    pub deep_model: String,
}

impl ProviderConfig {
    /// The provider's id: "claude", "openai", "deepseek", or a ready-made provider's id.
    pub fn id(&self) -> &str {
        if self.name.is_empty() { self.kind.id() } else { &self.name }
    }

    /// A ready-made provider (see [`crate::presets`]): OpenAI's dialect at its own address.
    pub fn preset(id: &str, base_url: &str, api_key: String, fast: &str, deep: &str) -> Self {
        Self { kind: ProviderKind::OpenAi, name: id.into(), base_url: base_url.trim_end_matches('/').into(), api_key, fast_model: fast.into(), deep_model: deep.into() }
    }

    pub fn claude(api_key: String) -> Self {
        Self {
            kind: ProviderKind::Claude,
            name: String::new(),
            base_url: "https://api.anthropic.com".into(),
            api_key,
            fast_model: "claude-opus-5-5".into(),
            deep_model: "claude-opus-5-5".into(),
        }
    }

    pub fn openai(api_key: String) -> Self {
        Self {
            kind: ProviderKind::OpenAi,
            name: String::new(),
            base_url: "https://api.openai.com/v1".into(),
            api_key,
            // Defaults; pick exact models in Settings → Models.
            fast_model: "gpt-5-mini".into(),
            deep_model: "gpt-5".into(),
        }
    }

    pub fn deepseek(api_key: String) -> Self {
        Self {
            kind: ProviderKind::DeepSeek,
            name: String::new(),
            base_url: "https://api.deepseek.com/anthropic".into(),
            api_key,
            fast_model: "deepseek-flash".into(),
            deep_model: "deepseek-flash".into(),
        }
    }

    /// Resolve from a key/value map (process env merged with `.env` files and settings).
    pub fn from_vars(vars: &HashMap<String, String>) -> Option<Self> {
        let get = |k: &str| vars.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let deepseek = get("DEEPSEEK").or_else(|| get("DEEPSEEK_API_KEY"));
        let claude = get("ANTHROPIC_API_KEY");
        let openai = get("OPENAI_API_KEY");
        let wanted = get("PIXIE_PROVIDER").map(|s| s.to_lowercase());
        let mut cfg = match (wanted.as_deref(), claude, openai, deepseek) {
            (Some("deepseek"), _, _, Some(k)) => Self::deepseek(k),
            (Some("openai"), _, Some(k), _) => Self::openai(k),
            (Some("claude" | "anthropic"), Some(k), _, _) => Self::claude(k),
            (_, Some(k), _, _) => Self::claude(k),
            (_, None, Some(k), _) => Self::openai(k),
            (_, None, None, Some(k)) => Self::deepseek(k),
            _ => return None,
        };
        let prefix = match cfg.kind {
            ProviderKind::Claude => "ANTHROPIC",
            ProviderKind::OpenAi => "OPENAI",
            ProviderKind::DeepSeek => "DEEPSEEK",
        };
        if let Some(m) = get(&format!("{prefix}_MODEL")) {
            cfg.fast_model = m.clone();
            cfg.deep_model = m;
        }
        if let Some(m) = get(&format!("{prefix}_FAST_MODEL")) {
            cfg.fast_model = m;
        }
        if let Some(m) = get(&format!("{prefix}_DEEP_MODEL")) {
            cfg.deep_model = m;
        }
        if let Some(u) = get(&format!("{prefix}_BASE_URL")) {
            cfg.base_url = u;
        }
        Some(cfg)
    }

    pub fn model_for(&self, effort: Effort) -> &str {
        match effort {
            Effort::Fast => &self.fast_model,
            _ => &self.deep_model,
        }
    }

    pub fn build(self) -> Arc<dyn Provider> {
        match self.kind {
            ProviderKind::OpenAi => Arc::new(crate::OpenAiProvider::new(self)),
            _ => Arc::new(AnthropicProvider::new(self)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn deepseek_from_all_caps_var() {
        let c = ProviderConfig::from_vars(&vars(&[("DEEPSEEK", "sk-1")])).unwrap();
        assert_eq!(c.kind, ProviderKind::DeepSeek);
        assert_eq!(c.api_key, "sk-1");
        assert!(c.base_url.ends_with("/anthropic"));
    }

    #[test]
    fn claude_is_default_when_both_present() {
        let c = ProviderConfig::from_vars(&vars(&[("DEEPSEEK", "a"), ("ANTHROPIC_API_KEY", "b")])).unwrap();
        assert_eq!(c.kind, ProviderKind::Claude);
        let c = ProviderConfig::from_vars(&vars(&[
            ("DEEPSEEK", "a"),
            ("ANTHROPIC_API_KEY", "b"),
            ("PIXIE_PROVIDER", "deepseek"),
        ]))
        .unwrap();
        assert_eq!(c.kind, ProviderKind::DeepSeek);
    }

    #[test]
    fn openai_key_and_choice() {
        let c = ProviderConfig::from_vars(&vars(&[("OPENAI_API_KEY", "o"), ("OPENAI_FAST_MODEL", "gpt-x")])).unwrap();
        assert_eq!(c.kind, ProviderKind::OpenAi);
        assert_eq!(c.fast_model, "gpt-x");
        let c = ProviderConfig::from_vars(&vars(&[("OPENAI_API_KEY", "o"), ("DEEPSEEK", "d"), ("PIXIE_PROVIDER", "deepseek")])).unwrap();
        assert_eq!(c.kind, ProviderKind::DeepSeek);
    }

    #[test]
    fn none_without_keys_and_model_override() {
        assert!(ProviderConfig::from_vars(&vars(&[("DEEPSEEK", "  ")])).is_none());
        let c = ProviderConfig::from_vars(&vars(&[("DEEPSEEK", "k"), ("DEEPSEEK_DEEP_MODEL", "deepseek-v4-pro")])).unwrap();
        assert_eq!(c.model_for(Effort::Fast), "deepseek-flash");
        assert_eq!(c.model_for(Effort::Deep), "deepseek-v4-pro");
    }
}
