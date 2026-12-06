# Safety model

The library makes three promises. This chapter states them precisely and points at the code that keeps them.

## No shell for ordinary commands

Every command run by `Manager` is built with `std::process::Command`, the executable is resolved to an absolute path, and arguments are passed as `OsString` slices. The library does not call `sh -c`, `cmd /c`, or any equivalent.

Implications:

- A value like `$(rm -rf ~)` is passed verbatim and is not interpreted.
- A value like `foo; bar` is a single argument, not two commands.
- Redirections (`>`, `|`), globbing, and variable expansion do not happen.

The one exception is the ZVM bootstrap, which runs an upstream installer. See [ZVM bootstrap](#zvm-bootstrap) below.

## No privilege escalation

The library never calls `sudo`, `doas`, `runas`, `Start-Process -Verb RunAs`, or any similar mechanism. It never checks whether the current user is an administrator.

If the ZVM installer requires elevation on your system, it fails or prints its own instructions. `zig-update` will not elevate on your behalf.

## No modification of existing installations

The library does not delete files outside its own temporary directory. It does not remove toolchains, does not edit `PATH`, and does not change shell startup files.

Installation and updates are performed by ZVM. If ZVM replaces or removes a toolchain, that is ZVM's behavior, not `zig-update`'s.

## Version validation

Before any version string is passed to ZVM as an argument, it is checked against a fixed character set:

- Non-empty.
- At most 100 bytes.
- Does not begin with `-`.
- Every byte is ASCII alphanumeric or one of `.`, `-`, `_`, `+`.

This is a defense against argument injection through `--version`. Passing `--version "--help"` fails the "does not begin with `-`" rule and is rejected with `UpdateError::InvalidVersion` before any process is spawned.

## Custom tool names

`CustomTool::new` validates the name the same way. The name is not passed to any process; it appears only in error messages. The validation exists so callers cannot construct a `CustomTool` whose name would corrupt log output (for example, by containing a newline).

## ZVM bootstrap

ZVM publishes an installer at `https://www.zvm.app/install.sh` (Unix) and `https://www.zvm.app/install.ps1` (Windows). That script is remote code: it is downloaded fresh on every bootstrap, and the upstream project may change it at any time. `zig-update` cannot review it.

The library separates the two steps so the caller can.

### Step 1: Download

`Manager::prepare_zvm_installer`:

- Creates a file in the OS temporary directory with mode `0600` on Unix.
- Uses `curl` with `--fail`, `--proto =https`, `--proto-redir =https`, and `--tlsv1.2`. Plain HTTP and protocol downgrades are refused.
- Refuses a download larger than 1 MiB.
- Refuses a download that is not valid UTF-8.
- Refuses a download that does not contain the string `zvm` (case-insensitive).
- Returns a `PreparedZvmInstaller` whose `Drop` implementation removes the file.

The size and content checks are sanity checks, not security checks. They cannot detect a malicious installer that still mentions `zvm`.

### Step 2: Execute

`Manager::run_zvm_installer` requires a `RemoteInstallerApproval` token. The token is constructed by the caller with `RemoteInstallerApproval::user_approved_remote_code()`. Its name records the intent; there is no hidden state.

Execution uses `bash <file>` on Unix and `powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File <file>` on Windows. The upstream installer may append to shell profiles or modify `PATH`. That is expected behavior of an interactive ZVM installation.

### What you can do

- Inspect `PreparedZvmInstaller::path()` before calling `run_zvm_installer`. The file is a regular file on your disk.
- Refuse to construct the approval token. Dropping the `PreparedZvmInstaller` deletes the downloaded file.
- Install ZVM yourself and skip `install zvm` / `install all`. `zig-update install zig` and `install zls` work with any ZVM already on `PATH`.
