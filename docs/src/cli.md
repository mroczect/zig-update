# Command-line interface

```
zig-update <command> [arguments]
```

## Commands

### `doctor`, `list`

```sh
zig-update doctor
```

Prints status for every tool the program knows about: `zvm`, `zig`, `zls`, `git`, `curl`, `bash`, `powershell`. For each tool, either `not found`, or the path plus the first line of `<tool> --version`.

`doctor` and `list` are identical. Both accept no further arguments.

Exit status is `0` when the command runs, regardless of which tools are present. The inventory is informational; it is not a validation step.

### `install <target>`

```sh
zig-update install zvm
zig-update install zig
zig-update install zls
zig-update install all
```

| Target | Effect                                                                             |
| :----- | :--------------------------------------------------------------------------------- |
| `zvm`  | Install ZVM unless it can already be located on `PATH` or in its default location. |
| `zig`  | Run `zvm install --force <version>`. Requires ZVM to be locatable.                 |
| `zls`  | Run `zvm install --force --zls <version>`. Installs Zig and a matching ZLS.        |
| `all`  | Install ZVM if not locatable, then run the ZLS path.                               |

All targets accept `--version <VERSION>`. Default: `master`.

### `update <target>`

```sh
zig-update update zvm
zig-update update zig
zig-update update zls
zig-update update all
```

| Target | Effect                                                                 |
| :----- | :--------------------------------------------------------------------- |
| `zvm`  | Run `zvm upgrade`.                                                     |
| `zig`  | Run `zvm install --force <version>`. Identical to `install zig`.       |
| `zls`  | Run `zvm install --force --zls <version>`. Identical to `install zls`. |
| `all`  | `zvm upgrade`, then `zvm install --force --zls <version>`.             |

`install zig` and `update zig` are the same operation because ZVM treats `install --force` as both a first install and an upgrade. The same applies to ZLS.

### `--help`, `-h`, `help`

Prints usage and exits `0`.

## Argument parsing

- First positional argument is the command. Second, if present, is the target.
- Only the `--version` flag is recognized, and it takes exactly one value: `--version 0.15.2`. The form `--version=0.15.2` is **not** accepted.
- Any other argument produces an error and exit status `1`.
- A missing target produces an error and exit status `1`.

## Version strings

Accepted characters are ASCII letters, digits, `.`, `-`, `_`, and `+`. Length must be at most 100 bytes, and the string must not begin with `-`.

Passing examples: `master`, `stable`, `0.15.2`, `0.18.0-dev.1452+1261d08ff`.
Failing examples: `--help`, `../master`, an empty string.

## Exit status

| Status | Meaning                                                                     |
| :----- | :-------------------------------------------------------------------------- |
| `0`    | Command completed. For `doctor`, this does not imply all tools are present. |
| `1`    | Error printed to stderr, prefixed with `error:`.                            |

## Examples

```sh
# Install Zig master through an already-installed ZVM
zig-update install zig

# Install ZLS stable and the matching Zig
zig-update install zls --version stable

# Upgrade everything to the default version
zig-update update all

# Check what is present without changing anything
zig-update doctor
```
