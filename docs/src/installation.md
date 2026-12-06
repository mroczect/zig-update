# Installation

## From source

```sh
cargo build --release
```

The binary is written to `target/release/zig-update` (`zig-update.exe` on Windows).

There are no system libraries beyond what `rustc` requires. The crate has no Cargo dependencies.

## From a release binary

Download the archive for your platform from the project's GitHub releases. Each archive contains the `zig-update` binary and a SHA-256 checksum. Verify the checksum before placing the binary on `PATH`.

## Prerequisites for install and update commands

`zig-update doctor` reports which of these are present. Install and update commands fail with a clear error if a required tool is missing.

| Tool                         | Needed for                           | Notes                           |
| :--------------------------- | :----------------------------------- | :------------------------------ |
| `curl`                       | Downloading the ZVM installer        | `curl.exe` on Windows.          |
| `bash`                       | Running the ZVM installer on Unix    |                                 |
| `powershell.exe` (or `pwsh`) | Running the ZVM installer on Windows |                                 |
| `git`                        | Nothing on the default path          | Detected by `doctor`; not used. |

Zig and ZLS are installed by ZVM. `zig-update` never builds ZLS from a Git checkout, so Git is not required.

## First run

```sh
zig-update doctor
```

Prints one line per detected tool. Nothing is installed or modified.

To install everything:

```sh
zig-update install all
```

If ZVM is not yet installed, this step is interactive. See [Safety model](./safety.md#zvm-bootstrap) for what happens and why.
