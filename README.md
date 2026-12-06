# zig-update

A command-line tool and Rust library that installs and updates ZVM, Zig, and ZLS together.

## What it does

- Installs ZVM (Zig Version Manager) by downloading and running the official installer.
- Installs Zig through ZVM.
- Installs ZLS through ZVM so the language server version always matches the compiler.
- Reports the location and version of ZVM, Zig, ZLS, Git, curl, bash, and PowerShell.
- Exposes the same operations as a Rust library (`zig_update`).

## What it does not do

- Does not build Zig or ZLS from source.
- Does not manage multiple Zig versions at once. Use ZVM directly for that.
- Does not modify `PATH` or shell startup files.
- Does not request or use administrator privileges.
- Does not delete existing toolchains.
- Has no Cargo dependencies; uses only the Rust standard library.

## Requirements

**Build:** Rust 1.85 or newer (`edition = "2024"`). Stable is sufficient.

**Runtime, for `install` and `update`:**

| Tool                       | Needed on                                            |
| :------------------------- | :--------------------------------------------------- |
| `curl`                     | Unix and Windows (Windows 10 1803+ ships `curl.exe`) |
| `bash`                     | Unix                                                 |
| `powershell.exe` or `pwsh` | Windows                                              |
| `git`                      | Optional; detected by `doctor`, never invoked        |

`zig-update doctor` lists what is present.

## Build

```sh
cargo build --release
```

Output: `target/release/zig-update` (`zig-update.exe` on Windows).

## Usage

```sh
# Report what is installed
zig-update doctor

# Install ZVM, Zig, and ZLS in one step
zig-update install all

# Install Zig only (ZVM must already be on PATH)
zig-update install zig --version 0.15.2

# Install ZLS with a matching Zig
zig-update install zls --version stable

# Update ZVM, then Zig and ZLS together
zig-update update all
```

## CLI reference

```
zig-update <command> [arguments]
```

### `doctor`, `list`

Print the location and version of each known tool (`zvm`, `zig`, `zls`, `git`, `curl`, `bash`, `powershell`), or `not found`. Accepts no further arguments. Both names run the same check.

Exit status is `0` regardless of which tools are present.

### `install <target> [--version <VERSION>]`

| Target | Action                                                                          |
| :----- | :------------------------------------------------------------------------------ |
| `zvm`  | Download and run the official ZVM installer, unless `zvm` is already locatable. |
| `zig`  | Run `zvm install --force <version>`.                                            |
| `zls`  | Run `zvm install --force --zls <version>`. This installs Zig as well.           |
| `all`  | Install ZVM if needed, then run the `zls` action.                               |

### `update <target> [--version <VERSION>]`

| Target | Action                                                                 |
| :----- | :--------------------------------------------------------------------- |
| `zvm`  | Run `zvm upgrade`.                                                     |
| `zig`  | Run `zvm install --force <version>`. Identical to `install zig`.       |
| `zls`  | Run `zvm install --force --zls <version>`. Identical to `install zls`. |
| `all`  | Run `zvm upgrade`, then the `zls` action.                              |

ZVM does not have a separate upgrade path for Zig or ZLS. `install --force` is how both a first install and an update are performed.

### `--version` flag

The only flag recognized by the CLI. It takes exactly one value and must appear as `--version <value>`. The form `--version=<value>` is rejected. Default: `master`.

Allowed characters: ASCII letters, digits, `.`, `-`, `_`, `+`. Length at most 100 bytes. Must not begin with `-`. This prevents an option-like value such as `--help` from being passed to ZVM as an argument.

### `--help`, `-h`, `help`

Print usage and exit `0`.

### Exit status

| Status | Meaning                                                                    |
| :----- | :------------------------------------------------------------------------- |
| `0`    | Command completed. For `doctor`, this does not mean all tools are present. |
| `1`    | An error was printed to stderr with the prefix `error:`.                   |

## The interactive ZVM bootstrap

The official ZVM installer is remote code downloaded on every bootstrap. It may append to shell startup files or modify `PATH`. `zig-update` cannot verify it, so the bootstrap is interactive:

1. The installer is downloaded to a temporary file (mode `0600` on Unix) using `curl` with `--fail --proto =https --proto-redir =https --tlsv1.2`. Downloads larger than 1 MiB, non-UTF-8 responses, and responses that do not contain `zvm` are rejected.
2. The path to the downloaded file is printed.
3. The program waits for the user to type `RUN`. Any other input cancels and deletes the file.
4. On `RUN`, the script runs under `bash` (Unix) or `powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File` (Windows).

Inspect the file before typing `RUN`. URLs: `https://www.zvm.app/install.sh` (Unix), `https://www.zvm.app/install.ps1` (Windows).

If you prefer to install ZVM yourself, do so, then use `zig-update install zig` or `install zls` — both work with any ZVM already on `PATH`.

## Library

```toml
[dependencies]
zig-update = { path = "../zig-update" }
```

Crate name is `zig-update`; library name is `zig_update`.

```rust
use zig_update::{Manager, Tool};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manager = Manager::new()?;

    for status in manager.doctor() {
        match status.path {
            Some(path) => println!("{}: {}", status.tool.name(), path.display()),
            None => println!("{}: not found", status.tool.name()),
        }
    }

    manager.install_zig()?;
    Ok(())
}
```

### Configuring paths and version

```rust
use zig_update::{Config, Manager};

let config = Config::new()?
    .with_home("/opt/builds")
    .with_zvm_root("/opt/zvm")
    .with_zig_version("0.15.2")?;

let manager = Manager::with_config(config);
```

`with_home` resets `zvm_root` and `zvm_install` to defaults derived from the new home. `with_zvm_root` resets `zvm_install`. `with_zvm_install_dir` sets only the directory containing the `zvm` executable. `with_zig_version` validates the string the same way the CLI does.

Defaults come from environment variables: `HOME` / `USERPROFILE`, `ZVM_PATH`, `ZVM_INSTALL`.

### ZVM bootstrap as a library

```rust
use zig_update::{Manager, RemoteInstallerApproval};

let manager = Manager::new()?;
let installer = manager.prepare_zvm_installer()?;

println!("downloaded to {}", installer.path().display());
// Read the file and ask the user.

let approval = RemoteInstallerApproval::user_approved_remote_code();
manager.run_zvm_installer(installer, approval)?;
```

`prepare_zvm_installer` only downloads. `run_zvm_installer` requires a `RemoteInstallerApproval` token. Dropping a `PreparedZvmInstaller` without executing it deletes the file.

### Custom tools

```rust
use std::ffi::OsString;
use zig_update::{CustomAction, CustomTool, Manager};

let manager = Manager::new()?;

let ripgrep = CustomTool::new(
    "ripgrep",
    "cargo",
    vec![OsString::from("install"), OsString::from("ripgrep")],
    vec![OsString::from("install"), OsString::from("ripgrep"), OsString::from("--force")],
)?;

manager.run_custom(&ripgrep, CustomAction::Install)?;
```

The executable and argument vector are passed directly to `std::process::Command`. No shell, no interpolation, no environment expansion. The tool name is validated (non-empty, ASCII alphanumeric plus `-` and `_`) and used only in error messages.

### Public surface

- `Config`, `Manager`, `Tool`, `ToolStatus`, `Platform`
- `CustomTool`, `CustomAction`
- `PreparedZvmInstaller`, `RemoteInstallerApproval`
- `UpdateError`, `Result<T>`
- `executable_available`, `executable_path`, `display_args`

## Safety model

Every `zvm`, `curl`, and custom-tool invocation uses `std::process::Command` with an explicit executable path and an `OsString` argument vector. Arguments like `$(...)`, `;`, `|`, `>`, `*` are passed verbatim and are not interpreted. There is no `sudo`, `doas`, `runas`, or `Start-Process -Verb RunAs`. `zig-update` does not delete files outside its temporary installer, does not edit `PATH`, and does not change shell startup files — toolchain replacement is performed by ZVM.

Version strings are validated against a fixed character set before any process is spawned, which blocks argument injection through `--version`.

The only exception is the ZVM bootstrap, which runs a downloaded upstream script. That script is not verified cryptographically. Downloading and executing are separate API calls so the caller can inspect it first. See [The interactive ZVM bootstrap](#the-interactive-zvm-bootstrap).

## Platform support

|                   | Unix (Linux, macOS, BSD)       | Windows                                   |
| :---------------- | :----------------------------- | :---------------------------------------- |
| ZVM installer     | `install.sh` via `bash`        | `install.ps1` via `powershell.exe`        |
| Download tool     | `curl`                         | `curl.exe`                                |
| Home lookup       | `HOME`, fallback `USERPROFILE` | `USERPROFILE`, fallback `HOME`            |
| `PATH` extensions | not used                       | `PATHEXT` (default `.COM;.EXE;.BAT;.CMD`) |

Any other target reports `UpdateError::UnsupportedPlatform` when the bootstrap is attempted. `doctor`, `inspect`, and `run_custom` work on any target.

`zig-update` is architecture-agnostic. The Zig binaries installed by ZVM still depend on the OS and CPU architecture that upstream ZVM and Zig support.

## Environment variables

| Variable      | Effect                                                                        |
| :------------ | :---------------------------------------------------------------------------- |
| `HOME`        | Base directory (fallback `USERPROFILE` on Unix).                              |
| `USERPROFILE` | Base directory on Windows (fallback `HOME`).                                  |
| `ZVM_PATH`    | Overrides `<home>/.zvm` as the ZVM root.                                      |
| `ZVM_INSTALL` | Overrides `<zvm_root>/self` as the directory containing the `zvm` executable. |
| `PATH`        | Standard executable lookup.                                                   |
| `PATHEXT`     | Windows only. Appended to bare executable names.                              |

## Troubleshooting

**`error: required executable 'curl' was not found`** — install `curl` from your package manager. Windows 10 1803+ ships `curl.exe`; if missing, `winget install curl.curl`.

**`error: required executable 'bash' was not found`** — install `bash`. On Alpine, `apk add bash`. macOS ships `/bin/bash`.

**`error: required executable 'powershell.exe' was not found`** — Windows PowerShell 5.1 is present on Windows 10 and 11. Reinstall it from Microsoft if removed.

**`error: the installer finished, but ZVM was not found`** — the installer likely modified a shell startup file that your current shell has not loaded. Open a new terminal.

**`error: install ZVM first with 'zig-update install zvm'`** — `install zig` and `install zls` require ZVM. Run `zig-update install zvm` or `install all`, then open a new terminal.

**`error: invalid Zig version`** — see [the `--version` flag](#--version-flag).

**`error: command '<path>' failed (exit code: <n>)`** — a child process exited non-zero. Reproduce the command manually to see its output.

## License

MIT. See `LICENSE`.