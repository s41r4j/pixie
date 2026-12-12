//! Claude Code and Codex CLI as Pixie's model, for people with one of them and no API key.
//!
//! Each turn starts the agent's own command-line program in a quiet folder of its own, tells it to
//! use only Pixie's tools (served over the small local MCP endpoint opencode already uses, with a
//! token that exists for this one turn), and reads its answer as it streams:
//!
//! - **Claude Code**: `claude -p --output-format stream-json`, built-in tools off, Pixie's tools on.
//!   Words stream as they're written, so speech starts on the first sentence.
//! - **Codex CLI**: `codex exec --json`, a read-only sandbox, Pixie's tools added through its
//!   config. Codex reports each message when it's complete, so speech starts a little later.
//!
//! The turn's tools run through `pixie_tools::execute` with the turn's own `ToolCtx`, as with an
//! API model. Slower to start than an API (the program has to launch), and the screenshot reaches
//! the model through the `look` tool instead of being attached.

use crate::opencode::{self, shared, Turn};
use crate::AppState;
use pixie_core::sync::LockOk;
use pixie_llm::{Content, Effort, LlmError, Message, OnEvent, Provider, Request, Response, StopReason, StreamEvent, ToolDef};
use pixie_tools::{AgentEvent, AgentOptions, AgentOutcome, ToolCtx};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Claude,
    Codex,
}

impl Kind {
    /// The provider id in Settings.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Claude => "harness-claude",
            Kind::Codex => "harness-codex",
        }
    }
    fn program(self) -> &'static str {
        match self {
            Kind::Claude => "claude",
            Kind::Codex => "codex",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Claude => "Claude Code",
            Kind::Codex => "Codex CLI",
        }
    }
}

pub fn kind_of(provider: &str) -> Option<Kind> {
    match provider {
        "harness-claude" => Some(Kind::Claude),
        "harness-codex" => Some(Kind::Codex),
        _ => None,
    }
}

/// Where the program is installed, if it is.
pub fn binary(kind: Kind) -> Option<PathBuf> {
    pixie_tools::coders::detect().into_iter().find(|c| c.name == kind.program()).map(|c| c.path)
}

/// The harness chosen as the model in Settings, when it's installed.
pub fn selected(app: &AppHandle) -> Option<Kind> {
    let st = app.state::<AppState>();
    let p = st.settings.lock().map(|s| s.provider.clone()).unwrap_or_default();
    kind_of(&p).filter(|k| binary(*k).is_some())
}

/// The model chosen for this effort ("" = the program's own default).
fn model_for(app: &AppHandle, kind: Kind, effort: Effort) -> String {
    let st = app.state::<AppState>();
    let m = st.settings.lock().map(|s| s.models.get(kind.id()).cloned().unwrap_or_default()).unwrap_or_default();
    let (fast, deep) = (m.fast.trim().to_string(), m.deep.trim().to_string());
    match effort {
        Effort::Fast => if fast.is_empty() { deep } else { fast },
        _ => if deep.is_empty() { fast } else { deep },
    }
}

/// Claude Code's MCP config for one turn. It goes in a file only the user can read, not on the
/// command line (where any program on the computer could see the token in the process list).
pub fn claude_mcp_config(port: u16, token: &str) -> String {
    json!({ "mcpServers": { "pixie": { "type": "http", "url": format!("http://127.0.0.1:{port}/mcp"), "headers": { "Authorization": format!("Bearer {token}") } } } }).to_string()
}

/// The arguments that start one turn (before the prompt, which goes in on stdin). `claude_cfg` is
/// the file holding [`claude_mcp_config`].
pub fn args(kind: Kind, system: &str, model: &str, effort: Effort, mcp: Option<u16>, claude_cfg: Option<&std::path::Path>, dir: &std::path::Path) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    let mut push = |s: &str| a.push(s.to_string());
    match kind {
        Kind::Claude => {
            for s in ["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--no-session-persistence", "--tools", "", "--system-prompt"] {
                push(s);
            }
            push(system);
            if let Some(file) = claude_cfg.filter(|_| mcp.is_some()) {
                push("--strict-mcp-config");
                push("--mcp-config");
                push(&file.display().to_string());
                push("--allowedTools");
                push("mcp__pixie");
            }
            if !model.is_empty() {
                push("--model");
                push(model);
            }
            if effort == Effort::Fast {
                push("--effort");
                push("low");
            }
        }
        Kind::Codex => {
            for s in ["exec", "--json", "--skip-git-repo-check", "--ephemeral", "-s", "read-only", "-c", "approval_policy=\"never\""] {
                push(s);
            }
            if let Some(port) = mcp {
                push("-c");
                push(&format!("mcp_servers.pixie.url=\"http://127.0.0.1:{port}/mcp\""));
                push("-c");
                push("mcp_servers.pixie.bearer_token_env_var=\"PIXIE_TURN_TOKEN\"");
                // Without this a tool call fails ("requires approval, but approval policy is never").
                // Only Pixie's own tools; its built-in shell stays behind the read-only sandbox.
                push("-c");
                push("mcp_servers.pixie.default_tools_approval_mode=\"approve\"");
            }
            if !model.is_empty() {
                push("-m");
                push(model);
            }
            push("-C");
            push(&dir.display().to_string());
            push("-");
        }
    }
    a
}

/// What a stream line from the program means for this turn.
#[derive(Debug, PartialEq)]
pub enum Line {
    /// More of the answer.
    Delta(String),
    /// A whole message (Codex).
    Message(String),
    /// One model call ended.
    Step,
    /// Finished: the tokens it used (input, output, cache read, cache write).
    Done { tokens: [u64; 4], error: Option<String>, hit_limit: bool },
    Ignore,
}

pub fn parse_line(kind: Kind, line: &str) -> Line {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return Line::Ignore };
    match kind {
        Kind::Claude => match v["type"].as_str().unwrap_or("") {
            "stream_event" => match v["event"]["type"].as_str().unwrap_or("") {
                "content_block_delta" if v["event"]["delta"]["type"] == "text_delta" => Line::Delta(v["event"]["delta"]["text"].as_str().unwrap_or("").to_string()),
                "message_stop" => Line::Step,
                _ => Line::Ignore,
            },
            "result" => {
                let u = &v["usage"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                let error = v["is_error"].as_bool().unwrap_or(false).then(|| v["result"].as_str().unwrap_or("Claude Code stopped with an error").to_string());
                Line::Done { tokens: [n("input_tokens"), n("output_tokens"), n("cache_read_input_tokens"), n("cache_creation_input_tokens")], error, hit_limit: v["subtype"] == "error_max_turns" }
            }
            _ => Line::Ignore,
        },
        Kind::Codex => match v["type"].as_str().unwrap_or("") {
            // Codex narrates ("I'll run the tool") before it works; only the final answer is spoken.
            "item.completed" if v["item"]["type"] == "agent_message" && v["item"]["phase"] != "commentary" => Line::Message(v["item"]["text"].as_str().unwrap_or("").to_string()),
            "turn.completed" => {
                let u = &v["usage"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                let cached = n("cached_input_tokens");
                Line::Done { tokens: [n("input_tokens").saturating_sub(cached), n("output_tokens"), cached, 0], error: None, hit_limit: false }
            }
            "turn.failed" => Line::Done { tokens: [0; 4], error: Some(v["error"]["message"].as_str().unwrap_or("Codex stopped with an error").to_string()), hit_limit: false },
            _ => Line::Ignore,
        },
    }
}

/// A person-sized version of what the program said when it failed.
pub fn explain(kind: Kind, msg: &str) -> String {
    let m = msg.to_lowercase();
    if m.contains("usage limit") || m.contains("rate limit") || m.contains("hit your limit") {
        format!("{} says you've used up your plan for now ({}). Try again later, or switch model in Settings → Models.", kind.label(), msg.trim().chars().take(140).collect::<String>())
    } else if m.contains("not logged in") || m.contains("login") || m.contains("authenticate") || m.contains("unauthorized") {
        format!("{} isn't signed in. Open it in a terminal and sign in, then try again.", kind.label())
    } else {
        msg.trim().chars().take(300).collect()
    }
}

fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
        f.write_all(text.as_bytes())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, text)
    }
}

fn path_with_tools() -> std::ffi::OsString {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    if cfg!(target_os = "macos") {
        dirs.extend([PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")]);
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

/// Start the program, feed it the prompt, and read its stream until it's done.
#[allow(clippy::too_many_arguments)]
async fn drive(
    app: &AppHandle,
    kind: Kind,
    system: &str,
    prompt: &str,
    effort: Effort,
    mcp: Option<(u16, String)>,
    cancel: &pixie_tools::CancellationToken,
    rx: Option<&mut tokio::sync::mpsc::UnboundedReceiver<AgentEvent>>,
    on_event: &mut (dyn FnMut(AgentEvent) + Send),
) -> Result<(String, usize, bool), LlmError> {
    let api = |e: String| LlmError::Api { status: 500, message: e };
    let bin = binary(kind).ok_or_else(|| api(format!("{} isn't installed on this computer.", kind.label())))?;
    let dir = app.state::<AppState>().data_dir.join("harness");
    std::fs::create_dir_all(&dir).map_err(|e| api(e.to_string()))?;
    let model = model_for(app, kind, effort);
    let mut cmd = tokio::process::Command::new(bin);
    // Claude Code reads the turn's token from a private file that is removed when the turn ends.
    let cfg_file = match (kind, &mcp) {
        (Kind::Claude, Some((port, token))) => {
            let f = dir.join(format!("mcp-{}.json", opencode::random_hex(6)));
            write_private(&f, &claude_mcp_config(*port, token)).map_err(|e| api(e.to_string()))?;
            Some(f)
        }
        _ => None,
    };
    cmd.args(args(kind, system, &model, effort, mcp.as_ref().map(|(p, _)| *p), cfg_file.as_deref(), &dir));
    cmd.current_dir(&dir).env("PATH", path_with_tools()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    if let Some((_, token)) = &mcp {
        cmd.env("PIXIE_TURN_TOKEN", token);
    }
    let spawned = cmd.spawn();
    log::info!("{}: started for this turn", kind.label());
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            if let Some(f) = &cfg_file {
                let _ = std::fs::remove_file(f);
            }
            return Err(api(format!("couldn't start {}: {e}", kind.label())));
        }
    };
    // Codex has no system-prompt option: the instructions lead the prompt.
    let full = if kind == Kind::Codex { format!("{system}\n\n---\n\n{prompt}") } else { prompt.to_string() };
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(full.as_bytes()).await.map_err(|e| api(e.to_string()))?;
        drop(stdin);
    }
    let mut out = BufReader::new(child.stdout.take().ok_or_else(|| api("no output from the agent".into()))?).lines();
    let mut err = child.stderr.take().ok_or_else(|| api("no output from the agent".into()))?;
    let stderr_task = tauri::async_runtime::spawn(async move {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s).await;
        s
    });
    let mut texts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut steps = 0usize;
    let mut done: Option<([u64; 4], Option<String>, bool)> = None;
    let deadline = tokio::time::Instant::now() + if effort == Effort::Fast { Duration::from_secs(180) } else { Duration::from_secs(3600) };
    let mut rx = rx;
    let outcome: Result<(), LlmError> = loop {
        let ev = async {
            match rx.as_mut() {
                Some(r) => r.recv().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = cancel.cancelled() => { log::info!("{}: the turn was stopped", kind.label()); let _ = child.kill().await; break Err(LlmError::Cancelled); }
            _ = tokio::time::sleep_until(deadline) => { let _ = child.kill().await; break Err(api(format!("{} took too long to answer", kind.label()))); }
            Some(e) = ev => on_event(e),
            line = out.next_line() => {
                let Ok(Some(line)) = line else { break Ok(()) };
                match parse_line(kind, &line) {
                    Line::Delta(d) => { cur.push_str(&d); on_event(AgentEvent::Text(d)); }
                    Line::Message(m) => { if !m.trim().is_empty() { texts.push(m.clone()); on_event(AgentEvent::Text(m)); } on_event(AgentEvent::Step { n: { steps += 1; steps } }); }
                    Line::Step => {
                        steps += 1;
                        if !cur.trim().is_empty() { texts.push(std::mem::take(&mut cur)); }
                        cur.clear();
                        on_event(AgentEvent::Step { n: steps });
                    }
                    Line::Done { tokens, error, hit_limit } => { done = Some((tokens, error, hit_limit)); }
                    Line::Ignore => {}
                }
            }
        }
    };
    let status = child.wait().await;
    log::info!("{}: finished ({status:?}), {steps} steps", kind.label());
    if let Some(f) = &cfg_file {
        let _ = std::fs::remove_file(f);
    }
    let stderr = stderr_task.await.unwrap_or_default();
    outcome?;
    if let Some(r) = rx.as_mut() {
        while let Ok(e) = r.try_recv() {
            on_event(e);
        }
    }
    let Some((tokens, error, hit_limit)) = done else {
        let why = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it stopped without an answer");
        return Err(api(explain(kind, why)));
    };
    if let Some(e) = error {
        return Err(api(explain(kind, &e)));
    }
    let kind_name = if effort == Effort::Fast { "voice" } else { "job" };
    opencode::record_usage(app, kind.id(), if model.is_empty() { kind.program() } else { &model }, kind_name, &json!({ "input": tokens[0], "output": tokens[1], "cache": { "read": tokens[2], "write": tokens[3] } }));
    if !cur.trim().is_empty() {
        texts.push(cur);
    }
    let final_text = texts.into_iter().rev().find(|t| !t.trim().is_empty()).unwrap_or_default();
    Ok((final_text.trim().to_string(), steps.max(1), hit_limit))
}

/// An agent turn with Pixie's tools, on the chosen harness.
#[allow(clippy::too_many_arguments)]
pub async fn run(
    app: &AppHandle,
    kind: Kind,
    system: &str,
    messages: Vec<Message>,
    tools: Vec<ToolDef>,
    ctx: &ToolCtx,
    opts: &AgentOptions,
    on_event: &mut (dyn FnMut(AgentEvent) + Send),
) -> Result<AgentOutcome, LlmError> {
    let api = |e: String| LlmError::Api { status: 500, message: e };
    let (port, _) = opencode::mcp_endpoint(app).await.map_err(api)?;
    let (text, files) = opencode::flatten(&messages);
    let system = if files.is_empty() { system.to_string() } else { format!("{system}\n\nTheir screen isn't attached to this message. Call the look tool when you need to see it.") };
    // One key for the turn, one token that names it. Both go when the turn ends.
    let key = format!("harness-{}", opencode::random_hex(8));
    let token = opencode::random_hex(24);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    shared().turns.lock_ok().insert(key.clone(), Turn { ctx: ctx.clone(), allowed: tools.iter().map(|t| t.name.clone()).collect(), events: tx });
    shared().tokens.lock_ok().insert(token.clone(), key.clone());
    let result = drive(app, kind, &system, &text, opts.effort, Some((port, token.clone())), &ctx.cancel, Some(&mut rx), on_event).await;
    shared().turns.lock_ok().remove(&key);
    shared().tokens.lock_ok().remove(&token);
    opencode::touch();
    let (final_text, steps, hit_limit) = result?;
    let mut messages = messages;
    messages.push(Message::assistant(vec![Content::text(final_text.clone())]));
    Ok(AgentOutcome { messages, final_text, steps, hit_limit })
}

/// Pixie's provider when a harness is the model. Tool loops go through [`run`]; this answers
/// the plain text calls (today's summary, learning memory notes) with the agent's tools off.
pub struct HarnessProvider {
    pub kind: Kind,
}

#[async_trait::async_trait]
impl Provider for HarnessProvider {
    fn label(&self) -> String {
        let m = opencode::app_handle().get().map(|a| model_for(a, self.kind, Effort::Fast)).unwrap_or_default();
        if m.is_empty() { self.kind.label().to_string() } else { format!("{} · {m}", self.kind.label()) }
    }

    fn supports_images(&self) -> bool {
        self.kind == Kind::Claude
    }

    fn sees_images_at(&self, _effort: Effort) -> bool {
        self.kind == Kind::Claude
    }

    async fn complete(&self, req: &Request, on_event: OnEvent<'_>) -> Result<Response, LlmError> {
        let app = opencode::app_handle().get().ok_or(LlmError::Decode("Pixie isn't ready yet".into()))?;
        let (text, _) = opencode::flatten(&req.messages);
        let cancel = pixie_tools::CancellationToken::new();
        let (out, _, _) = drive(app, self.kind, &req.system, &text, Effort::Fast, None, &cancel, None, &mut |_| {}).await?;
        on_event(StreamEvent::TextDelta(out.clone()));
        Ok(Response { content: vec![Content::text(out)], stop_reason: StopReason::EndTurn, usage: Default::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_stream_is_understood() {
        let d = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}}"#;
        assert_eq!(parse_line(Kind::Claude, d), Line::Delta("Hi".into()));
        assert_eq!(parse_line(Kind::Claude, r#"{"type":"stream_event","event":{"type":"message_stop"}}"#), Line::Step);
        assert_eq!(parse_line(Kind::Claude, r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"input_json_delta","partial_json":"{"}}}"#), Line::Ignore);
        let r = r#"{"type":"result","subtype":"success","is_error":false,"result":"ok","usage":{"input_tokens":4,"cache_creation_input_tokens":3938,"cache_read_input_tokens":3892,"output_tokens":43}}"#;
        assert_eq!(parse_line(Kind::Claude, r), Line::Done { tokens: [4, 43, 3892, 3938], error: None, hit_limit: false });
        let e = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in","usage":{}}"#;
        assert!(matches!(parse_line(Kind::Claude, e), Line::Done { error: Some(_), .. }));
        assert_eq!(parse_line(Kind::Claude, "not json"), Line::Ignore);
    }

    #[test]
    fn codex_stream_is_understood() {
        let m = r#"{"type":"item.completed","item":{"id":"item_3","type":"agent_message","text":"Hello"}}"#;
        assert_eq!(parse_line(Kind::Codex, m), Line::Message("Hello".into()));
        assert_eq!(parse_line(Kind::Codex, r#"{"type":"item.completed","item":{"type":"mcp_tool_call"}}"#), Line::Ignore);
        let c = r#"{"type":"item.completed","item":{"type":"agent_message","text":"I'll run it.","phase":"commentary"}}"#;
        assert_eq!(parse_line(Kind::Codex, c), Line::Ignore, "narration isn't spoken");
        let d = r#"{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":60,"output_tokens":7}}"#;
        assert_eq!(parse_line(Kind::Codex, d), Line::Done { tokens: [40, 7, 60, 0], error: None, hit_limit: false });
        let f = r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit."}}"#;
        assert!(matches!(parse_line(Kind::Codex, f), Line::Done { error: Some(_), .. }));
    }

    #[test]
    fn commands_keep_the_agent_to_pixies_tools() {
        let dir = std::path::Path::new("/tmp/h");
        let cfg = std::path::Path::new("/tmp/h/mcp.json");
        let a = args(Kind::Claude, "SYS", "", Effort::Fast, Some(4000), Some(cfg), dir);
        assert!(a.windows(2).any(|w| w == ["--tools", ""]), "built-in tools off");
        assert!(a.windows(2).any(|w| w == ["--allowedTools", "mcp__pixie"]));
        assert!(a.windows(2).any(|w| w == ["--mcp-config", "/tmp/h/mcp.json"]));
        assert!(!a.join(" ").contains("Bearer"), "the token is in a private file, not on the command line");
        let file = claude_mcp_config(4000, "tok");
        assert!(file.contains("http://127.0.0.1:4000/mcp") && file.contains("Bearer tok"));
        assert!(a.windows(2).any(|w| w == ["--effort", "low"]));
        assert!(a.windows(2).any(|w| w == ["--system-prompt", "SYS"]));
        assert!(!a.iter().any(|x| x == "--model"), "no model named: the program's own default");
        let c = args(Kind::Codex, "SYS", "gpt-x", Effort::Deep, Some(4000), None, dir);
        assert!(c.windows(2).any(|w| w == ["-s", "read-only"]));
        assert!(c.iter().any(|x| x == "mcp_servers.pixie.url=\"http://127.0.0.1:4000/mcp\""));
        assert!(c.iter().any(|x| x == "mcp_servers.pixie.default_tools_approval_mode=\"approve\""));
        assert!(!c.iter().any(|x| x.contains("Bearer") || x.contains("PIXIE_TURN_TOKEN=")), "the token is passed by environment, not on the command line");
        assert!(c.windows(2).any(|w| w == ["-m", "gpt-x"]));
        assert_eq!(c.last().unwrap(), "-");
        // Without tools (a plain text call) neither starts the MCP part.
        assert!(!args(Kind::Claude, "S", "", Effort::Deep, None, None, dir).iter().any(|x| x == "--mcp-config"));
    }

    #[test]
    fn failures_are_explained() {
        assert!(explain(Kind::Codex, "You’ve hit your usage limit. Upgrade to Pro").contains("used up your plan"));
        assert!(explain(Kind::Claude, "Not logged in · Please run /login").contains("isn't signed in"));
        assert_eq!(explain(Kind::Claude, "  boom "), "boom");
    }

    #[test]
    fn provider_ids_round_trip() {
        for k in [Kind::Claude, Kind::Codex] {
            assert_eq!(kind_of(k.id()), Some(k));
        }
        assert_eq!(kind_of("claude"), None, "the Anthropic API provider is a different thing");
    }
}
