//! Runs the probe scripts in hidden PowerShell processes, in parallel, each with a time limit.
use crate::model::{Probe, Scan};
use serde::de::DeserializeOwned;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PRELUDE: &str = include_str!("../probes/prelude.ps1");
pub const PROBE_COUNT: u32 = 6;

fn run_powershell(script: &str, limit: Duration) -> Result<String, String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut child = Command::new(format!(
        r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe"
    ))
    .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"])
    .arg(format!("{PRELUDE}\n{script}"))
    .creation_flags(CREATE_NO_WINDOW)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .map_err(|e| format!("Could not start Windows PowerShell: {e}"))?;

    // Drain both pipes on threads so a full pipe cannot stall the script.
    fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes
        })
    }
    let out = drain(child.stdout.take().ok_or("No output pipe")?);
    let err = drain(child.stderr.take().ok_or("No error pipe")?);

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("No answer within {} seconds", limit.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err(format!("Lost the query process: {e}")),
        }
    }
    let out = String::from_utf8_lossy(&out.join().unwrap_or_default()).trim().to_string();
    if out.is_empty() {
        let err = String::from_utf8_lossy(&err.join().unwrap_or_default()).trim().to_string();
        let line = err.lines().next().unwrap_or("no output").to_string();
        return Err(format!("Windows PowerShell failed: {line}"));
    }
    Ok(out)
}

fn read_probe<T: Probe + DeserializeOwned>(script: &str, limit: Duration) -> T {
    run_powershell(script, limit)
        .and_then(|json| serde_json::from_str(&json).map_err(|e| format!("Unreadable answer from Windows: {e}")))
        .unwrap_or_else(|reason| T::all_missing(&reason))
}

pub async fn run(on_progress: impl Fn(u32) + Send + Sync + 'static) -> Scan {
    let done = Arc::new(AtomicU32::new(0));
    let notify = Arc::new(on_progress);

    async fn probe<T, F>(script: &'static str, seconds: u64, done: Arc<AtomicU32>, notify: Arc<F>) -> T
    where
        T: Probe + DeserializeOwned + Send + 'static,
        F: Fn(u32) + Send + Sync + 'static,
    {
        let result = tokio::task::spawn_blocking(move || read_probe(script, Duration::from_secs(seconds)))
            .await
            .unwrap_or_else(|_| T::all_missing("The query stopped unexpectedly"));
        notify(done.fetch_add(1, Ordering::SeqCst) + 1);
        result
    }
    macro_rules! start {
        ($file:literal, $seconds:literal) => {
            probe(include_str!(concat!("../probes/", $file, ".ps1")), $seconds, done.clone(), notify.clone())
        };
    }

    let (system, graphics, storage, power, security, devices) = tokio::join!(
        start!("system", 40),
        start!("graphics", 40),
        start!("storage", 40),
        start!("battery", 40),
        start!("security", 60),
        start!("devices", 40),
    );

    let mut live = sysinfo::System::new();
    live.refresh_memory();
    Scan {
        scanned_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        elevated: crate::windows::is_elevated(),
        total_memory_bytes: live.total_memory(),
        uptime_seconds: sysinfo::System::uptime(),
        system,
        graphics,
        storage,
        power,
        security,
        devices,
    }
}
