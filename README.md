# NexusFlow

NexusFlow is a native Rust desktop app using Slint for its UI and `nexusflow-core` for workflow generation and execution. There is no webview, Node.js frontend, or local HTTP server.

## Requirements

- Rust 1.95 or newer and Cargo
- A desktop session supported by Slint
- For workflow execution: `rustc` and one supported terminal (`alacritty`, `kitty`, `gnome-terminal`, or `xterm`)

## Run

```sh
cargo run
```

The current Slint window accepts a delay duration as an `f64` and submits a one-node Rust workflow to the existing `nexusflow-core` engine. Whole-number inputs such as `1` are normalized to valid Rust float literals such as `1.0`. Workflow files are retained in a uniquely named, owner-only directory under the system temporary directory, and the core runner opens the generated program in a supported terminal.

The workflow engine also supports Rust, C, and Python workflows with code, delay, variable, branch, loop, file, notification, and process blocks. The current UI is a focused delay-workflow frontend; editing arbitrary DAG nodes and connections is not yet exposed in Slint.

Workflow code and process blocks run as the current user and are **not sandboxed**. Run only code you trust.

## Build and test

```sh
cargo test
cargo build --release
```

Slint compiles `ui/app.slint` into Rust during the build. The release executable is `target/release/nexusflow`.

## AppImage

Install `linuxdeploy` with its AppImage output plugin, then run:

```sh
./scripts/package-appimage.sh
```

The AppImage is written to `target/appimage/`. Bundling shared libraries does not make the application universally static; the graphics backend, host integration, and glibc baseline still constrain compatibility. Build on an appropriately old supported Linux baseline and test on each target distribution.

## Future scope

Service management, mount/unmount, clipboard monitoring, directory watchers, batch rename/compress, JSON/YAML parsing, HTTP requests, workflow persistence, secrets, and sandboxed execution are not implemented. Future workflow documents should be versioned and validated, and runtime-only state or resolved credentials should not be persisted in them. Trigger management and OS integration should remain in Rust and require explicit permission and lifecycle handling.
