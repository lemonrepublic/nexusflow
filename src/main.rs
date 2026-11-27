slint::include_modules!();

use nexusflow_core::{
    all_block_presets, export_rust_file, format_f64_literal, load_program_json, run_blocks_live,
    run_workflow, save_program_json, transpile_blocks_to_rust, Block, BlockCategory, BlockEditor,
    BlockPreset, BlockProgram, Language, StreamEvent,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

struct AppState {
    editor: BlockEditor,
    language: Language,
    selected_id: Option<String>,
    editor_code: String,
    editor_timeout: String,
    nesting_target: Option<String>,
    next_id: u64,
    statuses: HashMap<String, String>,
    log: String,
    event_receiver: Option<Receiver<StreamEvent>>,
    running: bool,
}

impl AppState {
    fn new() -> Self {
        let mut editor = BlockEditor::default();
        editor
            .append_block(Block::Repeat {
                id: "repeat-1".into(),
                times: 2,
                body: vec![Block::RustBlock {
                    id: "rust-2".into(),
                    code: "println!(\"Hello from NexusFlow!\");".into(),
                }],
            })
            .unwrap();
        let mut state = Self {
            editor,
            language: Language::Rust,
            selected_id: Some("repeat-1".into()),
            editor_code: String::new(),
            editor_timeout: String::new(),
            nesting_target: None,
            next_id: 3,
            statuses: HashMap::new(),
            log: "Ready. Workflows run with your permissions and are not sandboxed.".into(),
            event_receiver: None,
            running: false,
        };
        load_selected_block(&mut state);
        state
    }

    fn program(&self) -> &BlockProgram {
        &self.editor.program
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(AppState::new()));
    set_preset_categories(&ui);
    sync_preset_titles(&ui, "", "All");
    refresh_ui(&ui, &state.borrow());

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_delay(move |raw| add_block_from_ui(&ui_weak, &state, "delay", raw.as_str(), ""));
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_repeat(move |raw| {
            add_block_from_ui(&ui_weak, &state, "repeat", raw.as_str(), "")
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_command(move |command| {
            add_block_from_ui(&ui_weak, &state, "command", "", command.as_str())
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_bash(move |script| {
            add_block_from_ui(&ui_weak, &state, "bash", "", script.as_str())
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_rust(move |code| add_block_from_ui(&ui_weak, &state, "rust", "", code.as_str()));
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_c(move |code| add_block_from_ui(&ui_weak, &state, "c", "", code.as_str()));
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_python(move |code| {
            add_block_from_ui(&ui_weak, &state, "python", "", code.as_str())
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_note(move |text| add_block_from_ui(&ui_weak, &state, "note", "", text.as_str()));
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_select_block(move |id| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if find_block(&state.program().blocks, id.as_str()).is_some() {
                state.selected_id = Some(id.to_string());
                load_selected_block(&mut state);
                refresh_ui(&ui, &state);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_apply_block_edit(move |id, payload, duration| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            state.editor_code = payload.to_string();
            state.editor_timeout = duration.to_string();
            match apply_block_edit(&mut state, id.as_str(), payload.as_str(), duration.as_str()) {
                Ok(true) => append_log(&mut state, format!("Updated block {id}.")),
                Ok(false) => append_log(&mut state, format!("Block {id} no longer exists.")),
                Err(error) => append_log(&mut state, format!("Invalid block edit: {error}")),
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_apply_and_run_block(move |id, payload, duration| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            state.editor_code = payload.to_string();
            state.editor_timeout = duration.to_string();
            match apply_block_edit(&mut state, id.as_str(), payload.as_str(), duration.as_str()) {
                Ok(true) => {
                    append_log(
                        &mut state,
                        format!("Updated block {id}; starting workflow."),
                    );
                    start_live_run(&mut state);
                }
                Ok(false) => append_log(&mut state, format!("Block {id} no longer exists.")),
                Err(error) => append_log(&mut state, format!("Invalid block edit: {error}")),
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_nest_into_selected_repeat(move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            let Some(id) = state.selected_id.clone() else {
                append_log(
                    &mut state,
                    "Select a Repeat block to use it as the snap target.",
                );
                refresh_ui(&ui, &state);
                return;
            };
            if matches!(
                find_block(&state.program().blocks, &id),
                Some(Block::Repeat { .. })
            ) {
                state.nesting_target = Some(id.clone());
                append_log(
                    &mut state,
                    format!("New blocks will snap into Repeat {id}."),
                );
            } else {
                append_log(&mut state, "The selected block is not a Repeat container.");
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_clear_nesting_target(move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            state.nesting_target = None;
            append_log(&mut state, "New blocks will be added to the outer stack.");
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_delete_selected(move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            let Some(id) = state.selected_id.take() else {
                append_log(&mut state, "Select a block to remove.");
                refresh_ui(&ui, &state);
                return;
            };
            if state.editor.remove_block(&id) {
                state.statuses.remove(&id);
                append_log(&mut state, format!("Removed block {id}."));
            } else {
                append_log(&mut state, format!("Block {id} no longer exists."));
            }
            validate_selection(&mut state);
            validate_nesting_target(&mut state);
            load_selected_block(&mut state);
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_undo_action(move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            if state.editor.undo() {
                state.statuses.clear();
                validate_selection(&mut state);
                validate_nesting_target(&mut state);
                load_selected_block(&mut state);
                append_log(&mut state, "Undo.");
            } else {
                append_log(&mut state, "Nothing to undo.");
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_redo_action(move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            if state.editor.redo() {
                state.statuses.clear();
                validate_selection(&mut state);
                validate_nesting_target(&mut state);
                load_selected_block(&mut state);
                append_log(&mut state, "Redo.");
            } else {
                append_log(&mut state, "Nothing to redo.");
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_run_blocks(move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            start_live_run(&mut state);
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_run_terminal(move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            let language = state.language;
            let request = match state.program().workflow_request(language) {
                Ok(request) => request,
                Err(error) => {
                    append_log(
                        &mut state,
                        format!("Could not prepare terminal run: {error}"),
                    );
                    refresh_ui(&ui, &state);
                    return;
                }
            };
            let (event_tx, event_rx) = mpsc::channel();
            state.event_receiver = Some(event_rx);
            state.running = true;
            append_log(&mut state, "Preparing block program for terminal...");
            refresh_ui(&ui, &state);
            thread::spawn(move || match run_workflow(request) {
                Ok(result) => {
                    let _ = event_tx.send(StreamEvent::OutputLine {
                        stream: "stdout",
                        line: format!("{} Workspace: {}", result.message, result.workspace),
                    });
                    let _ = event_tx.send(StreamEvent::WorkflowFinished);
                }
                Err(message) => {
                    let _ = event_tx.send(StreamEvent::WorkflowFailed {
                        message: format!("Terminal run failed: {message}"),
                    });
                }
            });
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_set_language(move |language| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            state.language = match language.as_str() {
                "rust" => Language::Rust,
                "c" => Language::C,
                "python" => Language::Python,
                _ => {
                    append_log(
                        &mut state,
                        format!("Unsupported target language: {language}"),
                    );
                    refresh_ui(&ui, &state);
                    return;
                }
            };
            state.statuses.clear();
            let label = language_label(state.language);
            append_log(&mut state, format!("Execution target set to {label}."));
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_save_workflow(move |path| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            match save_program_json(state.program(), path.as_str()) {
                Ok(()) => append_log(&mut state, format!("Saved workflow to {}.", path.as_str())),
                Err(error) => append_log(
                    &mut state,
                    format!("[stderr] Could not save workflow: {error}"),
                ),
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_load_workflow(move |path| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            match load_program_json(path.as_str()) {
                Ok(program) => match state.editor.replace_program(program) {
                    Ok(()) => {
                        state.statuses.clear();
                        state.nesting_target = None;
                        state.selected_id = flatten_ids(&state.program().blocks).into_iter().next();
                        load_selected_block(&mut state);
                        append_log(
                            &mut state,
                            format!("Loaded workflow from {}.", path.as_str()),
                        );
                    }
                    Err(error) => append_log(
                        &mut state,
                        format!("[stderr] Could not load workflow: {error}"),
                    ),
                },
                Err(error) => append_log(
                    &mut state,
                    format!("[stderr] Could not load workflow: {error}"),
                ),
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_export_rust(move |path| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            match export_rust_file(&state.program().blocks, path.as_str()) {
                Ok(_) => append_log(
                    &mut state,
                    format!("Exported Rust source to {}.", path.as_str()),
                ),
                Err(error) => append_log(
                    &mut state,
                    format!("[stderr] Could not export Rust source: {error}"),
                ),
            }
            refresh_ui(&ui, &state);
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_filter_presets(move |query, category| {
            if let Some(ui) = ui_weak.upgrade() {
                sync_preset_titles(&ui, query.as_str(), category.as_str());
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_preset_block(move |index| {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let query = ui.get_preset_search().to_string();
            let category = ui.get_selected_category().to_string();
            let matches = filtered_presets(&query, &category);
            let Some(preset) = usize::try_from(index)
                .ok()
                .and_then(|index| matches.get(index).cloned())
            else {
                let mut state = state.borrow_mut();
                append_log(&mut state, "Select a valid block preset first.");
                refresh_ui(&ui, &state);
                return;
            };

            let mut state = state.borrow_mut();
            if state.running {
                return;
            }
            let id = allocate_block_id(&mut state, "preset");
            let block = match preset.into_block(id.clone()) {
                Ok(block) => block,
                Err(error) => {
                    append_log(&mut state, format!("Could not add preset: {error}"));
                    refresh_ui(&ui, &state);
                    return;
                }
            };
            let added = if let Some(target) = state.nesting_target.clone() {
                state.editor.insert_into_repeat(&target, block)
            } else {
                state.editor.append_block(block).map(|()| true)
            };
            match added {
                Ok(true) => {
                    state.selected_id = Some(id.clone());
                    load_selected_block(&mut state);
                    append_log(&mut state, format!("Added preset block {id}."));
                }
                Ok(false) => {
                    state.nesting_target = None;
                    append_log(
                        &mut state,
                        "Snap target is no longer a Repeat; preset was not added.",
                    );
                }
                Err(error) => {
                    append_log(&mut state, format!("Could not add preset: {error}"));
                }
            }
            refresh_ui(&ui, &state);
        });
    }

    let timer = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(50),
            move || {
                let Some(ui) = ui_weak.upgrade() else {
                    return;
                };
                let mut state = state.borrow_mut();
                let Some(receiver) = state.event_receiver.as_ref() else {
                    return;
                };
                let events: Vec<StreamEvent> = receiver.try_iter().collect();
                if events.is_empty() {
                    return;
                }
                for event in events {
                    apply_stream_event(&mut state, event);
                }
                refresh_ui(&ui, &state);
            },
        );
    }

    ui.run()
}

fn add_block_from_ui(
    ui_weak: &slint::Weak<AppWindow>,
    state: &Rc<RefCell<AppState>>,
    kind: &str,
    raw_param: &str,
    code: &str,
) {
    let Some(ui) = ui_weak.upgrade() else {
        return;
    };
    let mut state = state.borrow_mut();
    if state.running {
        return;
    }
    let id = allocate_block_id(&mut state, kind);
    let block = match make_block(&id, kind, raw_param, code) {
        Ok(block) => block,
        Err(error) => {
            append_log(&mut state, format!("Could not add block: {error}"));
            refresh_ui(&ui, &state);
            return;
        }
    };
    let added = if let Some(target) = state.nesting_target.clone() {
        state.editor.insert_into_repeat(&target, block)
    } else {
        state.editor.append_block(block).map(|()| true)
    };
    match added {
        Ok(true) => {
            state.selected_id = Some(id.clone());
            load_selected_block(&mut state);
            append_log(&mut state, format!("Added {kind} block {id}."));
        }
        Ok(false) => {
            state.nesting_target = None;
            append_log(
                &mut state,
                "Snap target is no longer a Repeat; added no block.",
            );
        }
        Err(error) => {
            append_log(&mut state, format!("Could not add block: {error}"));
        }
    }
    refresh_ui(&ui, &state);
}

fn allocate_block_id(state: &mut AppState, prefix: &str) -> String {
    loop {
        let id = format!("{prefix}-{}", state.next_id);
        state.next_id += 1;
        if find_block(&state.program().blocks, &id).is_none() {
            return id;
        }
    }
}

fn filtered_presets(query: &str, category: &str) -> Vec<BlockPreset> {
    let query = query.trim().to_lowercase();
    all_block_presets()
        .into_iter()
        .filter(|preset| {
            let category_matches = category.is_empty()
                || category.eq_ignore_ascii_case("All")
                || preset.category.label().eq_ignore_ascii_case(category);
            if !category_matches {
                return false;
            }
            query.is_empty()
                || preset.name.to_lowercase().contains(&query)
                || preset.id.to_lowercase().contains(&query)
                || preset.default_payload.to_lowercase().contains(&query)
        })
        .collect()
}

fn set_preset_categories(ui: &AppWindow) {
    let categories = std::iter::once("All".into())
        .chain(
            BlockCategory::ALL
                .into_iter()
                .map(|category| category.label().into()),
        )
        .collect::<Vec<slint::SharedString>>();
    ui.set_preset_categories(slint::ModelRc::new(slint::VecModel::from(categories)));
}

fn sync_preset_titles(ui: &AppWindow, query: &str, category: &str) {
    let titles = filtered_presets(query, category)
        .into_iter()
        .map(|preset| format!("[{}] {}", preset.category.label(), preset.name).into())
        .collect::<Vec<slint::SharedString>>();
    ui.set_preset_titles(slint::ModelRc::new(slint::VecModel::from(titles)));
    ui.set_selected_preset_index(0);
}

fn apply_block_edit(
    state: &mut AppState,
    block_id: &str,
    raw_payload: &str,
    raw_duration: &str,
) -> Result<bool, String> {
    if state.running {
        return Err("Cannot edit blocks while a workflow is running.".into());
    }
    let Some(block) = find_block(&state.program().blocks, block_id) else {
        return Ok(false);
    };
    let duration = if matches!(block, Block::Delay { .. }) {
        Some(format_f64_literal(raw_duration)?.0)
    } else {
        None
    };
    let updated = state
        .editor
        .update_block_payload(block_id, raw_payload, duration)?;
    if updated {
        state.statuses.remove(block_id);
        if state.selected_id.as_deref() == Some(block_id) {
            load_selected_block(state);
        }
    }
    Ok(updated)
}

fn start_live_run(state: &mut AppState) {
    if state.running {
        return;
    }
    if state.program().blocks.is_empty() {
        append_log(state, "Add at least one block before running.");
        return;
    }
    let program = state.editor.program.clone();
    let language = state.language;
    let (event_tx, event_rx) = mpsc::channel();
    state.event_receiver = Some(event_rx);
    state.running = true;
    state.statuses.clear();
    append_log(
        state,
        format!(
            "Starting live {} block program...",
            language_label(language)
        ),
    );
    thread::spawn(move || {
        if let Err(error) = run_blocks_live(&program, language, &event_tx) {
            eprintln!("Live block program failed: {error}");
        }
    });
}

fn load_selected_block(state: &mut AppState) {
    let values = state
        .selected_id
        .as_deref()
        .and_then(|id| find_block(&state.program().blocks, id))
        .map(|block| match block {
            Block::Delay { seconds, .. } => (String::new(), seconds.to_string()),
            Block::Repeat { times, .. } => (times.to_string(), String::new()),
            Block::CommandBlock { command, .. } => (command.clone(), String::new()),
            Block::BashBlock { script, .. } => (script.clone(), String::new()),
            Block::RustBlock { code, .. }
            | Block::CBlock { code, .. }
            | Block::PythonBlock { code, .. } => (code.clone(), String::new()),
            Block::NoteBlock { text, .. } => (text.clone(), String::new()),
        })
        .unwrap_or_default();
    state.editor_code = values.0;
    state.editor_timeout = values.1;
}

fn make_block(id: &str, kind: &str, raw_param: &str, code: &str) -> Result<Block, String> {
    match kind {
        "delay" => {
            let (seconds, _) = format_f64_literal(raw_param)?;
            Ok(Block::Delay {
                id: id.into(),
                seconds,
            })
        }
        "repeat" => Ok(Block::Repeat {
            id: id.into(),
            times: parse_repeat_count(raw_param)?,
            body: Vec::new(),
        }),
        "command" => Ok(Block::CommandBlock {
            id: id.into(),
            command: code.into(),
        }),
        "bash" => Ok(Block::BashBlock {
            id: id.into(),
            script: code.into(),
        }),
        "rust" => Ok(Block::RustBlock {
            id: id.into(),
            code: code.into(),
        }),
        "c" => Ok(Block::CBlock {
            id: id.into(),
            code: code.into(),
        }),
        "python" => Ok(Block::PythonBlock {
            id: id.into(),
            code: code.into(),
        }),
        "note" => Ok(Block::NoteBlock {
            id: id.into(),
            text: code.into(),
        }),
        _ => Err(format!("Unknown block type '{kind}'.")),
    }
}

fn parse_repeat_count(raw: &str) -> Result<u32, String> {
    let trimmed = raw.trim();
    let parsed = if let Ok(value) = trimmed.parse::<u32>() {
        value
    } else {
        let value = trimmed
            .parse::<f64>()
            .map_err(|_| format!("Invalid repeat count: '{trimmed}'"))?;
        if !value.is_finite() || value < 0.0 || value.fract() != 0.0 || value > 1_000_000.0 {
            return Err("Repeat count must be a whole number between 0 and 1000000.".into());
        }
        value as u32
    };
    if parsed > 1_000_000 {
        return Err("Repeat count cannot exceed one million.".into());
    }
    Ok(parsed)
}

fn find_block<'a>(blocks: &'a [Block], id: &str) -> Option<&'a Block> {
    for block in blocks {
        if block.id() == id {
            return Some(block);
        }
        if let Block::Repeat { body, .. } = block {
            if let Some(found) = find_block(body, id) {
                return Some(found);
            }
        }
    }
    None
}

fn flatten_blocks(blocks: &[Block], depth: i32, state: &AppState, output: &mut Vec<VisualBlock>) {
    for block in blocks {
        let (red, green, blue) = block.accent_rgb();
        output.push(VisualBlock {
            id: block.id().into(),
            kind: block.kind_label().into(),
            title: format!("{} · {}", block.kind_label(), block.id()).into(),
            param: block.parameter().into(),
            status: state
                .statuses
                .get(block.id())
                .cloned()
                .unwrap_or_default()
                .into(),
            depth,
            accent: slint::Color::from_rgb_u8(red, green, blue),
        });
        if let Block::Repeat { body, .. } = block {
            flatten_blocks(body, depth + 1, state, output);
        }
    }
}

fn validate_selection(state: &mut AppState) {
    if state
        .selected_id
        .as_ref()
        .is_some_and(|id| find_block(&state.program().blocks, id).is_none())
    {
        state.selected_id = flatten_ids(&state.program().blocks).into_iter().next();
    }
}

fn validate_nesting_target(state: &mut AppState) {
    if state.nesting_target.as_ref().is_some_and(|id| {
        !matches!(
            find_block(&state.program().blocks, id),
            Some(Block::Repeat { .. })
        )
    }) {
        state.nesting_target = None;
    }
}

fn flatten_ids(blocks: &[Block]) -> Vec<String> {
    let mut ids = Vec::new();
    for block in blocks {
        ids.push(block.id().to_string());
        if let Block::Repeat { body, .. } = block {
            ids.extend(flatten_ids(body));
        }
    }
    ids
}

fn append_log(state: &mut AppState, message: impl AsRef<str>) {
    const MAX_LOG_BYTES: usize = 24 * 1024;
    state.log.push_str(message.as_ref());
    state.log.push('\n');
    if state.log.len() > MAX_LOG_BYTES {
        let mut start = state.log.len() - MAX_LOG_BYTES;
        while !state.log.is_char_boundary(start) {
            start += 1;
        }
        state.log.drain(..start);
    }
}

fn apply_stream_event(state: &mut AppState, event: StreamEvent) {
    match event {
        StreamEvent::NodeStarted { id, label } => {
            state.statuses.insert(id.clone(), "Running".into());
            append_log(state, format!("▶ {label} ({id})"));
        }
        StreamEvent::OutputLine { stream, line } => {
            append_log(state, format!("[{stream}] {line}"));
        }
        StreamEvent::NodeFinished { id, elapsed_ms } => {
            state
                .statuses
                .insert(id.clone(), format!("{elapsed_ms} ms"));
            append_log(state, format!("✓ {id} finished in {elapsed_ms} ms"));
        }
        StreamEvent::NodeFailed {
            id,
            elapsed_ms,
            message,
        } => {
            state.statuses.insert(id.clone(), "Failed".into());
            append_log(
                state,
                format!("✗ {id} failed after {elapsed_ms} ms: {message}"),
            );
        }
        StreamEvent::WorkflowFinished => {
            state.running = false;
            state.event_receiver = None;
            append_log(state, "Workflow completed.");
        }
        StreamEvent::WorkflowFailed { message } => {
            state.running = false;
            state.event_receiver = None;
            append_log(state, format!("Workflow failed: {message}"));
        }
    }
}

fn language_label(language: Language) -> &'static str {
    match language {
        Language::Rust => "Rust",
        Language::C => "C",
        Language::Python => "Python",
    }
}

fn refresh_ui(ui: &AppWindow, state: &AppState) {
    let mut blocks = Vec::new();
    flatten_blocks(&state.program().blocks, 0, state, &mut blocks);
    ui.set_blocks(slint::ModelRc::new(slint::VecModel::from(blocks)));
    ui.set_selected_block_id(state.selected_id.as_deref().unwrap_or_default().into());
    ui.set_nesting_target(state.nesting_target.as_deref().unwrap_or_default().into());
    ui.set_language_name(language_label(state.language).into());
    ui.set_live_log(state.log.clone().into());
    ui.set_editor_code(state.editor_code.clone().into());
    ui.set_editor_timeout(state.editor_timeout.clone().into());
    ui.set_running(state.running);
    let selected = state
        .selected_id
        .as_deref()
        .and_then(|id| find_block(&state.program().blocks, id));
    ui.set_selected_block_kind(selected.map(Block::kind_label).unwrap_or_default().into());
    let rust_preview = match transpile_blocks_to_rust(&state.program().blocks, 0) {
        Ok(code) if code.is_empty() => "// Add blocks to preview generated Rust.".into(),
        Ok(code) => code,
        Err(error) => format!("// Preview error: {error}"),
    };
    ui.set_generated_rust(rust_preview.into());

    let parameter = match selected {
        Some(Block::Delay { seconds, .. }) => seconds.to_string(),
        Some(Block::Repeat { times, .. }) => times.to_string(),
        _ => "1.0".into(),
    };
    ui.set_param_input(parameter.into());
}

#[cfg(test)]
mod tests {
    use super::{filtered_presets, parse_repeat_count};

    #[test]
    fn repeat_count_accepts_integral_float_values_and_rejects_fractional_counts() {
        assert_eq!(parse_repeat_count("3").unwrap(), 3);
        assert_eq!(parse_repeat_count("3.0").unwrap(), 3);
        assert!(parse_repeat_count("3.5").is_err());
        assert!(parse_repeat_count("NaN").is_err());
        assert!(parse_repeat_count("1000001").is_err());
    }

    #[test]
    fn preset_filter_matches_search_and_category() {
        let ffmpeg = filtered_presets("FFMPEG", "All");
        assert!(!ffmpeg.is_empty());
        assert!(ffmpeg
            .iter()
            .all(|preset| preset.name.to_lowercase().contains("ffmpeg")
                || preset.id.to_lowercase().contains("ffmpeg")
                || preset.default_payload.to_lowercase().contains("ffmpeg")));

        let filesystems = filtered_presets("btrfs", "Filesystem");
        assert!(!filesystems.is_empty());
        assert!(filesystems
            .iter()
            .all(|preset| preset.category.label() == "Filesystem"));
        assert!(filtered_presets("definitely-not-a-preset", "All").is_empty());
    }
}
