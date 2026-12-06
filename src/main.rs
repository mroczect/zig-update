use std::io::{self, Write};
use std::process::ExitCode;

use zig_update::{Config, Manager, RemoteInstallerApproval, Tool};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        print_help();
        return Ok(());
    };

    if command == "--help" || command == "-h" || command == "help" {
        print_help();
        return Ok(());
    }

    let manager = Manager::with_config(Config::new().map_err(|error| error.to_string())?);

    match command.as_str() {
        "doctor" | "list" => {
            if args.next().is_some() {
                return Err(String::from("unexpected argument; run 'zig-update --help'"));
            }
            print_status(&manager);
            Ok(())
        }
        "install" | "update" => {
            let target = args
                .next()
                .ok_or_else(|| String::from("missing tool name; use zvm, zig, zls, or all"))?;
            let version = parse_version(args)?;
            let config = Config::new()
                .map_err(|error| error.to_string())?
                .with_zig_version(version)
                .map_err(|error| error.to_string())?;
            let manager = Manager::with_config(config);

            if command == "install" {
                install_target(&manager, &target)
            } else {
                update_target(&manager, &target)
            }
        }
        other => Err(format!(
            "unknown command '{other}'; run 'zig-update --help'"
        )),
    }
}

fn parse_version<I>(args: I) -> Result<String, String>
where
    I: Iterator<Item = String>,
{
    let mut version = String::from("master");
    let mut args = args;

    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--version" => {
                version = args
                    .next()
                    .ok_or_else(|| String::from("--version requires a value"))?;
            }
            _ => return Err(format!("unknown argument '{argument}'")),
        }
    }

    Ok(version)
}

fn install_target(manager: &Manager, target: &str) -> Result<(), String> {
    match target {
        "zvm" => {
            if manager.inspect(Tool::Zvm).is_installed() {
                println!("ZVM is already installed.");
                return Ok(());
            }
            install_zvm_interactively(manager)
        }
        "zig" => {
            manager.install_zig().map_err(|error| error.to_string())?;
            println!("Zig installed: {}", manager.config().zig_version());
            Ok(())
        }
        "zls" => {
            manager.install_zls().map_err(|error| error.to_string())?;
            println!(
                "Zig and matching ZLS installed: {}",
                manager.config().zig_version()
            );
            Ok(())
        }
        "all" => {
            if !manager.inspect(Tool::Zvm).is_installed() {
                install_zvm_interactively(manager)?;
            }
            manager
                .install_toolchain()
                .map_err(|error| error.to_string())?;
            println!(
                "Zig and matching ZLS installed: {}",
                manager.config().zig_version()
            );
            Ok(())
        }
        _ => Err(format!(
            "unknown tool '{target}'; supported targets: zvm, zig, zls, all"
        )),
    }
}

fn update_target(manager: &Manager, target: &str) -> Result<(), String> {
    match target {
        "zvm" => {
            manager.update_zvm().map_err(|error| error.to_string())?;
            println!("ZVM updated.");
            Ok(())
        }
        "zig" => {
            manager.update_zig().map_err(|error| error.to_string())?;
            println!("Zig updated: {}", manager.config().zig_version());
            Ok(())
        }
        "zls" => {
            manager.update_zls().map_err(|error| error.to_string())?;
            println!(
                "Zig and matching ZLS updated: {}",
                manager.config().zig_version()
            );
            Ok(())
        }
        "all" => {
            manager.update_all().map_err(|error| error.to_string())?;
            println!(
                "ZVM, Zig, and matching ZLS updated: {}",
                manager.config().zig_version()
            );
            Ok(())
        }
        _ => Err(format!(
            "unknown tool '{target}'; supported targets: zvm, zig, zls, all"
        )),
    }
}

fn install_zvm_interactively(manager: &Manager) -> Result<(), String> {
    println!("ZVM is not installed.");
    println!(
        "The official ZVM installer is remote code and may update your user PATH configuration."
    );
    println!("No administrator privileges will be requested by zig-update.");

    let installer = manager
        .prepare_zvm_installer()
        .map_err(|error| error.to_string())?;

    println!("Installer downloaded to: {}", installer.path().display());
    println!(
        "Inspect this file before execution. Type RUN to execute it, or anything else to cancel:"
    );
    print!("> ");
    io::stdout().flush().map_err(|error| error.to_string())?;

    let mut confirmation = String::new();
    io::stdin()
        .read_line(&mut confirmation)
        .map_err(|error| error.to_string())?;

    if confirmation.trim() != "RUN" {
        return Err(String::from(
            "ZVM installation cancelled; no installer was executed",
        ));
    }

    let approval = RemoteInstallerApproval::user_approved_remote_code();
    manager
        .run_zvm_installer(installer, approval)
        .map_err(|error| error.to_string())?;

    println!("ZVM installed.");
    Ok(())
}

fn print_status(manager: &Manager) {
    println!("Tool status");
    println!("-----------");

    for status in manager.doctor() {
        match status.path {
            Some(path) => {
                println!("{:<11} installed", status.tool.name());
                println!("      {}", path.display());
                if let Some(version) = status.version {
                    println!("      {version}");
                }
            }
            None => println!("{:<11} not found", status.tool.name()),
        }
    }
}

fn print_help() {
    println!(
        "zig-update

A small toolchain manager for ZVM, Zig, and ZLS.

USAGE:
    zig-update doctor
    zig-update list
    zig-update install <zvm|zig|zls|all> [--version <VERSION>]
    zig-update update  <zvm|zig|zls|all> [--version <VERSION>]

EXAMPLES:
    zig-update doctor
    zig-update install zvm
    zig-update install all
    zig-update install zig --version master
    zig-update install zls --version stable
    zig-update update all

NOTES:
    - The default Zig version is 'master'.
    - Installing or updating ZLS also installs the matching Zig version.
    - ZVM's official installer is downloaded first and requires explicit approval.
    - Commands are executed directly; zig-update does not use a shell or sudo.
    - Git is detected by 'doctor' but is not required for ZVM-managed ZLS.

Run 'zig-update --help' to display this message."
    );
}
