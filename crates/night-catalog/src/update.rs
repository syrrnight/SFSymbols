//! Manual update check against this project's GitHub releases.
//! Uses the system's curl and checksum tool, so there is no HTTP or TLS dependency.
//! Draft releases are only visible with a token in `SFSYMBOLS_GITHUB_TOKEN`.
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const RELEASES: &str = "https://api.github.com/repos/syrrnight/SFSymbols/releases?per_page=10";
const TOKEN: &str = "SFSYMBOLS_GITHUB_TOKEN";

#[derive(Debug, PartialEq)]
pub struct Update {
    pub version: String,
    name: String,
    url: String,
    sha256: String,
}

fn parse_version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = [next()?, next()?, next()?];
    parts.next().is_none().then_some(version)
}

/// The installer this build would be upgraded with.
fn suffix() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", _) => Some("-Windows-Universal.exe"),
        ("macos", "aarch64") => Some("-macOS-AppleSilicon-arm64.dmg"),
        ("macos", "x86_64") => Some("-macOS-Intel-x64.dmg"),
        ("linux", "x86_64") => Some("-Linux-x86_64.AppImage"),
        _ => None,
    }
}

fn newest(releases: &[Value], current: &str, suffix: &str) -> Option<Update> {
    let current = parse_version(current)?;
    releases
        .iter()
        .filter(|release| release["prerelease"] != true)
        .filter_map(|release| {
            let version = parse_version(release["tag_name"].as_str()?)?;
            let [a, b, c] = version;
            let wanted = format!("SFSymbols-{a}.{b}.{c}{suffix}");
            let asset = release["assets"]
                .as_array()?
                .iter()
                .find(|asset| asset["name"] == wanted.as_str())?;
            let update = Update {
                version: format!("{a}.{b}.{c}"),
                url: asset["url"].as_str()?.to_owned(),
                sha256: asset["digest"]
                    .as_str()?
                    .strip_prefix("sha256:")?
                    .to_owned(),
                name: wanted,
            };
            (version > current).then_some((version, update))
        })
        .max_by_key(|(version, _)| *version)
        .map(|(_, update)| update)
}

/// A command that does not flash a console window on Windows.
fn quiet(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

fn curl(url: &str, accept: &str, output: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut command = quiet("curl");
    command.args(["--silent", "--fail", "--location", "--proto", "=https"]);
    command.args(["--max-time", "600", "--config", "-"]);
    command.args(["--header", accept, "--user-agent", "SFSymbols"]);
    if let Some(path) = output {
        command.arg("--output").arg(path);
    }
    command.arg(url);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "curl is needed to check for updates, and was not found.")?;
    // The token goes through stdin so it never appears in the process list.
    if let Some(mut stdin) = child.stdin.take() {
        if let Ok(token) = std::env::var(TOKEN) {
            if token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                let _ = writeln!(stdin, "header = \"Authorization: Bearer {token}\"");
            }
        }
    }
    let result = child.wait_with_output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err("Couldn't reach GitHub. Check your connection and try again.".into());
    }
    Ok(result.stdout)
}

/// `Ok(None)` means this build is already the newest.
pub fn check() -> Result<Option<Update>, String> {
    let suffix = suffix().ok_or("No installer is made for this kind of computer.")?;
    let body = curl(RELEASES, "Accept: application/vnd.github+json", None)?;
    let releases: Vec<Value> =
        serde_json::from_slice(&body).map_err(|_| "GitHub sent an unexpected reply.")?;
    if releases.is_empty() {
        return Err("No releases are visible. Drafts need SFSYMBOLS_GITHUB_TOKEN.".into());
    }
    Ok(newest(&releases, env!("CARGO_PKG_VERSION"), suffix))
}

fn sha256(path: &Path) -> Option<String> {
    let (program, before, after): (&str, &[&str], &[&str]) = match std::env::consts::OS {
        "windows" => ("certutil", &["-hashfile"], &["SHA256"]),
        "macos" => ("shasum", &["-a", "256"], &[]),
        _ => ("sha256sum", &[], &[]),
    };
    let output = quiet(program)
        .args(before)
        .arg(path)
        .args(after)
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .find(|word| word.len() == 64 && word.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
}

/// Download to the Downloads folder, keeping the file only if its checksum matches.
pub fn download(update: &Update) -> Result<PathBuf, String> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .ok_or("Your home folder could not be found.")?;
    let folder = PathBuf::from(home).join("Downloads");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let target = folder.join(&update.name);
    let partial = folder.join(format!("{}.part", update.name));
    let fetched = curl(
        &update.url,
        "Accept: application/octet-stream",
        Some(&partial),
    );
    let verified = fetched.and_then(|_| {
        if sha256(&partial).as_deref() == Some(update.sha256.as_str()) {
            fs::rename(&partial, &target).map_err(|e| e.to_string())
        } else {
            Err("The download didn't match its checksum, so it was discarded.".into())
        }
    });
    if verified.is_err() {
        let _ = fs::remove_file(&partial);
    }
    verified.map(|_| target)
}

/// Hand the download to the platform. Returns what the person should do next.
pub fn install(path: &Path) -> Result<&'static str, String> {
    let failed = |e: std::io::Error| e.to_string();
    if cfg!(windows) {
        Command::new(path).spawn().map_err(failed)?;
        return Ok("Close SFSymbols, then finish the installer.");
    }
    if cfg!(target_os = "macos") {
        Command::new("open").arg(path).spawn().map_err(failed)?;
        return Ok("Quit SFSymbols, then drag the new app into Applications.");
    }
    // An AppImage updates by replacing its own file. Rename is atomic, so a
    // failure leaves the current version in place.
    let Some(current) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return Ok("The new AppImage is in your Downloads folder.");
    };
    let staged = current.with_extension("update");
    fs::copy(path, &staged).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)).map_err(failed)?;
    }
    fs::rename(&staged, &current).map_err(failed)?;
    Ok("Updated. Restart SFSymbols to use the new version.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, prerelease: bool) -> Value {
        let name = format!("SFSymbols-{}-x.bin", tag.trim_start_matches('v'));
        json!({"tag_name": tag, "prerelease": prerelease,
               "assets": [{"name": name, "url": "https://example.invalid", "digest": "sha256:ab"}]})
    }

    #[test]
    fn picks_only_a_newer_stable_release_with_a_matching_asset() {
        let releases = [
            release("v1.2.0", false),
            release("v1.10.0", false),
            release("v2.0.0", true),
            release("nightly", false),
        ];
        let found = newest(&releases, "1.0.0", "-x.bin").unwrap();
        assert_eq!(found.version, "1.10.0");
        assert_eq!(newest(&releases, "1.10.0", "-x.bin"), None);
        assert_eq!(newest(&releases, "1.0.0", "-other.bin"), None);
    }
}
