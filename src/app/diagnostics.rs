use std::{backtrace::Backtrace, fs, io::Write, time::SystemTime};

/// GUI builds may have no stderr handle. Keep panic diagnostics on this machine.
pub fn record(message: &str) {
    let primary = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("crash.log")));
    let fallback = std::env::temp_dir().join("Noia-DNF/crash.log");
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let entry = format!(
        "\n[unix={timestamp} pid={}] {message}\n",
        std::process::id()
    );
    for path in primary.into_iter().chain([fallback]) {
        if let Some(parent) = path.parent()
            && fs::create_dir_all(parent).is_ok()
            && let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path)
            && file.write_all(entry.as_bytes()).is_ok()
        {
            let _ = file.sync_all();
            break;
        }
    }
}

pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record(&format!("{info}\n{}", Backtrace::force_capture()));
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn panic_log_is_beside_executable() {
        const CHILD: &str = "NOIA_PANIC_LOG_TEST_CHILD";
        if std::env::var_os(CHILD).is_some() {
            super::install();
            panic!("panic-log-location-regression");
        }
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("panic-log-test.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let output = std::process::Command::new(exe)
            .env(CHILD, "1")
            .args([
                "--exact",
                "app::diagnostics::tests::panic_log_is_beside_executable",
            ])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let log = std::fs::read_to_string(dir.path().join("crash.log")).unwrap();
        assert!(log.contains("panic-log-location-regression"));
        assert!(log.contains("diagnostics.rs"));
        // A copied executable may not have its PDB available; raw stack frames
        // must still be recorded even when function names cannot be resolved.
        assert!(log.lines().any(|line| line.trim_start().starts_with("0:")));
        assert!(!dir.path().join("settings/crash.log").exists());
    }
}
