# Contributing

Contributions are welcome. Keep changes focused, document supported behavior, and do not claim a provider works until its real install workflow has been tested.

## Local checks

On Windows x64 with stable Rust installed:

```powershell
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build --release
```

SDK provider changes should include tests for version resolution and checksum handling. Exercise the official distribution end to end before marking a provider supported in `IMPLEMENTATION_STATUS.md`.

## Pull requests

Explain the user-visible change, security implications for downloads or process execution, and the commands used to validate it. Do not include vendor binaries or generated build output.
