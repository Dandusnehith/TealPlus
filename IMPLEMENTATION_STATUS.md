# Implementation status

Last updated: 2026-12-12

Teal+ is an early, Windows x64 CLI release. This file distinguishes working features from planned work; a feature is not complete merely because it appears in the product vision.

## Implemented

- Rust CLI with help, version, contextual errors, and Windows user-data paths.
- Official Node.js Windows x64 ZIP provider: stable/latest, LTS, major/minor/exact selection, vendor SHA-256 verification, staging, safe extraction, and multiple versions.
- Official Go Windows x64 ZIP provider: stable/latest and major/minor/exact selection, Go metadata SHA-256 verification, staging, safe extraction, and multiple versions.
- Per-SDK version selection, installed-version listing, shell environment output, basic diagnostics.
- Node.js and Go project templates with `Teal.toml`, executable build/run/test operations, and focused unit tests.
- Teal-generated Go greeter example with passing tests and a Teal-built Windows executable published with releases.
- Teal TX `.TX` lexer, parser, interpreter, project template, and CLI check/run/test/eval workflows; math, collection, string, Unicode, conversion, assertion, and JSON standard-library APIs; VS Code highlighting/snippets; and explicit language limitations.
- Latest Teal release check and Windows self-update through the verified release installer.
- GitHub Actions CI and Windows release workflow; GitHub Pages landing page with stable links to latest release assets.

## Not implemented yet

- Python, Rustup, Java, .NET, C/C++, Zig, and all other SDK providers.
- Full Python, C++, Rust, or C# compatibility; native TX compilation, imports/modules, async/await, ownership checking, inline assembly, and FFI.
- macOS/Linux SDK installs, Windows ARM64, GUI/Studio/Tauri, and an installer/uninstaller package.
- Teal package management, project dependencies/lockfile, workspaces, task runner, plugins, registries, profiles, rollback, SDK uninstall/repair, and persistent structured operation history.
- Runtime provider integration tests against every vendor and full Windows installer/upgrade acceptance tests.

`teal sdk install` deliberately rejects providers that are not implemented. It never substitutes another SDK or reports a fake successful install.
