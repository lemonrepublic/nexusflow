# NexusFlow

NexusFlow is a native Rust desktop app using Slint for its UI and `nexusflow-core` for workflow generation and execution. There is no webview, Node.js frontend, or local HTTP server.

## Requirements

- Rust 1.95 or newer and Cargo
- A desktop session supported by Slint
- `bash` on `PATH` for Command and Bash blocks
- For workflow execution: `rustc` and one supported terminal (`alacritty`, `kitty`, `gnome-terminal`, or `xterm`)

## Run

```sh
cargo run
```

The Slint editor is a color-coded block workspace. Add delay, repeat, Command, Bash, Rust, C, Python, and note blocks; select a Repeat and choose **Snap into selected Repeat** before adding blocks to nest them. The searchable, categorized preset catalog contains 100+ Bash builtin, filesystem, networking, DevOps, Git/GitHub, text/JSON, media, math, and debugging blocks. Presets only add editable blocks; they do not execute until you run the workflow. Some presets require optional tools such as `jq`, `ffmpeg`, `gh`, or `podman`, which are not installed automatically. Clear the snap target to return to the outer stack. Select any block to load its payload into the inspector, apply edits in place, or **Apply & Run**; edits are undoable with `Ctrl+Z` and redoable with `Ctrl+Y`. Delay accepts values such as `1` and previews a valid Rust float literal (`1.0`); repeat counts are whole numbers up to one million. Command blocks run a shell command with `bash -lc`; Bash blocks run scripts with `bash -euo pipefail -c`.

The editor shows generated Rust for the complete nested stack. Save/load block trees as JSON and export a standalone `.rs` file from the toolbar. Choose Rust, C, or Python as the execution target, then use **Run live** to see stdout, stderr, top-level block status/timing, and errors in the app. **Run in terminal** launches the same generated program in a supported terminal. A language-specific code block runs when its language is selected; other languages' code blocks are shown as comments in the generated target. Generated files are retained in a uniquely named, owner-only directory under the system temporary directory.

Workflow code, process, Command, and Bash blocks run as the current user and are **not sandboxed**. Bash blocks stream stdout/stderr live, and a failing command/pipeline reports an execution error. Run only commands and scripts you trust. Workflows persist across launches only when saved explicitly as JSON.

## Build and test

```sh
cargo test --workspace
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

Service management, mount/unmount, clipboard monitoring, directory watchers, batch rename/compress, JSON/YAML workflow parsing, secrets, and sandboxed execution are not implemented. Workflow JSON is validated but does not yet include an explicit schema version; runtime-only state or resolved credentials should not be persisted in workflow documents. Trigger management and OS integration should remain in Rust and require explicit permission and lifecycle handling.
