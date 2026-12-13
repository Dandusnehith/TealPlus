use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use std::{fs, path::PathBuf};

#[derive(Parser)]
#[command(
    name = "teal",
    version,
    about = "A Windows SDK manager, project toolchain, and Teal TX language"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Show supported SDKs and installed versions
    Sdk {
        #[command(subcommand)]
        command: SdkCommand,
    },
    /// Create a working project from a supported template
    New {
        name: String,
        #[arg(long, default_value = "node")]
        template: String,
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
    /// Build the Teal project in the current directory
    Build,
    /// Run the Teal project in the current directory
    Run,
    /// Test the Teal project in the current directory
    Test,
    /// Check or run a .TX language source file
    Tx {
        #[command(subcommand)]
        command: TxCommand,
    },
    /// Check local Teal configuration and installed SDKs
    Doctor,
    /// Check for or install the latest Teal release
    #[command(name = "self")]
    SelfManage {
        #[command(subcommand)]
        command: SelfCommand,
    },
    /// Print shell commands that activate the selected SDKs
    Env {
        #[arg(long, default_value = "powershell")]
        shell: String,
    },
}

#[derive(Subcommand)]
enum SdkCommand {
    /// List supported and installed SDKs
    List,
    /// Install the latest or a selected version of node or go
    Install {
        /// SDK name with optional version, for example node@22 or go@1.25.5
        sdk: String,
        #[arg(long)]
        lts: bool,
    },
    /// Show versions installed by Teal
    Versions { sdk: Option<String> },
    /// Select the version used by teal env
    Use { sdk: String, version: String },
    /// Install the latest version of an SDK already installed
    Update { sdk: String },
}

#[derive(Subcommand)]
enum SelfCommand {
    /// Check for or install the latest Teal release
    Update {
        #[arg(long)]
        check: bool,
    },
}

#[derive(Subcommand)]
enum TxCommand {
    /// Check .TX source syntax without running it
    Check { file: PathBuf },
    /// Run a .TX source file
    Run { file: PathBuf },
    /// Run one .TX test file and report success
    Test { file: PathBuf },
    /// Run a short TX program passed on the command line
    Eval { source: String },
}

fn main() {
    if let Err(error) = run() {
        eprintln!("teal: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        None => {
            use clap::CommandFactory;
            Cli::command().print_help()?;
            println!();
        }
        Some(Command::Sdk { command }) => match command {
            SdkCommand::List => teal::sdk::list()?,
            SdkCommand::Install { sdk, lts } => {
                let (name, version) = parse_sdk_spec(&sdk)?;
                teal::sdk::install(&name, version.as_deref(), lts)?;
            }
            SdkCommand::Versions { sdk } => {
                let sdk = sdk.map(|name| name.to_ascii_lowercase());
                teal::sdk::versions(sdk.as_deref())?;
            }
            SdkCommand::Use { sdk, version } => {
                teal::sdk::select(&sdk.to_ascii_lowercase(), &version)?
            }
            SdkCommand::Update { sdk } => {
                teal::sdk::install(&sdk.to_ascii_lowercase(), None, false)?;
            }
        },
        Some(Command::New {
            name,
            template,
            path,
        }) => teal::project::create(&name, &template, &path)?,
        Some(Command::Build) => teal::project::execute("build")?,
        Some(Command::Run) => teal::project::execute("run")?,
        Some(Command::Test) => teal::project::execute("test")?,
        Some(Command::Tx { command }) => match command {
            TxCommand::Check { file } => {
                let source = read_tx_file(&file)?;
                teal::tx::check(&source).map_err(anyhow::Error::msg)?;
                println!("TX syntax is valid: {}", file.display());
            }
            TxCommand::Run { file } => {
                let source = read_tx_file(&file)?;
                let result = teal::tx::run(&source).map_err(anyhow::Error::msg)?;
                print!("{}", result.output);
            }
            TxCommand::Test { file } => {
                let source = read_tx_file(&file)?;
                let result = teal::tx::run(&source).map_err(anyhow::Error::msg)?;
                print!("{}", result.output);
                println!("TX test passed: {}", file.display());
            }
            TxCommand::Eval { source } => {
                let result = teal::tx::run(&source).map_err(anyhow::Error::msg)?;
                print!("{}", result.output);
            }
        },
        Some(Command::Doctor) => teal::doctor()?,
        Some(Command::SelfManage { command }) => match command {
            SelfCommand::Update { check } => teal::self_update(check)?,
        },
        Some(Command::Env { shell }) => {
            if shell != "powershell" {
                bail!("only --shell powershell is currently supported");
            }
            teal::sdk::print_environment()?;
        }
    }
    Ok(())
}

fn read_tx_file(file: &PathBuf) -> Result<String> {
    if !file
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("tx"))
    {
        bail!(
            "TX source files must use the .TX extension: {}",
            file.display()
        );
    }
    fs::read_to_string(file).with_context(|| format!("reading TX source file {}", file.display()))
}

fn parse_sdk_spec(spec: &str) -> Result<(String, Option<String>)> {
    let (name, version) = spec
        .split_once('@')
        .map_or((spec, None), |(name, version)| (name, Some(version)));
    let name = name.to_ascii_lowercase();
    if !matches!(name.as_str(), "node" | "go") {
        bail!("unsupported SDK '{name}'; supported SDKs are node and go");
    }
    if version.is_some_and(str::is_empty) {
        bail!("version after '@' must not be empty");
    }
    Ok((name, version.map(str::to_owned)))
}

#[cfg(test)]
mod tests {
    use super::{parse_sdk_spec, read_tx_file};

    #[test]
    fn parses_sdk_and_optional_version() {
        assert_eq!(
            parse_sdk_spec("Node@22").unwrap(),
            ("node".to_owned(), Some("22".to_owned()))
        );
        assert_eq!(parse_sdk_spec("go").unwrap(), ("go".to_owned(), None));
    }

    #[test]
    fn rejects_empty_or_unknown_sdk_specs() {
        assert!(parse_sdk_spec("node@").is_err());
        assert!(parse_sdk_spec("python").is_err());
    }

    #[test]
    fn reads_tx_files_case_insensitively_and_rejects_other_extensions() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("sample.TX");
        std::fs::write(&source, "print(42);").unwrap();
        assert_eq!(read_tx_file(&source).unwrap(), "print(42);");
        assert!(read_tx_file(&directory.path().join("sample.py")).is_err());
    }
}
