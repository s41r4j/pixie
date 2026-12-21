//! Optional Caramel-2 playback on Apple Silicon. One offline MLX worker per app.

use crate::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{broadcast, mpsc, watch};

pub const FEMALE: &str = "caramel-2-female";
pub const MALE: &str = "caramel-2-male";
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Normal,
    Thinking,
    Happy,
    Excited,
    Serious,
}

impl Tone {
    const ALL: [Self; 5] = [
        Self::Normal,
        Self::Thinking,
        Self::Happy,
        Self::Excited,
        Self::Serious,
    ];
    const MARKER_START: u32 = 0xF1000;

    pub fn marker(tag: &str) -> Option<char> {
        let tone = match tag.strip_prefix("tone ")? {
            "normal" => Self::Normal,
            "thinking" => Self::Thinking,
            "happy" => Self::Happy,
            "excited" => Self::Excited,
            "serious" => Self::Serious,
            _ => return None,
        };
        char::from_u32(Self::MARKER_START + tone as u32)
    }

    pub fn from_marker(marker: char) -> Option<Self> {
        let index = (marker as u32).checked_sub(Self::MARKER_START)?;
        Self::ALL.get(index as usize).copied()
    }
}

const IO_TIMEOUT: Duration = Duration::from_secs(10);
const LOAD_TIMEOUT: Duration = Duration::from_secs(45);
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
static FAILED: AtomicBool = AtomicBool::new(false);

pub fn supported() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}

#[derive(Clone)]
struct Source {
    python: PathBuf,
    weights: PathBuf,
}

fn desktop_source() -> Option<Source> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let desktop = PathBuf::from(std::env::var_os("HOME")?).join("Desktop/Voice Model/caramel-2");
    let python = desktop.join(".venv/bin/python");
    let weights = desktop.join("weights");
    (python.is_file() && crate::caramel_install::has_weights(&weights))
        .then_some(Source { python, weights })
}

fn installed_source(app: &AppHandle) -> Option<Source> {
    let dir = crate::caramel_install::root(app);
    let python = dir.join("runtime/bin/python3.12");
    let weights = dir.join("weights");
    if python.is_file() && crate::caramel_install::has_weights(&weights) {
        return Some(Source { python, weights });
    }
    None
}

#[derive(Serialize)]
pub struct Status {
    pub supported: bool,
    pub installed: bool,
    desktop: bool,
    pub failed: bool,
    download: crate::caramel_install::Progress,
}

pub fn status(app: &AppHandle) -> Status {
    Status {
        supported: supported(),
        installed: supported() && (installed_source(app).is_some() || desktop_source().is_some()),
        desktop: supported() && installed_source(app).is_none() && desktop_source().is_some(),
        failed: FAILED.load(Ordering::Acquire),
        download: crate::caramel_install::progress(),
    }
}

pub fn retry() {
    FAILED.store(false, Ordering::Release);
}

struct Request {
    generation: u64,
    source: Source,
    id: String,
    text: String,
    voice: &'static str,
    tone: Tone,
    gain: f32,
    rate: f64,
}

struct Playback {
    requests: mpsc::UnboundedSender<Request>,
    generation: watch::Sender<u64>,
}

static PLAYBACK: OnceLock<Playback> = OnceLock::new();

pub fn speak(
    app: &AppHandle,
    id: &str,
    text: &str,
    voice: &str,
    speed: f64,
    loudness: &str,
    tone: Tone,
) -> bool {
    if !supported() || FAILED.load(Ordering::Acquire) {
        return false;
    }
    let Some(source) = installed_source(app).or_else(desktop_source) else {
        return false;
    };
    let playback = PLAYBACK.get_or_init(|| {
        let (requests, queue) = mpsc::unbounded_channel();
        let (generation, cancel) = watch::channel(0);
        tauri::async_runtime::spawn(run(app.clone(), queue, cancel));
        Playback {
            requests,
            generation,
        }
    });
    let generation = *playback.generation.borrow();
    let gain = match loudness {
        "quiet" => 0.65,
        "loud" => 1.0,
        _ => 0.85,
    };
    playback
        .requests
        .send(Request {
            generation,
            source,
            id: id.into(),
            text: text.into(),
            voice: if voice == MALE { MALE } else { FEMALE },
            tone,
            gain,
            rate: speed.clamp(0.8, 1.3),
        })
        .is_ok()
}

pub fn stop() {
    if let Some(playback) = PLAYBACK.get() {
        playback
            .generation
            .send_modify(|generation| *generation = generation.wrapping_add(1));
    }
}

struct Worker {
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    _child: Child,
}

impl Worker {
    async fn launch(app: &AppHandle, source: &Source) -> Result<Self, String> {
        let script = app
            .path()
            .resource_dir()
            .ok()
            .map(|path| path.join("resources/caramel/worker.py"));
        let script = script
            .filter(|path| path.is_file())
            .or_else(|| {
                cfg!(debug_assertions).then(|| {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../../resources/caramel/worker.py")
                })
            })
            .ok_or("Caramel-2 worker resource is missing")?;
        let mut child = Command::new(&source.python)
            .args(["-s", "-B"])
            .arg(&script)
            .arg(&source.weights)
            .env_clear()
            .env("HF_HUB_OFFLINE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| e.to_string())?;
        let input = child.stdin.take().ok_or("Caramel-2 stdin is unavailable")?;
        let output = BufReader::new(
            child
                .stdout
                .take()
                .ok_or("Caramel-2 stdout is unavailable")?,
        )
        .lines();
        let mut worker = Self {
            input,
            output,
            _child: child,
        };
        let hello = worker.read(LOAD_TIMEOUT).await?;
        if hello["ready"] != true {
            return Err("Caramel-2 did not initialize".into());
        }
        log::info!("Caramel-2 loaded in {} ms", hello["load_ms"]);
        Ok(worker)
    }

    async fn read(&mut self, timeout: Duration) -> Result<Value, String> {
        let line = tokio::time::timeout(timeout, self.output.next_line())
            .await
            .map_err(|_| "Caramel-2 timed out")?
            .map_err(|e| e.to_string())?
            .ok_or("Caramel-2 worker exited")?;
        serde_json::from_str(&line).map_err(|e| e.to_string())
    }
}

async fn run(
    app: AppHandle,
    mut queue: mpsc::UnboundedReceiver<Request>,
    mut cancel: watch::Receiver<u64>,
) {
    let mut worker = None;
    loop {
        let request = match tokio::time::timeout(IDLE_TIMEOUT, queue.recv()).await {
            Ok(Some(request)) => request,
            Ok(None) => break,
            Err(_) => {
                worker = None;
                let Some(request) = queue.recv().await else {
                    break;
                };
                request
            }
        };
        if request.generation != *cancel.borrow_and_update() {
            continue;
        }
        if FAILED.load(Ordering::Acquire) {
            crate::speech::system_voice(&app, &request.id, &request.text);
            continue;
        }
        let mut started = false;
        let result = tokio::select! {
            biased;
            _ = cancel.changed() => None,
            result = play(&app, &mut worker, &request, &mut started) => Some(result),
        };
        if matches!(result, Some(Ok(()))) {
            continue;
        }
        worker = None;
        let helper = app.state::<AppState>().helper.clone();
        if started || result.is_none() {
            let _ = helper
                .call(
                    "caramel_abort",
                    json!({ "utterance": request.id }),
                    IO_TIMEOUT,
                )
                .await;
        }
        if let Some(Err(error)) = result {
            log::warn!("Caramel-2 playback: {error}");
            FAILED.store(true, Ordering::Release);
            if request.generation != *cancel.borrow() {
                continue;
            }
            if started {
                crate::session::speech_failed(&app, &request.id);
            } else {
                crate::speech::system_voice(&app, &request.id, &request.text);
            }
        }
    }
}

async fn play(
    app: &AppHandle,
    worker: &mut Option<Worker>,
    request: &Request,
    started: &mut bool,
) -> Result<(), String> {
    if worker.is_none() {
        *worker = Some(Worker::launch(app, &request.source).await?);
    }
    let worker = worker.as_mut().ok_or("Caramel-2 worker is unavailable")?;
    let helper = app.state::<AppState>().helper.clone();
    let mut events = helper.subscribe();
    let line = format!(
        "{}\n",
        json!({ "text": request.text, "voice": request.voice, "tone": request.tone })
    );
    worker
        .input
        .write_all(line.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let first_buffer = std::time::Instant::now();
    loop {
        // The first phrase after loading also compiles the model's GPU code, which can take a while.
        let wait = if *started { IO_TIMEOUT } else { LOAD_TIMEOUT };
        let response = worker.read(wait).await?;
        if let Some(pcm) = response["pcm"].as_str() {
            helper.call("caramel_chunk", json!({ "utterance": request.id, "pcm": pcm, "gain": request.gain, "rate": request.rate }), IO_TIMEOUT).await?;
            if !*started {
                log::info!(
                    "Caramel-2 first audio in {} ms after worker ready",
                    first_buffer.elapsed().as_millis()
                );
                *started = true;
            }
        } else if response["done"] == true && *started {
            break;
        } else {
            return Err(response["error"]
                .as_str()
                .unwrap_or("Caramel-2 returned no audio")
                .into());
        }
    }
    helper
        .call(
            "caramel_finish",
            json!({ "utterance": request.id }),
            IO_TIMEOUT,
        )
        .await?;
    tokio::time::timeout(Duration::from_secs(120), async {
        loop {
            let (event, data) = match events.recv().await {
                Ok(event) => event,
                // Microphone levels can fill the channel while a phrase is synthesized.
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(e) => return Err(e.to_string()),
            };
            if event == "speak_end" && data["id"] == request.id {
                return Ok(());
            }
            if event == "restarted" {
                return Err("Native audio helper restarted".into());
            }
        }
    })
    .await
    .map_err(|_| "Caramel-2 playback did not finish".to_string())?
}
