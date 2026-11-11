# NexusFlow

NexusFlow is a Linux desktop workflow-canvas starter built with Tauri v2, React, TypeScript, and React Flow.

## Requirements

- Node.js and npm
- Rust stable and Cargo
- A Linux desktop session with Tauri's WebKitGTK development dependencies installed
- For execution: `rustc` for Rust workflows, `gcc` for C workflows, or `python3` for Python workflows
- One supported terminal emulator: `alacritty`, `kitty`, `gnome-terminal`, or `xterm`

## Run

```sh
npm install
npm run tauri dev
```

Create and connect blocks on the canvas, choose a target language, then run the workflow. Blocks are ordered by their connections; canvas insertion order breaks ties when multiple blocks are ready. Rust and C snippets are inserted into a generated `main` function, so enter statements rather than a second `main`. Python snippets are run as a script.

Select one or more blocks or connections and use **Delete selected**, **Delete**, or **Backspace** to remove them; deleting a block also removes its connections. Text-entry controls keep their normal Backspace/Delete behavior. Blocks can also be removed with the trash button on each node. The searchable library is grouped into collapsible categories; planned blocks are shown disabled and cannot be added to workflows.

Functional blocks include text variables, an if/else block with editable language-specific branch snippets, a numeric for-loop with an editable body, UTF-8 file read/write, desktop notifications (`notify-send`), and direct process execution. The loop range uses an exclusive end. The process block passes each argument separately and never invokes a shell; nonzero exit status stops the workflow. File paths and process choices can still have significant effects because workflows run as your user.

Generated files are stored in a uniquely named, owner-only directory under the system temporary directory. They are retained for inspection. Workflow code is launched as the current user and is **not sandboxed**; run only code you trust.

## Current scope

Service management, mount/unmount, clipboard monitoring, directory watchers, batch rename/compress, JSON/YAML parsing, HTTP requests, and sandboxed execution are not implemented. Arbitrary code snippets are not sandboxed.

## Architecture extension points

The following boundaries are intended to support future capabilities without putting operating-system behavior in React components or persisting runtime-only state in the workflow graph. These are architectural directions, not features currently implemented.

- **Workflow document:** Keep a versioned, serializable document containing workflow metadata, language, nodes, and edges. Keep callbacks, selection state, editor state, execution status, and secret values out of the document. Validate documents at import and IPC boundaries, and provide explicit migrations when the schema changes.
- **Execution service:** Keep graph validation and execution behind Tauri commands. For progress and debugging, evolve the current single-result `run_workflow` operation into start, control, and event channels with a run ID. Emit structured per-block start/success/failure events, captured output, and safe variable snapshots; add pause, resume, step, and cancel controls. The current backend compiles an entire graph into one program, so true block-level stepping and variable inspection require a per-block execution mode or generated instrumentation; they cannot be reliably added just by highlighting React Flow nodes.
- **Triggers:** Define triggers as references to a saved workflow plus validated configuration, separate from the workflow document. A trigger manager should own lifecycle, permissions, and status. File watching and schedule registration should live in the Rust backend, with an explicit choice of Linux service integration (for example, user-level systemd timers) rather than silently installing or changing system services. Triggered runs should use the same execution service and run-event channel as manual runs.
- **`.nexus` bundles:** Start with a versioned manifest and workflow JSON; use a compressed archive only when bundling assets is needed. Treat imported bundles as untrusted input, enforce size and path limits, and never include resolved credentials. Templates can use the same validated document format and later be provided by a local or remote catalog.
- **Secrets:** Store only opaque secret references in workflow nodes. Resolve them in the backend from a Linux system keyring at execution time and pass them to child processes through a controlled environment, never through graph JSON, generated source, logs, or run-event payloads. Missing secrets and unavailable keyring services must fail explicitly; plaintext fallback storage is not acceptable.
- **Git blocks:** Model Git operations as typed blocks with validated arguments, and invoke Git directly without a shell, following the existing process-block pattern. Surface exit status and captured output through the execution service. Do not silently add credential handling; Git authentication should use the user's existing Git credential helper or future secret references.

The existing React Flow editor and `run_workflow` command are the current implementation baseline; none of the triggers, debugger, bundle, keyring, or Git-block capabilities above is available yet. Workflow code and process blocks continue to run with the user's permissions and are not sandboxed.
