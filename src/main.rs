use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "teal",
    version,
    about = "A reliable Windows SDK and project toolchain"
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
    use super::parse_sdk_spec;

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
}
