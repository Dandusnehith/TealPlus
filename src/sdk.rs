use crate::TealPaths;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
use tempfile::TempDir;

const NODE_INDEX: &str = "https://nodejs.org/dist/index.json";
const GO_INDEX: &str = "https://go.dev/dl/?mode=json&include=all";
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 1024 * 1024 * 1024;

pub fn http_client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("TealPlus/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(60 * 10))
        .build()
        .context("creating HTTPS client")
}

pub fn list() -> Result<()> {
    println!("Supported SDK providers:");
    println!("  node  Official Node.js Windows x64 ZIP (checksum verified)");
    println!("  go    Official Go Windows x64 ZIP (checksum verified)");
    println!("Other providers are not implemented yet.");
    for name in ["node", "go"] {
        let versions = installed_versions(name)?;
        if versions.is_empty() {
            println!("{name}: not installed");
        } else {
            println!("{name}: {}", versions.join(", "));
        }
    }
    Ok(())
}

pub fn versions(sdk: Option<&str>) -> Result<()> {
    let names: Vec<&str> = match sdk {
        Some("node") => vec!["node"],
        Some("go") => vec!["go"],
        Some(other) => bail!("unsupported SDK '{other}'; supported SDKs are node and go"),
        None => vec!["node", "go"],
    };
    for name in names {
        let installed = installed_versions(name)?;
        println!(
            "{name}: {}",
            if installed.is_empty() {
                "none".to_owned()
            } else {
                installed.join(", ")
            }
        );
    }
    Ok(())
}

pub fn install(name: &str, requested: Option<&str>, lts: bool) -> Result<()> {
    if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        bail!("official Teal SDK providers currently support Windows x64 only");
    }
    if requested == Some("latest") && lts {
        bail!("choose either an exact version or --lts, not both");
    }
    let client = http_client()?;
    let paths = TealPaths::discover()?;
    paths.ensure()?;
    match name {
        "node" => install_node(&client, &paths, requested, lts),
        "go" => {
            if lts {
                bail!("Go does not publish an LTS channel; omit --lts");
            }
            install_go(&client, &paths, requested)
        }
        other => bail!("unsupported SDK '{other}'; supported SDKs are node and go"),
    }
}

pub fn select(name: &str, version: &str) -> Result<()> {
    if !matches!(name, "node" | "go") {
        bail!("unsupported SDK '{name}'; supported SDKs are node and go");
    }
    let paths = TealPaths::discover()?;
    let destination = paths.sdks.join(name).join(version);
    if !destination.is_dir() {
        bail!("{name} {version} is not installed; run `teal sdk install {name}@{version}`");
    }
    paths.ensure()?;
    fs::write(paths.config.join(format!("{name}.version")), version)
        .with_context(|| format!("saving selected {name} version"))?;
    println!("Selected {name} {version}.");
    Ok(())
}

pub fn print_environment() -> Result<()> {
    let paths = TealPaths::discover()?;
    let mut entries = Vec::new();
    for sdk in ["node", "go"] {
        let Some(version) = selected_version(&paths, sdk)? else {
            continue;
        };
        let root = paths.sdks.join(sdk).join(version);
        entries.push(if sdk == "go" { root.join("bin") } else { root });
    }
    if entries.is_empty() {
        bail!(
            "no Teal-managed SDK versions selected; install one with `teal sdk install node` or `teal sdk install go`"
        );
    }
    let paths = entries
        .iter()
        .map(|path| path.to_string_lossy().replace('\'', "''"))
        .collect::<Vec<_>>()
        .join(";");
    println!("$env:PATH = '{paths};' + $env:PATH");
    Ok(())
}

pub fn executable(sdk: &str, executable: &str) -> Result<PathBuf> {
    let paths = TealPaths::discover()?;
    if let Some(version) = selected_version(&paths, sdk)? {
        let root = paths.sdks.join(sdk).join(version);
        let candidate = match sdk {
            "node" => root.join("node.exe"),
            "go" => root.join("bin").join("go.exe"),
            _ => bail!("unsupported SDK '{sdk}'"),
        };
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    find_on_path(executable).with_context(|| {
        format!(
            "no selected Teal {sdk} SDK or '{executable}' on PATH; run `teal sdk install {sdk}`"
        )
    })
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).find_map(|dir| {
        let candidate = dir.join(name);
        if candidate.is_file() {
            Some(candidate)
        } else if cfg!(windows) {
            let exe = dir.join(format!("{name}.exe"));
            exe.is_file().then_some(exe)
        } else {
            None
        }
    })
}

fn selected_version(paths: &TealPaths, name: &str) -> Result<Option<String>> {
    let selection_file = paths.config.join(format!("{name}.version"));
    if selection_file.is_file() {
        let version = fs::read_to_string(&selection_file)
            .with_context(|| format!("reading selected {name} version"))?
            .trim()
            .to_owned();
        if !version.is_empty() && paths.sdks.join(name).join(&version).is_dir() {
            return Ok(Some(version));
        }
    }
    Ok(installed_versions(name)?.into_iter().next())
}

fn installed_versions(name: &str) -> Result<Vec<String>> {
    let root = TealPaths::discover()?.sdks.join(name);
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut result = fs::read_dir(&root)
        .with_context(|| format!("reading installed {name} SDKs"))?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            entry
                .file_type()
                .ok()
                .filter(|kind| kind.is_dir())
                .map(|_| entry.file_name().to_string_lossy().into_owned())
        })
        .collect::<Vec<_>>();
    result.sort_by_key(|version| std::cmp::Reverse(version_key(version)));
    Ok(result)
}

fn version_key(version: &str) -> (u32, u32, u32) {
    let mut pieces = version
        .trim_start_matches('v')
        .split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0));
    (
        pieces.next().unwrap_or(0),
        pieces.next().unwrap_or(0),
        pieces.next().unwrap_or(0),
    )
}

#[derive(Deserialize)]
struct NodeRelease {
    version: String,
    lts: serde_json::Value,
    files: Vec<String>,
}

fn install_node(
    client: &reqwest::blocking::Client,
    paths: &TealPaths,
    requested: Option<&str>,
    lts: bool,
) -> Result<()> {
    let releases: Vec<NodeRelease> = client
        .get(NODE_INDEX)
        .send()
        .context("fetching the official Node.js version index")?
        .error_for_status()
        .context("Node.js version index returned an error")?
        .json()
        .context("parsing Node.js version index")?;
    let release = releases
        .iter()
        .find(|release| {
            release.files.iter().any(|file| file == "win-x64-zip")
                && !release.version.contains('-')
                && (!lts || release.lts.as_bool().unwrap_or(false) || release.lts.is_string())
                && requested.is_none_or(|spec| version_matches(&release.version, spec))
        })
        .with_context(|| {
            requested.map_or_else(
                || "no matching stable Node.js release is available".to_owned(),
                |version| format!("no stable Node.js release matches '{version}'"),
            )
        })?;
    let version = release.version.trim_start_matches('v');
    let destination = paths.sdks.join("node").join(version);
    if destination.exists() {
        if destination.join("node.exe").is_file() {
            println!("Node.js {version} is already installed.");
            return Ok(());
        }
        bail!(
            "an incomplete Node.js {version} directory already exists at {}; inspect it before removing it",
            destination.display()
        );
    }
    let archive_name = format!("node-v{version}-win-x64.zip");
    let base_url = format!("https://nodejs.org/dist/v{version}");
    let checksum_url = format!("{base_url}/SHASUMS256.txt");
    let checksums = get_text(client, &checksum_url)?;
    let expected = checksum_for(&checksums, &archive_name)
        .with_context(|| format!("finding the official checksum for {archive_name}"))?;
    let archive_url = format!("{base_url}/{archive_name}");
    install_zip(
        client,
        paths,
        "node",
        version,
        &archive_url,
        &expected,
        true,
    )?;
    println!("Installed Node.js {version} from the official Node.js distribution.");
    Ok(())
}

fn version_matches(full: &str, requested: &str) -> bool {
    let full = full.trim_start_matches("go").trim_start_matches('v');
    let requested = requested.trim_start_matches('v');
    full == requested
        || (requested
            .split('.')
            .all(|piece| !piece.is_empty() && piece.chars().all(|c| c.is_ascii_digit()))
            && full.starts_with(&format!("{requested}.")))
}

#[derive(Deserialize)]
struct GoRelease {
    version: String,
    files: Vec<GoFile>,
}

#[derive(Deserialize)]
struct GoFile {
    filename: String,
    os: String,
    arch: String,
    sha256: String,
}

fn install_go(
    client: &reqwest::blocking::Client,
    paths: &TealPaths,
    requested: Option<&str>,
) -> Result<()> {
    let releases: Vec<GoRelease> = client
        .get(GO_INDEX)
        .send()
        .context("fetching the official Go version index")?
        .error_for_status()
        .context("Go version index returned an error")?
        .json()
        .context("parsing Go version index")?;
    let release = releases
        .iter()
        .find(|release| {
            !release.version.contains("rc")
                && !release.version.contains("beta")
                && requested.is_none_or(|version| version_matches(&release.version, version))
                && release.files.iter().any(|file| {
                    file.os == "windows" && file.arch == "amd64" && file.filename.ends_with(".zip")
                })
        })
        .with_context(|| {
            requested.map_or_else(
                || "no stable Go release is available".to_owned(),
                |version| format!("no stable Go release matches '{version}'"),
            )
        })?;
    let file = release
        .files
        .iter()
        .find(|file| {
            file.os == "windows" && file.arch == "amd64" && file.filename.ends_with(".zip")
        })
        .context("official Go release has no Windows x64 ZIP")?;
    let version = release.version.trim_start_matches("go");
    let destination = paths.sdks.join("go").join(version);
    if destination.exists() {
        if destination.join("bin").join("go.exe").is_file() {
            println!("Go {version} is already installed.");
            return Ok(());
        }
        bail!(
            "an incomplete Go {version} directory already exists at {}; inspect it before removing it",
            destination.display()
        );
    }
    let url = format!("https://go.dev/dl/{}", file.filename);
    install_zip(client, paths, "go", version, &url, &file.sha256, true)?;
    println!("Installed Go {version} from the official Go distribution.");
    Ok(())
}

fn get_text(client: &reqwest::blocking::Client, url: &str) -> Result<String> {
    client
        .get(url)
        .send()
        .with_context(|| format!("requesting {url}"))?
        .error_for_status()
        .with_context(|| format!("request failed for {url}"))?
        .text()
        .with_context(|| format!("reading response from {url}"))
}

fn checksum_for(checksums: &str, filename: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let hash = fields.next()?;
        let name = fields.next()?.trim_start_matches('*');
        (name == filename && valid_sha256(hash)).then(|| hash.to_ascii_lowercase())
    })
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn install_zip(
    client: &reqwest::blocking::Client,
    paths: &TealPaths,
    sdk: &str,
    version: &str,
    url: &str,
    expected_sha256: &str,
    strip_one_directory: bool,
) -> Result<()> {
    if !valid_sha256(expected_sha256) {
        bail!("official server provided an invalid SHA-256 checksum");
    }
    let destination = paths.sdks.join(sdk).join(version);
    if destination.exists() {
        bail!(
            "{sdk} {version} is already installed at {}",
            destination.display()
        );
    }
    let parent = destination
        .parent()
        .context("SDK destination has no parent")?;
    fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    let staging = TempDir::new_in(parent).context("creating SDK staging directory")?;
    let archive_path = staging.path().join("download.zip");
    let mut response = client
        .get(url)
        .send()
        .with_context(|| format!("downloading {url}"))?
        .error_for_status()
        .with_context(|| format!("download failed for {url}"))?;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_DOWNLOAD_BYTES)
    {
        bail!("SDK archive exceeds the 512 MiB download limit");
    }
    let mut archive = File::create(&archive_path).context("creating temporary SDK archive")?;
    let mut hasher = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = response.read(&mut buffer).context("reading SDK download")?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > MAX_DOWNLOAD_BYTES {
            bail!("SDK archive exceeds the 512 MiB download limit");
        }
        hasher.update(&buffer[..count]);
        archive
            .write_all(&buffer[..count])
            .context("writing SDK archive")?;
    }
    let actual = format!("{:x}", hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        bail!("SHA-256 verification failed for {sdk} {version}; refusing to extract");
    }
    archive.flush().context("flushing SDK archive")?;
    drop(archive);
    let payload = staging.path().join("payload");
    fs::create_dir(&payload).context("creating SDK extraction directory")?;
    let file = File::open(&archive_path).context("opening verified SDK archive")?;
    let mut zip = zip::ZipArchive::new(file).context("reading verified SDK ZIP archive")?;
    let mut extracted_bytes = 0u64;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).context("reading SDK archive entry")?;
        extracted_bytes = extracted_bytes.saturating_add(entry.size());
        if extracted_bytes > MAX_EXTRACTED_BYTES {
            bail!("SDK archive expands beyond the 1 GiB extraction limit");
        }
        let raw_name = entry.name().replace('\\', "/");
        let components = Path::new(&raw_name).components().collect::<Vec<_>>();
        if components.iter().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) || raw_name.contains(':')
        {
            bail!("unsafe path in SDK archive: {raw_name}");
        }
        let relative = if strip_one_directory {
            let Some((_, rest)) = raw_name.split_once('/') else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            PathBuf::from(rest)
        } else {
            PathBuf::from(&raw_name)
        };
        let output = payload.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output).context("creating SDK directory")?;
            continue;
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            bail!("SDK archive contains an unsupported symbolic link");
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).context("creating SDK directory")?;
        }
        let mut output_file = File::create(&output).context("creating extracted SDK file")?;
        std::io::copy(&mut entry, &mut output_file).context("extracting SDK file")?;
    }
    let executable = match sdk {
        "node" => payload.join("node.exe"),
        "go" => payload.join("bin").join("go.exe"),
        _ => bail!("no executable validation for SDK '{sdk}'"),
    };
    if !executable.is_file() {
        bail!(
            "verified archive did not contain the expected {}",
            executable.display()
        );
    }
    fs::rename(&payload, &destination).with_context(|| {
        format!(
            "moving verified {sdk} installation into {}",
            destination.display()
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{checksum_for, valid_sha256, version_matches};

    #[test]
    fn resolves_exact_and_major_versions_without_matching_similar_prefixes() {
        assert!(version_matches("v22.4.0", "22"));
        assert!(version_matches("v22.4.0", "22.4"));
        assert!(version_matches("v22.4.0", "v22.4.0"));
        assert!(version_matches("go1.25.5", "1.25"));
        assert!(!version_matches("v220.0.0", "22"));
        assert!(!version_matches("v22.4.0", "22.5"));
    }

    #[test]
    fn parses_node_checksum_lines_and_rejects_bad_hashes() {
        let hash = "a".repeat(64);
        assert_eq!(
            checksum_for(
                &format!("{hash} *node-v22.0.0-win-x64.zip\n"),
                "node-v22.0.0-win-x64.zip"
            ),
            Some(hash)
        );
        assert!(checksum_for("bad-hash file.zip", "file.zip").is_none());
        assert!(!valid_sha256("abc"));
    }
}
