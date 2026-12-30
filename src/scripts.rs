use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::app::Action;
use crate::model::{ApplyResult, Snapshot};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Finds a repo folder (`scripts` or `assets`) next to the exe, two levels up
/// (target/debug -> project root while developing) or the crate root itself.
fn locate(kind: &str, probe: &str) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let direct = dir.join(kind);
            if direct.join(probe).exists() {
                return direct;
            }
            if let Some(root) = dir.parent().and_then(|p| p.parent()) {
                let dev = root.join(kind);
                if dev.join(probe).exists() {
                    return dev;
                }
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(kind)
}

pub fn scripts_dir() -> PathBuf {
    locate("scripts", "collect.ps1")
}

pub fn assets_dir() -> PathBuf {
    locate("assets", "fonts")
}

fn run_powershell(script: &Path, args: &[String]) -> Result<String, String> {
    let name = script
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "script".to_string());
    let mut cmd = Command::new("powershell.exe");
    cmd.arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-File")
        .arg(script);
    for arg in args {
        cmd.arg(arg);
    }
    if let Some(dir) = script.parent() {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::null());
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("could not start PowerShell for {name}: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout)
        .trim()
        .trim_start_matches('\u{feff}')
        .to_string();
    if stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{name} produced no output")
        } else {
            stderr
        });
    }
    Ok(stdout)
}

/// Runs the aggregator script that fills every placeholder at once.
pub fn run_collect() -> Result<Snapshot, String> {
    let out = run_powershell(&scripts_dir().join("collect.ps1"), &[])?;
    if std::env::var_os("SHOWSPOT_DEBUG").is_some() {
        if let Some(base) = std::env::var_os("LOCALAPPDATA") {
            let dir = std::path::PathBuf::from(base).join("Showspot");
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("last-snapshot.json"), &out);
        }
    }
    serde_json::from_str::<Snapshot>(&out).map_err(|e| format!("could not parse snapshot JSON: {e}"))
}

/// Runs one of the `set-*.ps1` settings scripts.
pub fn run_action(action: &Action) -> Result<ApplyResult, String> {
    let dir = scripts_dir();
    let (script, args): (&str, Vec<String>) = match action {
        Action::SetSsid(value) => ("set-ssid.ps1", vec!["-Ssid".into(), value.clone()]),
        Action::SetPassword(value) => ("set-password.ps1", vec!["-Password".into(), value.clone()]),
        Action::SetMaxPeers(max) => ("set-max-peers.ps1", vec!["-Max".into(), max.to_string()]),
        Action::SetEnabled(state) => ("set-enabled.ps1", vec!["-State".into(), state.clone()]),
        Action::SetUltra(state) => ("set-ultra.ps1", vec!["-State".into(), state.clone()]),
    };
    let out = run_powershell(&dir.join(script), &args)?;
    serde_json::from_str::<ApplyResult>(&out).map_err(|e| format!("could not parse {script} JSON: {e}"))
}

/// Starts an elevated copy of Showspot (one UAC prompt) for registry changes.
pub fn relaunch_elevated() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let exe_text = exe.to_string_lossy().replace('\'', "''");
    let command = format!("Start-Process -FilePath '{exe_text}' -Verb RunAs");
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &command]);
    cmd.stdin(Stdio::null());
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}
