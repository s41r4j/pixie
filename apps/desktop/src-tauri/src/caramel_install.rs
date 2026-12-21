//! Verified, cancellable installation of the optional Caramel-2 runtime and weights.

use crate::AppState;
use pixie_core::sync::LockOk;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;

const MODEL_URL: &str =
    "https://huggingface.co/naklecha/caramel-2/resolve/c9d3330b16626cbbf49339387c67386326aed792";
const MODEL: &[(&str, u64, &str)] = &[
    (
        "config.json",
        4171,
        "8e1d5c0363d9cc824d7ac4030c7e67234c4a518566d9ad15b9275b634d2b937e",
    ),
    (
        "tokenizer.json",
        3676772,
        "f8984687e4a92a3503d521396d454b7d68e9fdaab2a0288eb3536c7c1aa4bc20",
    ),
    (
        "model.safetensors",
        2201743416,
        "8b450164f911c252e4bf3c6814acc4baf7c1c77d9c991fa0c129da07a87ff08a",
    ),
    (
        "vocoder.safetensors",
        182957428,
        "ca9f684d651c06ce388a091300afac81675102c10a11b39f4454adc721fe1e73",
    ),
    (
        "voices.safetensors",
        1789343,
        "d7d9b56e15e1a2be6a4200cfae415a86f3c91ef6122a85a1a35ff747dd6f76f1",
    ),
];

const TEMP_PREFIX: &str = ".caramel-";
/// Room for unpacking the runtime, and to leave the disk usable afterwards.
const SPARE: u64 = 1_000_000_000;
/// Failures in a row without a byte arriving before a download gives up.
const RETRIES: u32 = 5;
const RETRY_DELAY: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 2 });

#[derive(Clone, Default, Serialize)]
pub struct Progress {
    available: bool,
    installing: bool,
    done: u64,
    total: u64,
    error: Option<String>,
}

static STATE: Mutex<Option<(Progress, watch::Sender<bool>)>> = Mutex::new(None);

fn runtime() -> Option<(&'static str, u64, &'static str)> {
    Some((
        option_env!("PIXIE_CARAMEL_RUNTIME_URL")?,
        option_env!("PIXIE_CARAMEL_RUNTIME_BYTES")?.parse().ok()?,
        option_env!("PIXIE_CARAMEL_RUNTIME_SHA256")?,
    ))
}

pub fn root(app: &AppHandle) -> PathBuf {
    crate::kokoro::voices_dir(&app.state::<AppState>().data_dir).join("caramel-2-v1")
}

pub fn has_weights(path: &Path) -> bool {
    MODEL.iter().all(|(name, size, _)| {
        path.join(name)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == *size)
    })
}

pub fn progress() -> Progress {
    STATE
        .lock_ok()
        .as_ref()
        .map(|(p, _)| p.clone())
        .unwrap_or_else(|| Progress {
            available: runtime().is_some(),
            total: MODEL.iter().map(|(_, size, _)| size).sum::<u64>()
                + runtime().map_or(0, |(_, size, _)| size),
            ..Progress::default()
        })
}

pub fn cancel() {
    if let Some((progress, tx)) = STATE.lock_ok().as_ref() {
        if progress.installing {
            tx.send_replace(true);
        }
    }
}

pub fn install(app: AppHandle) -> Result<(), String> {
    if !crate::caramel::supported() {
        return Err("Caramel-2 requires a Mac with Apple Silicon.".into());
    }
    let root = root(&app);
    if has_weights(&root.join("weights")) && root.join("runtime/bin/python3.12").is_file() {
        return Ok(());
    }
    let runtime = runtime().ok_or("The Caramel-2 runtime is available in Pixie releases. This build does not include a runtime download.")?;
    let (tx, cancel) = watch::channel(false);
    {
        let mut state = STATE.lock_ok();
        if state.as_ref().is_some_and(|(p, _)| p.installing) {
            return Ok(());
        }
        *state = Some((
            Progress {
                available: true,
                installing: true,
                total: runtime.1 + MODEL.iter().map(|(_, size, _)| size).sum::<u64>(),
                ..Progress::default()
            },
            tx,
        ));
    }
    tauri::async_runtime::spawn(async move {
        let result = install_files(&root, runtime, cancel.clone()).await;
        if result.is_ok() {
            crate::caramel::retry();
        }
        if let Some((p, _)) = STATE.lock_ok().as_mut() {
            p.installing = false;
            p.error = result.err().filter(|_| !*cancel.borrow());
        }
    });
    Ok(())
}

async fn install_files(
    root: &Path,
    runtime: (&str, u64, &str),
    mut cancel: watch::Receiver<bool>,
) -> Result<(), String> {
    let parent = root.parent().ok_or("Missing Caramel-2 data directory")?;
    std::fs::create_dir_all(parent).map_err(disk_error)?;
    let need = runtime.1 + MODEL.iter().map(|(_, size, _)| size).sum::<u64>() + SPARE;
    if let Some(free) = free_space(parent).filter(|free| *free < need) {
        return Err(format!(
            "Caramel-2 needs about {:.1} GB of free disk space; {:.1} GB is free.",
            need as f64 / 1e9,
            free as f64 / 1e9
        ));
    }
    let temp = tempfile::Builder::new()
        .prefix(TEMP_PREFIX)
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    let stage = temp.path().join("install");
    let weights = stage.join("weights");
    std::fs::create_dir_all(&weights).map_err(|e| e.to_string())?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;
    let archive = temp.path().join("runtime.tar.gz");
    let downloads = async {
        fetch(&client, runtime, &archive).await?;
        for &(name, size, sha) in MODEL {
            let url = format!("{MODEL_URL}/{name}");
            fetch(&client, (&url, size, sha), &weights.join(name)).await?;
        }
        Ok::<_, String>(())
    };
    tokio::select! {
        biased;
        _ = cancel.changed() => return Err("Download cancelled".into()),
        result = downloads => result?,
    }
    let mut tar = tokio::process::Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&stage)
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| e.to_string())?;
    let result = tokio::select! {
        biased;
        _ = cancel.changed() => {
            let _ = tar.kill().await;
            return Err("Download cancelled".into());
        }
        result = tar.wait() => result.map_err(|e| e.to_string())?,
    };
    if !result.success()
        || !stage.join("runtime/bin/python3.12").is_file()
        || !has_weights(&weights)
    {
        return Err("Caramel-2 installation is incomplete.".into());
    }
    if *cancel.borrow() {
        return Err("Download cancelled".into());
    }
    // An incomplete previous install can be replaced after the new one passes verification.
    if root.exists() {
        std::fs::rename(root, temp.path().join("previous")).map_err(|e| e.to_string())?;
    }
    if let Err(e) = std::fs::rename(stage, root) {
        if temp.path().join("previous").exists() {
            let _ = std::fs::rename(temp.path().join("previous"), root);
        }
        return Err(e.to_string());
    }
    Ok(())
}

/// Partial downloads left by a crash or a forced quit; a normal failure cleans up after itself.
pub fn sweep(data_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(crate::kokoro::voices_dir(data_dir)) else {
        return;
    };
    let stale: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_PREFIX))
        .map(|e| e.path())
        .collect();
    if !stale.is_empty() {
        std::thread::spawn(move || {
            for path in stale {
                let _ = std::fs::remove_dir_all(path);
            }
        });
    }
}

#[cfg(target_os = "macos")]
fn free_space(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `path` is NUL-terminated and `stat` is a valid out pointer, read only on success.
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(path.as_ptr(), &mut stat) == 0)
            .then(|| stat.f_bavail as u64 * stat.f_frsize as u64)
    }
}

#[cfg(not(target_os = "macos"))]
fn free_space(_path: &Path) -> Option<u64> {
    None
}

fn disk_error(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::StorageFull {
        "Your disk is full. Free up some space and try again.".into()
    } else {
        e.to_string()
    }
}

enum Broken {
    /// The connection failed: ask again for the rest.
    Retry(String),
    Fatal(String),
}

/// Download one file, carrying on from where it was when the connection drops, then verify it.
async fn fetch(
    client: &reqwest::Client,
    item: (&str, u64, &str),
    path: &Path,
) -> Result<(), String> {
    let (url, size, sha) = item;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut file = tokio::fs::File::create(path).await.map_err(disk_error)?;
    let mut hash = Sha256::new();
    let mut received = 0;
    let mut failures = 0;
    while received < size {
        let before = received;
        match pull(client, url, size, &mut received, &mut hash, &mut file).await {
            Ok(()) => {}
            Err(Broken::Fatal(e)) => return Err(format!("Could not download {name}: {e}")),
            Err(Broken::Retry(e)) => {
                failures = if received > before { 1 } else { failures + 1 };
                if failures > RETRIES {
                    return Err(format!("Could not download {name}: {e}"));
                }
                log::info!("{name}: {e}; continuing from {received} bytes");
                tokio::time::sleep(RETRY_DELAY * failures).await;
            }
        }
    }
    file.flush().await.map_err(disk_error)?;
    if format!("{:x}", hash.finalize()) != sha {
        return Err(format!("{name} failed verification. Try the download again."));
    }
    Ok(())
}

async fn pull(
    client: &reqwest::Client,
    url: &str,
    size: u64,
    received: &mut u64,
    hash: &mut Sha256,
    file: &mut tokio::fs::File,
) -> Result<(), Broken> {
    let retry = |e: reqwest::Error| Broken::Retry(e.without_url().to_string());
    let mut request = client.get(url);
    if *received > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={received}-"));
    }
    let mut response = request.send().await.map_err(retry)?;
    let status = response.status();
    if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(Broken::Retry(format!("the server answered {status}")));
    }
    if !status.is_success() {
        return Err(Broken::Fatal(format!("the server answered {status}")));
    }
    if *received > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(Broken::Fatal("the connection dropped. Try the download again.".into()));
    }
    while let Some(chunk) = response.chunk().await.map_err(retry)? {
        if *received + chunk.len() as u64 > size {
            return Err(Broken::Fatal("it is larger than expected.".into()));
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| Broken::Fatal(disk_error(e)))?;
        hash.update(&chunk);
        *received += chunk.len() as u64;
        if let Some((progress, _)) = STATE.lock_ok().as_mut() {
            progress.done += chunk.len() as u64;
        }
    }
    if *received < size {
        return Err(Broken::Retry("the connection closed early".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Serves `body`, closing the first connection after `cut` bytes; later ones honour Range.
    fn server(body: &'static [u8], cut: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let mut seen = vec![];
            for _ in 0..if cut < body.len() { 2 } else { 1 } {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buf = [0; 2048];
                let n = socket.read(&mut buf).unwrap();
                let head = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                let from = head
                    .lines()
                    .find_map(|l| l.strip_prefix("range: bytes="))
                    .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok());
                let start = from.unwrap_or(0);
                let end = if seen.is_empty() { cut } else { body.len() };
                let status = if from.is_some() { "206 Partial Content" } else { "200 OK" };
                write!(socket, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len() - start).unwrap();
                socket.write_all(&body[start..end]).unwrap();
                seen.push(head);
            }
            seen
        });
        (url, handle)
    }

    #[tokio::test]
    async fn a_dropped_download_continues_and_verifies() {
        let body = b"the first half, and then the second half";
        let sha = format!("{:x}", Sha256::digest(body));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        let (url, server) = server(body, 15);
        fetch(&reqwest::Client::new(), (&url, body.len() as u64, &sha), &path).await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), body);
        assert!(server.join().unwrap()[1].contains("range: bytes=15-"));
    }

    #[tokio::test]
    async fn wrong_contents_and_sizes_are_refused() {
        let body = b"tampered";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        let (url, _server) = server(body, body.len());
        let e = fetch(&reqwest::Client::new(), (&url, 8, "00"), &path).await.unwrap_err();
        assert!(e.contains("failed verification"), "{e}");
        let (url, _server) = server(body, body.len());
        let e = fetch(&reqwest::Client::new(), (&url, 4, "00"), &path).await.unwrap_err();
        assert!(e.contains("larger than expected"), "{e}");
    }
}
