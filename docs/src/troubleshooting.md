# Troubleshooting

## `error: required executable 'curl' was not found`

`prepare_zvm_installer` needs `curl` to download the installer. Install it from the system package manager. On Windows, `curl.exe` ships with Windows 10 1803 and later; if missing, install it with `winget install curl.curl`.

## `error: required executable 'bash' was not found`

On Unix, the ZVM installer runs under `bash`. Most Linux distributions include it, and macOS ships `/bin/bash`. On Alpine and other minimal images, run `apk add bash`.

## `error: required executable 'powershell.exe' was not found`

Windows needs PowerShell to run `install.ps1`. Windows PowerShell 5.1 is present on Windows 10 and 11. If it has been removed, install it from Microsoft.

## `error: downloaded installer is unexpectedly large`

The installer exceeded 1 MiB. This is either a network error that produced a large error page, or the upstream script has grown. Check the response size manually:

```sh
curl -fL https://www.zvm.app/install.sh | wc -c
```

If the file is legitimately larger, `zig-update` needs a higher limit before it can proceed. Until then, install ZVM manually and use `zig-update install zig` afterward.

## `error: downloaded installer is not valid UTF-8 text`

The response was not the installer script. The usual cause is a proxy returning an HTML error page with status `200`, or an unexpected redirect. Verify the URL is reachable and returns the expected content.

## `error: downloaded file does not look like a ZVM installer`

The response did not contain the string `zvm` in any case. Same causes as above.

## `error: command '<path>' failed (exit code: <n>)`

A child process (`zvm`, `bash`, `powershell.exe`, `curl`, or a `CustomTool` executable) exited non-zero. The error names the program. Reproduce it manually:

- For `zvm`: run `zvm install --force <version>` or `zvm upgrade`.
- For `curl`: re-run the download with `-v` instead of `--silent`.
- For `bash` / `powershell.exe`: run the script directly.

## `error: the installer finished, but ZVM was not found in its default location or PATH`

The ZVM installer exited zero but the `zvm` executable is not visible to the current process. Usually the installer appended to a shell startup file that the current shell has not loaded. Open a new terminal and run `zvm --version`.

## `error: unknown tool '<name>'; supported targets: zvm, zig, zls, all`

The second argument to `install` or `update` must be one of `zvm`, `zig`, `zls`, or `all`, case-sensitive.

## `error: invalid Zig version "<value>"; use letters, digits, '.', '-', '_', or '+'`

The version string contains a character outside the allowed set or begins with `-`. See [Version strings](./cli.md#version-strings).

## `error: install ZVM first with 'zig-update install zvm', then open a new terminal`

`install zig` and `install zls` call ZVM but do not install it. Run `zig-update install zvm` (or `install all`), open a new terminal, then retry.

## Debugging what the tool sees

`zig-update doctor` prints each tool's path and version. Compare it with what your shell resolves:

```sh
zig-update doctor
which zvm zig zls      # Unix
where zvm zig zls      # Windows
```