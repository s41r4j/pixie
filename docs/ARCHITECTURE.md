# Pixie architecture (0.8)

Pixie's code and binary are still called `Pixie` (identifier `pixie.s41r4j.in`).

```
                 ┌──────────────── Pixie.app (Tauri, Rust) ────────────────┐
 hold ⌃⌥ ──────▶ │ hotkey poll (20 ms) ─▶ session (voice loop) ─▶ llm::Provider ─│──▶ Claude / OpenAI /
                 │        │                    │  tools::run (tool loop)          │     DeepSeek
                 │        ▼                    ▼                                  │
                 │  panel · overlay · shelf · guide (made at launch)             │
                 │  settings · note · canvas (made when opened, freed on close)  │
                 │        ▲                    │                                  │
                 │   events (pixie://event)     jobs (workspace, note.md)    │
                 └─────────┬───────────────────────────┬──────────────┬─────────┘
                    JSON lines (stdio)          unix socket         stdio JSON-RPC
                           ▼                           ▼                ▼
                 pixie-helper (Swift)    native host ⇄ extension   MCP servers
                 Speech · AVAudioEngine ·     (same binary, Chrome      (mcp.json)
                 ScreenCaptureKit+Vision ·     native messaging)
                 AVSpeechSynthesizer · AX ·
                 WebKit PDF · PDFKit text

 pixie-voice (C, sherpa-onnx): Kokoro WAV synthesis on macOS
 Caramel-2 (Python, MLX): 48 kHz PCM streamed to the Swift helper on Apple Silicon
 Windows / Linux: no Swift helper; src-tauri/src/native/ answers the same commands in-process
   (Windows: GDI capture, Windows OCR, UI Automation, SendInput, WinRT speech in and out;
    Linux: grim/scrot, tesseract, xdotool, espeak-ng)
```

## Voice turn

1. **⌃⌥ down**: interrupt anything in flight (barge-in), open the notch (`agent-launch`), start
   `listen_start` (on-device Speech when available, mic level meter) and, in parallel, a
   screenshot of the screen under the pointer with OCR lines and the frontmost window's
   controls (`e1`, `e2`… with frames). Our windows are excluded from capture.
2. **⌃⌥ up**: `listen_stop` → final transcript. Empty → "didn't catch that".
3. Prompt (`crates/core/src/prompt.rs`, golden-tested), ordered for prompt caching: tools →
   system prompt with only what stays the same (identity → persona → mode → policy → stable
   environment → plan/note → the job → final contract) → history → the newest user message, which
   starts with `prompt::context`: RIGHT NOW (time, front app, window) and, for voice, the screen
   description (`Capture::describe_for`: the 30 controls and 40 text lines that match the request
   or sit nearest the pointer; `look full=true` for all). Questions with no screen words skip the
   screen (`screen::about_screen`). On Claude, `cache_control` marks the last tool, the system
   prompt and the end of history, plus automatic caching for the turn's own steps
   (`AnthropicProvider::cache_marks`). Screenshot (1280 px wide) attached when the model takes
   images and screen sharing is on. Usage records uncached, cache-read and cache-write tokens and
   prices each at its own rate (`usage.rs`). Jobs cap a tool result at 20k characters and stub
   results older than the last 6 steps from step 15, every 10 steps (`agent.rs`).
4. `SpeechStream` cuts the streamed answer into phrases and routes them through
   `speech.rs` to the selected engine. Kokoro warms when the user starts talking.
   `pixie_voice::say` expands numbers and symbols and produces phonemes for Kokoro's
   sidecar. The helper plays the resulting WAV and estimates `speak_word` events from
   its duration. The system voice uses native speech events. Caramel-2 streams PCM and
   emits phrase start and end events. Pixie uses the system voice when the selected
   engine is unavailable.
5. Tools during the turn: `highlight`, `draw` (overlay), `mac_step` (AX), `note`/`note_answer`
   (the paper card), `start_job`, web, device, browser, apps, connectors, `canvas` (Excalidraw,
   used on its own when it helps; Settings → General → Drawing), `memory`, `pixie` and `look`.
   ≤ 12 steps. Computer use over several steps (`screen.rs`): every `mac_step` action ends with the
   helper's `screen_state` (Accessibility only: app, window, focused field, controls, text), which
   replaces `last_capture` so clicks snap to the newest screen. Control ids are Pixie's, not the
   helper's: `screen::stabilize` keeps the same id for the same control (kind + label + frame,
   or the only one of its kind and label) for the whole request and reports ids that went away;
   on the Mac an id is pressed at its current position (`press_point`).
6. Today's chat carries on all day (last 12 turns in full, older ones summarised). The notch collapses
   7 s after speech ends unless hovered.

## Caramel-2 and interface audio

- On Apple Silicon, `caramel.rs` starts a persistent Python/MLX worker the first time
  Caramel-2 is used and unloads it after two idle minutes. `resources/caramel/worker.py`
  sends 48 kHz mono PCM over JSON lines. The Swift helper plays buffers through
  `AVAudioEngine` and applies playback rate and gain. Stop invalidates queued speech
  and interrupts playback and active synthesis.
- Spoken Caramel-2 turns can carry a `[[tone serious]]`-style tag before a point.
  `narrate.rs` filters those tags out of displayed text, history and speech input.
  `SpeechStream` starts a new phrase at a tone boundary and passes one of five styles
  to MLX. Each Caramel-2 phrase runs its pointer and drawing cues at playback start.
- Selecting Caramel-2 in Settings → Voice starts `caramel_install.rs` when files are
  missing. The installer downloads the release runtime from GitHub and the five model
  files from a pinned Hugging Face revision. It verifies the expected sizes and SHA-256
  digests in a staging directory, then moves the install into
  `<app_data>/voices/caramel-2-v1`. During installation or after a playback failure,
  the system voice handles subsequent phrases.
- The sound bus in `crates/voice` plays interface sounds by slot from the resource
  manifest. The acoustic notch pair uses `agent-launch` and `agent-close`. Slot names
  keep user sound files, gains and mute settings associated with the same events.

## opencode as the model

`src/opencode.rs`. When Settings picks opencode, `opencode::run_agent` replaces Pixie's tool
loop: one `opencode serve` (own `XDG_CONFIG_HOME` and `OPENCODE_DB`, random password, a shell
watcher that ends it with Pixie, stopped after 10 idle minutes), one session per turn or job run
with agent `pixie` (opencode's tools denied), Pixie's system prompt as the session's
instructions entry, earlier turns and the screenshot in the prompt. Pixie's tools are served
back over a localhost HTTP MCP endpoint with a bearer token; each call is routed by opencode's
session id to that turn's `ToolCtx` and run by `pixie_tools::execute`. Text streams from
`/api/event`; usage goes to usage.jsonl. `OpencodeProvider` answers plain text calls
(summaries, memory) through `/api/experimental/generate/text`.

## Other models, routines and shared context (0.8.4)

- `harness.rs` runs Claude Code or the Codex CLI as the model; `acp.rs` speaks the Agent Client
  Protocol to other coding agents, as the model or as a `delegate` helper.
- `routines.rs`: a 30 s clock starts due routines as background jobs.
- `context.rs`: read-only copies of today's chat, memory and recent jobs in `~/.pixie` for coding
  agents (`share_context`).

## Jobs

`<app_data>/jobs/<id>/{note.md, output/, tmp/, inbox/, AGENTS.md, state.json}`. The job runs
the same tool loop with the job prompt (≤ 60 steps, deeper effort), emits plan/progress/note
events, can `ask_user` (card turns amber, sound, toast), and ends with the report blocks
(`DONE_TITLE`, `NEXT_ACTIONS`, `ARTIFACTS`, `LEARNED`, parsed by `crates/core/src/report.rs`).
`LEARNED` lines go to `<app_data>/memory.md` and come back in the environment block. Follow-ups
from the note window continue the same conversation.

## Hard rules in code

- Path denylist (`.ssh`, `.gnupg`, `Library/Keychains`, `.aws`, `.config/gh`, `.env*`), checked
  on the literal and symlink-resolved path, before any read; `bash` commands naming them are
  refused (`crates/tools/src/guard.rs`).
- `device_save_file` never overwrites (` 2`, ` 3`, …). `write`/`edit` only inside the job
  folder or temp.
- `bash`: job cwd, 300 s default timeout, 50 KB output cap.
- Background jobs can't click around (`mac_step` only `open`); password fields are never typed
  into by the extension; secure input pauses screen capture.

## Updates and experiments

- `updates.rs`: tauri-plugin-updater against `releases/latest/download/latest.json` (minisign
  public key in `tauri.conf.json`; CI signs with the repo secrets). Checks 25 s after launch and
  every 6 h; keeps the verified download in memory and, at a quiet moment (or at once after Check
  now), opens the `update` window (`views/Update.tsx`): Install and Relaunch, Install on Quit
  (also what closing it means), Skip This Version (`rollback::skip`). Notes are `latest.json`'s,
  i.e. the version's CHANGELOG section. A waiting download installs at quit.
- `settings.experimental` holds per-feature switches: `connectors`, and `3d` (`scene3d.rs`: the
  `scene3d` tool, a `scene` window running `views/Scene3D.tsx` with Three.js, lazy-loaded, drawing
  only while something moves). The Excalidraw canvas in `canvas.rs`, files in
  `<app_data>/canvases/`, graduated in 0.7.6 and replaced the old board.
- Narrated drawing (`narrate.rs`): marks inside the answer text (`[[circle e12]]`,
  `[[arrow e3 e7]]`, `[[3d heart]]`) are cut out of the stream in `speech.rs`, replaced by
  private-use stand-ins so the sentence splitter knows their sentence, and run on that
  utterance's `speak_start` (at once when nothing is spoken). They go through
  `overlay::highlight` / `overlay::draw`, so they snap to the same controls as the tools.
- Self-healing (`heal.rs`): the logger tees to `<app_data>/logs/pixie.log`; a panic hook writes
  `logs/crash.txt`, picked up on the next launch (a toast, and a problems entry); settings and
  memory are written with `save_safely` (temp file + rename + `.last-good` copy) and read with
  `load_safely` (a damaged file is set aside as `.damaged` and the copy restored);
  `heal::note` keeps `issues.md`; `myself::checkup` and `open_report` back the `pixie` actions
  checkup / issues / report and Settings → About → Health. Reports open
  `github.com/s41r4j/pixie/issues/new?title=&body=` in their browser, redacted (`heal::redact`);
  nothing is posted by Pixie.
- Watchdogs (`watchdog.rs`): every 30 s pings the helper (twice, 8 s), checks the voice server
  for sentences waiting 40 s with no output (`kokoro::hung`) and pings each connector (`ping`,
  silence only counts); a hung part is restarted, three in five minutes and it's left alone
  (`judge`). Every 5 s: the hotkey poller's heartbeat (`hotkey::since_tick`, a replacement poller
  takes over by generation) and notch modes nothing drives any more (`stuck_after`). Helper
  errors that mean a permission is off go through `watchdog::helper_error`: toast, open the
  pane, poll for it to come back.
- Pointing (0.8.2, `overlay.rs`, `screen.rs`, `narrate.rs`): numbers from the model are tried as
  screen points and, when it saw the screenshot, as image pixels; whichever snaps to a real control
  or text line wins (`snap_scored`). Names go through `screen::norm` (case, punctuation, OCR's I/l/1
  and 0/O) and match by most of their words. Marks carry the number of words before them
  (`narrate::placed`) and fire on the voice's `speak_word` events two words early, so the pointer
  arrives as the thing is named. The helper sets `AXManualAccessibility` on the front app once so
  Chromium and Electron build their page's Accessibility tree.
- Exact clicks and asking first (0.8.1): the helper keeps each snapshot's AX elements by
  generation (`gen`, last 8), marks controls whose middle is outside their scroll areas, window or
  every screen as `hidden`, and answers `element` (live frame, hidden, covered), `scroll_to`,
  `press_element`, `hit_test` and `activate`. `buddy::live_target` resolves an id to the live
  control before a click or press; points are clicked as given. `safety.rs` decides what's risky
  (labels, keys, typed commands) and asks in a system dialog before it happens.
- Idle cost (0.8.1): the overlay's frame loop stops once the buddy has settled on a still pointer
  and `wake` restarts it (any event, or a mode leaving "follow"). `emit` sends the fast events
  only where they're drawn (`only_for`: `buddy.cursor` to the overlay, `mic.level` to the panel
  and Settings, `speech.word` to the panel); `onEvent` listens as the current window so both the
  broadcast and the targeted events arrive. The poll thread sleeps 40 ms instead of 20 after 3 s
  with no modifier held and the pointer still (`hotkey::pace`). The helper's `capture` runs the
  JPEG, OCR and AX snapshot in parallel and returns `took_ms`; `session` logs stage times.
- Pixie's speech to text (0.8.1, `crates/stt` + `stt.rs`): `ffi.rs` loads sherpa-onnx's C API at
  runtime (structs mirror the vendored v2.0.1 header; sizes are asserted in a test). The
  recogniser runs as a child of the same program (`pixie --stt-engine <runtime> <model>`,
  `engine.rs`): audio frames in on stdin, JSON lines out, so a bad library can't crash the app
  and the model stays loaded for 10 minutes. `stt.rs` reads the microphone with cpal, resamples
  to 16 kHz mono, pipes it, and sends each new text to `live_type_update` (Swift helper on the
  Mac, `native::live` elsewhere), which types only the changed end (`text::keystrokes`).
  `session.rs` picks it with `stt::wanted` and falls back to the helper's `listen_*`.
- Canvas kit (0.8.1, `canvas_kit.rs`): `canvas` draw with `make` is laid out in Rust into plain
  Excalidraw skeletons (pure, unit-tested), then drawn like any elements. `edit` is applied in
  the window (`applyChanges` in `Canvas.tsx`); `[[canvas id]]` marks go through `narrate.rs` to
  `canvas::focus`.
- 3D (0.8.1, `Scene3D.tsx`, `scene3d.rs`): `sanitize` bounds everything the window draws. Each
  object is a pivot group (parts nest by `parent`); copies are one InstancedMesh. Frames are
  drawn on demand (at most 60 a second); shadows update only on frames where something moved.
  Since 0.8.2 the window is destroyed on close (not hidden), drops quality after 30 slow frames
  (past the first 10, which compile shaders), pauses motion after 60 s untouched, and rebuilds
  from `scene3d_get` after `webglcontextrestored`.
- Ready-made 3D models (0.8.3, `kits.rs`): `{"name", "kit"}` in a `scene3d` show is expanded by
  `sanitize` into plain objects before cleaning: the body (named as asked, `kit` set) and its
  parts (`<name> <part>`, `parent` the body or another part, `detail: true`, `of` the body).
  Kits are written in kit space (y up, front +z, standing on the base point; parts relative to
  their parent's centre); `scale` multiplies every length, and copies of a rotated part are
  turned into its own frame (`unrotate`). The window shows a detail label only when lit or
  exploded, puts a kit's label above the whole model, and fades a kit's body as it explodes.
  `write_preview_scene` (an ignored test) writes a cleaned scene for `?preview=scene&scene=`.
- Locks (0.8.2, `pixie_core::sync::LockOk`): `lock_ok()` instead of `.lock().unwrap()`, so a
  panic while a lock is held doesn't make every later lock panic too.
- App ID (`rename.rs`): up to 0.8.0 the ID was `com.openclicky.app`; since 0.8.1 it's `pixie.s41r4j.in`
  and the program is `pixie`. `move_data` renames the old data folder to the new one before
  anything opens it and leaves a symlink (a junction on Windows) at the old path; the browser
  bridge removes the old host registration.
- Rollback (`rollback.rs`, macOS): `keep_current` copies the bundle to `<app_data>/previous`
  before `update.install`; `launches.json` counts launches that end within a minute without
  Quit; the third in a row on the version an update brought swaps the copy back from a detached
  shell after Pixie exits, and `skip-version` keeps the updater from offering it again.
- Agents' processes (`pixie_tools::children`): `bash` and coding agents spawn in their own
  process group, listed in `<app_data>/agents.pids`; dropped guards end a stopped command's whole
  group, Quit ends all, and the helper ends the listed groups when its stdin closes.
- Several screens (0.8.0): `panel::pinned_screen` / `home_screen` place the notch by the
  `notch_screen` setting; `AX.snapshot` widens its screen filter to the front window's frame when
  the window crosses the edge; `look` in Live mode defaults to `display=window`; the capture lists
  the front app's off-screen windows (`AX.elsewhere`), used only by `session::desktops_line`.
- Type as you speak (`LiveTyper` in the helper): `listen_start live_type` checks a text field has
  focus; each partial is diffed against what's typed (backspaces, then unicode key events from a
  private event source so held dictate keys don't apply); `live_type_finish` swaps in the tidied
  text; a focus change stops it.
- Several screens (`screen.rs`): `displays()` lists named screens (a main-thread hop, no
  capture); `screens_line` adds one RIGHT NOW line only when there's more than one;
  `look display=…` resolves a screen and the helper's `capture` takes an `at` point.
- Personalities: `settings.persona` adds a STYLE block after the identity in `prompt.rs` (Pix adds
  nothing; jobs never get one); faces are `brand-face-*` icons, read by `lib/persona.ts`.

## Decisions (simplest behaviour-preserving option; what's next)

| Topic | Choice | Next |
|---|---|---|
| Native APIs | Swift helper sidecar over JSON lines on macOS; in-process native layer on Windows/Linux | none |
| STT / TTS | Apple Speech (on-device where the language supports it); Kokoro (local) or the system voice for answers | Streaming cloud STT/TTS adapters |
| Models | Anthropic Messages for Claude and DeepSeek, an OpenAI client, live model lists with prices | none |
| Hotkey | Polling `CGEventSourceFlagsState` (no permission needed) | Event tap to swallow keys |
| Notch window | Transparent borderless NSWindow over the menu bar; click-through except the drawn shape (`hit.rs`) | NSPanel subclass |
| Web search | DuckDuckGo HTML, Bing fallback (no key) | Pluggable search API |
| Browser | `chrome.scripting` + DOM refs; the app binary doubles as native host | CDP for trusted input; Windows registration |
| Connectors | MCP stdio servers from `mcp.json`, plus a gallery | HTTP transport + OAuth sign-in UI |
| Memory | Webviews only for windows in use; voice model unloads after 5 quiet minutes | none |

See [ROADMAP.md](ROADMAP.md) for what's open.

## Tests (`npm test`)

note DSL parser · report parser · prompt goldens per mode · path denylist + never-overwrite ·
tool loop against a scripted provider · SSE accumulator · provider config · MCP client against a
fake stdio server · native-messaging framing · notes ops · web parsing · hotkey chords ·
sentence splitter · dotenv · skills loader · resource slots · audio bus.
