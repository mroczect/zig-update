# Development

## Build and test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The crate has no dependencies, so `cargo test` does not require network access after the first build.

## Layout

```
src/
├── lib.rs      # Library code and unit tests
└── main.rs     # CLI entry point and argument parsing
docs/src/       # This book (mdBook)
```

The library lives in one file. It is about 600 lines including tests. Splitting it would add import noise without improving readability.

## Adding a built-in tool

1. Add a variant to `Tool`.
2. Add the variant to `Tool::ALL`.
3. Add `name` and `executable_name` arms.
4. Add a `locate_tool` arm with default locations, or fall through to `PATH`.

`doctor` output and `inspect` return values update automatically because both iterate over `Tool::ALL`.

## Adding a CLI command

`main.rs` has two dispatchers, `install_target` and `update_target`. Each takes a `&str` target and a `&Manager`. To add a command, add a branch in `run` and a matching pair of dispatcher functions if it is install/update-shaped.

The CLI is intentionally separate from the library. Anything the CLI does is reachable through `Manager`. If a method on `Manager` exists only because the CLI needs it, reconsider whether it belongs in the library at all.

## Version validation

`validate_version` is the single place that decides what a valid version string is. If you need to accept a new character, change it there. `Config::with_zig_version`, `Manager::run_zvm_install`, and the CLI all call this function.

## Testing

Current tests cover `validate_version` and `CustomTool::new` name validation. Both are pure. There are no integration tests that spawn processes, because those depend on the host's installed tools.

When adding code that touches the filesystem or spawns a process, isolate the decision logic into a pure helper that can be tested without side effects. `locate_tool` is an example: it takes a `Config` and returns `Option<PathBuf>`, and can be tested by constructing `Config` values without touching disk.

## Documentation

```sh
mdbook serve docs
```

Rendered HTML is written to `docs/book/`. That directory is generated output and should not be committed. If it is tracked in your working tree, add `docs/book` to `.gitignore`.
