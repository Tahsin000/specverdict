//! WebView2 needs a folder on disk. It gets a temporary one per run, removed on exit.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessesToUpdate, System};

const PREFIX: &str = "SpecVerdict-";

pub fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("{PREFIX}{}", std::process::id()))
}

/// Retries because WebView2 releases its files shortly after the window closes.
pub fn remove(folder: &Path, patience: Duration) -> bool {
    let started = Instant::now();
    loop {
        if !folder.exists() || std::fs::remove_dir_all(folder).is_ok() {
            return true;
        }
        if started.elapsed() > patience {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Process id from a leftover folder name, or None if the folder is not one of ours.
fn owner(name: &str) -> Option<u32> {
    name.strip_prefix(PREFIX)?.parse().ok()
}

/// Clears folders left by a crash. Folders of copies that are still running stay.
pub fn sweep() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let stale: Vec<(PathBuf, u32)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| Some((e.path(), owner(e.file_name().to_str()?)?)))
        .collect();
    if stale.is_empty() {
        return;
    }
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    for (path, pid) in stale {
        let running = pid != std::process::id()
            && system
                .process(Pid::from_u32(pid))
                .is_some_and(|p| p.name().to_string_lossy().to_lowercase().contains("specverdict"));
        if !running {
            remove(&path, Duration::ZERO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::owner;

    #[test]
    fn only_own_folders_match() {
        assert_eq!(owner("SpecVerdict-412"), Some(412));
        assert_eq!(owner("SpecVerdict-battery-412.xml"), None);
        assert_eq!(owner("SpecVerdict-"), None);
        assert_eq!(owner("Other-412"), None);
    }
}
