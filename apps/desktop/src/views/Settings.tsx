// Settings + first-run welcome: permissions, the model key, voice, sounds, connectors.
import { MemoryPanel } from "./SettingsMemory";
import { RoutinesPanel } from "./SettingsRoutines";
import { PERSONAS, personaOf } from "../lib/persona";
import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, IS_MAC, MACHINE, onEvent, OS, slotUrl, type CheckItem, type UpdateStatus, type PermissionInfo, type PermState, type ResourcesReport, type Settings as SettingsT, type SettingsView, type Voice } from "../lib/bridge";
import { Glyph, Mark, Wordmark } from "../components/Mark";
import { CodingPanel, ModelsPanel, UsagePanel } from "./SettingsModels";
import { AppsPanel, ConnectorsPanel } from "./SettingsApps";
import { chordLabel, Kbd, PRESETS, useShortcuts } from "../lib/keys";

type Tab = "welcome" | "general" | "setup" | "ai" | "usage" | "coding" | "voice" | "sounds" | "memory" | "routines" | "apps" | "connectors" | "experimental" | "about";

const PILL: Record<PermState, { text: string; tone: "ok" | "warn" | "muted" }> = {
  granted: { text: "Allowed", tone: "ok" },
  denied: { text: "Off", tone: "warn" },
  restricted: { text: "Blocked by policy", tone: "warn" },
  not_determined: { text: "Not asked yet", tone: "muted" },
  not_granted: { text: "Not allowed", tone: "warn" },
  unchecked: { text: "Not checked", tone: "muted" },
};

function PermRow({ p, onChange }: { p: PermissionInfo; onChange: () => void }) {
  const [busy, setBusy] = useState(false);
  const pill = PILL[p.state];
  const granted = p.state === "granted";
  return (
    <li className={`row ${granted ? "row--ok" : ""}`}>
      <div className="row__text">
        <div className="row__label">
          {p.label}
          {!p.required && <span className="row__opt">optional</span>}
        </div>
        <div className="row__why">{p.why}</div>
        {(p.id === "screen" || p.id === "accessibility") && !granted && (
          <div className="row__hint">
            Turn Pixie on in System Settings
            {p.restart_hint && (
              <>
                , then{" "}
                <button className="btn--inline" onClick={() => api.relaunch()}>
                  relaunch
                </button>
              </>
            )}
            . Still off?{" "}
            <button
              className="btn--inline"
              onClick={async () => {
                await api.resetPermission(p.id).catch(console.error);
                onChange();
              }}
            >
              Reset
            </button>
          </div>
        )}
      </div>
      <div className="row__side">
        <span className={`pill pill--${pill.tone}`}>{pill.text}</span>
        {!granted && (
          <div className="row__actions">
            <button
              className="btn btn--primary"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                try {
                  await api.requestPermission(p.id);
                  if (p.id === "screen" || p.id === "accessibility") api.guideShow(p.id);
                } finally {
                  setBusy(false);
                  onChange();
                }
              }}
            >
              {p.state === "unchecked" ? "Check" : "Allow"}
            </button>
            <button
              className="btn btn--link"
              onClick={() => {
                api.openPermissionSettings(p.id);
                if (p.id === "screen" || p.id === "accessibility") api.guideShow(p.id);
              }}
            >
              Open Settings
            </button>
          </div>
        )}
      </div>
    </li>
  );
}

function usePermissions() {
  const [perms, setPerms] = useState<PermissionInfo[]>([]);
  const refresh = useCallback(() => {
    api.permissions().then(setPerms).catch(console.error);
  }, []);
  useEffect(() => {
    refresh();
    const t = window.setInterval(() => document.visibilityState === "visible" && refresh(), 1500);
    window.addEventListener("focus", refresh);
    return () => {
      clearInterval(t);
      window.removeEventListener("focus", refresh);
    };
  }, [refresh]);
  return { perms, refresh, ready: perms.length > 0 && perms.filter((p) => p.required).every((p) => p.state === "granted") };
}

function Permissions() {
  const { perms, refresh } = usePermissions();
  if (!IS_MAC)
    return (
      <div className="stack-gap">
        <div className="banner banner--muted">
          {OS === "windows"
            ? "Windows doesn't ask apps for screen or accessibility access, so there's nothing to switch on here."
            : "Linux doesn't ask apps for these. Pixie uses grim or scrot for screenshots, tesseract for reading text and xdotool for clicks, if they're installed."}
        </div>
        {OS === "windows" && (
          <ul className="rows">
            {[
              ["Microphone", "Privacy & security → Microphone → let desktop apps use your microphone.", "ms-settings:privacy-microphone"],
              ["Speech recognition", "Privacy & security → Speech → Online speech recognition on. Windows turns your voice into text with it.", "ms-settings:privacy-speech"],
            ].map(([label, why, url]) => (
              <SRow key={url} sid={`perm_${label}`} label={label} why={why}>
                <button className="btn btn--ghost" onClick={() => api.openTarget(url)}>Open Settings</button>
              </SRow>
            ))}
          </ul>
        )}
      </div>
    );
  return (
    <ul className="rows">
      {perms.map((p) => (
        <PermRow key={p.id} p={p} onChange={refresh} />
      ))}
    </ul>
  );
}

const PROVIDER_QUICK = [
  { id: "claude", name: "Claude", field: "anthropic_key" as const, placeholder: "sk-ant-…", where: "console.anthropic.com" },
  { id: "openai", name: "OpenAI", field: "openai_key" as const, placeholder: "sk-…", where: "platform.openai.com" },
  { id: "deepseek", name: "DeepSeek", field: "deepseek_key" as const, placeholder: "sk-…", where: "platform.deepseek.com" },
];

/** Onboarding: pick a provider, paste its key, test it. (Full control lives in Settings → Models.) */
function QuickBrain({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const current = view?.settings.provider || (view?.provider?.startsWith("Claude") ? "claude" : view?.provider?.startsWith("OpenAI") ? "openai" : view?.provider?.startsWith("DeepSeek") ? "deepseek" : "claude");
  const [pick, setPick] = useState(current);
  const p = PROVIDER_QUICK.find((x) => x.id === pick) ?? PROVIDER_QUICK[0];
  const [key, setKey] = useState("");
  const [test, setTest] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => setKey(view?.settings[p.field] ?? ""), [p.field, view]);
  return (
    <div className="stack-gap">
      <div className="choice-cards">
        {PROVIDER_QUICK.map((x) => (
          <button key={x.id} className={`choice ${pick === x.id ? "choice--on" : ""}`} onClick={() => setPick(x.id)}>
            <b>{x.name}</b>
            <span>{view?.settings[x.field] ? "key set" : `key from ${x.where}`}</span>
          </button>
        ))}
      </div>
      <label className="field">
        <span>{p.name} API key</span>
        <input type="password" placeholder={p.placeholder} value={key} onChange={(e) => setKey(e.target.value)} />
      </label>
      <div className="row-actions">
        <button
          className="btn btn--primary"
          disabled={!key.trim()}
          onClick={async () => {
            setTest({ ok: true, text: "checking…" });
            try {
              onSaved(await api.setSettings({ [p.field]: key.trim(), provider: p.id } as Partial<SettingsT>));
              setTest({ ok: true, text: await api.providerTest() });
            } catch (e) {
              setTest({ ok: false, text: String(e) });
            }
          }}
        >
          Save and test
        </button>
        {test && <span className={test.ok ? "ok-text" : "bad-text"}>{test.text}</span>}
      </div>
      <p className="muted small">Keys stay on this {MACHINE}. You can add the others and pick exact models later in Settings → Models.</p>
    </div>
  );
}

/** Live mic check: a level meter and the words as they're heard. */
function MicCheck() {
  const [on, setOn] = useState(false);
  const [levels, setLevels] = useState<number[]>(() => Array(24).fill(0));
  const [heard, setHeard] = useState("");
  const [err, setErr] = useState("");
  useEffect(() => {
    const un = onEvent((e) => {
      if (e.kind === "mic.level") setLevels((l) => [...l.slice(1), Math.min(1, e.payload.level * 1.2)]);
      if (e.kind === "mic.partial") setHeard(e.payload.text);
    });
    return () => {
      un.then((f) => f());
      api.micTestStop().catch(() => {});
    };
  }, []);
  const start = async () => {
    setErr("");
    setHeard("");
    try {
      await api.micTestStart();
      setOn(true);
    } catch (e) {
      setErr(String(e));
    }
  };
  const stop = async () => {
    setOn(false);
    const t = await api.micTestStop().catch(() => "");
    if (t) setHeard(t);
    setLevels(Array(24).fill(0));
  };
  return (
    <div className={`miccheck ${on ? "miccheck--on" : ""}`}>
      <div className="miccheck__meter" aria-hidden>
        {levels.map((l, i) => (
          <i key={i} style={{ height: `${6 + Math.round(l * 40)}px` }} />
        ))}
      </div>
      <div className="miccheck__heard">{heard ? `“${heard}”` : on ? "Listening… say “hi Pixie, what's on my screen?”" : "Press the button and say something."}</div>
      <button className={`btn ${on ? "" : "btn--primary"}`} onClick={on ? stop : start}>
        {on ? "Done" : "Test my mic"}
      </button>
      {err && <div className="bad-text small">{/permission|denied|not allowed/i.test(err) ? "Pixie needs Microphone and Speech Recognition (previous step)." : err}</div>}
    </div>
  );
}

function mb(n: number) {
  return `${Math.round(n / 1e6)} MB`;
}

/** Natural voice status with a real progress bar. Starts the download when asked (or `auto`). */
function VoiceDownload({ auto = false }: { auto?: boolean }) {
  const [vs, setVs] = useState<Awaited<ReturnType<typeof api.voiceStatus>> | null>(null);
  const [step, setStep] = useState("");
  const [err, setErr] = useState("");
  useEffect(() => {
    const load = () => api.voiceStatus().then((v) => {
      setVs(v);
      return v;
    });
    load().then((v) => {
      if (auto && v && !v.installed && !v.installing) api.voiceInstall().catch((e) => setErr(String(e)));
    }).catch(() => {});
    const t = setInterval(() => document.visibilityState === "visible" && load(), 1000);
    const un = onEvent((e) => {
      if (e.kind !== "voice.install") return;
      setStep(e.payload.step);
      if (e.payload.step === "error") setErr(String(e.payload.error));
      load();
    });
    return () => {
      clearInterval(t);
      un.then((f) => f());
    };
  }, [auto]);
  if (!vs) return null;
  if (vs.installed) return <div className={`banner ${vs.ready ? "banner--ok" : "banner--muted"}`}>{vs.ready ? "■ Natural voice is ready, on this Mac." : "Natural voice is starting…"}</div>;
  const pct = vs.total ? Math.min(100, Math.round((vs.done / vs.total) * 100)) : 0;
  return (
    <div className="banner banner--warn vdl">
      {vs.installing ? (
        <>
          <div className="vdl__row">
            <b>{step === "unpack" ? "Unpacking…" : "Downloading the natural voice"}</b>
            <span>{vs.total ? `${mb(vs.done)} of ${mb(vs.total)} · ${pct}%` : "starting…"}</span>
          </div>
          <div className="vdl__bar"><i style={{ width: `${pct}%` }} /></div>
          <span className="muted small">Pixie uses the system voice until it's done. You can keep going.</span>
        </>
      ) : (
        <>
          <div className="vdl__row">
            <b>The natural voice isn't downloaded yet</b>
            <span>about 370 MB, runs offline</span>
          </div>
          <span className="muted small">Until then Pixie speaks with the system voice.</span>
          <div className="row-actions">
            <button className="btn btn--primary" onClick={() => api.voiceInstall().catch((e) => setErr(String(e)))}>Download natural voice</button>
            {err && <span className="bad-text small">{err}</span>}
          </div>
        </>
      )}
    </div>
  );
}

/** Pixie's own speech to text: download it, choose when it's used, and type as you speak. */
function SpeechEngine({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const [st, setSt] = useState<Awaited<ReturnType<typeof api.sttStatus>> | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    const load = () => api.sttStatus().then(setSt).catch(() => {});
    load();
    const un = onEvent((e) => {
      if (e.kind !== "stt.install") return;
      if (e.payload.step === "error") setErr(String(e.payload.error ?? "The download failed."));
      load();
    });
    return () => {
      un.then((f) => f());
    };
  }, []);
  const s = view?.settings;
  const save = (patch: Partial<SettingsT>) => api.setSettings(patch).then(onSaved).then(() => api.sttStatus().then(setSt));
  const engine = s?.stt_engine || "auto";
  const system = IS_MAC ? "Apple's" : OS === "windows" ? "Windows'" : "the system's";
  const pct = st && st.total > 0 ? Math.min(100, Math.round((st.done / st.total) * 100)) : 0;
  if (st && !st.supported) return <p className="row__why">Pixie's own speech to text isn't available for this kind of computer yet.</p>;
  return (
    <div className="stack-gap" data-sid="stt_engine">
      <div className="choice-cards choice-cards--2">
        <button className={`choice ${engine !== "system" ? "choice--on" : ""}`} onClick={() => save({ stt_engine: engine === "pixie" ? "pixie" : "auto" })}>
          <b>Pixie's speech to text</b>
          <span>{st?.installed ? "Ready · on this computer, offline. Words appear as you speak. English." : st?.installing ? `Downloading… ${pct}%` : "Not downloaded yet · about 75 MB (115 MB without the natural voice)"}</span>
        </button>
        <button className={`choice ${engine === "system" ? "choice--on" : ""}`} onClick={() => save({ stt_engine: "system" })}>
          <b>System speech to text</b>
          <span>{OS === "linux" ? "Linux has none of its own, so Pixie can't hear you with this." : `${system} recogniser. Nothing to download; the text goes in when you stop.${OS === "mac" ? " Some languages are recognised by Apple's online service." : ""}`}</span>
        </button>
      </div>
      {engine !== "system" && st && !st.installed && (
        <div className="row-actions">
          <button
            className="btn btn--primary"
            disabled={st.installing}
            onClick={() => {
              setErr("");
              api.sttInstall().then(() => api.sttStatus().then(setSt)).catch((e) => setErr(String(e)));
            }}
          >
            {st.installing ? `Downloading… ${pct}%` : "Download"}
          </button>
          {err && <span className="bad-text small">{err}</span>}
        </div>
      )}
      {engine !== "system" && st?.installed && (
        <>
          <label className="field">
            <span>Use it for</span>
            <select value={engine} onChange={(e) => save({ stt_engine: e.target.value })}>
              <option value="auto">Dictation{OS === "linux" ? " and talking to Pixie" : ` (talking to Pixie uses ${system})`}</option>
              <option value="pixie">Dictation and talking to Pixie</option>
            </select>
          </label>
          <ul className="rows">
            <SRow sid="dictate_live" label="Type as I speak" why="Dictated words go into the text field while you talk; punctuation and capitals are tidied when you stop. Off: the text goes in when you stop.">
              <Switch label="Type as I speak" on={s?.dictate_live ?? true} onChange={(v) => save({ dictate_live: v })} />
            </SRow>
          </ul>
          <div className="row-actions">
            <button className="btn" onClick={() => api.sttRemove().then(() => api.sttStatus().then(setSt))}>Remove the download</button>
          </div>
        </>
      )}
    </div>
  );
}

const TONE_PREVIEWS = {
  normal: { label: "Neutral", text: "The download button is on the right." },
  thinking: { label: "Thoughtful", text: "Hmm, let me check what changed." },
  happy: { label: "Warm", text: "That worked. You're all set." },
  excited: { label: "Excited", text: "We did it! Everything is ready." },
  serious: { label: "Serious", text: "Before continuing, make a copy of the original file." },
} as const;

function VoicePanel({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const [voices, setVoices] = useState<Voice[]>([]);
  const [def, setDef] = useState("");
  const [vs, setVs] = useState<Awaited<ReturnType<typeof api.voiceStatus>> | null>(null);
  const [caramel, setCaramel] = useState<Awaited<ReturnType<typeof api.caramelStatus>> | null>(null);
  const [voiceError, setVoiceError] = useState("");
  const [previewTone, setPreviewTone] = useState<keyof typeof TONE_PREVIEWS>("happy");
  const reloadCaramel = () => api.caramelStatus().then(setCaramel).catch(() => {});
  useEffect(() => {
    api.voices().then((v) => {
      setVoices(v.voices);
      setDef(v.default);
    }).catch(() => {});
    const load = () => {
      void api.voiceStatus().then(setVs).catch(() => {});
      void reloadCaramel();
    };
    load();
    const t = setInterval(() => document.visibilityState === "visible" && load(), 1000);
    return () => clearInterval(t);
  }, []);
  const s = view?.settings;
  const selectedCaramel = s?.voice_engine === "caramel" && caramel?.supported === true;
  const natural = s?.voice_engine !== "caramel" && s?.voice_engine !== "apple" && vs?.supported !== false;
  const download = caramel?.download;
  const gb = (bytes: number) => (bytes / 1e9).toFixed(2);
  const lang = navigator.language.slice(0, 2);
  const mine = voices.filter((v) => v.language.startsWith(lang));
  const sorted = [...mine].sort((a, b) => ({ premium: 0, enhanced: 1, default: 2 })[a.quality] - ({ premium: 0, enhanced: 1, default: 2 })[b.quality]);
  const save = (patch: Partial<SettingsT>) => api.setSettings(patch).then(onSaved);
  const installCaramel = async () => {
    setVoiceError("");
    try {
      await api.caramelInstall();
      await reloadCaramel();
    } catch (error) {
      setVoiceError(String(error));
    }
  };
  const selectCaramel = async () => {
    setVoiceError("");
    try {
      await save({ voice_engine: "caramel" });
      if (!caramel?.installed) await installCaramel();
    } catch (error) {
      setVoiceError(String(error));
    }
  };
  const previewCaramel = async (voice?: string) => {
    setVoiceError("");
    try {
      if (voice) await save({ caramel_voice: voice });
      await api.caramelRetry();
      await api.voiceTest(TONE_PREVIEWS[previewTone].text, previewTone);
    } catch (error) {
      setVoiceError(String(error));
    }
  };
  return (
    <div className="stack-gap">
      <div className="choice-cards choice-cards--2" data-sid="voice_engine">
        <button className={`choice ${natural ? "choice--on" : ""}`} disabled={vs?.supported === false} onClick={() => save({ voice_engine: "kokoro" })}>
          <b>Kokoro</b>
          <span>{vs?.supported === false ? "Mac only for now" : vs?.installed ? (vs.ready ? "Ready · runs on this Mac, offline" : "Starting…") : vs?.installing ? "Downloading…" : "Not downloaded yet"}</span>
        </button>
        <button className={`choice ${!natural && !selectedCaramel ? "choice--on" : ""}`} onClick={() => save({ voice_engine: "apple" })}>
          <b>System voice</b>
          <span>The {IS_MAC ? "macOS" : OS === "windows" ? "Windows" : "system"} voice you pick below. Nothing to download.</span>
        </button>
        {caramel?.supported && (
          <button className={`choice ${selectedCaramel ? "choice--on" : ""}`} disabled={!caramel.installed && !download?.available} onClick={selectCaramel}>
            <b>Caramel-2</b>
            <span>{caramel.installed
              ? caramel.desktop ? "English · Desktop model available in this dev build" : "English · runs offline"
              : download?.available ? `English · ${gb(download.total)} GB download` : "Available in Pixie release builds"}</span>
          </button>
        )}
      </div>
      {selectedCaramel && download?.installing && (
        <div className="stack-gap">
          <progress aria-label="Caramel-2 download" max={download.total} value={download.done} />
          <div className="row-actions">
            <span className="muted small">{download.done >= download.total ? "Installing…" : `${gb(download.done)} of ${gb(download.total)} GB`}</span>
            <button className="btn btn--ghost" onClick={() => api.caramelCancel().then(reloadCaramel)}>Cancel download</button>
          </div>
        </div>
      )}
      {selectedCaramel && !caramel?.installed && download?.available && !download.installing && (
        <button className="btn btn--ghost" onClick={installCaramel}>Download Caramel-2</button>
      )}
      {selectedCaramel && (voiceError || download?.error || caramel?.failed) && (
        <p className="banner banner--warn" role="status">{voiceError || download?.error || "Caramel-2 couldn’t play. Pixie is using the system voice. Try the preview again."}</p>
      )}
      {selectedCaramel && caramel?.installed && (
        <>
          <div className="voices">
            {[["caramel-2-female", "Female"], ["caramel-2-male", "Male"]].map(([id, label]) => (
              <button key={id} className={`voice ${s?.caramel_voice === id ? "is-on" : ""}`} onClick={() => previewCaramel(id)}>
                <b>{label}</b>
              </button>
            ))}
          </div>
          <label className="field">
            <span>Preview tone</span>
            <select value={previewTone} onChange={(event) => setPreviewTone(event.target.value as keyof typeof TONE_PREVIEWS)}>
              {Object.entries(TONE_PREVIEWS).map(([tone, { label }]) => <option key={tone} value={tone}>{label}</option>)}
            </select>
          </label>
        </>
      )}
      {natural && <VoiceDownload />}
      {((natural && vs?.installed) || (selectedCaramel && caramel?.installed)) && (
        <>
          {natural && vs?.installed && <div className="voices">
            {vs.voices.map((v) => (
              <button
                key={v.id}
                className={`voice ${s?.kokoro_voice === v.id ? "is-on" : ""}`}
                onClick={() => save({ kokoro_voice: v.id }).then(() => api.voiceTest(`Hi, I'm ${v.name}. I'll be right up here in your notch.`))}
              >
                <b>{v.name}</b>
                <span>{v.description}</span>
              </button>
            ))}
          </div>}
          <label className="field" data-sid="voice_speed">
            <span>Speed · {(s?.voice_speed ?? 1).toFixed(2)}×</span>
            <input type="range" min={0.8} max={1.3} step={0.05} value={s?.voice_speed ?? 1} onChange={(e) => save({ voice_speed: parseFloat(e.target.value) })} />
          </label>
          <label className="field" data-sid="voice_loudness">
            <span>Loudness</span>
            <select
              value={s?.voice_loudness ?? "normal"}
              onChange={(e) => {
                const l = e.target.value as "quiet" | "normal" | "loud";
                save({ voice_loudness: l }).then(() => api.voiceTest(l === "loud" ? "This is loud, for a busy room." : l === "quiet" ? "This is quiet." : "This is my normal level."));
              }}
            >
              <option value="quiet">Quiet</option>
              <option value="normal">Normal</option>
              <option value="loud">Loud, for a busy room</option>
            </select>
          </label>
        </>
      )}
      {!natural && !selectedCaramel && (
        <>
          <label className="field">
            <span>Voice</span>
            <select value={s?.voice_id || ""} onChange={(e) => save({ voice_id: e.target.value })}>
              <option value="">Best available ({voices.find((v) => v.id === def)?.name ?? "system"})</option>
              {sorted.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name} · {v.language}
                  {v.quality !== "default" ? ` · ${v.quality}` : ""}
                </option>
              ))}
            </select>
          </label>
          <label className="field" data-sid="voice_speed">
            <span>Speed</span>
            <input type="range" min={0.4} max={0.65} step={0.01} value={s?.speech_rate ?? 0.52} onChange={(e) => save({ speech_rate: parseFloat(e.target.value) })} />
          </label>
        </>
      )}
      <div className="row-actions">
        <button className="btn btn--primary" disabled={selectedCaramel && !caramel?.installed} onClick={() => selectedCaramel ? previewCaramel() : api.voiceTest()}>Hear it</button>
        {selectedCaramel && caramel?.installed && <button className="btn btn--ghost" onClick={() => api.voiceStop()}>Stop preview</button>}
      </div>
      <h3 className="sub">Listening</h3>
      <SpeechEngine view={view} onSaved={onSaved} />
      <MicCheck />
      <label className="field" data-sid="locale">
        <span>Speech recognition language</span>
        <input placeholder={navigator.language} value={s?.locale ?? ""} onChange={(e) => save({ locale: e.target.value })} />
      </label>
    </div>
  );
}

/** Every sound Pixie plays, what it's for, grouped. */
const SOUND_GROUPS: { title: string; sounds: [string, string][] }[] = [
  { title: "Notch", sounds: [["agent-launch", "The notch opens"], ["agent-close", "The notch closes"], ["type-keys", "Dictation types your words"], ["nope", "Something went wrong"]] },
  { title: "Agents", sounds: [["paper-place", "An agent starts"], ["badge-pop", "A step is done"], ["agent-needs-you", "An agent has a question"], ["agent-done", "An agent is finished"]] },
  { title: "Buddy & marks", sounds: [["target-ping", "Pointing at something"], ["whoosh", "The buddy flies to a spot"], ["gel-pop", "The buddy clicks"], ["pen-flick", "Drawing a circle or arrow"], ["highlighter", "Underlining or boxing"], ["stamp", "A tick mark"]] },
  { title: "Canvas & setup", sounds: [["pencil-paper-bed", "Drawing on the canvas (loops)"], ["home-reveal", "The welcome window"], ["tada", "Setup finished"]] },
];

function fileToBase64(f: File): Promise<string> {
  return new Promise((ok, bad) => {
    const r = new FileReader();
    r.onload = () => ok(String(r.result).split(",")[1] ?? "");
    r.onerror = () => bad(r.error);
    r.readAsDataURL(f);
  });
}

function SoundRow({ slot, what, view, onSaved }: { slot: string; what: string; view: SettingsView; onSaved: (v: SettingsView) => void }) {
  const pref = view.settings.sounds?.[slot] ?? { volume: 1, muted: false, custom: "" };
  const [vol, setVol] = useState(pref.volume);
  const [err, setErr] = useState("");
  const file = useRef<HTMLInputElement>(null);
  useEffect(() => setVol(pref.volume), [pref.volume]);
  const save = (p: Partial<typeof pref>) => api.setSettings({ sounds: { ...(view.settings.sounds ?? {}), [slot]: { ...pref, ...p } } }).then(onSaved);
  const customName = pref.custom ? pref.custom.split("/").pop() : "";
  return (
    <li className={`row sound ${pref.muted ? "sound--muted" : ""}`} data-sid={`sound-${slot}`}>
      <button className="sound__play" title="Play" onClick={() => api.playSound(slot)} disabled={pref.muted}>▶</button>
      <div className="row__text sound__text">
        <div className="row__label">{what}</div>
        <div className="row__why">
          {customName ? <>your file · {customName}</> : <>default · {slot}</>}
          {err && <span className="bad-text"> · {err}</span>}
        </div>
      </div>
      <input
        className="sound__vol"
        type="range"
        min={0}
        max={1.5}
        step={0.05}
        value={vol}
        disabled={pref.muted}
        title={`${Math.round(vol * 100)}%`}
        onChange={(e) => setVol(parseFloat(e.target.value))}
        onPointerUp={() => save({ volume: vol }).then(() => api.playSound(slot))}
        onKeyUp={() => save({ volume: vol })}
      />
      <span className="sound__pct">{Math.round(vol * 100)}%</span>
      <div className="sound__src">
        <button className="btn btn--ghost btn--sm" onClick={() => file.current?.click()}>{customName ? "Change" : "Custom…"}</button>
        {customName && (
          <button className="btn btn--link btn--sm" onClick={() => api.soundCustom(slot, "", "").then(onSaved)}>Default</button>
        )}
        <input
          ref={file}
          type="file"
          accept=".wav,.mp3,.flac,.ogg,audio/*"
          hidden
          onChange={async (e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (!f) return;
            setErr("");
            try {
              onSaved(await api.soundCustom(slot, f.name, await fileToBase64(f)));
            } catch (x) {
              setErr(String(x));
            }
          }}
        />
      </div>
      <Switch label={`Play “${what}”`} on={!pref.muted} onChange={(v) => save({ muted: !v })} />
    </li>
  );
}

function SoundsPanel({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const [res, setRes] = useState<ResourcesReport | null>(null);
  const [master, setMaster] = useState(view?.settings.master_volume ?? 1);
  useEffect(() => {
    api.resourcesReport().then(setRes).catch(() => {});
  }, []);
  useEffect(() => setMaster(view?.settings.master_volume ?? 1), [view?.settings.master_volume]);
  if (!view) return null;
  const on = !view.settings.muted;
  return (
    <div className="stack-gap stack-gap--wide">
      <ul className="rows">
        <SRow sid="sounds_on" label="Play sounds" why="Off silences every sound below (the voice still speaks).">
          <Switch label="Play sounds" on={on} onChange={(v) => api.setSettings({ muted: !v }).then(onSaved)} />
        </SRow>
        <SRow sid="master_volume" label={`Overall volume · ${Math.round(master * 100)}%`} why="Scales every sound; each one also has its own level.">
          <input
            className="sound__vol sound__vol--wide"
            type="range"
            min={0}
            max={1.5}
            step={0.05}
            value={master}
            disabled={!on}
            onChange={(e) => setMaster(parseFloat(e.target.value))}
            onPointerUp={() => api.setSettings({ master_volume: master }).then((v) => { onSaved(v); api.playSound("badge-pop"); })}
          />
        </SRow>
      </ul>
      {SOUND_GROUPS.map((g) => (
        <div key={g.title} className={on ? "" : "is-dim"}>
          <h3 className="sub">{g.title}</h3>
          <ul className="rows sounds">
            {g.sounds.map(([slot, what]) => (
              <SoundRow key={slot} slot={slot} what={what} view={view} onSaved={onSaved} />
            ))}
          </ul>
        </div>
      ))}
      <p className="muted small">
        Custom sounds: .wav, .mp3, .flac or .ogg under 5 MB, kept in Pixie's support folder.
        {res && ` ${res.sounds} sounds from ${res.pack === "local" ? "your local pack" : "the app"}${res.missing.length ? `, ${res.missing.length} missing` : ""}.`}
      </p>
    </div>
  );
}

function Switch({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <button role="switch" aria-checked={on} aria-label={label} data-tip={`${label}: ${on ? "on" : "off"}. Click to turn it ${on ? "off" : "on"}.`} className={`switch ${on ? "switch--on" : ""}`} onClick={() => onChange(!on)}>
      <i />
    </button>
  );
}

/** Which screen the notch uses; only shown with more than one screen connected. */
function NotchScreen({ value, onPick }: { value: string; onPick: (v: string) => void }) {
  const [screens, setScreens] = useState<string[]>([]);
  useEffect(() => {
    api.screenList().then(setScreens).catch(() => {});
  }, []);
  if (screens.length < 2 && value === "follow") return null;
  return (
    <>
      <h3 className="sub">Screens</h3>
      <ul className="rows">
        <SRow sid="notch_screen" label="Notch on" why="Where Pixie opens when you talk or type. The screen you're using follows you; pick one to keep it there. Screens without a camera notch get the same bar at the top centre.">
          <select className="mem-select" value={value} onChange={(e) => onPick(e.target.value)}>
            <option value="follow">The screen I'm using</option>
            <option value="builtin">The built-in screen</option>
            {screens
              .filter((n) => !/built.?in/i.test(n))
              .map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            {value !== "follow" && value !== "builtin" && !screens.includes(value) && <option value={value}>{value} (not connected)</option>}
          </select>
        </SRow>
      </ul>
    </>
  );
}

function SRow({ sid, label, why, children }: { sid: string; label: string; why?: string; children: React.ReactNode }) {
  return (
    <li className="row" data-sid={sid}>
      <div className="row__text">
        <div className="row__label">{label}</div>
        {why && <div className="row__why">{why}</div>}
      </div>
      <div className="row__control">{children}</div>
    </li>
  );
}

const BUDDY_MODES: { id: "always" | "idle" | "off"; label: string; why: string }[] = [
  { id: "always", label: "Always on", why: "Rides next to your pointer all the time." },
  { id: "idle", label: "Idle mode", why: "Invisible until Pixie listens, thinks, talks, points or works on your screen; then it pops in and fades away after." },
  { id: "off", label: "Off", why: "No buddy. Pixie still points and draws with marks." },
];

function GeneralPanel({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const s = view?.settings;
  const save = (patch: Partial<SettingsT>) => api.setSettings(patch).then(onSaved);
  const mode = s?.buddy === false ? "off" : (s?.buddy_mode ?? "always");
  const persona = personaOf(s?.persona).id;
  return (
    <div className="stack-gap">
      <h3 className="sub">Buddy</h3>
      <div className="choice-cards" data-sid="buddy_mode">
        {BUDDY_MODES.map((m) => (
          <button key={m.id} className={`choice ${mode === m.id ? "choice--on" : ""}`} onClick={() => save({ buddy: true, buddy_mode: m.id })}>
            <span className={`choice__demo choice__demo--${m.id}`}>
              <span className="choice__cursor"><Glyph name="cursor" size={18} /></span>
              <i className="choice__buddy" />
            </span>
            <b>{m.label}</b>
            <span>{m.why}</span>
          </button>
        ))}
      </div>
      <h3 className="sub">Personality</h3>
      <div className="persona-cards" data-sid="persona">
        {PERSONAS.map((p) => (
          <button key={p.id} className={`choice persona ${persona === p.id ? "choice--on" : ""}`} onClick={() => save({ persona: p.id })}>
            <span className="persona__face">
              <i className="pmark" style={{ width: 34, height: 34, ["--icon" as string]: `url(${slotUrl("icon", p.icon)})` }} aria-hidden />
            </span>
            <b>
              {p.name} <span className="persona__ascii">{p.face}</span>
            </b>
            <span className="persona__style">{p.style}</span>
            <span className="persona__sample">“{p.sample}”</span>
          </button>
        ))}
      </div>
      {persona === "xtrem" && (
        <ul className="rows">
          <SRow sid="spicy" label="Spicy" why="Xtrem may swear a little (damn, hell, crap). Never at you, never slurs, and never around errors, money or deleting.">
            <Switch label="Spicy" on={!!s?.spicy} onChange={(v) => save({ spicy: v })} />
          </SRow>
        </ul>
      )}
      <p className="muted small">Personalities change how replies sound, not the voice, what Pixie can do or how careful it is. Documents and reports from agents keep the plain style. Say “be Eon” or “switch to Xtrem” any time.</p>
      <h3 className="sub">Drawing</h3>
      <div className="choice-cards choice-cards--plain" data-sid="canvas_use">
        {DRAWING.map((d) => (
          <button key={d.id} className={`choice ${(s?.canvas_use ?? "helps") === d.id ? "choice--on" : ""}`} onClick={() => save({ canvas_use: d.id })}>
            <b>{d.label}</b>
            <span>{d.why}</span>
          </button>
        ))}
      </div>
      <h3 className="sub">Shortcuts</h3>
      <ShortcutRows view={view} onSaved={onSaved} />
      <h3 className="sub">Doing things</h3>
      <ul className="rows">
        <SRow sid="can_click" label="Let Pixie click and type for me" why="When you ask it to do something, the buddy clicks, types, drags and copies one step at a time, and live agents work on your screen. Off: it only points and tells you where.">
          <Switch label="Let Pixie click" on={s?.can_click ?? true} onChange={(v) => save({ can_click: v })} />
        </SRow>
        <SRow sid="share_screen" label="Look at the screen when I ask" why="Sends a screenshot with voice questions so Pixie can see and point.">
          <Switch label="Look at the screen" on={s?.share_screen ?? true} onChange={(v) => save({ share_screen: v })} />
        </SRow>
      </ul>
      <NotchScreen value={s?.notch_screen ?? "follow"} onPick={(v) => save({ notch_screen: v })} />
      <h3 className="sub">Answers</h3>
      <ul className="rows">
        <SRow sid="speak_answers" label="Speak answers out loud" why="Voice answers are spoken and never shown as text; the notch just widens while Pixie talks. Past answers are in the notch's Chat tab.">
          <Switch label="Speak answers" on={s?.speak_answers ?? true} onChange={(v) => save({ speak_answers: v })} />
        </SRow>
        <SRow sid="typed_answers" label="Typed questions get typed answers" why="Reply the way you asked: talk and Pixie talks back; type and it writes back, without saying anything out loud.">
          <Switch label="Typed answers" on={(s?.typed_answers ?? "spoken") === "text"} onChange={(v) => save({ typed_answers: v ? "text" : "spoken" })} />
        </SRow>
        <SRow sid="show_typed_text" label="Show typed answers in the notch" why={(s?.typed_answers ?? "spoken") === "text" ? "The notch drops down with the whole answer to read; it stays while you hover and Esc closes it. Off: answers wait in the notch's Chat tab." : "For typed answers (switch on the one above first)."}>
          <Switch label="Show typed answers" on={s?.show_typed_text ?? true} onChange={(v) => save({ show_typed_text: v })} />
        </SRow>
        <SRow sid="user_name" label="What should I call you?">
          <input className="inline-input" placeholder="Your name" defaultValue={s?.user_name ?? ""} onBlur={(e) => save({ user_name: e.target.value })} />
        </SRow>
      </ul>
    </div>
  );
}

const LINKS: [string, string, string][] = [
  ["GitHub", "github.com/s41r4j", "https://github.com/s41r4j"],
  ["X", "x.com/s41r4j", "https://x.com/s41r4j"],
  ["Source", "github.com/s41r4j/pixie", "https://github.com/s41r4j/pixie"],
  ["Website", "pixie.s41r4j.in", "https://pixie.s41r4j.in"],
];

/** Experiments: off by default; a tool that's off isn't offered to the model at all. */
const EXPERIMENTS: { id: string; label: string; why: string }[] = [
  {
    id: "connectors",
    label: "Connectors",
    why: "GitHub, Notion, Slack, Linear, Jira and more as tools Pixie can use. Shows Settings → Connectors. Off: no connector servers run and their tools aren't offered.",
  },
  {
    id: "3d",
    label: "3D explanations",
    why: "For things easier to grasp in 3D (the heart, a molecule, an engine, the planets), Pixie builds a model you can spin and turns to each part as it explains. Opens in its own window; closing it frees the memory.",
  },
  {
    id: "type_live",
    label: "Type as you speak",
    why: "Dictated words appear wherever your text cursor is while you talk, terminals included, and the tidied text replaces them when you stop. With no text cursor they go on the clipboard. Off: the text goes in when you stop.",
  },
];

const DRAWING: { id: "asked" | "helps" | "often"; label: string; why: string }[] = [
  { id: "asked", label: "Only when I ask", why: "Draws on the canvas when you ask for a diagram or sketch." },
  { id: "helps", label: "When it helps", why: "Also draws on its own when a picture explains it better: flows, steps, how things connect." },
  { id: "often", label: "Often", why: "Sketches most explanations, even a few boxes and arrows." },
];

function ExperimentalPanel({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const on = view?.settings.experimental ?? {};
  const set = (id: string, v: boolean) => api.setSettings({ experimental: { ...on, [id]: v } }).then(onSaved);
  if (!EXPERIMENTS.length)
    return (
      <div className="stack-gap">
        <div className="banner banner--muted">Nothing to try early right now. The Excalidraw canvas graduated: it's always on, and Settings → General → Drawing sets how often Pixie uses it.</div>
      </div>
    );
  return (
    <div className="stack-gap">
      <div className="banner banner--muted">These are early. They can be rough, and they may change or disappear in a later version.</div>
      <ul className="rows">
        {EXPERIMENTS.map((x) => (
          <SRow key={x.id} sid={`exp_${x.id}`} label={x.label} why={x.why}>
            <Switch on={!!on[x.id]} onChange={(v) => set(x.id, v)} label={x.label} />
          </SRow>
        ))}
      </ul>
    </div>
  );
}

function ConnectorsOff({ onOpen }: { onOpen: () => void }) {
  return (
    <div className="stack-gap">
      <div className="banner banner--muted">
        Connectors are switched off. Turn them on in{" "}
        <button className="btn btn--link" onClick={onOpen}>
          Experimental
        </button>
        .
      </div>
    </div>
  );
}

function ago(ts: number | null): string {
  if (!ts) return "not yet";
  const m = Math.round((Date.now() / 1000 - ts) / 60);
  return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`;
}

function Updates({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const [u, setU] = useState<UpdateStatus | null>(null);
  useEffect(() => {
    api.updateStatus().then(setU).catch(() => {});
    const un = onEvent((e) => e.kind === "update.state" && setU(e.payload as UpdateStatus));
    return () => {
      un.then((f) => f());
    };
  }, []);
  const pct = u && u.total ? Math.min(100, Math.round((u.done / u.total) * 100)) : 0;
  const mb = u ? (u.done / 1048576).toFixed(1) : "0";
  const line = !u
    ? ""
    : u.phase === "checking"
      ? "Checking GitHub…"
      : u.phase === "downloading"
        ? `Downloading ${u.version}${u.total ? ` · ${pct}%` : u.done > 0 ? ` · ${mb} MB` : "…"}`
        : u.phase === "ready"
          ? u.on_quit
            ? `${u.version} is downloaded and installs when Pixie quits.`
            : `${u.version} is downloaded and ready to install.`
          : u.phase === "up_to_date"
            ? `You're on the newest version · checked ${ago(u.checked_at)}`
            : u.phase === "error"
              ? (u.error ?? "Couldn't check.")
              : u.supported
                ? `Checks GitHub on launch and every 6 hours · last ${ago(u.checked_at)}`
                : "Development build: updates are off.";
  return (
    <>
      <h3 className="sub">Updates</h3>
      <ul className="rows">
        <SRow sid="auto_update" label="Update automatically" why="Checks for and downloads new versions in the background. When one is ready, a window shows what's new: install it now, when Pixie quits, or skip it.">
          <Switch on={view?.settings.auto_update ?? true} onChange={(v) => api.setSettings({ auto_update: v }).then(onSaved)} label="Update automatically" />
        </SRow>
      </ul>
      {u?.phase === "downloading" ? (
        // The box itself fills as the download goes; a sweep when the size isn't known yet.
        <div
          className={`banner banner--muted banner--fill${u.total > 0 ? "" : " is-unknown"}`}
          role="progressbar"
          aria-label="Download progress"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={u.total > 0 ? pct : undefined}
        >
          <span className="banner__fill" style={u.total > 0 ? { width: `${pct}%` } : undefined} />
          <span className="banner__text">{line}</span>
        </div>
      ) : (
        <div className={`banner ${u?.phase === "ready" ? "banner--ok" : u?.phase === "error" ? "banner--warn" : "banner--muted"}`}>{line}</div>
      )}
      <div className="row-actions">
        {u?.phase === "ready" ? (
          <>
            <button className="btn btn--primary" onClick={() => api.updateRestart().catch(console.error)}>Install and Relaunch</button>
            <button className="btn btn--ghost" onClick={() => api.updateShow().catch(console.error)}>See what's new</button>
          </>
        ) : (
          <button className="btn btn--ghost" disabled={!u?.supported || u.phase === "checking" || u.phase === "downloading"} onClick={() => api.updateCheck().then(setU).catch(console.error)}>
            Check now
          </button>
        )}
        <button className="btn btn--link" onClick={() => api.openTarget("https://github.com/s41r4j/pixie/releases")}>What's new</button>
      </div>
    </>
  );
}

/** Settings → About → Health: a checkup, a report the user posts, and the log. */
function Health() {
  const [checks, setChecks] = useState<CheckItem[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [opened, setOpened] = useState("");
  const run = () => {
    setBusy(true);
    api.checkup().then(setChecks).catch(console.error).finally(() => setBusy(false));
  };
  const bad = checks?.filter((c) => !c.ok).length ?? 0;
  return (
    <>
      <h3 className="sub" data-sid="health">Health</h3>
      <p className="muted small">Pixie notes problems it worked around on this computer. Nothing is sent anywhere: a report opens a filled-in GitHub issue for you to read and submit yourself.</p>
      {checks && (
        <>
          <div className={`banner ${bad ? "banner--warn" : "banner--ok"}`}>{bad ? `${bad} problem${bad > 1 ? "s" : ""} found` : "Everything checked out."}</div>
          <ul className="kv">
            {checks.map((c) => (
              <li key={c.name}><span style={{ whiteSpace: "nowrap" }}>{c.ok ? "✓" : "✗"} {c.name}</span><b>{c.detail}</b></li>
            ))}
          </ul>
        </>
      )}
      {opened && <div className="banner banner--muted">The issue is open in {opened}. Check it, then press Submit there.</div>}
      <div className="row-actions">
        <button className="btn btn--ghost" disabled={busy} onClick={run}>{busy ? "Checking…" : "Run a checkup"}</button>
        <button className="btn btn--ghost" onClick={() => api.reportProblem().then(setOpened).catch(console.error)}>Report a problem</button>
        <button className="btn btn--link" onClick={() => api.showLog()}>Show log</button>
      </div>
    </>
  );
}

/** Settings → About → Speed: how long answers take, from the saved turns on this computer. */
function Speed() {
  const [r, setR] = useState<Awaited<ReturnType<typeof api.latencyReport>> | null>(null);
  useEffect(() => {
    api.latencyReport().then(setR).catch(console.error);
  }, []);
  const rows: [string, string][] = [
    ["transcript", "Words ready after you let go"],
    ["asked", "Model asked"],
    ["first_words", "First words back"],
    ["done", "Answer finished"],
  ];
  const sec = (ms: number) => `${(ms / 1000).toFixed(1)} s`;
  return (
    <>
      <h3 className="sub" data-sid="speed">Speed</h3>
      <p className="muted small">Median and slowest-tenth times over your last {r?.turns ?? 0} answers, kept on this computer only.</p>
      {r && r.turns > 0 ? (
        <ul className="kv">
          {rows.filter(([k]) => r.stages[k]).map(([k, label]) => (
            <li key={k}><span>{label}</span><b>{sec(r.stages[k].p50)} · {sec(r.stages[k].p90)}</b></li>
          ))}
        </ul>
      ) : (
        <p className="muted small">Ask a few questions and the times show up here.</p>
      )}
    </>
  );
}

function AboutPanel({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const [st, setSt] = useState<Awaited<ReturnType<typeof api.status>> | null>(null);
  useEffect(() => {
    api.status().then(setSt);
  }, []);
  return (
    <div className="stack-gap">
      <div className="about-card">
        <Mark size={64} />
        <div>
          <Wordmark />
          <p className="muted">Version {st?.version} · free and open source (MIT)</p>
        </div>
      </div>
      <Updates view={view} onSaved={onSaved} />
      <Health />
      <Speed />
      <h3 className="sub">Made by</h3>
      <div className="dev-card">
        <div className="dev-card__name">s41r4j</div>
        <div className="dev-card__links">
          {LINKS.map(([k, label, url]) => (
            <button key={k} className="dev-link" onClick={() => api.openTarget(url)}>
              <span>{k}</span>
              <b>{label}</b>
            </button>
          ))}
        </div>
        <p className="muted small">Ideas, bugs and pull requests are welcome on GitHub.</p>
      </div>
      <h3 className="sub" data-sid="credits">Built with</h3>
      <p className="muted small">Pixie is MIT-licensed and stands on open-source work: <b>Excalidraw</b> (the canvas), <b>Mermaid</b> (flowcharts), <b>three.js</b> (3D), <b>React</b> and <b>Tauri</b> (the app), <b>sherpa-onnx</b> and the <b>Kokoro</b> voice (downloaded when you ask for it), and fonts under the SIL Open Font License. Thank you.</p>
      <p className="muted small"><b>Caramel-2</b> is by Cloudy Softwares Inc. and was distilled from OpenBMB’s VoxCPM2. Both are Apache-2.0.</p>
      <div className="row-actions">
        <button className="btn btn--ghost" onClick={() => api.showNotices()}>Open-source licences</button>
      </div>
      <h3 className="sub">This {MACHINE}</h3>
      <ul className="kv">
        <li><span>Model</span><b>{st?.provider ?? "not set"}</b></li>
        <li><span>Native helper</span><b>{st?.helper ? "running" : "missing"}</b></li>
        <li><span>Support folder</span><button className="btn btn--link" onClick={() => st && api.openTarget(st.data_dir)}>Show</button></li>
      </ul>
    </div>
  );
}

/** Pick a modifier chord: presets (fn can only be picked, not recorded) or record one. */
function ShortcutPicker({ value, other, onPick }: { value: string; other: string; onPick: (c: string) => void }) {
  const [rec, setRec] = useState(false);
  useEffect(() => {
    if (!rec) return;
    const down = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") return setRec(false);
      const parts = [e.ctrlKey && "ctrl", e.altKey && "option", e.shiftKey && "shift", e.metaKey && "cmd"].filter(Boolean) as string[];
      if (parts.length >= 2) {
        const c = parts.join("+");
        if (chordLabel(c) !== chordLabel(other)) onPick(c);
        setRec(false);
      }
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, [rec, other, onPick]);
  return (
    <div className="kpick">
      <div className={`kpick__now ${rec ? "kpick__now--rec" : ""}`}>{rec ? <span>Hold the keys…</span> : <Kbd chord={value} />}</div>
      <div className="kpick__presets">
        {PRESETS.filter((p) => chordLabel(p) !== chordLabel(other)).map((p) => (
          <button key={p} className={`tagbox kpick__chip ${chordLabel(p) === chordLabel(value) ? "tagbox--on" : ""}`} onClick={() => onPick(p)}>
            {chordLabel(p)}
          </button>
        ))}
        <button className="btn btn--ghost btn--sm" onClick={() => setRec(!rec)}>{rec ? "Cancel" : "Record"}</button>
      </div>
    </div>
  );
}

function ShortcutRows({ view, onSaved }: { view: SettingsView | null; onSaved: (v: SettingsView) => void }) {
  const s = view?.settings;
  const talk = s?.shortcut_talk || "ctrl+option";
  const dictate = s?.shortcut_dictate || "fn+ctrl";
  return (
    <ul className="rows">
      <SRow sid="shortcut_talk" label="Talk to Pixie" why="Hold to talk, let go to send. A quick tap opens the text box.">
        <ShortcutPicker value={talk} other={dictate} onPick={(c) => api.setSettings({ shortcut_talk: c }).then(onSaved)} />
      </SRow>
      <SRow sid="shortcut_dictate" label="Dictate" why={s?.dictate_mode === "toggle" ? (dictate === "fn" ? "Hold fn a moment to start and speak, press it again to stop: clean text is typed into whatever field has focus." : "Press once and speak, press again to stop: clean text is typed into whatever field has focus.") : "Hold and speak: clean text is typed into whatever field has focus."}>
        <ShortcutPicker value={dictate} other={talk} onPick={(c) => api.setSettings({ shortcut_dictate: c }).then(onSaved)} />
      </SRow>
      {(talk === "fn" || dictate === "fn") && (
        <li className="row row--note">
          fn on its own is shared with your Mac (press it twice for the Mac's own Dictation), so Pixie only starts once you've held fn for a moment. Quick presses stay the Mac's.
        </li>
      )}
      <SRow sid="dictate_mode" label="Press to start, press to stop" why="Dictate without holding the keys: press the dictate shortcut once to start, again to stop. Off: hold while you speak.">
        <Switch label="Dictate toggle" on={s?.dictate_mode === "toggle"} onChange={(v) => api.setSettings({ dictate_mode: v ? "toggle" : "hold" }).then(onSaved)} />
      </SRow>
      <SRow sid="shortcut_esc" label="Stop" why="Stops speaking, the answer and any live agent, and closes the notch.">
        <kbd>esc</kbd>
      </SRow>
    </ul>
  );
}

const STEPS = ["Hi", "You", "Switches", "Brain", "Voice", "Keys", "Go"];

function Welcome({ view, onSaved, done }: { view: SettingsView | null; onSaved: (v: SettingsView) => void; done: () => void }) {
  const [step, setStep] = useState(0);
  const [name, setName] = useState("");
  const { perms, refresh, ready } = usePermissions();
  const keys = useShortcuts();
  useEffect(() => {
    api.playSound("home-reveal").catch(() => {});
  }, []);
  useEffect(() => setName(view?.settings.user_name ?? ""), [view?.settings.user_name]);
  const nav = (back: number, next: number, label = "Next", skip?: () => void) => (
    <div className="welcome__nav">
      <button className="btn btn--link" onClick={() => setStep(back)}>Back</button>
      <span className="welcome__navr">
        {skip && <button className="btn btn--link" onClick={skip}>Skip</button>}
        <button className="btn btn--primary" onClick={() => setStep(next)}>{label}</button>
      </span>
    </div>
  );
  return (
    <div className="welcome">
      <div className="welcome__steps">
        {STEPS.map((t, i) => (
          <span key={t} className={i === step ? "is-on" : i < step ? "is-done" : ""}>{t}</span>
        ))}
      </div>
      {step === 0 && (
        <div className="welcome__hero">
          <Mark size={96} live />
          <h1>Hi, I'm Pixie.</h1>
          <p>I live up in your notch. Hold <Kbd chord={keys.talk} /> and ask me anything: I see your screen, point at things, do things for you, and take bigger jobs off your hands.</p>
          {/* The natural voice starts downloading now, so it's ready by the voice step. */}
          <VoiceDownloadSilent />
          <button className="btn btn--primary btn--big" onClick={() => setStep(1)}>Let's set up</button>
        </div>
      )}
      {step === 1 && (
        <div className="welcome__step">
          <h2>What should I call you?</h2>
          <p className="muted">I'll use it when I talk to you. You can change it any time in Settings → General.</p>
          <label className="field">
            <span>Your name</span>
            <input autoFocus placeholder="e.g. Sam" value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && api.setSettings({ user_name: name.trim() }).then((v) => { onSaved(v); setStep(2); })} />
          </label>
          <div className="welcome__nav">
            <button className="btn btn--link" onClick={() => setStep(0)}>Back</button>
            <span className="welcome__navr">
              <button className="btn btn--link" onClick={() => setStep(2)}>Skip</button>
              <button className="btn btn--primary" disabled={!name.trim()} onClick={() => api.setSettings({ user_name: name.trim() }).then((v) => { onSaved(v); setStep(2); })}>Next</button>
            </span>
          </div>
        </div>
      )}
      {step === 2 && (
        <div className="welcome__step">
          <h2>A few switches</h2>
          <p className="muted">These let me hear you, see the screen and point at buttons. Everything stays on this {MACHINE} unless a question needs a model{OS === "mac" ? ", or your language needs Apple's speech service" : OS === "windows" ? ", or Windows turns your speech into text online" : ""}.</p>
          <ul className="rows">
            {perms.map((p) => (
              <PermRow key={p.id} p={p} onChange={refresh} />
            ))}
          </ul>
          {nav(1, 3, ready ? "Next" : "Skip for now")}
        </div>
      )}
      {step === 3 && (
        <div className="welcome__step">
          <h2>My brain</h2>
          <p className="muted">Pick who answers and paste a key.</p>
          <QuickBrain view={view} onSaved={onSaved} />
          {nav(2, 4)}
        </div>
      )}
      {step === 4 && (
        <div className="welcome__step">
          <h2>Can we hear each other?</h2>
          <p className="muted">First you: test the mic and watch your words appear. Then me.</p>
          <MicCheck />
          <VoiceDownload auto />
          <div className="row-actions">
            <button className="btn btn--ghost" onClick={() => api.voiceTest(`Hi${name.trim() ? ` ${name.trim()}` : ""}! I'm right up here in the notch whenever you need me.`)}>Hear my voice</button>
          </div>
          {nav(3, 5)}
        </div>
      )}
      {step === 5 && (
        <div className="welcome__step">
          <h2>The keys</h2>
          <p className="muted">Everything else is talking. Change these any time in Settings → General.</p>
          <ShortcutRows view={view} onSaved={onSaved} />
          <ul className="tips">
            <li><b>Hover the notch</b> · Chat (this conversation) and Agents (work in the background or on your screen)</li>
            <li><b>“Where's…?” “Circle the total”</b> · the buddy points and draws; marks fade on their own</li>
            <li><b>“Do this for me”</b> · it clicks, types and copies; bigger tasks become a live agent you can watch</li>
            <li><b>“Draw how this works”</b> · it sketches on a canvas you can edit and keep; Show Canvas in the menu bar brings it back</li>
          </ul>
          {nav(4, 6)}
        </div>
      )}
      {step === 6 && (
        <div className="welcome__hero">
          <Mark size={80} />
          <h1>Try it now</h1>
          <p>Hold <Kbd chord={keys.talk} /> and say: <span className="hand big-hand">“What's on my screen?”</span></p>
          <p className="muted">Or “where's the share button?”, “make me a one-page PDF about tea”, “rename these files for me”. Hold <Kbd chord={keys.dictate} /> to dictate into any text field.</p>
          <div className="welcome__nav welcome__nav--center">
            <button className="btn btn--link" onClick={() => setStep(5)}>Back</button>
            <button
              className="btn btn--primary btn--big"
              onClick={() => {
                api.onboardingDone();
                api.playSound("tada").catch(() => {});
                done();
              }}
            >
              Done
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

/** Kick off the natural-voice download quietly on the first screen. */
function VoiceDownloadSilent() {
  useEffect(() => {
    api
      .voiceStatus()
      .then((v) => {
        if (!v.installed && !v.installing) api.voiceInstall().catch(() => {});
      })
      .catch(() => {});
  }, []);
  return null;
}

type TabDef = { id: Tab; label: string; icon: string; blurb: string };
const GROUPS: { title: string; tabs: TabDef[] }[] = [
  {
    title: "Pixie",
    tabs: [
      { id: "general", label: "General", icon: "sliders", blurb: "The buddy, clicking for you, and how answers come back." },
      { id: "voice", label: "Voice", icon: "speaker", blurb: "How Pixie sounds and which language it listens for." },
      { id: "sounds", label: "Sounds", icon: "waveform", blurb: "Little sounds for starts, finishes and nudges." },
      { id: "routines", label: "Routines", icon: "terminal", blurb: "Jobs Pixie starts by itself at set times." },
      { id: "memory", label: "Memory", icon: "chat", blurb: "What Pixie remembers about you, and when a new day's chat starts." },
    ],
  },
  {
    title: "Brains",
    tabs: [
      { id: "ai", label: "Models", icon: "sparkle", blurb: "Claude, OpenAI or DeepSeek with a key, or opencode's free models on this computer." },
      { id: "usage", label: "Usage", icon: "grid", blurb: "Tokens and cost per model, priced from the live price list." },
      { id: "coding", label: "Coding", icon: "terminal", blurb: `Which coding agent on this ${MACHINE} takes code tasks, and with which model.` },
    ],
  },
  {
    title: IS_MAC ? "Mac" : "System",
    tabs: [
      { id: "setup", label: "Permissions", icon: "lock", blurb: `What Pixie may hear, see and do on this ${MACHINE}.` },
      { id: "apps", label: "Apps", icon: "grid", blurb: "Calendar, Reminders, Contacts, Mail, your Google account and Chrome." },
      { id: "connectors", label: "Connectors", icon: "layers", blurb: "GitHub, Notion, Slack, Linear and more in one click, plus Chrome." },
      { id: "experimental", label: "Experimental", icon: "sparkle", blurb: "New things to try early. They may change or go away." },
      { id: "about", label: "About", icon: "eye", blurb: "Version, updates, and where Pixie keeps its files." },
    ],
  },
];
const TABS = GROUPS.flatMap((g) => g.tabs);

/** Every setting, for search. `sid` matches a data-sid in the panel so it can be found and flashed. */
const INDEX: { tab: Tab; sid?: string; title: string; words: string }[] = [
  { tab: "general", sid: "buddy_mode", title: "Buddy: always on, idle mode, off", words: "pointer cursor follow character companion hide invisible idle" },
  { tab: "general", sid: "can_click", title: "Let Pixie click and type for me", words: "computer use control mouse keyboard type copy clipboard live agent pointer only" },
  { tab: "general", sid: "share_screen", title: "Look at the screen when I ask", words: "screenshot privacy see vision" },
  { tab: "general", sid: "speak_answers", title: "Speak answers out loud", words: "voice text mute talk" },
  { tab: "general", sid: "typed_answers", title: "Typed questions get typed answers", words: "reply text written type answer same way silent read" },
  { tab: "general", sid: "show_typed_text", title: "Show typed answers in the notch", words: "text reply show read display answer" },
  { tab: "voice", sid: "voice_loudness", title: "Voice loudness", words: "volume loud quiet louder hear level" },
  { tab: "general", sid: "user_name", title: "What should I call you?", words: "name" },
  { tab: "general", sid: "shortcut_talk", title: "Talk shortcut", words: "hotkey keys keyboard shortcut ctrl option hold push to talk" },
  { tab: "general", sid: "shortcut_dictate", title: "Dictate shortcut", words: "hotkey keys keyboard shortcut fn dictation" },
  { tab: "general", sid: "dictate_mode", title: "Dictate: press to start, press to stop", words: "dictation toggle hold tap start stop hands free" },
  { tab: "general", sid: "notch_screen", title: "Notch on: which screen Pixie uses", words: "screen display monitor external second built-in laptop notch where multiple displays" },
  { tab: "voice", sid: "stt_engine", title: "Speech to text", words: "stt dictation engine pixie own recogniser realtime live type as you speak words appear offline download model whisper" },
  { tab: "voice", sid: "dictate_live", title: "Type as I speak", words: "dictation live typing realtime words appear while talking" },
  { tab: "experimental", sid: "exp_type_live", title: "Type as you speak (Experimental)", words: "dictation live typing words appear while talking realtime stt speech to text" },
  { tab: "voice", sid: "locale", title: "Test my mic", words: "microphone check hear listen" },
  { tab: "sounds", sid: "master_volume", title: "Overall volume", words: "loud quiet master" },
  { tab: "sounds", title: "Custom sounds", words: "file replace change own default" },
  { tab: "ai", title: "Fallback model", words: "backup failover second model outage" },
  { tab: "about", sid: "auto_update", title: "Updates: automatic, check now", words: "update upgrade new version download install restart release" },
  { tab: "memory", sid: "memory_mode", title: "Memory: automatic, only when I ask, off", words: "remember forget notes learn long-term memory about me private" },
  { tab: "memory", sid: "chat_reset_hour", title: "New chat each day at", words: "chat history conversation reset midnight day new chat continue" },
  { tab: "memory", sid: "memory_add", title: "Notes Pixie keeps about you", words: "memory notes facts preferences people projects edit delete forget" },
  { tab: "general", sid: "persona", title: "Personality: Pix, Inos, Xtrem, Eon", words: "persona personality style tone character funny nerdy concise short spicy swear face" },
  { tab: "general", sid: "canvas_use", title: "Drawing: how often Pixie uses the canvas", words: "canvas excalidraw draw diagram sketch whiteboard board proactive often export png svg" },
  { tab: "about", title: "Made by s41r4j", words: "developer author github x twitter credits" },
  { tab: "voice", title: "Voice engine · Kokoro, Caramel-2 or system", words: "tts speech speaker download kokoro caramel" },
  { tab: "voice", title: "Voice speed", words: "rate fast slow" },
  { tab: "voice", title: "Speech recognition language", words: "locale language dictation listen" },
  { tab: "sounds", title: "Play sounds", words: "mute audio effects" },
  { tab: "ai", title: "Claude key and models", words: "anthropic api key opus sonnet haiku fable" },
  { tab: "ai", title: "OpenAI key and models", words: "gpt api key chatgpt" },
  { tab: "ai", title: "DeepSeek key and models", words: "api key flash pro" },
  { tab: "ai", title: "Voice model and agents model", words: "fast deep jobs choose pick latest newest context window" },
  { tab: "usage", title: "Tokens and cost", words: "spend money price bill analytics tokens per day" },
  { tab: "usage", title: "Refresh prices", words: "openrouter price list cost per million" },
  { tab: "coding", title: "Coding agent: Codex, Claude Code, opencode", words: "code harness t3 local agent model sandbox permissions folder" },
  { tab: "setup", title: "Microphone, Speech, Screen Recording, Accessibility", words: "permission privacy allow reset tcc" },
  { tab: "apps", sid: "chrome", title: "Chrome extension", words: "browser tabs extension" },
  { tab: "experimental", sid: "exp_connectors", title: "Connectors switch (Experimental)", words: "mcp connectors integrations github notion slack linear turn on show" },
  { tab: "about", sid: "credits", title: "Built with, open-source licences", words: "credits licence license licenses open source excalidraw mermaid three react tauri sherpa kokoro fonts thanks notices" },
  { tab: "about", sid: "health", title: "Checkup, report a problem, log", words: "health checkup check yourself problem bug report issue github log crash broken fix" },
  { tab: "experimental", sid: "exp_3d", title: "3D explanations (Experimental)", words: "3d three model spin rotate anatomy molecule explain" },
  { tab: "connectors", title: "Connectors: GitHub, Notion, Slack, Linear, Jira, Brave Search", words: "mcp notion github slack linear jira confluence atlassian brave search folder connectors integrations" },
  { tab: "apps", sid: "app_calendar", title: "Calendar", words: "events meetings schedule eventkit icloud google calendar" },
  { tab: "apps", sid: "app_reminders", title: "Reminders", words: "todo tasks remind list" },
  { tab: "apps", sid: "app_contacts", title: "Contacts", words: "people email phone address book" },
  { tab: "apps", sid: "app_mail", title: "Apple Mail", words: "email inbox draft reply mail.app" },
  { tab: "apps", title: "Google account: Gmail and Google Calendar", words: "google gmail calendar sign in oauth email drafts integrations" },
  { tab: "about", title: "Version and support folder", words: "about version folder logs" },
  { tab: "usage", title: "Filter by provider or voice/agents", words: "filter all time total spent" },
];

function search(q: string, hidden: Tab[]) {
  const terms = q.toLowerCase().split(/\s+/).filter(Boolean);
  if (!terms.length) return [];
  return INDEX.filter((e) => !hidden.includes(e.tab)).map((e) => {
    const tab = TABS.find((t) => t.id === e.tab)!;
    const hay = `${e.title} ${e.words} ${tab.label}`.toLowerCase();
    const score = terms.every((t) => hay.includes(t)) ? terms.reduce((n, t) => n + (e.title.toLowerCase().includes(t) ? 2 : 1), 0) : 0;
    return { e, tab, score };
  })
    .filter((r) => r.score > 0)
    .sort((a, b) => b.score - a.score);
}

export function Settings() {
  const [tab, setTab] = useState<Tab>(() => (new URLSearchParams(location.search).get("tab") as Tab) || "general");
  const [view, setView] = useState<SettingsView | null>(null);
  const [q, setQ] = useState("");
  const [flash, setFlash] = useState<string | null>(null);
  const searchBox = useRef<HTMLInputElement>(null);
  useEffect(() => {
    api.settings().then((v) => {
      setView(v);
      if (!v.settings.onboarded) setTab("welcome");
    });
    const un = onEvent((e) => {
      if (e.kind === "settings.tab") setTab(e.payload.tab);
      // Pixie changed a setting itself (the pixie tool): show the new values.
      if (e.kind === "settings.external") api.settings().then(setView).catch(() => {});
    });
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey && (e.key === "f" || e.key === "k")) || (e.key === "/" && document.activeElement?.tagName !== "INPUT")) {
        e.preventDefault();
        searchBox.current?.focus();
        searchBox.current?.select();
      }
      if (e.key === "Escape" && document.activeElement === searchBox.current) setQ("");
    };
    window.addEventListener("keydown", onKey);
    return () => {
      un.then((f) => f());
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  // After jumping to a setting, scroll it into view and flash it.
  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => {
      const el = document.querySelector(`[data-sid="${flash}"]`);
      el?.scrollIntoView({ block: "center", behavior: "smooth" });
      el?.classList.add("flash");
      setTimeout(() => el?.classList.remove("flash"), 1400);
      setFlash(null);
    }, 80);
    return () => clearTimeout(t);
  }, [flash, tab]);

  if (tab === "welcome") {
    return (
      <div className="settings settings--welcome" data-tauri-drag-region>
        <Welcome view={view} onSaved={setView} done={() => { setTab("setup"); getCurrentWindow().close(); }} />
      </div>
    );
  }

  // Connectors only show when their Experimental switch is on.
  const hidden: Tab[] = view?.settings.experimental?.connectors ? [] : ["connectors"];
  const results = search(q, hidden);
  const go = (t: Tab, sid?: string) => {
    setTab(t);
    setQ("");
    if (sid) setFlash(sid);
  };
  const cur = TABS.find((t) => t.id === tab);

  return (
    <div className="settings">
      <nav className="settings__nav" data-tauri-drag-region>
        <div className="settings__brand" data-tauri-drag-region>
          <Mark size={26} />
          <span className="wordmark">Pixie</span>
        </div>
        <label className="ssearch">
          <Glyph name="eye" size={13} />
          <input
            data-tip="Find any setting. ⌘F from anywhere in Settings."
            ref={searchBox}
            value={q}
            placeholder="Search settings"
            spellCheck={false}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && results[0]) go(results[0].e.tab, results[0].e.sid);
            }}
          />
          <kbd>⌘F</kbd>
        </label>
        {GROUPS.map((g) => (
          <div key={g.title} className="navgroup">
            <div className="navgroup__title">{g.title}</div>
            {g.tabs.filter((t) => !hidden.includes(t.id)).map((t) => (
              <button key={t.id} className={`navbtn ${tab === t.id && !q ? "is-on" : ""}`} onClick={() => go(t.id)} data-tip={t.blurb}>
                <Glyph name={t.icon} size={14} />
                {t.label}
              </button>
            ))}
          </div>
        ))}
        <div className="settings__spacer" />
        <button className="navbtn navbtn--muted" onClick={() => setTab("welcome")}>Show welcome</button>
      </nav>
      <section className="settings__body">
        {q ? (
          <>
            <header className="settings__head" data-tauri-drag-region>
              <h1>Search</h1>
              <p className="settings__blurb">{results.length ? `${results.length} match${results.length === 1 ? "" : "es"} for “${q}”` : `Nothing matches “${q}”.`}</p>
            </header>
            <div className="settings__content">
              <ul className="sresults">
                {results.map(({ e, tab: t }, i) => (
                  <li key={i}>
                    <button className={`sresult ${i === 0 ? "sresult--first" : ""}`} onClick={() => go(e.tab, e.sid)}>
                      <Glyph name={t.icon} size={14} />
                      <span className="sresult__title">{e.title}</span>
                      <span className="sresult__where">{t.label}</span>
                      {i === 0 && <kbd>↵</kbd>}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          </>
        ) : (
          <>
            <header className="settings__head" data-tauri-drag-region>
              <h1>{cur?.label}</h1>
              {cur?.blurb && <p className="settings__blurb">{cur.blurb}</p>}
            </header>
            <div className="settings__content">
              {tab === "general" && <GeneralPanel view={view} onSaved={setView} />}
              {tab === "setup" && <Permissions />}
              {tab === "ai" && <ModelsPanel view={view} onSaved={setView} />}
              {tab === "usage" && <UsagePanel view={view} onSaved={setView} />}
              {tab === "coding" && <CodingPanel view={view} onSaved={setView} />}
              {tab === "voice" && <VoicePanel view={view} onSaved={setView} />}
              {tab === "sounds" && <SoundsPanel view={view} onSaved={setView} />}
              {tab === "apps" && <AppsPanel view={view} onSaved={setView} />}
              {tab === "connectors" && (hidden.includes("connectors") ? <ConnectorsOff onOpen={() => go("experimental", "exp_connectors")} /> : <ConnectorsPanel />)}
              {tab === "routines" && <RoutinesPanel />}
              {tab === "memory" && <MemoryPanel view={view} onSaved={setView} />}
              {tab === "experimental" && <ExperimentalPanel view={view} onSaved={setView} />}
              {tab === "about" && <AboutPanel view={view} onSaved={setView} />}
            </div>
          </>
        )}
      </section>
    </div>
  );
}
