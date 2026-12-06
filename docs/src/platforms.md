# Platform support

`zig-update` builds on any target supported by Rust's standard library, but the installer flow and tool detection differ between Unix-like systems and Windows.

## Summary

|                       | Unix                            | Windows                            |
| :-------------------- | :------------------------------ | :--------------------------------- |
| ZVM installer         | `install.sh` via `bash`         | `install.ps1` via `powershell.exe` |
| Download tool         | `curl`                          | `curl.exe`                         |
| Home variable         | `HOME` (fallback `USERPROFILE`) | `USERPROFILE` (fallback `HOME`)    |
| `PATH` separator      | `:`                             | `;`                                |
| Executable resolution | `PATH` only                     | `PATH` plus `PATHEXT`              |

Any other target yields `Platform::Unsupported` from `Platform::current()`, and `prepare_zvm_installer` fails with `UpdateError::UnsupportedPlatform`. The rest of the library (`inspect`, `doctor`, `run_custom`) does not require a specific platform.

## Environment variables

| Variable      | Read by                       | Effect                                                                        |
| :------------ | :---------------------------- | :---------------------------------------------------------------------------- |
| `HOME`        | `Config::new`                 | Base directory. Falls back to `USERPROFILE` on Unix.                          |
| `USERPROFILE` | `Config::new`                 | Base directory on Windows. Falls back to `HOME`.                              |
| `ZVM_PATH`    | `Config::new`                 | Overrides `<home>/.zvm` as the ZVM root.                                      |
| `ZVM_INSTALL` | `Config::new`                 | Overrides `<zvm_root>/self` as the directory containing the `zvm` executable. |
| `PATH`        | `find_program`                | Standard executable lookup.                                                   |
| `PATHEXT`     | `find_program` (Windows only) | Extensions appended when resolving a bare name.                               |

## Tool detection

`Manager::inspect` tries these locations in order, stopping at the first existing file:

For `zvm`:

1. `<zvm_install>/zvm` (`zvm.exe` on Windows)
2. `<zvm_root>/self/zvm` (`zvm.exe` on Windows)
3. `<zvm_root>/bin/zvm` (`zvm.exe` on Windows)
4. `PATH`

For `zig` and `zls`:

1. `<zvm_root>/bin/zig` (or `zls`), with `.exe` on Windows
2. `PATH`

For `git`, `curl`, `bash`, `powershell`: `PATH` only.

On Windows, `PATH` lookup appends each entry from `PATHEXT` (default `.COM;.EXE;.BAT;.CMD`) to the bare name. If the requested name already has an extension, no `PATHEXT` entries are appended, so `find_program("curl.exe")` does not waste time checking `curl.exe.EXE`.

## Architecture

`zig-update` is architecture-agnostic. The Zig binaries it installs still depend on the OS and CPU architecture that upstream ZVM and Zig support. `zig-update` does not check architecture before calling ZVM; if the ZVM installer fails on an unsupported architecture, its own error message will say so.
