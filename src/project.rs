use crate::sdk;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::tempdir_in;

#[derive(Deserialize)]
struct ProjectFile {
    project: ProjectMetadata,
}

#[derive(Deserialize)]
struct ProjectMetadata {
    name: String,
    language: String,
}

pub fn create(name: &str, template: &str, parent: &Path) -> Result<()> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        bail!("project name must contain only ASCII letters, numbers, '-' or '_'");
    }
    if !matches!(template, "node" | "go") {
        bail!("supported templates are node and go");
    }
    let project = parent.join(name);
    if project.exists() {
        bail!("destination already exists: {}", project.display());
    }
    fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    let staging = tempdir_in(parent).context("creating temporary project directory")?;
    let staged_project = staging.path().join(name);
    fs::create_dir(&staged_project).context("creating staged project directory")?;
    match template {
        "node" => create_node_project(name, &staged_project)?,
        "go" => create_go_project(name, &staged_project)?,
        _ => unreachable!(),
    }
    fs::rename(&staged_project, &project)
        .with_context(|| format!("moving completed project into {}", project.display()))?;
    println!("Created {template} project at {}", project.display());
    Ok(())
}

fn create_node_project(name: &str, root: &Path) -> Result<()> {
    let package = serde_json::json!({
        "name": name,
        "private": true,
        "type": "module",
        "scripts": {
            "start": "node index.js",
            "test": "node --test"
        }
    });
    fs::write(
        root.join("package.json"),
        serde_json::to_string_pretty(&package)? + "\n",
    )
    .context("writing package.json")?;
    fs::write(
        root.join("index.js"),
        "export function main() {\n  console.log('Hello from Teal+');\n}\n\nmain();\n",
    )
    .context("writing Node.js entry point")?;
    fs::create_dir(root.join("test")).context("creating test directory")?;
    fs::write(
        root.join("test").join("basic.test.js"),
        "import test from 'node:test';\nimport assert from 'node:assert/strict';\n\ntest('Node.js test runner works', () => {\n  assert.equal(2 + 2, 4);\n});\n",
    )
    .context("writing Node.js test")?;
    write_teal_config(root, name, "node")
}

fn create_go_project(name: &str, root: &Path) -> Result<()> {
    fs::write(root.join("go.mod"), format!("module {name}\n\ngo 1.22\n"))
        .context("writing go.mod")?;
    fs::write(
        root.join("main.go"),
        "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hello from Teal+\")\n}\n",
    )
    .context("writing Go entry point")?;
    fs::write(
        root.join("main_test.go"),
        "package main\n\nimport \"testing\"\n\nfunc TestArithmetic(t *testing.T) {\n\tif 2+2 != 4 {\n\t\tt.Fatal(\"unexpected arithmetic result\")\n\t}\n}\n",
    )
    .context("writing Go test")?;
    write_teal_config(root, name, "go")
}

fn write_teal_config(root: &Path, name: &str, language: &str) -> Result<()> {
    let content = format!("[project]\nname = {name:?}\nlanguage = {language:?}\n");
    fs::write(root.join("Teal.toml"), content).context("writing Teal.toml")
}

fn load_project() -> Result<(PathBuf, ProjectFile)> {
    let root = std::env::current_dir().context("reading current directory")?;
    let config = root.join("Teal.toml");
    let content = fs::read_to_string(&config).with_context(|| {
        format!(
            "no Teal.toml found in {}; run `teal new` first",
            root.display()
        )
    })?;
    let project: ProjectFile = toml::from_str(&content).context("parsing Teal.toml")?;
    if !matches!(project.project.language.as_str(), "node" | "go") {
        bail!(
            "unsupported project language '{}'; supported languages are node and go",
            project.project.language
        );
    }
    Ok((root, project))
}

pub fn execute(action: &str) -> Result<()> {
    let (root, project) = load_project()?;
    let language = project.project.language.as_str();
    let name = project.project.name.as_str();
    let (program, args): (PathBuf, Vec<String>) = match (language, action) {
        ("node", "build") => (
            sdk::executable("node", "node")?,
            vec!["--check".to_owned(), "index.js".to_owned()],
        ),
        ("node", "run") => (
            sdk::executable("node", "node")?,
            vec!["index.js".to_owned()],
        ),
        ("node", "test") => (sdk::executable("node", "node")?, vec!["--test".to_owned()]),
        ("go", "build") => {
            let output = PathBuf::from("build").join(format!("{name}.exe"));
            (
                sdk::executable("go", "go")?,
                vec![
                    "build".to_owned(),
                    "-o".to_owned(),
                    output.to_string_lossy().into_owned(),
                    ".".to_owned(),
                ],
            )
        }
        ("go", "run") => (
            sdk::executable("go", "go")?,
            vec!["run".to_owned(), ".".to_owned()],
        ),
        ("go", "test") => (
            sdk::executable("go", "go")?,
            vec!["test".to_owned(), "./...".to_owned()],
        ),
        (_, other) => bail!("unsupported project operation '{other}'"),
    };
    if language == "go" && action == "build" {
        fs::create_dir_all(root.join("build")).context("creating build output directory")?;
    }
    println!("{action} {} ({language})", project.project.name);
    let status = Command::new(&program)
        .args(&args)
        .current_dir(&root)
        .status()
        .with_context(|| format!("starting {} for {language} project", program.display()))?;
    if !status.success() {
        bail!("{language} {action} failed with {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::create;

    #[test]
    fn creates_node_project_with_test_and_teal_config() {
        let temp = tempfile::tempdir().unwrap();
        create("sample-app", "node", temp.path()).unwrap();
        let root = temp.path().join("sample-app");
        assert!(root.join("Teal.toml").is_file());
        assert!(root.join("package.json").is_file());
        assert!(root.join("test").join("basic.test.js").is_file());
    }

    #[test]
    fn refuses_to_overwrite_a_project() {
        let temp = tempfile::tempdir().unwrap();
        create("sample-app", "go", temp.path()).unwrap();
        assert!(create("sample-app", "go", temp.path()).is_err());
    }
}
