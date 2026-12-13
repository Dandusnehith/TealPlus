pub mod project;
pub mod sdk;
pub mod tx;

use anyhow::{Context, Result};
use std::{fs, path::PathBuf};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "Dandusnehith/TealPlus";

#[derive(Clone, Debug)]
pub struct TealPaths {
    pub root: PathBuf,
    pub sdks: PathBuf,
    pub bin: PathBuf,
    pub config: PathBuf,
}

impl TealPaths {
    pub fn discover() -> Result<Self> {
        let local = dirs::data_local_dir()
            .context("cannot determine the Windows local app-data directory")?;
        let root = local.join("Teal+");
        Ok(Self {
            sdks: root.join("sdks"),
            bin: root.join("bin"),
            config: root.join("config"),
            root,
        })
    }

    pub fn ensure(&self) -> Result<()> {
        for path in [&self.sdks, &self.bin, &self.config] {
            fs::create_dir_all(path).with_context(|| format!("creating {}", path.display()))?;
        }
        Ok(())
    }
}

pub fn doctor() -> Result<()> {
    let paths = TealPaths::discover()?;
    println!("Teal+ {VERSION}");
    println!("Data directory: {}", paths.root.display());
    println!("Platform: {}", std::env::consts::OS);
    println!("Architecture: {}", std::env::consts::ARCH);
    match std::env::var("PATH") {
        Ok(path)
            if path
                .split(';')
                .any(|entry| entry.eq_ignore_ascii_case(&paths.bin.to_string_lossy())) =>
        {
            println!("Teal SDK bin on PATH: yes");
        }
        _ => println!("Teal SDK bin on PATH: no (run `teal env` to activate in this shell)"),
    }
    if paths.root.exists() {
        println!("Teal data directory: present");
    } else {
        println!("Teal data directory: not created yet");
    }
    sdk::list()
}

pub fn self_update(check_only: bool) -> Result<()> {
    let client = sdk::http_client()?;
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let release: serde_json::Value = client
        .get(url)
        .send()
        .context("checking the latest Teal GitHub release")?
        .error_for_status()
        .context("GitHub release lookup failed")?
        .json()
        .context("reading GitHub release metadata")?;
    let tag = release["tag_name"]
        .as_str()
        .context("release has no tag_name")?;
    let current = semver::Version::parse(VERSION)?;
    let latest = semver::Version::parse(tag.trim_start_matches('v'))
        .with_context(|| format!("invalid release tag '{tag}'"))?;
    if latest <= current {
        println!("Teal is up to date ({VERSION}).");
        return Ok(());
    }
    println!("Teal {latest} is available (installed: {current}).");
    if check_only {
        return Ok(());
    }
    #[cfg(not(windows))]
    anyhow::bail!(
        "automatic Teal updates are currently supported only on Windows; download the release from GitHub"
    );
    #[cfg(windows)]
    {
        let current_exe =
            std::env::current_exe().context("locating the running Teal executable")?;
        if current_exe.file_name().and_then(|name| name.to_str()) != Some("teal.exe") {
            anyhow::bail!("run the installed teal.exe to update Teal");
        }
        let script_url =
            format!("https://raw.githubusercontent.com/{GITHUB_REPO}/main/install.ps1");
        let script = client
            .get(script_url)
            .send()
            .context("downloading the official Teal updater")?
            .error_for_status()
            .context("official updater download failed")?
            .text()
            .context("reading the official updater")?;
        let temp_script =
            std::env::temp_dir().join(format!("teal-update-{}.ps1", std::process::id()));
        fs::write(&temp_script, script).context("writing temporary update script")?;
        let status = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&temp_script)
            .arg("-WaitForPid")
            .arg(std::process::id().to_string())
            .spawn()
            .context("starting the official Teal updater")?;
        let _ = status;
        println!("Updater started. Teal will be replaced after this command exits.");
    }
    Ok(())
}
