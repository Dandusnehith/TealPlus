# Security policy

Report security issues privately to the repository owner through GitHub's security advisory feature. Do not publish exploit details in a public issue.

## Installation design

- SDK archives are fetched only from the official Node.js and Go distribution hosts.
- The expected SHA-256 comes from the same vendor's release metadata/checksum file and is verified before extraction.
- Downloads are streamed to a temporary directory on the destination volume and capped at 512 MiB.
- Extraction rejects absolute paths, parent traversal, drive-qualified names, and symbolic links. The expected compiler/runtime executable must exist before the staged install is moved into place.
- The Teal updater requires a release checksum asset and verifies it before replacing the installed executable.
- The PowerShell installer is published in this repository. Review `install.ps1` before piping it to `iex`.

Checksum verification protects against corruption and mismatched artifacts; it does not independently authenticate a compromised vendor, GitHub account, or release workflow.
