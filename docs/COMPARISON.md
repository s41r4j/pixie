# Pixie and HeyClicky, side by side

Two parts: what the code shows today (checked by searching this repo on 2026-12-12), and a test
plan to run on a real Mac with both apps, so "better" rests on numbers.

HeyClicky facts come from its public changelog, website and the metadata of its Mac app (v1.1.2
build). Nothing here comes from running or decompiling it.

## 1. What this repo has, and what it lacks

| Area | HeyClicky (per its changelog) | Pixie today (from the code) |
|---|---|---|
| Hold a key, talk, spoken answer | Yes | Yes (`hotkey.rs`, `session.rs`) |
| Own speech to text | Cloud models, 117 languages for dictation | Two engines (`stt.rs`): the system recogniser for the language set in Settings → Voice (works for other languages on Mac), and Pixie's own on-device model, which is **English only** and is used only for English. Not measured against HeyClicky on non-English speech |
| Pointing and marks timed to speech | Yes, anchored to the page when it scrolls | Marks timed to the voice (`narrate.rs`); **no scroll anchoring** |
| Drawing, 2D and 3D | Yes | Excalidraw canvas, 3D scenes and 41 kits (`canvas_kit.rs`, `scene3d.rs`, `kits.rs`) |
| Background jobs | Named, resumable, Stop, Retry, 20-minute idle stop | Jobs with plan, progress, ask, cancel (`jobs.rs`); Retry, plain error messages and a 30-minute idle stop added; **no names** |
| Repeating tasks ("every Monday at 9") | Yes (Mac) | `routines.rs` (added after this audit, shipped in 0.8.4): the `routine` tool adds, lists, pauses and removes them, with a list in Settings → Routines; a 30 s clock starts due ones as background jobs. Unit-tested, **not yet tried live** |
| Suggestions and next-step pills | Yes | **None found** |
| Coding agents as the chat model | Claude Code, Codex, OpenCode and any ACP agent | Since 0.8.4: Claude Code, Codex CLI, opencode and ACP agents (`harness.rs`, `acp.rs`, `opencode.rs`). Claude Code, Codex and opencode (over ACP) tried end to end with tool calls |
| Computer control | Mouse and typing, with permission | `mac_step` (click, type, UI tree) with a risky-action check (`safety.rs`) |
| "Always approve" that sticks | Yes | Partly: an Allow for a button or menu choice covers the same action for 5 minutes (`safety.rs`, memory only). Typed commands and messages always ask |
| Skills / app know-how | About 100 | 18 playbooks in `skills/` (5 original, 13 added after this audit: files, spreadsheets, writing, code review, git, summaries, translation, planning, learning, troubleshooting, data analysis, shopping research, meeting notes) plus MCP connectors |
| Browser | Chrome extension on the Web Store | Native-messaging bridge (`browser.rs`, `native-host`); Windows pending |
| Memory | Day to day, preferences | Daily chat, running summary, long-term notes (`memory.rs`) |
| Updates | Sparkle, hourly check, installs when idle | Signed GitHub updates, 6-hourly check, installs when idle |
| Crash reports | Sentry, PLCrashReporter, PostHog | Local crash note and "Report a problem"; **nothing sent** by design |
| Windows / Linux | Windows shipped | Built in CI; **never tried on a real machine** (CHECKLIST.md) |
| Price | Free / Pro $16–20 / Max $80–100 | Free, MIT, your own keys |

### Where Pixie can honestly claim an edge
Open source; local-first speech and voice; no account or usage limits; nothing leaves the
computer except the model calls you configure; self-healing settings; a canvas for diagrams.

### Biggest gaps, in the order they likely matter
1. On-device speech in other languages (Pixie's own model is English only; other languages rely on the system recogniser).
2. Named jobs (routines and the idle stop now exist, untried live).
3. A longer-lived "always approve" (today it lasts 5 minutes).
4. Marks that stay anchored when a page scrolls.
5. More skills (18 against about 100) and a Chrome extension on the Web Store.
6. A real-machine pass on Windows and Linux.

## 2. Test plan (run both apps on the same Mac, same network, same hour)

Setup: macOS 14.2+; same display and same front app for each pair; sign HeyClicky in on its free
plan, and give Pixie the model you normally use. Close other heavy apps. Run each task 5 times per
app and record every run; the median hides one bad run, so keep the worst too.

| # | Task | What to record |
|---|---|---|
| 1 | Say "what's on my screen?" on a busy desktop | Time from key-up to first spoken word; correct or not |
| 2 | In Safari on a long page, ask "where do I click to sign in?" | Did the mark land on the right control (yes/no); time to mark |
| 3 | Same, then scroll the page | Does the mark stay with its target (yes/no) |
| 4 | In System Settings, ask for "turn on Dark Mode" and let it act | Success (yes/no); steps; wrong clicks |
| 5 | Dictate a 30-word sentence into TextEdit | Words wrong; time from key-up to final text |
| 6 | Dictate the same sentence in another language you speak | Words wrong, or "not supported" |
| 7 | "Explain how DNS works" with a diagram | Time to first visual; was it correct and readable |
| 8 | Start a 5-minute research job, then ask a follow-up | Finished (yes/no); follow-up used earlier work (yes/no) |
| 9 | Turn the Wi-Fi off mid-job, then on | What the app says; does Retry work |
| 10 | "Every Monday at 9 check my downloads folder" | Supported (yes/no) |
| 11 | Leave the app idle for 1 hour on battery | Battery % used (Activity Monitor → Energy, or `pmset -g batt`) |
| 12 | Launch cold: quit, start, ask one question | Seconds until it answers; peak memory (Activity Monitor) |

Pixie's side of tasks 1, 5 and 8 is timed for you: Settings → About → Speed shows the median and
slowest-tenth for each stage. For HeyClicky, use a screen recording and read the times from it.

### Results sheet (copy this)

| # | Pixie median | Pixie worst | HeyClicky median | HeyClicky worst | Notes |
|---|---|---|---|---|---|
| 1 | | | | | |
| 2 | | | | | |
| 3 | | | | | |
| 4 | | | | | |
| 5 | | | | | |
| 6 | | | | | |
| 7 | | | | | |
| 8 | | | | | |
| 9 | | | | | |
| 10 | | | | | |
| 11 | | | | | |
| 12 | | | | | |

Rule for calling a winner: a task counts only if it was run 5 times each, on the same day. Where
the gap is under 20% or the runs overlap, call it a tie.
