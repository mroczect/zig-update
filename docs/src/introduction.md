# Introduction

`zig-update` is a command-line tool and Rust library that installs and updates three related tools:

- **ZVM** — a version manager for the Zig compiler.
- **Zig** — the compiler itself, installed through ZVM.
- **ZLS** — the Zig Language Server, installed through ZVM so its version always matches Zig.

The crate has no Cargo dependencies, uses only the Rust standard library, and does not invoke a shell for ordinary commands.

## Scope

ZVM already installs Zig and ZLS. `zig-update` adds three things on top:

1. A single command (`zig-update install all`) that installs ZVM, Zig, and a matching ZLS in one step.
2. Version validation before a version string reaches ZVM, so a value like `--help` or `../foo` is rejected locally.
3. A library API (`zig_update`) that other Rust programs can call without shelling out to the CLI.

If ZVM alone is sufficient, install ZVM directly. `zig-update` is for managing the three tools together and for programs that need the same behavior programmatically.

## Non-goals

- Does not compile Zig or ZLS from source.
- Does not manage multiple Zig versions side by side. That is ZVM's responsibility.
- Does not modify `PATH` or shell startup files. The ZVM installer may; `zig-update` does not.
- Does not request administrator privileges.
- Does not delete existing tool installations.

## Next

- [Installation](./installation.md) — build or install the binary.
- [Command-line interface](./cli.md) — commands and flags.
- [Library usage](./library.md) — call the API from Rust.
- [Safety model](./safety.md) — what the tool will and will not execute.
