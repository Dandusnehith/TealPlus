const installCommand = document.querySelector("#install-command").textContent;
const copyStatus = document.querySelector("#copy-status");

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
document.querySelector("#copy-install-hero").addEventListener("click", copyInstallCommand);
