const repository = "Dandusnehith/TealPlus";
const releaseUrl = `https://api.github.com/repos/${repository}/releases/latest`;
const installCommand = document.querySelector("#install-command").textContent;
const copyStatus = document.querySelector("#copy-status");
const releaseStatus = document.querySelector("#release-status");
const releaseVersion = document.querySelector("#release-version");
const downloadButton = document.querySelector("#download-button");

async function copyInstallCommand() {
  let copied = false;
  try {
    await navigator.clipboard.writeText(installCommand);
    copied = true;
  } catch {
    const command = document.querySelector("#install-command");
    const selection = window.getSelection();
    const range = document.createRange();
    range.selectNodeContents(command);
    selection.removeAllRanges();
    selection.addRange(range);
    copied = document.execCommand("copy");
    selection.removeAllRanges();
  }
  copyStatus.textContent = copied
    ? "Copied — paste into PowerShell to install or update Teal."
    : "Copy was blocked by the browser. Select the command above and copy it manually.";
}

document.querySelector("#copy-install").addEventListener("click", copyInstallCommand);
document.querySelector("#install-latest").addEventListener("click", copyInstallCommand);

async function showLatestRelease() {
  try {
    const response = await fetch(releaseUrl, {
      headers: { Accept: "application/vnd.github+json" },
      cache: "no-store",
    });
    if (!response.ok) throw new Error(`GitHub returned ${response.status}`);
    const release = await response.json();
    const archive = release.assets.find((asset) => asset.name === "teal-windows-x64.zip");
    releaseStatus.textContent = `Latest release ${release.tag_name} · Windows x64`;
    releaseVersion.textContent = `Checks for ${release.tag_name} and installs`;
    if (archive) {
      downloadButton.href = archive.browser_download_url;
      downloadButton.setAttribute("download", archive.name);
      downloadButton.querySelector("strong").textContent = "Download Teal";
    } else {
      downloadButton.href = release.html_url;
    }
  } catch {
    releaseStatus.textContent = "Latest release unavailable · open source";
    releaseVersion.textContent = "Browse GitHub releases";
  }
}

showLatestRelease();
