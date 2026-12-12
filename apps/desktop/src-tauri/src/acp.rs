//! The Agent Client Protocol (ACP): talk to any coding agent that speaks it, already on this computer.
//!
//! ACP is JSON-RPC over the agent's stdin and stdout (one JSON message per line). Pixie is the
//! client: it starts the agent program, then `initialize`, `session/new`, `session/prompt`, and reads
//! `session/update` notifications while the answer streams. Checked against a real agent
//! (`opencode acp`): the message shapes below are what it sends.
//!
//! - **As the model.** Pixie's tools go to the agent as an HTTP MCP server in `session/new`
//!   (the same local endpoint and per-turn token Claude Code and Codex use) when the agent says it
//!   takes HTTP MCP servers. The agent's own tools may still ask permission; for a chat turn only
//!   Pixie's tools are allowed.
//! - **As a helper.** The `delegate` tool gives a task to an agent in a folder. There its
//!   permission requests are answered by kind: reading, searching and editing are allowed;
//!   running commands, deleting and moving are refused.
//!
//! The client is hand-written (about 300 lines) so no new dependency is needed. The official Rust
//! crate (`agent-client-protocol`) could replace it later.

use crate::opencode::{self, shared, Turn};
use crate::AppState;
use pixie_core::sync::LockOk;
use pixie_llm::{Content, Effort, LlmError, Message, OnEvent, Provider, Request, Response, StopReason, StreamEvent, ToolDef};
use pixie_tools::{AgentEvent, AgentOptions, AgentOutcome, ToolCtx, ToolOutput};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// An agent program that speaks ACP.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AcpAgent {
    pub id: String,
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
}

/// Agents Pixie knows how to start, offered when their program is found. Anything else can be
/// added by hand in Settings.
const KNOWN: &[(&str, &str, &str, &[&str])] = &[
    ("opencode", "opencode", "opencode", &["acp"]),
    ("codex-acp", "Codex (ACP adapter)", "codex-acp", &[]),
    ("claude-agent-acp", "Claude (ACP adapter)", "claude-agent-acp", &[]),
    ("claude-code-acp", "Claude Code (ACP adapter)", "claude-code-acp", &[]),
    ("goose", "Goose", "goose", &["acp"]),
];

pub fn known() -> Vec<AcpAgent> {
    KNOWN.iter().map(|(id, name, cmd, args)| AcpAgent { id: id.to_string(), name: name.to_string(), command: cmd.to_string(), args: args.iter().map(|a| a.to_string()).collect() }).collect()
}

/// The program's location: a path as given, or the first match on the usual search folders.
pub fn resolve(command: &str) -> Option<PathBuf> {
    let c = command.trim();
    if c.is_empty() {
        return None;
    }
    if c.contains('/') || c.contains('\\') {
        let p = PathBuf::from(c);
        return p.is_file().then_some(p);
    }
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ""] } else { &[""] };
    pixie_tools::coders::search_dirs().iter().flat_map(|d| exts.iter().map(move |e| d.join(format!("{c}{e}")))).find(|p| p.is_file())
}

/// Every agent on offer: the known ones that are installed, then the ones added by hand (found or
/// not, so a typo shows).
pub fn agents(custom: &[AcpAgent]) -> Vec<(AcpAgent, Option<PathBuf>)> {
    let mut out: Vec<(AcpAgent, Option<PathBuf>)> = known().into_iter().filter_map(|a| resolve(&a.command).map(|p| (a, Some(p)))).collect();
    for a in custom.iter().filter(|a| !a.id.is_empty() && !a.command.trim().is_empty()) {
        if !out.iter().any(|(x, _)| x.id == a.id) {
            out.push((a.clone(), resolve(&a.command)));
        }
    }
    out
}

/// "acp-<id>" is the provider id in Settings.
pub fn provider_id(id: &str) -> String {
    format!("acp-{id}")
}

pub fn agent_of(provider: &str) -> Option<&str> {
    provider.strip_prefix("acp-").filter(|id| !id.is_empty())
}

/// A name made safe to use as an id.
pub fn slug(name: &str) -> String {
    let s: String = name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    s.trim_matches('-').chars().take(32).collect()
}

/// The agent chosen as the model in Settings, when its program is found.
pub fn selected(app: &AppHandle) -> Option<(AcpAgent, PathBuf)> {
    let st = app.state::<AppState>();
    let (provider, custom) = st.settings.lock().map(|s| (s.provider.clone(), s.acp_agents.clone())).unwrap_or_default();
    let id = agent_of(&provider)?;
    agents(&custom).into_iter().find(|(a, p)| a.id == id && p.is_some()).map(|(a, p)| (a, p.unwrap_or_default()))
}

fn model_for(app: &AppHandle, agent: &AcpAgent, effort: Effort) -> String {
    let st = app.state::<AppState>();
    let m = st.settings.lock().map(|s| s.models.get(&provider_id(&agent.id)).cloned().unwrap_or_default()).unwrap_or_default();
    let (fast, deep) = (m.fast.trim().to_string(), m.deep.trim().to_string());
    match effort {
        Effort::Fast => if fast.is_empty() { deep } else { fast },
        _ => if deep.is_empty() { fast } else { deep },
    }
}

// ---- the protocol's messages -----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Policy {
    /// A chat turn: only Pixie's own tools may run.
    Chat,
    /// A task given to an agent: read, search and edit; no commands, deletes or moves.
    Delegate,
}

/// The reply to `session/request_permission` under a policy.
pub fn permission_reply(policy: Policy, req: &Value) -> Value {
    let call = &req["params"]["toolCall"];
    let title = call["title"].as_str().unwrap_or("").to_lowercase();
    let kind = call["kind"].as_str().unwrap_or("other");
    let allow = match policy {
        Policy::Chat => title.contains("pixie"),
        Policy::Delegate => matches!(kind, "read" | "edit" | "search" | "fetch" | "think") || title.contains("pixie"),
    };
    let wanted = if allow { "allow_once" } else { "reject_once" };
    let options = req["params"]["options"].as_array().cloned().unwrap_or_default();
    let pick = options.iter().find(|o| o["kind"] == wanted).or_else(|| options.iter().find(|o| !allow && o["kind"].as_str().is_some_and(|k| k.starts_with("reject"))));
    match pick.and_then(|o| o["optionId"].as_str()) {
        Some(id) => json!({ "outcome": { "outcome": "selected", "optionId": id } }),
        None => json!({ "outcome": { "outcome": "cancelled" } }),
    }
}

/// What a `session/update` says.
#[derive(Debug, PartialEq)]
pub enum Update {
    Text(String),
    /// The agent started or finished using a tool: text before it was not the final answer.
    Tool,
    Ignore,
}

pub fn parse_update(msg: &Value) -> Update {
    let u = &msg["params"]["update"];
    match u["sessionUpdate"].as_str().unwrap_or("") {
        "agent_message_chunk" if u["content"]["type"] == "text" => Update::Text(u["content"]["text"].as_str().unwrap_or("").to_string()),
        "tool_call" => Update::Tool,
        _ => Update::Ignore,
    }
}

/// The `mcpServers` entry that gives the agent Pixie's tools for one turn.
pub fn mcp_servers(port: u16, token: &str) -> Value {
    json!([{ "type": "http", "name": "pixie", "url": format!("http://127.0.0.1:{port}/mcp"), "headers": [{ "name": "Authorization", "value": format!("Bearer {token}") }] }])
}

/// A friendlier version of an agent's error.
pub fn explain(name: &str, msg: &str) -> String {
    let m = msg.to_lowercase();
    if m.contains("auth") || m.contains("login") || m.contains("sign in") || m.contains("api key") {
        format!("{name} isn't signed in. Open it in a terminal and sign in, then try again.")
    } else if m.contains("usage limit") || m.contains("rate limit") || m.contains("quota") {
        format!("{name} has hit its usage limit for now. Try again later or pick another model.")
    } else {
        msg.trim().chars().take(300).collect()
    }
}

fn path_with_tools() -> std::ffi::OsString {
    std::env::join_paths(pixie_tools::coders::search_dirs()).unwrap_or_default()
}

// ---- one turn --------------------------------------------------------------------------------

struct Wire {
    stdin: tokio::process::ChildStdin,
    out: tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    next: i64,
}

impl Wire {
    async fn send(&mut self, v: Value) -> Result<(), String> {
        let mut s = v.to_string();
        s.push('\n');
        self.stdin.write_all(s.as_bytes()).await.map_err(|e| e.to_string())?;
        self.stdin.flush().await.map_err(|e| e.to_string())
    }

    async fn request(&mut self, method: &str, params: Value) -> Result<i64, String> {
        self.next += 1;
        let id = self.next;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await?;
        Ok(id)
    }

    /// Wait for the answer to request `id`, answering the agent's own requests on the way.
    async fn answer_of(&mut self, id: i64, policy: Policy, limit: Duration) -> Result<Value, String> {
        let end = tokio::time::Instant::now() + limit;
        loop {
            let line = tokio::time::timeout_at(end, self.out.next_line()).await.map_err(|_| "no answer from the agent".to_string())?.map_err(|e| e.to_string())?;
            let Some(line) = line else { return Err("the agent closed the connection".into()) };
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            if v.get("id") == Some(&json!(id)) && v.get("method").is_none() {
                return match v.get("error") {
                    Some(e) => Err(e["message"].as_str().unwrap_or("the agent refused").to_string()),
                    None => Ok(v["result"].clone()),
                };
            }
            self.reply_to_agent(&v, policy).await?;
        }
    }

    /// The agent asked us something: answer it (permission, or "not supported").
    async fn reply_to_agent(&mut self, v: &Value, policy: Policy) -> Result<(), String> {
        let (Some(method), Some(id)) = (v["method"].as_str(), v.get("id")) else { return Ok(()) };
        let reply = if method == "session/request_permission" {
            json!({ "jsonrpc": "2.0", "id": id, "result": permission_reply(policy, v) })
        } else {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("{method} isn't supported by Pixie") } })
        };
        self.send(reply).await
    }
}

/// One conversation turn with an ACP agent: start it, ask, stream the answer, stop it.
#[allow(clippy::too_many_arguments)]
async fn drive(
    app: &AppHandle,
    agent: &AcpAgent,
    path: &std::path::Path,
    prompt: Vec<Value>,
    cwd: &std::path::Path,
    mcp: Option<(u16, String)>,
    policy: Policy,
    effort: Effort,
    cancel: &pixie_tools::CancellationToken,
    rx: Option<&mut tokio::sync::mpsc::UnboundedReceiver<AgentEvent>>,
    on_event: &mut (dyn FnMut(AgentEvent) + Send),
) -> Result<(String, usize, bool), LlmError> {
    let api = |e: String| LlmError::Api { status: 500, message: explain(&agent.name, &e) };
    std::fs::create_dir_all(cwd).map_err(|e| api(e.to_string()))?;
    let mut cmd = tokio::process::Command::new(path);
    cmd.args(&agent.args).current_dir(cwd).env("PATH", path_with_tools()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| api(format!("couldn't start {}: {e}", agent.name)))?;
    let stdin = child.stdin.take().ok_or_else(|| api("no input to the agent".into()))?;
    let out = BufReader::new(child.stdout.take().ok_or_else(|| api("no output from the agent".into()))?).lines();
    let mut err = child.stderr.take().ok_or_else(|| api("no output from the agent".into()))?;
    let stderr_task = tauri::async_runtime::spawn(async move {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s).await;
        s
    });
    let mut wire = Wire { stdin, out, next: 0 };
    let result = turn(app, agent, &mut wire, prompt, cwd, mcp, policy, effort, cancel, rx, on_event).await;
    let _ = child.kill().await;
    let _ = child.wait().await;
    let stderr = stderr_task.await.unwrap_or_default();
    match result {
        Err(LlmError::Api { message, .. }) if message.contains("closed the connection") || message.contains("no answer") => {
            let why = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
            Err(api(if why.is_empty() { message } else { why.to_string() }))
        }
        other => other,
    }
}

#[allow(clippy::too_many_arguments)]
async fn turn(
    app: &AppHandle,
    agent: &AcpAgent,
    wire: &mut Wire,
    prompt: Vec<Value>,
    cwd: &std::path::Path,
    mcp: Option<(u16, String)>,
    policy: Policy,
    effort: Effort,
    cancel: &pixie_tools::CancellationToken,
    mut rx: Option<&mut tokio::sync::mpsc::UnboundedReceiver<AgentEvent>>,
    on_event: &mut (dyn FnMut(AgentEvent) + Send),
) -> Result<(String, usize, bool), LlmError> {
    let api = |e: String| LlmError::Api { status: 500, message: explain(&agent.name, &e) };
    let init = wire
        .request("initialize", json!({ "protocolVersion": 1, "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false }, "clientInfo": { "name": "pixie", "version": app.package_info().version.to_string() } }))
        .await
        .map_err(api)?;
    let caps = wire.answer_of(init, policy, Duration::from_secs(30)).await.map_err(api)?;
    let takes_http = caps["agentCapabilities"]["mcpCapabilities"]["http"].as_bool().unwrap_or(false);
    let servers = match &mcp {
        Some((port, token)) if takes_http => mcp_servers(*port, token),
        _ => json!([]),
    };
    let new = wire.request("session/new", json!({ "cwd": cwd.display().to_string(), "mcpServers": servers })).await.map_err(api)?;
    let session = wire.answer_of(new, policy, Duration::from_secs(30)).await.map_err(api)?;
    let sid = session["sessionId"].as_str().ok_or_else(|| api("the agent didn't start a session".into()))?.to_string();
    // A model picked in Settings, if the agent lets it be chosen (best effort).
    let model = model_for(app, agent, effort);
    if !model.is_empty() && session["configOptions"].as_array().is_some_and(|o| o.iter().any(|x| x["id"] == "model")) {
        if let Ok(id) = wire.request("session/set_config_option", json!({ "sessionId": sid, "configId": "model", "value": model })).await {
            let _ = wire.answer_of(id, policy, Duration::from_secs(15)).await;
        }
    }
    let pid = wire.request("session/prompt", json!({ "sessionId": sid, "prompt": prompt })).await.map_err(api)?;
    let mut texts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut steps = 0usize;
    let deadline = tokio::time::Instant::now() + if effort == Effort::Fast { Duration::from_secs(180) } else { Duration::from_secs(3600) };
    let finished: Value = loop {
        let ev = async {
            match rx.as_mut() {
                Some(r) => r.recv().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = wire.send(json!({ "jsonrpc": "2.0", "method": "session/cancel", "params": { "sessionId": sid } })).await;
                return Err(LlmError::Cancelled);
            }
            _ = tokio::time::sleep_until(deadline) => return Err(api(format!("{} took too long to answer", agent.name))),
            Some(e) = ev => on_event(e),
            line = wire.out.next_line() => {
                let Ok(Some(line)) = line else { return Err(api("the agent closed the connection".into())) };
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                if v.get("id") == Some(&json!(pid)) && v.get("method").is_none() {
                    if let Some(e) = v.get("error") {
                        return Err(api(e["message"].as_str().unwrap_or("the agent refused").to_string()));
                    }
                    break v["result"].clone();
                }
                if v["method"] == "session/update" {
                    match parse_update(&v) {
                        Update::Text(t) => { cur.push_str(&t); on_event(AgentEvent::Text(t)); }
                        Update::Tool => {
                            steps += 1;
                            if !cur.trim().is_empty() { texts.push(std::mem::take(&mut cur)); }
                            on_event(AgentEvent::Step { n: steps });
                        }
                        Update::Ignore => {}
                    }
                } else {
                    wire.reply_to_agent(&v, policy).await.map_err(api)?;
                }
            }
        }
    };
    if let Some(r) = rx.as_mut() {
        while let Ok(e) = r.try_recv() {
            on_event(e);
        }
    }
    if !cur.trim().is_empty() {
        texts.push(cur);
    }
    let u = &finished["usage"];
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    let cached = n("cachedReadTokens");
    let label = if model.is_empty() { agent.id.clone() } else { model };
    opencode::record_usage(app, &provider_id(&agent.id), &label, if effort == Effort::Fast { "voice" } else { "job" }, &json!({ "input": n("inputTokens").saturating_sub(cached), "output": n("outputTokens"), "cache": { "read": cached, "write": 0 } }));
    let hit_limit = matches!(finished["stopReason"].as_str(), Some("max_tokens" | "max_turn_requests"));
    if finished["stopReason"] == "refusal" {
        return Err(api("the agent declined to answer".into()));
    }
    let final_text = texts.into_iter().rev().find(|t| !t.trim().is_empty()).unwrap_or_default();
    Ok((final_text.trim().to_string(), steps.max(1), hit_limit))
}

/// Pixie's prompt as ACP content blocks: instructions first (ACP has no system prompt), then the
/// question, then the screenshot when the agent takes images.
fn prompt_blocks(system: &str, messages: &[Message], with_images: bool) -> Vec<Value> {
    let (text, _) = opencode::flatten(messages);
    let mut blocks = vec![json!({ "type": "text", "text": format!("{system}\n\n---\n\n{text}") })];
    if with_images {
        if let Some(last) = messages.last() {
            for c in &last.content {
                if let Content::Image { source } = c {
                    blocks.push(json!({ "type": "image", "data": source.data, "mimeType": source.media_type }));
                }
            }
        }
    }
    blocks
}

/// An agent turn with Pixie's tools, on the chosen ACP agent.
#[allow(clippy::too_many_arguments)]
pub async fn run(
    app: &AppHandle,
    agent: &AcpAgent,
    path: &std::path::Path,
    system: &str,
    messages: Vec<Message>,
    tools: Vec<ToolDef>,
    ctx: &ToolCtx,
    opts: &AgentOptions,
    on_event: &mut (dyn FnMut(AgentEvent) + Send),
) -> Result<AgentOutcome, LlmError> {
    let api = |e: String| LlmError::Api { status: 500, message: e };
    let (port, _) = opencode::mcp_endpoint(app).await.map_err(api)?;
    let key = format!("acp-{}", opencode::random_hex(8));
    let token = opencode::random_hex(24);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    shared().turns.lock_ok().insert(key.clone(), Turn { ctx: ctx.clone(), allowed: tools.iter().map(|t| t.name.clone()).collect(), events: tx });
    shared().tokens.lock_ok().insert(token.clone(), key.clone());
    let cwd = app.state::<AppState>().data_dir.join("harness");
    let prompt = prompt_blocks(system, &messages, true);
    let result = drive(app, agent, path, prompt, &cwd, Some((port, token.clone())), Policy::Chat, opts.effort, &ctx.cancel, Some(&mut rx), on_event).await;
    shared().turns.lock_ok().remove(&key);
    shared().tokens.lock_ok().remove(&token);
    opencode::touch();
    let (final_text, steps, hit_limit) = result?;
    let mut messages = messages;
    messages.push(Message::assistant(vec![Content::text(final_text.clone())]));
    Ok(AgentOutcome { messages, final_text, steps, hit_limit })
}

/// Pixie's provider when an ACP agent is the model: plain text calls (summaries, memory notes).
pub struct AcpProvider {
    pub id: String,
}

#[async_trait::async_trait]
impl Provider for AcpProvider {
    fn label(&self) -> String {
        let name = opencode::app_handle().get().and_then(|a| {
            let custom = a.state::<AppState>().settings.lock().map(|s| s.acp_agents.clone()).unwrap_or_default();
            agents(&custom).into_iter().find(|(x, _)| x.id == self.id).map(|(x, _)| x.name)
        });
        name.unwrap_or_else(|| self.id.clone())
    }

    fn supports_images(&self) -> bool {
        true
    }

    fn sees_images_at(&self, _effort: Effort) -> bool {
        true
    }

    async fn complete(&self, req: &Request, on_event: OnEvent<'_>) -> Result<Response, LlmError> {
        let app = opencode::app_handle().get().ok_or(LlmError::Decode("Pixie isn't ready yet".into()))?;
        let custom = app.state::<AppState>().settings.lock().map(|s| s.acp_agents.clone()).unwrap_or_default();
        let (agent, path) = agents(&custom).into_iter().find(|(a, p)| a.id == self.id && p.is_some()).map(|(a, p)| (a, p.unwrap_or_default())).ok_or(LlmError::Decode("that agent isn't installed".into()))?;
        let cwd = app.state::<AppState>().data_dir.join("harness");
        let cancel = pixie_tools::CancellationToken::new();
        let prompt = prompt_blocks(&req.system, &req.messages, false);
        let (out, _, _) = drive(app, &agent, &path, prompt, &cwd, None, Policy::Chat, Effort::Fast, &cancel, None, &mut |_| {}).await?;
        on_event(StreamEvent::TextDelta(out.clone()));
        Ok(Response { content: vec![Content::text(out)], stop_reason: StopReason::EndTurn, usage: Default::default() })
    }
}

// ---- giving a task to an agent ---------------------------------------------------------------

pub fn delegate_tool() -> ToolDef {
    ToolDef {
        name: "delegate".into(),
        description: "Give a task to another coding agent on this computer that speaks ACP (see the environment for which). It works in dir and returns what it did; it can read, search and edit files there but not run commands. agent=<id>. Write the task as a complete brief: goal, files, constraints, how to check. Review its summary and the files before you report.".into(),
        input_schema: json!({ "type": "object", "properties": { "agent": { "type": "string" }, "task": { "type": "string" }, "dir": { "type": "string" } }, "required": ["agent", "task"] }),
    }
}

/// Which ACP agents `delegate` could use, as a line for the prompt ("" when none).
pub fn available(app: &AppHandle) -> Vec<String> {
    let custom = app.state::<AppState>().settings.lock().map(|s| s.acp_agents.clone()).unwrap_or_default();
    agents(&custom).into_iter().filter(|(_, p)| p.is_some()).map(|(a, _)| a.id).collect()
}

pub async fn call_delegate(app: &AppHandle, ctx: &ToolCtx, input: &Value) -> ToolOutput {
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let (id, task) = (s("agent"), s("task"));
    if task.is_empty() {
        return ToolOutput::err("Give the agent a task.");
    }
    let custom = app.state::<AppState>().settings.lock().map(|s| s.acp_agents.clone()).unwrap_or_default();
    let all = agents(&custom);
    let Some((agent, Some(path))) = all.iter().find(|(a, _)| a.id == id || a.name.eq_ignore_ascii_case(&id)).cloned() else {
        let have: Vec<String> = all.iter().filter(|(_, p)| p.is_some()).map(|(a, _)| a.id.clone()).collect();
        return ToolOutput::err(format!("No ACP agent named \"{id}\" is installed. Available: {}.", if have.is_empty() { "none".into() } else { have.join(", ") }));
    };
    let dir = match input.get("dir").and_then(Value::as_str).filter(|d| !d.trim().is_empty()) {
        Some(d) => {
            let p = pixie_tools::guard::expand(d);
            let p = if p.is_absolute() { p } else { ctx.cwd.join(p) };
            match pixie_tools::guard::check_path(&p) {
                Ok(p) => p,
                Err(e) => return ToolOutput::err(e.to_string()),
            }
        }
        None => ctx.cwd.join("output"),
    };
    let prompt = vec![json!({ "type": "text", "text": format!("You are working in {} (your current folder). Paths in this task are relative to it.\n\n{task}", dir.display()) })];
    match drive(app, &agent, &path, prompt, &dir, None, Policy::Delegate, Effort::Deep, &ctx.cancel, None, &mut |_| {}).await {
        Ok((text, _, _)) => ToolOutput::ok(if text.is_empty() { format!("{} finished; check the files in {}.", agent.name, dir.display()) } else { format!("{} says:\n{text}", agent.name) }),
        Err(LlmError::Cancelled) => ToolOutput::err("Stopped."),
        Err(e) => ToolOutput::err(e.friendly()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perm(title: &str, kind: &str) -> Value {
        json!({ "id": 7, "method": "session/request_permission", "params": { "sessionId": "s", "toolCall": { "toolCallId": "t", "title": title, "kind": kind }, "options": [
            { "optionId": "a1", "name": "Allow once", "kind": "allow_once" }, { "optionId": "a2", "name": "Always", "kind": "allow_always" }, { "optionId": "r1", "name": "Reject", "kind": "reject_once" } ] } })
    }

    #[test]
    fn chat_allows_only_pixies_tools() {
        assert_eq!(permission_reply(Policy::Chat, &perm("pixie_look", "other"))["outcome"]["optionId"], "a1");
        assert_eq!(permission_reply(Policy::Chat, &perm("bash", "execute"))["outcome"]["optionId"], "r1");
        assert_eq!(permission_reply(Policy::Chat, &perm("write file", "edit"))["outcome"]["optionId"], "r1");
    }

    #[test]
    fn delegate_edits_but_never_runs_or_deletes() {
        for (t, k, want) in [("read x", "read", "a1"), ("edit x", "edit", "a1"), ("grep", "search", "a1"), ("rm -rf", "execute", "r1"), ("delete x", "delete", "r1"), ("mv", "move", "r1")] {
            assert_eq!(permission_reply(Policy::Delegate, &perm(t, k))["outcome"]["optionId"], want, "{t}");
        }
        // No usable option at all: cancel, never guess.
        let none = json!({ "params": { "toolCall": { "title": "x", "kind": "execute" }, "options": [] } });
        assert_eq!(permission_reply(Policy::Delegate, &none)["outcome"]["outcome"], "cancelled");
    }

    #[test]
    fn updates_are_read_as_the_real_agent_sends_them() {
        let text = json!({ "method": "session/update", "params": { "sessionId": "s", "update": { "sessionUpdate": "agent_message_chunk", "messageId": "m", "content": { "type": "text", "text": "ready" } } } });
        assert_eq!(parse_update(&text), Update::Text("ready".into()));
        let tool = json!({ "method": "session/update", "params": { "update": { "sessionUpdate": "tool_call", "toolCallId": "t" } } });
        assert_eq!(parse_update(&tool), Update::Tool);
        let other = json!({ "method": "session/update", "params": { "update": { "sessionUpdate": "usage_update", "used": 1 } } });
        assert_eq!(parse_update(&other), Update::Ignore);
    }

    #[test]
    fn mcp_entry_carries_the_turn_token() {
        let m = mcp_servers(4000, "tok");
        assert_eq!(m[0]["type"], "http");
        assert_eq!(m[0]["url"], "http://127.0.0.1:4000/mcp");
        assert_eq!(m[0]["headers"][0], json!({ "name": "Authorization", "value": "Bearer tok" }));
    }

    #[test]
    fn ids_and_names() {
        assert_eq!(agent_of("acp-opencode"), Some("opencode"));
        assert_eq!(agent_of("acp-"), None);
        assert_eq!(agent_of("claude"), None);
        assert_eq!(slug("  My Agent (v2)! "), "my-agent--v2");
        assert!(known().iter().all(|a| !a.command.is_empty()));
        assert!(explain("X", "Authentication required").contains("signed in"));
    }

    #[test]
    fn custom_agents_are_listed_even_when_missing() {
        let custom = vec![AcpAgent { id: "mine".into(), name: "Mine".into(), command: "/no/such/program".into(), args: vec![] }];
        let all = agents(&custom);
        assert!(all.iter().any(|(a, p)| a.id == "mine" && p.is_none()));
    }
}
