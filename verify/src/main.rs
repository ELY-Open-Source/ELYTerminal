//! The one gate, `cargo verify`; `cargo verify run [BINARY]` runs the real run alone, `cargo verify lint` the mechanical rules.

mod interrupt;
mod lint;
mod run;

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

type Stage = Box<dyn Fn() -> Result<(), String>>;

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("verify's folder lies in the repository");
    if let Err(error) = env::set_current_dir(root) {
        eprintln!("verify: could not enter {}: {error}", root.display());
        return ExitCode::FAILURE;
    }
    if let Err(error) = interrupt::install() {
        eprintln!("verify: {error}");
        return ExitCode::FAILURE;
    }
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let stages: Vec<(&str, Stage)> = match args.first().and_then(|word| word.to_str()) {
        None => vec![
            ("cargo", Box::new(cargo_version)),
            ("fmt", Box::new(|| cargo(&["fmt", "--check"]))),
            (
                "clippy",
                // Apart, so the app is checked with the features it ships with.
                Box::new(|| {
                    let lints = ["--all-targets", "--", "-D", "warnings"];
                    cargo(&[&["clippy", "--locked"][..], &lints].concat())?;
                    cargo(&[&["clippy", "--locked", "--package", "verify"][..], &lints].concat())
                }),
            ),
            (
                "build",
                Box::new(|| cargo(&["build", "--locked", "--release"])),
            ),
            (
                "tests",
                Box::new(|| {
                    cargo(&["test", "--locked", "--quiet"])?;
                    cargo(&["test", "--locked", "--quiet", "--package", "verify"])
                }),
            ),
            ("real run", Box::new(|| run::real_run(None))),
            ("lint", Box::new(lint::check)),
        ],
        Some("run") if args.len() <= 2 => {
            let binary = args.get(1).map(PathBuf::from);
            vec![("real run", Box::new(move || run::real_run(binary.clone())))]
        }
        Some("lint") if args.len() == 1 => vec![("lint", Box::new(lint::check))],
        _ => {
            eprintln!("verify: usage: cargo verify [run [BINARY] | lint]");
            return ExitCode::FAILURE;
        }
    };
    let whole = stages.len() > 1;
    for (name, stage) in stages {
        println!("== {name}");
        if let Err(error) = stage().and_then(|()| interrupt::check()) {
            eprintln!("verify: the {name} stage failed: {error}");
            return ExitCode::FAILURE;
        }
    }
    if whole {
        println!("verify: every stage passed");
    }
    ExitCode::SUCCESS
}

/// The cargo that runs verify, as cargo names it to the programs it runs.
fn cargo_path() -> Result<OsString, String> {
    env::var_os("CARGO").ok_or_else(|| "CARGO is not set; start verify as `cargo verify`".into())
}

fn cargo_version() -> Result<(), String> {
    let cargo = cargo_path()?;
    let output = Command::new(&cargo)
        .arg("--version")
        .output()
        .map_err(|error| format!("could not start {}: {error}", Path::new(&cargo).display()))?;
    let version = String::from_utf8_lossy(&output.stdout);
    print!("{version}");
    if !output.status.success() {
        return Err(format!("`cargo --version` exited with {}", output.status));
    }
    if !version.contains("huacnlee") {
        return Err(format!(
            "{} is not huacnlee's: https://huacnlee.github.io/cargo/",
            Path::new(&cargo).display()
        ));
    }
    Ok(())
}

fn cargo(args: &[&str]) -> Result<(), String> {
    let cargo = cargo_path()?;
    let status = Command::new(&cargo)
        .args(args)
        .status()
        .map_err(|error| format!("could not start `cargo {}`: {error}", args.join(" ")))?;
    interrupt::check()?;
    if !status.success() {
        return Err(format!("`cargo {}` exited with {status}", args.join(" ")));
    }
    Ok(())
}
