//! Ready-made OpenAI-compatible providers: pick one, paste a key, choose a model.
//!
//! Every entry speaks the OpenAI Chat Completions dialect at `base_url` and lists its models at
//! `<base_url>/models`, so one client covers them all. Model names change often, so none are
//! baked in: Settings → Models loads each provider's live list. Local servers need no key.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    /// One line for the screen.
    pub hint: &'static str,
    pub base_url: &'static str,
    /// Where the user gets a key (shown as text, not opened by the app).
    pub keys: &'static str,
    /// A server on this computer: no key needed.
    pub local: bool,
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "openrouter", name: "OpenRouter", hint: "One key for hundreds of models from every maker.", base_url: "https://openrouter.ai/api/v1", keys: "openrouter.ai/keys", local: false },
    Preset { id: "nvidia", name: "NVIDIA", hint: "NVIDIA's hosted models (build.nvidia.com).", base_url: "https://integrate.api.nvidia.com/v1", keys: "build.nvidia.com", local: false },
    Preset { id: "qwen", name: "Qwen", hint: "Alibaba's Qwen models through DashScope (international).", base_url: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", keys: "modelstudio.console.alibabacloud.com", local: false },
    Preset { id: "gemini", name: "Gemini", hint: "Google's Gemini models.", base_url: "https://generativelanguage.googleapis.com/v1beta/openai", keys: "aistudio.google.com/apikey", local: false },
    Preset { id: "xai", name: "xAI", hint: "Grok models.", base_url: "https://api.x.ai/v1", keys: "console.x.ai", local: false },
    Preset { id: "mistral", name: "Mistral", hint: "Mistral's own models.", base_url: "https://api.mistral.ai/v1", keys: "console.mistral.ai", local: false },
    Preset { id: "groq", name: "Groq", hint: "Very fast open models.", base_url: "https://api.groq.com/openai/v1", keys: "console.groq.com/keys", local: false },
    Preset { id: "together", name: "Together AI", hint: "Open models, many sizes.", base_url: "https://api.together.xyz/v1", keys: "api.together.ai/settings/api-keys", local: false },
    Preset { id: "fireworks", name: "Fireworks", hint: "Fast hosted open models.", base_url: "https://api.fireworks.ai/inference/v1", keys: "fireworks.ai/account/api-keys", local: false },
    Preset { id: "cerebras", name: "Cerebras", hint: "Very fast open models.", base_url: "https://api.cerebras.ai/v1", keys: "cloud.cerebras.ai", local: false },
    Preset { id: "moonshot", name: "Moonshot (Kimi)", hint: "Kimi models.", base_url: "https://api.moonshot.ai/v1", keys: "platform.moonshot.ai", local: false },
    Preset { id: "zai", name: "Z.ai (GLM)", hint: "GLM models.", base_url: "https://api.z.ai/api/paas/v4", keys: "z.ai/manage-apikey", local: false },
    Preset { id: "ollama", name: "Ollama", hint: "Models running on this computer.", base_url: "http://localhost:11434/v1", keys: "ollama.com (no key needed)", local: true },
    Preset { id: "lmstudio", name: "LM Studio", hint: "Models running on this computer.", base_url: "http://localhost:1234/v1", keys: "lmstudio.ai (no key needed)", local: true },
    Preset { id: "custom", name: "Other (OpenAI-compatible)", hint: "Any server that speaks the OpenAI API: type its address.", base_url: "", keys: "your provider", local: false },
];

pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_not_builtin() {
        let mut seen = std::collections::HashSet::new();
        for p in PRESETS {
            assert!(seen.insert(p.id), "duplicate {}", p.id);
            assert!(!["claude", "openai", "deepseek", "opencode"].contains(&p.id));
            assert!(p.local || p.id == "custom" || p.base_url.starts_with("https://"), "{} should be https", p.id);
            assert!(!p.base_url.ends_with('/'), "{}: no trailing slash", p.id);
        }
        assert_eq!(find("nvidia").unwrap().name, "NVIDIA");
        assert!(find("nope").is_none());
    }
}
