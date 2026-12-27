//! Runs the six probes in parallel. Each one always returns, with a reason for anything it could not read.
#[cfg(target_os = "macos")]
use crate::mac as probes;
use crate::model::{Platform, Probe, Scan};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

pub const PROBE_COUNT: u32 = 6;

/// On Windows every probe is a PowerShell script.
#[cfg(windows)]
mod windows_probes {
    use crate::command;
    use crate::model::*;
    use serde::de::DeserializeOwned;
    use std::process::Command;
    use std::time::Duration;

    fn read<T: Probe + DeserializeOwned>(script: &str, seconds: u64) -> T {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let mut powershell = Command::new(format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe"));
        powershell
            .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"])
            .arg(format!("{}\n{script}", include_str!("../probes/prelude.ps1")));
        command::run(&mut powershell, Duration::from_secs(seconds))
            .and_then(|json| serde_json::from_str(&json).map_err(|e| format!("Unreadable answer from Windows: {e}")))
            .unwrap_or_else(|reason| T::all_missing(&reason))
    }

    pub fn system() -> SystemInfo {
        read(include_str!("../probes/system.ps1"), 40)
    }
    pub fn graphics() -> Graphics {
        read(include_str!("../probes/graphics.ps1"), 40)
    }
    pub fn storage() -> Storage {
        read(include_str!("../probes/storage.ps1"), 40)
    }
    pub fn power() -> Power {
        read(include_str!("../probes/battery.ps1"), 40)
    }
    pub fn security() -> Security {
        read(include_str!("../probes/security.ps1"), 60)
    }
    pub fn devices() -> Devices {
        read(include_str!("../probes/devices.ps1"), 40)
    }
}
#[cfg(windows)]
use windows_probes as probes;

pub async fn run(on_progress: impl Fn(u32) + Send + Sync + 'static) -> Scan {
    let done = Arc::new(AtomicU32::new(0));
    let notify = Arc::new(on_progress);

    async fn probe<T, F>(read: fn() -> T, done: Arc<AtomicU32>, notify: Arc<F>) -> T
    where
        T: Probe + Send + 'static,
        F: Fn(u32) + Send + Sync + 'static,
    {
        let result = tokio::task::spawn_blocking(read)
            .await
            .unwrap_or_else(|_| T::all_missing("The query stopped unexpectedly"));
        notify(done.fetch_add(1, Ordering::SeqCst) + 1);
        result
    }

    let (system, graphics, storage, power, security, devices) = tokio::join!(
        probe(probes::system, done.clone(), notify.clone()),
        probe(probes::graphics, done.clone(), notify.clone()),
        probe(probes::storage, done.clone(), notify.clone()),
        probe(probes::power, done.clone(), notify.clone()),
        probe(probes::security, done.clone(), notify.clone()),
        probe(probes::devices, done.clone(), notify.clone()),
    );

    let mut live = sysinfo::System::new();
    live.refresh_memory();
    Scan {
        platform: Platform::current(),
        scanned_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        elevated: crate::elevation::is_elevated(),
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
