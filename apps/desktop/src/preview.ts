// Browser preview of every view with mocked IPC, for design work outside the app:
//   npm run dev -w apps/desktop, then open http://localhost:1420/?preview=panel&mode=answer
// Views: panel (modes: listening, thinking, answer, idle, toast, dictating), overlay, shelf,
// settings (tab=welcome|setup|ai|voice|sounds|connectors|apps|experimental|about; exp=on shows Connectors,
// novision=1 the Models warning), note.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { Job, NoteDoc } from "./lib/bridge";

const params = new URLSearchParams(location.search);
export const previewView = params.get("preview");

const NOTE: NoteDoc = {
  title: "Desk pick",
  pages: [
    {
      name: "The pick",
      blocks: [
        { type: "answer", text: "Buy the Fully Jarvis: steadiest under $700.", attrs: { big: "$599", note: "on sale till Friday" } },
        {
          type: "container", name: "tiles", label: "", attrs: {}, lines: [],
          children: [
            { type: "object", name: "figure", label: "Price", attrs: { value: "$599", delta: "-8%", good: "down" } },
            { type: "object", name: "status", label: "Stock", attrs: { state: "ok", note: "ships Friday" } },
            { type: "object", name: "countdown", label: "Sale ends", attrs: { to: "2026-11-12 23:59" } },
            { type: "object", name: "spark", label: "Price trend", attrs: { values: "649, 649, 629, 599", unit: "" } },
          ],
        },
        { type: "object", name: "sticky", label: "Measure your desk depth first", attrs: { color: "yellow" } },
        {
          type: "list", ordered: false,
          items: [
            { text: "Checked 14 reviews", checked: true, marks: ["new"], detail: ["Wirecutter and two forums"] },
            { text: "Compare warranty terms", checked: false, marks: ["now"], detail: [] },
            { text: "Order before Friday", checked: false, marks: [], detail: [] },
          ],
        },
        { type: "object", name: "question", label: "Do you want the 48\" top?", attrs: { yes: "Get the 48 inch top", no: "Keep the 60 inch", yes_label: "48\"", no_label: "60\"" } },
        { type: "object", name: "ask", label: "Find it cheaper", attrs: { say: "Find an equally steady desk for less" } },
      ],
    },
    {
      name: "Compared",
      blocks: [
        { type: "table", header: ["Desk", "Price", "Wobble"], rows: [["Jarvis", "$599", "low"], ["Uplift V2", "$649", "lowest"], ["Flexispot E7", "$499", "medium"]] },
        { type: "container", name: "chart", label: "Reviewer scores", attrs: { unit: "/10" }, lines: ["Jarvis: 9.1", "Uplift V2: 9.3", "Flexispot E7: 8.2"], children: [] },
        { type: "object", name: "link", label: "Wirecutter: standing desks", attrs: { url: "https://www.nytimes.com/wirecutter/reviews/best-standing-desk/" } },
      ],
    },
  ],
};

const now = Date.now();
const JOBS: Job[] = [
  {
    id: "a", title: "Desk Pick", state: "done", instructions: "", cwd: "/tmp/a", created_at: now - 60_000, updated_at: now, steps: 9,
    plan: [{ label: "Read reviews", status: "done" }, { label: "Compare", status: "done" }, { label: "Write it up", status: "done" }],
    progress: "", question: null, error: null, unread: true,
    report: { body: "The Jarvis is the steadiest desk under $700, on sale for $599 until Friday.", done_title: "Desk Pick", next_actions: ["Find it cheaper", "Make a one-page PDF"], artifacts: ["/tmp/a/output/desks.pdf"], learned: [], choices: [], draft: null },
  },
  {
    id: "b", title: "Tea one-pager", state: "running", instructions: "", cwd: "/tmp/b", created_at: now - 30_000, updated_at: now, steps: 4,
    plan: [{ label: "Research", status: "done" }, { label: "Write", status: "in_progress" }, { label: "Make PDF", status: "pending" }, { label: "Check", status: "pending" }],
    progress: "Reading teaclass.com", question: null, error: null, unread: true, report: null,
  },
  {
    id: "c", title: "Inbox sweep", state: "waiting_on_user", instructions: "", cwd: "/tmp/c", created_at: now - 10_000, updated_at: now, steps: 3,
    plan: [{ label: "Read inbox", status: "done" }, { label: "Draft replies", status: "in_progress" }, { label: "Send", status: "pending" }],
    progress: "", question: { question: "Should I reply to the landlord as you or as the household?", choices: ["As me", "As the household"] }, error: null, unread: true, report: null, kind: "background",
  },
  {
    id: "d", title: "Rename slides", state: "running", instructions: "", cwd: "/tmp/d", created_at: now - 5_000, updated_at: now, steps: 2,
    plan: [{ label: "Open Keynote", status: "done" }, { label: "Rename each slide", status: "in_progress" }, { label: "Check", status: "pending" }],
    progress: "Clicking slide 3", question: null, error: null, unread: true, report: null, kind: "live",
  },
];

export function installPreview() {
  if (!previewView) return;
  mockWindows(previewView);
  const mode = params.get("mode") ?? "answer";
  mockIPC(
    (cmd, args) => {
      switch (cmd) {
        case "panel_mode": return mode;
        case "provider_presets": return [{ id: "openrouter", name: "OpenRouter", hint: "One key for hundreds of models.", keys: "openrouter.ai/keys", local: false, custom: false }, { id: "nvidia", name: "NVIDIA", hint: "NVIDIA's hosted models.", keys: "build.nvidia.com", local: false, custom: false }, { id: "ollama", name: "Ollama", hint: "Models on this computer.", keys: "no key needed", local: true, custom: false }, { id: "custom", name: "Other (OpenAI-compatible)", hint: "Type its address.", keys: "your provider", local: false, custom: true }];
        case "acp_agents": return [{ id: "opencode", name: "opencode", command: "opencode", args: ["acp"], installed: true, custom: false }];
        case "acp_agent_set": return null;
        case "routines_list": return [{ id: "r1", title: "Check downloads", instructions: "", days: [1, 4], hour: 9, minute: 0, enabled: true }];
        case "routine_enable": case "routine_remove": return null;
        case "latency_report": return { turns: 12, stages: { transcript: { p50: 420, p90: 800, n: 12 }, asked: { p50: 900, p90: 1500, n: 12 }, first_words: { p50: 2100, p90: 3400, n: 12 }, done: { p50: 4200, p90: 7000, n: 12 }, total: { p50: 4300, p90: 7100, n: 12 } } };
        case "panel_screen": return { frame: { x: 0, y: 0, w: 1710, h: 1107 }, top_inset: 34, notch_width: 185, scale: 2 };
        case "theme": return null;
        case "jobs_list": return JOBS;
        case "chats_list": return [
          { id: "c3", title: "What's a good name for this deck?", started: now - 300_000, updated: now - 30_000, count: 3, preview: "Try “Tea, Briefly”." },
          { id: "c2", title: "How do I export this as a PDF?", started: now - 86_400_000, updated: now - 86_000_000, count: 2, preview: "File, then Export To, then PDF." },
          { id: "c1", title: "Summarise this page", started: now - 3 * 86_400_000, updated: now - 3 * 86_000_000, count: 4, preview: "It's a review of standing desks." },
        ];
        case "chat_get": return { id: "c3", title: "What's a good name for this deck?", started: now - 300_000, updated: now - 30_000, entries: [
          { q: "Where's the share button in Keynote?", a: "Top right of the toolbar, the square with the arrow. I circled it.", at: now - 300_000 },
          { q: "Can you copy the slide titles for me?", a: "Done, all nine titles are on your clipboard.", at: now - 120_000 },
          { q: "What's a good name for this deck?", a: "Try “Tea, Briefly”. Short and it says what it is.", at: now - 30_000 },
        ] };
        case "chat_log": return [
          { q: "Where's the share button in Keynote?", a: "Top right of the toolbar, the square with the arrow. I circled it.", at: now - 300_000 },
          { q: "Can you copy the slide titles for me?", a: "Done, all nine titles are on your clipboard.", at: now - 120_000 },
          { q: "What's a good name for this deck?", a: "Try “Tea, Briefly”. Short and it says what it is.", at: now - 30_000 },
        ];
        case "job_get": return JOBS[0];
        case "job_note": return NOTE;
        case "session_note": return null;
        case "settings_get": return { settings: { deepseek_key: "sk-1••••abcd", anthropic_key: "sk-a••••wxyz", provider: "claude", voice_id: "", speech_rate: 0.52, voice_engine: "kokoro", kokoro_voice: 3, voice_speed: 1, openai_key: "", models: { claude: { fast: "claude-haiku-5-5", deep: "claude-opus-5-5" } }, prices: {}, coding: { agent: "codex", models: { codex: "" }, codex_sandbox: "workspace-write", claude_permission: "acceptEdits", dir: "" }, buddy: true, buddy_mode: "idle", can_click: true, fallback: "deepseek:deepseek-flash", shortcut_talk: "ctrl+option", shortcut_dictate: params.get("dictate") ?? "fn+ctrl", sounds: { "agent-done": { volume: 0.6, muted: false, custom: "/Users/me/Library/Application Support/pixie.s41r4j.in/custom-sounds/agent-done.wav" }, "whoosh": { volume: 1, muted: true, custom: "" } }, speak_answers: true, share_screen: true, master_volume: 1, muted: false, onboarded: params.get("tab") !== "welcome", user_name: "", locale: "", apps: { calendar: true, reminders: true }, google_client_id: "1234-abc.apps.googleusercontent.com", google_client_secret: "GOCS••••xyz", auto_update: true, experimental: { connectors: params.get("exp") === "on" }, voice_loudness: "normal", memory: "auto", chat_reset_hour: 0, persona: (params.get("persona") ?? "pix"), spicy: false, canvas_use: "helps" }, provider: "Claude · claude-haiku-5-5", key_hint: "sk-a••••wxyz", active: "claude", effective: { claude: { fast: "claude-haiku-5-5", deep: "claude-opus-5-5" }, openai: { fast: "gpt-5-mini", deep: "gpt-5" }, deepseek: { fast: "deepseek-flash", deep: "deepseek-flash" } }, vision: params.get("novision") ? { talk: false, agents: true } : { talk: true, agents: true } };
        case "permissions_status": if (previewView === "guide") return []; return [
          { id: "microphone", label: "Microphone", why: "Hear you while you hold ⌃⌥.", required: true, state: "granted", restart_hint: false },
          { id: "screen", label: "Screen Recording", why: "See what you're looking at when you ask about it.", required: true, state: "not_granted", restart_hint: true },
          { id: "accessibility", label: "Accessibility", why: "Point at buttons and type into fields for you.", required: true, state: "not_granted", restart_hint: false },
          { id: "speech", label: "Speech Recognition", why: "Turn your voice into text, on this Mac.", required: true, state: "granted", restart_hint: false },
          { id: "files", label: "Desktop, Documents & Downloads", why: "Find and save files where you keep them.", required: false, state: "unchecked", restart_hint: false },
        ];
        case "voices": return { voices: [{ id: "ava", name: "Ava", language: "en-US", quality: "premium" }, { id: "sam", name: "Samantha", language: "en-US", quality: "default" }], default: "ava" };
        case "status": return { helper: true, provider: "DeepSeek · deepseek-flash", browser: false, connectors: [], data_dir: "/Users/me/Library/Application Support/pixie.s41r4j.in", version: "0.2.0" };
        case "models_available": return { prices_at: now - 3_600_000, models: [
          { id: "claude-opus-5-5", name: "Claude Opus 5.5", vision: true, created: now - 9e8, price: { input: 4, output: 20 }, context: 1000000 },
          { id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5", vision: true, created: now - 9.5e8, price: { input: 2, output: 10 }, context: 1000000 },
          { id: "claude-haiku-5-5", name: "Claude Haiku 5.5", vision: true, created: now - 1e9, price: { input: 0.1, output: 0.5 }, context: 1000000 },
          { id: "claude-fable-5-1", name: "Claude Fable 5.1", vision: true, created: now - 2e9, price: { input: 10, output: 50 }, context: 1000000 },
          { id: "claude-opus-5", name: "Claude Opus 5", vision: true, created: now - 5e9, price: { input: 5, output: 25 }, context: 1000000 },
        ] };
        case "prices_refresh": return { models: 120, fetched_at: now };
        case "opencode_status": return { installed: true, version: "opencode v2.2.5", running: true, selected: false, models: [
          { id: "opencode/deepseek-v4.1-flash-free", name: "DeepSeek V4.1 Flash Free", provider: "opencode", free: true, images: true, tools: true, context: 200000 },
          { id: "opencode/glm-5.3-flash-free", name: "GLM 5.3 Flash Free", provider: "opencode", free: true, images: true, tools: true, context: 200000 },
          { id: "opencode/big-pickle", name: "Big Pickle", provider: "opencode", free: true, images: false, tools: true, context: 200000 },
          { id: "deepseek/deepseek-flash", name: "DeepSeek Flash", provider: "deepseek", free: false, images: true, tools: true, context: 1048576 },
        ] };
        case "usage_summary": return { days: 30, requests: 128, input: 1840000, output: 96000, cost: 2.41, unpriced: true, models: [
          { model: "claude-opus-5-5", provider: "claude", requests: 40, input: 520000, output: 16000, voice: 30, job: 10, cost: 2.4, price: { input: 4, output: 20 } },
          { model: "deepseek-flash", provider: "deepseek", requests: 88, input: 1320000, output: 80000, voice: 80, job: 8, cost: 0.1, price: { input: 0.045, output: 0.5 } } ],
          prices_at: now - 3_600_000, providers: ["claude", "deepseek"], all_time: { requests: 412, tokens: 6_420_000, cost: 7.83, since: now - 12 * 86_400_000 },
          by_day: [{ day: new Date().toISOString().slice(0, 10), tokens: 198600, cost: 0.04 }, { day: new Date(Date.now() - 3 * 864e5).toISOString().slice(0, 10), tokens: 52000, cost: 0.01 }] };
        case "coders_status": return { agents: [
          { id: "codex", label: "Codex CLI", installed: true, path: "/opt/homebrew/bin/codex", version: "codex-cli 0.166.0" },
          { id: "claude", label: "Claude Code", installed: true, path: "/opt/homebrew/bin/claude", version: "2.1.318 (Claude Code)" },
          { id: "opencode", label: "opencode", installed: true, path: "/opt/homebrew/bin/opencode", version: "v2.2.5" } ], t3code: true };
        case "stt_status": return { supported: true, installed: params.get("stt") !== "dl", installing: false, done: 0, total: 0, engine: "auto", in_use: true };
        case "stt_install":
        case "stt_remove": return null;
        case "voice_status": return { installed: params.get("voice") !== "dl", ready: true, installing: params.get("voice") === "dl", done: 128_000_000, total: 372_000_000, voices: [{ id: 3, name: "Heart", description: "warm, American (default)" }, { id: 2, name: "Bella", description: "bright, American" }, { id: 16, name: "Michael", description: "relaxed, American" }, { id: 21, name: "Emma", description: "clear, British" }] };
        case "memory_list": return [
          { id: "m1", text: "Prefers short answers without small talk", kind: "preference", source: "said", created: Date.now() - 864e5 * 3, updated: Date.now() - 864e5 * 3, uses: 4, last_used: Date.now() },
          { id: "m2", text: "Works on Pixie, a Rust + Tauri desktop app", kind: "project", source: "learned", created: Date.now() - 864e5, updated: Date.now() - 864e5, uses: 1, last_used: 0 },
          { id: "m3", text: "Their manager is Priya", kind: "person", source: "learned", created: Date.now() - 36e5, updated: Date.now() - 36e5, uses: 0, last_used: 0 },
          { id: "m4", text: "Uses Warp with Claude Code in a split pane", kind: "howto", source: "job", created: Date.now() - 72e5, updated: Date.now() - 72e5, uses: 0, last_used: 0 },
        ];
        case "memory_add": case "memory_update": return { id: "m9", text: String((args as Record<string, unknown>)?.text ?? ""), kind: String((args as Record<string, unknown>)?.kind ?? "other"), source: "you", created: Date.now(), updated: Date.now(), uses: 0, last_used: 0 };
        case "memory_delete": case "memory_clear": return null;
        case "canvas_list": return [{ id: "demo", title: "Signup flow", modified: Math.floor(Date.now() / 1000), shapes: 7 }];
        case "canvas_load": return null;
        case "screen_list": return ["Built-in Retina Display", "LG UltraFine"];
        case "checkup": return [{ name: "Screen and speech helper", ok: true, detail: "answering" }, { name: "Permissions", ok: false, detail: "Accessibility not allowed (Settings → Permissions)" }, { name: "Model", ok: true, detail: "DeepSeek · deepseek-flash answered in 0.9 s" }, { name: "Voice", ok: true, detail: "natural voice installed" }, { name: "Disk space", ok: true, detail: "112.4 GB free" }, { name: "Problems today", ok: true, detail: "none" }];
        case "report_problem": return "Google Chrome";
        case "show_log": return null;
        case "show_notices": return null;
        case "scene3d_get": {
          // ?scene=/@fs/…json: a cleaned scene written by the `write_preview_scene` test (kits).
          const file = params.get("scene");
          if (file?.startsWith("/")) return fetch(file).then((r) => r.json());
          const ring = (n: number, r: number, y: number) => Array.from({ length: n }, (_, i) => [Math.cos((i / n) * 6.283) * r, y, Math.sin((i / n) * 6.283) * r]);
          const helix = (turns: number, r: number, phase: number) => Array.from({ length: 30 }, (_, i) => [Math.cos((i / 29) * turns * 6.283 + phase) * r, (i / 29) * 5 - 2.5, Math.sin((i / 29) * turns * 6.283 + phase) * r]);
          if (params.get("scene") === "machine")
            return { title: "How a gearbox turns", objects: [
              { name: "housing", shape: "box", at: [0, 0, 0], size: [5.2, 2.6, 2.2], color: "grey", label: "Housing", opacity: 0.25, material: "glass", rotate: [0, 0, 0], parent: "", motion: {} },
              { name: "drive gear", shape: "gear", at: [-1.2, 0, 0], size: [2, 0.4, 2], teeth: 14, color: "orange", label: "Drive gear", material: "metal", rotate: [90, 0, 0], opacity: 1, parent: "", motion: { spin: 60, axis: "y" } },
              { name: "driven gear", shape: "gear", at: [1.05, 0, 0], size: [2.6, 0.4, 2.6], teeth: 18, color: "blue", label: "Driven gear", material: "metal", rotate: [90, 10, 0], opacity: 1, parent: "", motion: { spin: -46.7, axis: "y" } },
              { name: "input shaft", shape: "cylinder", at: [-1.2, 0, 1.6], size: [0.3, 2.4, 0.3], color: "white", label: "Input shaft", material: "metal", rotate: [90, 0, 0], opacity: 1, parent: "", motion: {} },
              { name: "output shaft", shape: "cylinder", at: [1.05, 0, -1.6], size: [0.3, 2.4, 0.3], color: "white", label: "Output shaft", material: "metal", rotate: [90, 0, 0], opacity: 1, parent: "", motion: {} },
              { name: "bolts", shape: "cylinder", at: [-2.4, 1.35, 0.9], size: [0.18, 0.12, 0.18], color: "black", label: "", material: "metal", rotate: [0, 0, 0], opacity: 1, parent: "", motion: {}, copies: [[4.8, 0, 0], [0, 0, -1.8], [4.8, 0, -1.8]] } ],
              links: [{ from: "input shaft", to: "drive gear", label: "power in", flow: true }, { from: "driven gear", to: "output shaft", label: "slower, stronger", flow: true }] };
          return { title: "Inside a cell (simplified)", objects: [
            { name: "membrane", shape: "sphere", at: [0, 0, 0], size: [7, 7, 7], color: "teal", label: "Cell membrane", opacity: 0.18, material: "glass", rotate: [0, 0, 0], parent: "", motion: {} },
            { name: "nucleus", shape: "sphere", at: [0, 0, 0], size: [2.4, 2.4, 2.4], color: "purple", label: "Nucleus", opacity: 1, material: "matte", rotate: [0, 0, 0], parent: "", motion: { pulse: { amount: 0.05, period: 2.4 } } },
            { name: "dna", shape: "tube", at: [0, 0, 0], size: [0.12, 0.12, 0.12], color: "yellow", label: "DNA", path: helix(3, 0.45, 0).map((p) => [p[0], p[1] * 0.34, p[2]]), opacity: 1, material: "glow", rotate: [0, 0, 0], parent: "nucleus", motion: { spin: 40, axis: "y" } },
            { name: "mitochondria", shape: "capsule", at: [2.2, 0.6, 0.8], size: [0.6, 1.4, 0.6], color: "orange", label: "Mitochondria", opacity: 1, material: "matte", rotate: [0, 0, 60], parent: "", motion: { bob: { height: 0.15, period: 4 } }, copies: [[-4.4, -1, 0.2], [-1.4, 1.6, -2.6]] },
            { name: "ribosomes", shape: "sphere", at: [0, 0, 0], size: [0.16, 0.16, 0.16], color: "pink", label: "Ribosomes", opacity: 1, material: "matte", rotate: [0, 0, 0], parent: "", motion: {}, copies: [...ring(40, 2.3, 0.4), ...ring(36, 2.7, -0.9), ...ring(30, 2.0, 1.6)] },
            { name: "golgi", shape: "torus", at: [-2, -0.6, 1.2], size: [1.3, 1.3, 1.3], color: "green", label: "Golgi", opacity: 1, material: "matte", rotate: [70, 0, 20], parent: "", motion: {} },
            { name: "vesicle", shape: "sphere", at: [-0.2, -0.6, 2.6], size: [0.4, 0.4, 0.4], color: "blue", label: "Vesicle", opacity: 1, material: "matte", rotate: [0, 0, 0], parent: "", motion: { orbit: { around: [0, -0.6, 0], period: 14 } } } ],
            links: [{ from: "nucleus", to: "golgi", label: "proteins", flow: true }] };
        }
        case "canvas_take_ops": {
          if ((window as unknown as { __tookOps?: boolean }).__tookOps) return [];
          (window as unknown as { __tookOps?: boolean }).__tookOps = true;
          const kind = params.get("draw") ?? "elements";
          // ?draw=/some.json: a draw input from a file (what `make` produced, for a look at it).
          if (kind.startsWith("/")) return fetch(kind).then((r) => r.json()).then((v) => (Array.isArray(v) ? v : [v]).map((input, i) => ({ req: i + 1, canvas: "demo", action: input.action ?? "draw", input })));
          const input =
            kind === "mermaid"
              ? { action: "draw", title: "Signup flow", mermaid: "flowchart LR\n  A[Visit site] --> B{Has account?}\n  B -- yes --> C[Sign in]\n  B -- no --> D[Sign up]\n  D --> E[Verify email]\n  E --> C\n  C --> F((Dashboard))" }
              : { action: "draw", title: "How Pixie answers", elements: [
                    { type: "rectangle", id: "you", x: 40, y: 120, width: 180, height: 80, label: { text: "You ask" }, backgroundColor: "#ffec99", fillStyle: "solid", roundness: { type: 3 } },
                    { type: "rectangle", id: "pixie", x: 320, y: 120, width: 200, height: 80, label: { text: "Pixie looks\nat the screen" }, backgroundColor: "#a5d8ff", fillStyle: "solid", roundness: { type: 3 } },
                    { type: "diamond", id: "need", x: 620, y: 100, width: 180, height: 120, label: { text: "Big job?" } },
                    { type: "ellipse", id: "say", x: 900, y: 40, width: 180, height: 80, label: { text: "Answers out loud" }, backgroundColor: "#b2f2bb", fillStyle: "solid" },
                    { type: "ellipse", id: "agent", x: 900, y: 220, width: 180, height: 80, label: { text: "Starts an agent" }, backgroundColor: "#d0bfff", fillStyle: "solid" },
                    { type: "arrow", x: 0, y: 0, start: { id: "you" }, end: { id: "pixie" } },
                    { type: "arrow", x: 0, y: 0, start: { id: "pixie" }, end: { id: "need" } },
                    { type: "arrow", x: 0, y: 0, start: { id: "need" }, end: { id: "say" }, label: { text: "no" } },
                    { type: "arrow", x: 0, y: 0, start: { id: "need" }, end: { id: "agent" }, label: { text: "yes" } },
                    { type: "text", x: 40, y: 360, text: "Drawn by Pixie · edit anything", fontSize: 20, strokeColor: "#868e96" },
                  ] };
          return [{ req: 1, canvas: "demo", action: "draw", input }];
        }
        case "canvas_done": console.log("canvas_done", JSON.stringify(args)); return null;
        case "update_status":
        case "update_check":
          // The update window shows the real notes of the version in package.json (a separate
          // chunk, loaded only here).
          if (previewView === "update")
            return import("../../../CHANGELOG.md?raw").then(({ default: md }) => {
              const v = params.get("v") ?? "0.8.2";
              const section = md.split(/^## /m).find((p) => p.startsWith(`${v} `)) ?? "";
              const notes = section.split("\n").slice(1).join("\n").trim();
              return { current: "0.8.1", phase: "ready", version: v, notes, error: null, done: 1, total: 1, checked_at: now / 1000, auto: params.get("auto") !== "0", on_quit: false, supported: true };
            });
          return { current: "0.7.0", phase: params.get("update") ?? "up_to_date", version: "0.7.1", notes: "Fixes.", error: null, done: 9_400_000, total: params.get("unknown") ? 0 : 22_800_000, checked_at: Math.floor(Date.now() / 1000) - 600, auto: true, on_quit: false, supported: true };
        case "apps_status": return { supported: true, on: { calendar: true, reminders: true, contacts: false, mail: false }, calendar: "granted", reminders: "granted", contacts: "not_determined", mail: "ask", google: { configured: true, signed_in: params.get("google") === "on", email: "you@gmail.com" } };
        case "connectors_gallery": return { node: true, path: "/Users/me/Library/Application Support/pixie.s41r4j.in/mcp.json",
          custom: [{ id: "my-db", name: "my-db", command: "uvx", args: ["mcp-server-sqlite", "--db-path", "~/data.db"], group: "custom", auth: "custom", added: true, on: true, tools: 6, error: null, env: {}, tool_list: [] }],
          presets: [
          { id: "github", name: "GitHub", group: "work", auth: "token", blurb: "Issues, pull requests, code search and files in your repos, through GitHub's own server.", help: "Create a fine-grained token.", help_url: "https://github.com", fields: [{ key: "GITHUB_PERSONAL_ACCESS_TOKEN", label: "Personal access token", placeholder: "github_pat_…" }], folder: false, added: true, on: true, tools: 41, error: null, env: { GITHUB_PERSONAL_ACCESS_TOKEN: "gith••••a1b" }, args: [], tool_list: [{ name: "search_issues", description: "Search issues" }, { name: "create_pull_request", description: "Open a PR" }, { name: "get_file_contents", description: "Read a file" }, { name: "list_commits", description: "" }] },
          { id: "linear", name: "Linear", group: "work", auth: "browser", blurb: "Find, create and update issues, projects and comments.", fields: [], folder: false, added: true, on: true, tools: null, error: null, env: {}, args: [] },
          { id: "atlassian", name: "Jira & Confluence", group: "work", auth: "browser", blurb: "Search and update Jira issues and Confluence pages.", fields: [], folder: false, added: false, on: false, tools: null, error: null, env: null, args: null, help_url: "https://atlassian.com" },
          { id: "sentry", name: "Sentry", group: "work", auth: "token", blurb: "Look up errors, issues and releases in your Sentry projects.", fields: [{ key: "SENTRY_AUTH_TOKEN", label: "Auth token", placeholder: "sntryu_…" }], folder: false, added: true, on: true, tools: null, error: "sentry: initialize timed out. It said: Error: 401 Unauthorized: invalid token", env: {}, args: [] },
          { id: "notion", name: "Notion", group: "notes", auth: "token", blurb: "Search, read and add pages in the workspaces you share with it.", fields: [{ key: "NOTION_TOKEN", label: "Integration secret", placeholder: "ntn_…" }], folder: false, added: true, on: false, tools: null, error: null, env: {}, args: [] },
          { id: "slack", name: "Slack", group: "notes", auth: "token", community: true, blurb: "Read channels, threads and DMs, and search messages. Posting stays off.", fields: [{ key: "SLACK_MCP_XOXP_TOKEN", label: "User OAuth token", placeholder: "xoxp-…" }], folder: false, added: false, on: false, tools: null, error: null, env: null, args: null, help_url: "https://api.slack.com/apps" },
          { id: "brave", name: "Brave Search", group: "search", auth: "token", blurb: "Private web, news and image search with fresh results.", fields: [{ key: "BRAVE_API_KEY", label: "API key", placeholder: "BSA…" }], folder: false, added: false, on: false, tools: null, error: null, env: null, args: null, help_url: "https://brave.com" },
          { id: "context7", name: "Context7", group: "search", auth: "none", blurb: "Up-to-date docs and code examples for libraries and frameworks.", fields: [], folder: false, added: false, on: false, tools: null, error: null, env: null, args: null, help_url: "https://context7.com" },
          { id: "files", name: "A folder", group: "files", auth: "folder", blurb: "Read and write files in one folder you choose.", fields: [], folder: true, added: false, on: false, tools: null, error: null, env: null, args: null }
        ] };
        case "resources_report": return { root: "", pack: "local", sounds: 37, missing: [] };
        default: return null;
      }
    },
    { shouldMockEvents: true },
  );

  // Script a scene per view.
  const ev = (kind: string, payload: unknown, delay: number, job_id: string | null = null) =>
    setTimeout(() => emit("pixie://event", { kind, job_id, payload }), delay);
  // scripts/shots: events sent in by the screenshot script instead of the demo below.
  (window as unknown as { __previewEmit: typeof ev }).__previewEmit = ev;
  if (previewView === "panel") {
    if (mode === "listening" || mode === "dictating") {
      ev("mic.partial", { text: "where's the share button in this" }, 200);
      let t = 0;
      const tick = () => {
        emit("pixie://event", { kind: "mic.level", job_id: null, payload: { level: 0.3 + 0.6 * Math.abs(Math.sin(t++ / 3)) } });
      };
      setInterval(tick, 60);
    }
    if (mode === "thinking" || mode === "answer") {
      ev("turn.start", { turn: 0, text: "Where's the share button in Keynote?" }, 100);
      ev("turn.tool", { turn: 0, name: "highlight", input: { label: "Share" } }, 300);
    }
    if (mode === "answer") {
      ev("turn.tool_done", { turn: 0, name: "highlight", ok: true, summary: "" }, 500);
      ev("speech.segment", { id: "s1", text: "It's the square with the arrow, top right of the toolbar.", turn: 0 }, 600);
      ev("speech.segment", { id: "s2", text: "I've circled it for you.", turn: 0 }, 700);
      ev("speech.word", { id: "s1", at: 10, len: 6 }, 900);
      if (params.get("note")) ev("session.note", { doc: { title: "", pages: [{ name: "", blocks: [{ type: "answer", text: "Share → Export To → PDF…", attrs: { big: "⌘⇧E" } }] }] } }, 800);
    }
    if (mode === "toast") ev("toast", { text: "Desk Pick is ready", kind: "done", job: "a" }, 100);
  }
  if (previewView === "overlay" && params.get("scripted")) {
    ev("overlay.screen", { screen: { frame: { x: 0, y: 0, w: window.innerWidth, h: window.innerHeight }, top_inset: 34, notch_width: 185, scale: 2 }, window: { x: 0, y: 0, w: window.innerWidth, h: window.innerHeight }, origin: { x: 0, y: 0, w: window.innerWidth, h: window.innerHeight } }, 0);
  } else if (previewView === "overlay") {
    ev("overlay.screen", { screen: { frame: { x: 0, y: 0, w: window.innerWidth, h: window.innerHeight }, top_inset: 34, notch_width: 185, scale: 2 }, window: { x: 0, y: 0, w: window.innerWidth, h: window.innerHeight }, origin: { x: 0, y: 0, w: window.innerWidth, h: 900 } }, 50);
    ev("buddy.cursor", { x: 300, y: 200 }, 100);
    ev("speech.start", { id: "b1" }, 200);
    ev("overlay.highlight", { rect: { x: 560, y: 120, w: 150, h: 36 } }, 300);
    ev("overlay.draw", { ops: [{ kind: "circle", x: 140, y: 330, w: 200, h: 48 }, { kind: "underline", x: 520, y: 420, w: 260, h: 20 }, { kind: "arrow", x: 860, y: 480, to_x: 720, to_y: 180 }] }, 500);
  }
  if (previewView === "guide") ev("guide.show", { perm: "accessibility", app: "/Applications/Pixie.app", icon: "" }, 150);
  if (previewView === "settings" && params.get("tab")) ev("settings.tab", { tab: params.get("tab") }, 300);
  if (previewView === "note") location.hash = params.get("side") === "chats" ? "job=chats:c3" : "job=a";
  document.documentElement.classList.add("preview");
  if (params.get("static")) document.documentElement.classList.add("static");
}
