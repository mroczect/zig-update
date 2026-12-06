# Library usage

The `zig_update` crate exposes the same operations as the CLI. Every command the CLI runs is reachable through a method on `Manager`.

```toml
[dependencies]
zig-update = { path = "../zig-update" }
```

## Public surface

| Type                      | Purpose                                                                                          |
| :------------------------ | :----------------------------------------------------------------------------------------------- |
| `Config`                  | Paths and version selection.                                                                     |
| `Manager`                 | Operations: install, update, inspect, run custom tools.                                          |
| `Tool`                    | The seven executables the manager knows about.                                                   |
| `ToolStatus`              | Result of inspecting one tool.                                                                   |
| `Platform`                | `Unix`, `Windows`, or `Unsupported`.                                                             |
| `CustomTool`              | A command-backed tool supplied by the calling application.                                       |
| `CustomAction`            | `Install` or `Update`.                                                                           |
| `PreparedZvmInstaller`    | A downloaded installer that has not yet run. Deletes itself on drop.                             |
| `RemoteInstallerApproval` | A token acknowledging that the caller has obtained approval to execute the downloaded installer. |
| `UpdateError`             | Error enum.                                                                                      |
| `Result<T>`               | Alias for `std::result::Result<T, UpdateError>`.                                                 |

## Minimal example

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

`Manager::new()` reads `HOME` (or `USERPROFILE` on Windows), `ZVM_PATH`, and `ZVM_INSTALL`. It returns `UpdateError::HomeDirectoryUnavailable` if neither home variable is set.

## Configuring paths and version

```rust
use zig_update::{Config, Manager};

let config = Config::new()?
    .with_home("/opt/builds")
    .with_zvm_root("/opt/zvm")
    .with_zig_version("0.15.2")?;

let manager = Manager::with_config(config);
```

`with_zig_version` validates the string the same way the CLI does and returns `UpdateError::InvalidVersion` on failure.

Path overrides are independent. Setting an earlier one may reset later ones:

| Method                 | Affects                                                                                    | Default                            |
| :--------------------- | :----------------------------------------------------------------------------------------- | :--------------------------------- |
| `with_home`            | Base directory. Resets `zvm_root` to `<home>/.zvm` and `zvm_install` to `<zvm_root>/self`. | `HOME` / `USERPROFILE`             |
| `with_zvm_root`        | Directory where ZVM stores toolchains. Resets `zvm_install`.                               | `ZVM_PATH` or `<home>/.zvm`        |
| `with_zvm_install_dir` | Directory containing the `zvm` executable itself.                                          | `ZVM_INSTALL` or `<zvm_root>/self` |

## Inspecting tools

```rust
use zig_update::{Manager, Tool};

let manager = Manager::new()?;
let status = manager.inspect(Tool::Zig);

if let Some(path) = status.path {
    println!("zig at {}", path.display());
}
if let Some(version) = status.version {
    println!("version: {}", version);
}
```

`inspect` checks the ZVM-managed locations first, then `PATH`. The `version` field is the first line of `<tool> --version` (stdout preferred, stderr when stdout is empty). If the command does not run, `version` is `None` and no error is returned — `inspect` is diagnostic, not fallible.

## ZVM bootstrap

Downloading and executing the ZVM installer are two separate calls. This gives the caller a chance to inspect the script.

```rust
use zig_update::{Manager, RemoteInstallerApproval};

let manager = Manager::new()?;
let installer = manager.prepare_zvm_installer()?;

println!("downloaded to {}", installer.path().display());
// The caller reads the file and asks the user.

let approval = RemoteInstallerApproval::user_approved_remote_code();
manager.run_zvm_installer(installer, approval)?;
```

`prepare_zvm_installer` downloads `https://www.zvm.app/install.sh` (Unix) or `https://www.zvm.app/install.ps1` (Windows) and applies these checks before returning:

- File size greater than 0 and at most 1 MiB.
- Valid UTF-8.
- Content contains the string `zvm` (case-insensitive).

The temporary file is created with mode `0600` on Unix and removed when the `PreparedZvmInstaller` is dropped, whether or not it was executed.

`RemoteInstallerApproval::user_approved_remote_code()` is safe to call at any time. The convention is to call it only after the user has confirmed.

`run_zvm_installer` uses `bash` on Unix and `powershell.exe` on Windows with `-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File`. It does not use `sudo`, does not request elevation, and does not modify `PATH`. The upstream installer may modify the user's shell configuration; that is the installer's behavior, not `zig-update`'s.

After the installer exits successfully, `run_zvm_installer` locates `zvm` again. If it cannot, the call fails with `UpdateError::MissingExecutable` and a hint to open a new terminal.

## Custom tools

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

`CustomTool::new` validates the name: non-empty, ASCII alphanumeric plus `-` and `_`. The name is used only for diagnostics. The executable is the second argument.

`run_custom` passes the executable and argument vector directly to `std::process::Command`. No shell, no interpolation, no environment expansion.

## Error handling

`UpdateError` is a plain enum with no hidden sources. Two variants carry an `io::Error`: `CommandStart` and `Io`.

| Variant                             | When it occurs                                                                    |
| :---------------------------------- | :-------------------------------------------------------------------------------- |
| `HomeDirectoryUnavailable`          | Neither `HOME` nor `USERPROFILE` is set.                                          |
| `UnsupportedPlatform`               | Neither `cfg(windows)` nor `cfg(unix)`.                                           |
| `InvalidVersion(String)`            | A version string contains a forbidden character or begins with `-`.               |
| `InvalidCustomToolName(String)`     | A `CustomTool` name contains a character outside ASCII alphanumeric, `-`, or `_`. |
| `MissingExecutable { name, hint }`  | A required program is not on `PATH` or in a default location.                     |
| `CommandStart { program, source }`  | `Command::spawn` failed.                                                          |
| `CommandFailed { program, status }` | A child process exited non-zero.                                                  |
| `Io { operation, path, source }`    | A file operation failed.                                                          |
| `InstallerTooLarge(u64)`            | Downloaded installer exceeds 1 MiB.                                               |
| `InstallerNotUtf8`                  | Downloaded installer is not valid UTF-8.                                          |
| `InvalidInstaller`                  | Downloaded installer is empty or does not contain `zvm`.                          |

## Free functions

```rust
pub fn executable_available(name: &str) -> bool
pub fn executable_path(tool: Tool) -> Option<PathBuf>
pub fn display_args(args: &[OsString]) -> String
```

`executable_available` and `executable_path` perform the same lookup that `Manager::inspect` uses, without constructing a `Manager`.

`display_args` joins arguments for display only. It is not used to build command lines.
