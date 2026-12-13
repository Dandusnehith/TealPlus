# Teal+

Teal+ is a Windows x64 command-line SDK manager and project toolchain. It installs official Node.js and Go distributions into your user profile, verifies their SHA-256 checksums before extraction, and provides project creation, build, run, test, and update commands.

This is the first usable release, not the full product vision. Unsupported languages and desktop features are not simulated; see [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md).

## Install Teal

Open PowerShell and run:

```powershell
irm https://raw.githubusercontent.com/Dandusnehith/TealPlus/main/install.ps1 | iex
```

The installer checks the latest GitHub release, downloads the Windows x64 archive and its published SHA-256 checksum, verifies the archive, and installs `teal.exe` under `%LOCALAPPDATA%\Teal+\bin`. It adds that directory to your **user** PATH. Open a new terminal after first installation.

To update later, run the same command or use:

```powershell
teal self update
```

To check without installing:

```powershell
teal self update --check
```

## Build from source

Requirements: stable Rust, Cargo, and Windows x64.

```powershell
cargo test --all-targets
cargo build --release
.\target\release\teal.exe --help
```

## SDKs

Teal currently supports official Windows x64 ZIP distributions for Node.js and Go. Downloads are staged, capped at 512 MiB, SHA-256 verified against the vendor's version metadata, checked for unsafe paths, and only then moved into the SDK directory.

```powershell
teal sdk list
teal sdk install node
teal sdk install node@22
teal sdk install node --lts
teal sdk install go
teal sdk install go@1.25
teal sdk versions
teal sdk use node 22.15.0
teal env
```

`teal env` prints a PowerShell command that activates selected Teal-managed SDKs in the current shell. Apply it with:

```powershell
Invoke-Expression (teal env)
```

Install paths:

```text
%LOCALAPPDATA%\Teal+\sdks\node\<version>\
%LOCALAPPDATA%\Teal+\sdks\go\<version>\
%LOCALAPPDATA%\Teal+\bin\
```

## Projects

Create a ready-to-run Node.js, Go, or Teal TX project:

```powershell
teal new hello-node --template node
teal new hello-go --template go
teal new hello-tx --template tx
```

Each generated project has a `Teal.toml`, source files, and a runnable test. From its folder:

```powershell
teal build
teal run
teal test
```

Node projects use the real Node executable (`node --check`, `node index.js`, `node --test`). Go projects use the real Go toolchain (`go build`, `go run`, `go test`). TX projects use Teal's included interpreter and check, run, or execute every `.TX` test file.

### Build the example executable

The [Teal+ Go greeter](examples/teal-greeter/) is a complete sample project. From its folder:

```powershell
teal sdk install go
teal test
teal build
.\build\teal-greeter.exe Ada Lovelace
```

Teal+ runs the Go tests and builds a Windows `.exe` with the official Go compiler. You can also [download the prebuilt example](https://github.com/Dandusnehith/TealPlus/releases/latest/download/teal-greeter-windows-x64.exe).

## Teal TX language

Teal TX is Teal's own `.TX` language. It borrows familiar ideas from Python, C++, Rust, and C#, but it is a distinct interpreted language—not a Python/C++/Rust/C# compatibility layer or native compiler.

```tx
struct Point {
    x: int;
    y: int;
    fn sum() -> int {
        return this.x + this.y;
    }
}

fn main() {
    let points = [Point(2, 3), Point(4, 5)];
    let totals = [point.sum() for point in points];
    for total in totals {
        print(total);
    }
}

main();
```

Check or run an individual source file:

```powershell
teal tx check .\main.TX
teal tx run .\main.TX
```

The current runtime supports variables with basic type annotations, functions and closures, structs and methods, enums, arithmetic/boolean/bitwise/comparison operators, arrays/tuples/sets/maps, indexing and member access, list comprehensions, if/else, while/for, match, return/break/continue, try/catch, and a standard library for math, collections, strings, Unicode, JSON, conversions, and assertions. See [the TX language guide](docs/TX_LANGUAGE.md) for the full catalog and limitations.

VS Code syntax highlighting, bracket/comment configuration, and snippets are available as a local extension in [`editors/vscode-teal-tx/`](editors/vscode-teal-tx/).

TX also has direct test and expression workflows:

```powershell
teal tx test .\tests\basic.TX
teal tx eval 'print(2 ** 10);'
```

TX is not CPython, C++, Rust, or C#. It does not currently implement their full grammars or runtimes, native code generation, ownership/borrow checking, inline assembly, imports/modules, async/await, or FFI.

## Commands

```text
teal --help
teal --version
teal sdk list
teal sdk install <node|go>[@version] [--lts]
teal sdk versions [node|go]
teal sdk use <node|go> <installed-version>
teal sdk update <node|go>
teal new <name> --template <node|go>
teal build | run | test
teal tx check <file.TX>
teal tx run <file.TX>
teal tx test <file.TX>
teal tx eval <source>
teal doctor
teal self update [--check]
teal env [--shell powershell]
```

## Development

```powershell
cargo fmt --all
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Release builds are produced by GitHub Actions for Windows x64 when a `v*` tag is pushed. The static landing page is in [`site/`](site/) and is deployed to GitHub Pages from the `main` branch.

## Security

See [SECURITY.md](SECURITY.md) for reporting instructions and installation security details. SDK providers only download from official vendor hosts; Teal release updates verify the checksum asset published alongside the release archive.

## License

MIT. See [LICENSE](LICENSE).
