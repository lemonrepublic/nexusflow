use crate::{
    run_workflow_live, Language, NodeData, StreamEvent, WorkflowEdge, WorkflowNode, WorkflowRequest,
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::mpsc::Sender};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Block {
    Delay {
        id: String,
        seconds: f64,
    },
    Repeat {
        id: String,
        times: u32,
        body: Vec<Block>,
    },
    CommandBlock {
        id: String,
        command: String,
    },
    BashBlock {
        id: String,
        script: String,
    },
    RustBlock {
        id: String,
        code: String,
    },
    CBlock {
        id: String,
        code: String,
    },
    PythonBlock {
        id: String,
        code: String,
    },
    NoteBlock {
        id: String,
        text: String,
    },
}

impl Block {
    pub fn id(&self) -> &str {
        match self {
            Self::Delay { id, .. }
            | Self::Repeat { id, .. }
            | Self::CommandBlock { id, .. }
            | Self::BashBlock { id, .. }
            | Self::RustBlock { id, .. }
            | Self::CBlock { id, .. }
            | Self::PythonBlock { id, .. }
            | Self::NoteBlock { id, .. } => id,
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Delay { .. } => "Delay",
            Self::Repeat { .. } => "Repeat",
            Self::CommandBlock { .. } => "Command",
            Self::BashBlock { .. } => "Bash",
            Self::RustBlock { .. } => "Rust",
            Self::CBlock { .. } => "C",
            Self::PythonBlock { .. } => "Python",
            Self::NoteBlock { .. } => "Note",
        }
    }

    pub fn parameter(&self) -> String {
        match self {
            Self::Delay { seconds, .. } => format!("{seconds}s"),
            Self::Repeat { times, .. } => format!("{times} times"),
            Self::CommandBlock { command, .. } => first_line(command),
            Self::BashBlock { script, .. } => first_line(script),
            Self::RustBlock { code, .. }
            | Self::CBlock { code, .. }
            | Self::PythonBlock { code, .. } => first_line(code),
            Self::NoteBlock { text, .. } => first_line(text),
        }
    }

    pub fn accent_rgb(&self) -> (u8, u8, u8) {
        match self {
            Self::Delay { .. } => (56, 117, 204),
            Self::Repeat { .. } => (190, 132, 41),
            Self::CommandBlock { .. } => (92, 112, 176),
            Self::BashBlock { .. } => (156, 112, 54),
            Self::RustBlock { .. } => (210, 103, 55),
            Self::CBlock { .. } => (35, 145, 148),
            Self::PythonBlock { .. } => (54, 145, 91),
            Self::NoteBlock { .. } => (108, 91, 145),
        }
    }
}

fn first_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    if text.lines().count() > 1 {
        format!("{}…", line.chars().take(48).collect::<String>())
    } else {
        line.chars().take(52).collect()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct BlockProgram {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Default)]
pub struct BlockEditor {
    pub program: BlockProgram,
    undo_stack: Vec<BlockProgram>,
    redo_stack: Vec<BlockProgram>,
}

impl BlockEditor {
    pub fn replace_program(&mut self, program: BlockProgram) -> Result<(), String> {
        program.validate()?;
        if self.program != program {
            self.snapshot();
            self.program = program;
        }
        Ok(())
    }

    pub fn append_block(&mut self, block: Block) -> Result<(), String> {
        ensure_unique_addition(&self.program.blocks, &block)?;
        self.snapshot();
        self.program.blocks.push(block);
        Ok(())
    }

    pub fn insert_into_repeat(&mut self, repeat_id: &str, child: Block) -> Result<bool, String> {
        ensure_unique_addition(&self.program.blocks, &child)?;
        let mut next = self.program.clone();
        if !insert_into_repeat(&mut next.blocks, repeat_id, &child) {
            return Ok(false);
        }
        self.snapshot();
        self.program = next;
        Ok(true)
    }

    pub fn replace_block(&mut self, block_id: &str, replacement: Block) -> Result<bool, String> {
        if block_id != replacement.id() {
            return Err("Editing a block cannot change its ID.".into());
        }
        let mut next = self.program.clone();
        if !replace_block(&mut next.blocks, block_id, &replacement) {
            return Ok(false);
        }
        validate_unique_ids(&next.blocks)?;
        if next == self.program {
            return Ok(true);
        }
        self.snapshot();
        self.program = next;
        Ok(true)
    }

    pub fn update_block_payload(
        &mut self,
        block_id: &str,
        raw_payload: &str,
        timeout_secs: Option<f64>,
    ) -> Result<bool, String> {
        let mut next = self.program.clone();
        if !update_block_payload(&mut next.blocks, block_id, raw_payload, timeout_secs)? {
            return Ok(false);
        }
        if next == self.program {
            return Ok(true);
        }
        self.snapshot();
        self.program = next;
        Ok(true)
    }

    pub fn remove_block(&mut self, block_id: &str) -> bool {
        let mut next = self.program.clone();
        if !remove_block(&mut next.blocks, block_id) {
            return false;
        }
        self.snapshot();
        self.program = next;
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(self.program.clone());
        self.program = previous;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(self.program.clone());
        self.program = next;
        true
    }

    fn snapshot(&mut self) {
        self.undo_stack.push(self.program.clone());
        self.redo_stack.clear();
    }
}

fn ensure_unique_addition(blocks: &[Block], addition: &Block) -> Result<(), String> {
    let mut ids = Vec::new();
    collect_ids(blocks, &mut ids);
    let mut added_ids = Vec::new();
    collect_ids(std::slice::from_ref(addition), &mut added_ids);

    for id in &added_ids {
        if id.is_empty() || ids.contains(id) {
            return Err(format!("Block ID '{id}' is empty or already in use."));
        }
    }
    for (index, id) in added_ids.iter().enumerate() {
        if added_ids[..index].contains(id) {
            return Err(format!("Duplicate block ID '{id}' in added block tree."));
        }
    }
    Ok(())
}

fn validate_unique_ids(blocks: &[Block]) -> Result<(), String> {
    let mut ids = Vec::new();
    collect_ids(blocks, &mut ids);
    for (index, id) in ids.iter().enumerate() {
        if id.is_empty() || ids[..index].contains(id) {
            return Err(format!("Block ID '{id}' is empty or duplicated."));
        }
    }
    Ok(())
}

fn collect_ids<'a>(blocks: &'a [Block], ids: &mut Vec<&'a str>) {
    for block in blocks {
        ids.push(block.id());
        if let Block::Repeat { body, .. } = block {
            collect_ids(body, ids);
        }
    }
}

fn insert_into_repeat(blocks: &mut [Block], target_id: &str, child: &Block) -> bool {
    for block in blocks {
        if let Block::Repeat { id, body, .. } = block {
            if id == target_id {
                body.push(child.clone());
                return true;
            }
            if insert_into_repeat(body, target_id, child) {
                return true;
            }
        }
    }
    false
}

fn replace_block(blocks: &mut [Block], target_id: &str, replacement: &Block) -> bool {
    for block in blocks {
        if block.id() == target_id {
            *block = replacement.clone();
            return true;
        }
        if let Block::Repeat { body, .. } = block {
            if replace_block(body, target_id, replacement) {
                return true;
            }
        }
    }
    false
}

fn update_block_payload(
    blocks: &mut [Block],
    target_id: &str,
    raw_payload: &str,
    timeout_secs: Option<f64>,
) -> Result<bool, String> {
    for block in blocks {
        if block.id() == target_id {
            if timeout_secs.is_some() && !matches!(block, Block::Delay { .. }) {
                return Err("A duration value can only be applied to a Delay block.".into());
            }
            match block {
                Block::Delay { seconds, .. } => {
                    let raw_seconds = timeout_secs
                        .map(|seconds| format!("{seconds:?}"))
                        .unwrap_or_else(|| raw_payload.to_string());
                    let (value, _) = format_f64_literal(&raw_seconds)?;
                    *seconds = value;
                }
                Block::Repeat { times, .. } => {
                    let value = raw_payload
                        .trim()
                        .parse::<u32>()
                        .map_err(|_| format!("Invalid repeat count: '{}'.", raw_payload.trim()))?;
                    if value > 1_000_000 {
                        return Err("Repeat count cannot exceed one million.".into());
                    }
                    *times = value;
                }
                Block::CommandBlock { command, .. } => *command = raw_payload.to_string(),
                Block::BashBlock { script, .. } => *script = raw_payload.to_string(),
                Block::RustBlock { code, .. }
                | Block::CBlock { code, .. }
                | Block::PythonBlock { code, .. } => *code = raw_payload.to_string(),
                Block::NoteBlock { text, .. } => *text = raw_payload.to_string(),
            }
            return Ok(true);
        }
        if let Block::Repeat { body, .. } = block {
            if update_block_payload(body, target_id, raw_payload, timeout_secs)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn remove_block(blocks: &mut Vec<Block>, target_id: &str) -> bool {
    if let Some(index) = blocks.iter().position(|block| block.id() == target_id) {
        blocks.remove(index);
        return true;
    }
    for block in blocks {
        if let Block::Repeat { body, .. } = block {
            if remove_block(body, target_id) {
                return true;
            }
        }
    }
    false
}

pub fn format_f64_literal(raw: &str) -> Result<(f64, String), String> {
    let trimmed = raw.trim();
    let value = trimmed
        .parse::<f64>()
        .map_err(|_| format!("Invalid float value: '{trimmed}'"))?;
    if !value.is_finite() || !(0.0..=86_400.0).contains(&value) {
        return Err("Duration must be a finite number between 0 and 86400 seconds".into());
    }
    Ok((value, format!("{value:?}")))
}

pub fn transpile_blocks(blocks: &[Block], language: Language) -> Result<String, String> {
    let mut output = String::new();
    let mut repeat_index = 0usize;
    transpile_into(blocks, language, 0, &mut repeat_index, &mut output)?;
    Ok(output)
}

pub fn transpile_blocks_to_rust(blocks: &[Block], indent: usize) -> Result<String, String> {
    let mut output = String::new();
    let mut repeat_index = 0usize;
    transpile_into(
        blocks,
        Language::Rust,
        indent,
        &mut repeat_index,
        &mut output,
    )?;
    Ok(output)
}

fn transpile_into(
    blocks: &[Block],
    language: Language,
    indent: usize,
    repeat_index: &mut usize,
    output: &mut String,
) -> Result<(), String> {
    let pad = "    ".repeat(indent);
    for block in blocks {
        match block {
            Block::Delay { seconds, .. } => {
                let (_, literal) = format_f64_literal(&seconds.to_string())?;
                match language {
                    Language::Rust => output.push_str(&format!(
                        "{pad}std::thread::sleep(std::time::Duration::from_secs_f64({literal}));\n"
                    )),
                    Language::C => output.push_str(&format!(
                        "{pad}usleep((useconds_t)((double){literal} * 1000000.0));\n"
                    )),
                    Language::Python => output.push_str(&format!("{pad}time.sleep({literal})\n")),
                }
            }
            Block::Repeat { times, body, .. } => {
                if *times > 1_000_000 {
                    return Err("Repeat count cannot exceed one million.".into());
                }
                *repeat_index += 1;
                let index = *repeat_index;
                match language {
                    Language::Rust => {
                        output.push_str(&format!("{pad}for _ in 0..{times} {{\n"));
                    }
                    Language::C => output.push_str(&format!(
                        "{pad}for (unsigned long long nexusflow_repeat_{index} = 0; nexusflow_repeat_{index} < {times}; ++nexusflow_repeat_{index}) {{\n"
                    )),
                    Language::Python => output.push_str(&format!(
                        "{pad}for _nexusflow_repeat_{index} in range({times}):\n"
                    )),
                }
                transpile_into(body, language, indent + 1, repeat_index, output)?;
                match language {
                    Language::Rust | Language::C => output.push_str(&format!("{pad}}}\n")),
                    Language::Python if body.is_empty() => {
                        output.insert_str(
                            output.len(),
                            &format!("{}pass\n", "    ".repeat(indent + 1)),
                        );
                    }
                    Language::Python => {}
                }
            }
            Block::CommandBlock { command, .. } => {
                append_shell_block(output, language, &["-lc", command], &pad)?;
            }
            Block::BashBlock { script, .. } => {
                append_shell_block(output, language, &["-euo", "pipefail", "-c", script], &pad)?;
            }
            Block::RustBlock { code, .. } => {
                append_code_block(output, language, "Rust", code, &pad)
            }
            Block::CBlock { code, .. } => append_code_block(output, language, "C", code, &pad),
            Block::PythonBlock { code, .. } => {
                append_code_block(output, language, "Python", code, &pad)
            }
            Block::NoteBlock { text, .. } => append_comment(output, language, text, &pad, "Note"),
        }
    }
    Ok(())
}

fn append_shell_block(
    output: &mut String,
    language: Language,
    args: &[&str],
    pad: &str,
) -> Result<(), String> {
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err("Shell block contains a NUL character.".into());
    }
    let args = args
        .iter()
        .map(|arg| (*arg).to_string())
        .collect::<Vec<_>>();
    output.push_str(pad);
    output.push_str(&crate::process_source(language, "bash", &args));
    Ok(())
}

fn append_code_block(output: &mut String, language: Language, kind: &str, code: &str, pad: &str) {
    let active = matches!(
        (kind, language),
        ("Rust", Language::Rust) | ("C", Language::C) | ("Python", Language::Python)
    );
    if active {
        for line in code.lines() {
            output.push_str(pad);
            output.push_str(line);
            output.push('\n');
        }
    } else {
        append_comment(output, language, code, pad, kind);
    }
}

fn append_comment(output: &mut String, language: Language, text: &str, pad: &str, label: &str) {
    let marker = match language {
        Language::Python => "#",
        Language::Rust | Language::C => "//",
    };
    if text.is_empty() {
        output.push_str(&format!("{pad}{marker} {label} block\n"));
        return;
    }
    for line in text.lines() {
        output.push_str(&format!("{pad}{marker} {label}: {line}\n"));
    }
}

impl BlockProgram {
    pub fn validate(&self) -> Result<(), String> {
        validate_blocks(&self.blocks)
    }

    pub fn workflow_request(&self, language: Language) -> Result<WorkflowRequest, String> {
        self.validate()?;
        let mut nodes = Vec::with_capacity(self.blocks.len());
        let mut repeat_index = 0usize;
        for block in &self.blocks {
            nodes.push(block_to_node(block, language, &mut repeat_index)?);
        }
        let edges = nodes
            .windows(2)
            .map(|pair| WorkflowEdge {
                source: pair[0].id.clone(),
                target: pair[1].id.clone(),
            })
            .collect();
        Ok(WorkflowRequest {
            language,
            nodes,
            edges,
        })
    }
}

fn validate_blocks(blocks: &[Block]) -> Result<(), String> {
    validate_unique_ids(blocks)?;
    for block in blocks {
        match block {
            Block::Delay { id, seconds } => {
                format_f64_literal(&seconds.to_string())
                    .map_err(|error| format!("Invalid Delay block {id}: {error}"))?;
            }
            Block::Repeat { id, times, body } => {
                if *times > 1_000_000 {
                    return Err(format!("Repeat block {id} cannot exceed one million."));
                }
                validate_blocks(body)?;
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn save_program_json(program: &BlockProgram, path: impl AsRef<Path>) -> Result<(), String> {
    program.validate()?;
    let json = serde_json::to_string_pretty(program)
        .map_err(|error| format!("Failed to serialize workflow JSON: {error}"))?;
    fs::write(path.as_ref(), json).map_err(|error| {
        format!(
            "Failed to write workflow file {}: {error}",
            path.as_ref().display()
        )
    })
}

pub fn load_program_json(path: impl AsRef<Path>) -> Result<BlockProgram, String> {
    let content = fs::read_to_string(path.as_ref()).map_err(|error| {
        format!(
            "Failed to read workflow file {}: {error}",
            path.as_ref().display()
        )
    })?;
    let program: BlockProgram = serde_json::from_str(&content)
        .map_err(|error| format!("Failed to parse workflow JSON: {error}"))?;
    program.validate()?;
    Ok(program)
}

pub fn render_standalone_rust(blocks: &[Block]) -> Result<String, String> {
    validate_blocks(blocks)?;
    let body = transpile_blocks_to_rust(blocks, 1)?;
    Ok(format!(
        "// Generated by NexusFlow\nfn main() {{\n{body}}}\n"
    ))
}

pub fn export_rust_file(blocks: &[Block], path: impl AsRef<Path>) -> Result<String, String> {
    let source = render_standalone_rust(blocks)?;
    fs::write(path.as_ref(), &source).map_err(|error| {
        format!(
            "Failed to export Rust file {}: {error}",
            path.as_ref().display()
        )
    })?;
    Ok(source)
}

fn block_to_node(
    block: &Block,
    language: Language,
    repeat_index: &mut usize,
) -> Result<WorkflowNode, String> {
    let mut data = NodeData {
        label: format!("{} block", block.kind_label()),
        code: String::new(),
        seconds: 0.0,
        variable_name: String::new(),
        value: String::new(),
        condition_value: String::new(),
        operator: "equals".into(),
        then_code: String::new(),
        else_code: String::new(),
        start: 0,
        end: 3,
        body_code: String::new(),
        path: String::new(),
        content: String::new(),
        append: false,
        title: String::new(),
        message: String::new(),
        executable: String::new(),
        args: Vec::new(),
        note: String::new(),
    };

    let kind = match block {
        Block::Delay { seconds, .. } => {
            data.seconds = *seconds;
            "delayNode"
        }
        Block::Repeat { times, body, .. } => {
            if *times > 1_000_000 {
                return Err("Repeat count cannot exceed one million.".into());
            }
            *repeat_index += 1;
            let body_code = transpile_blocks(body, language)?;
            let repeat_id = *repeat_index;
            data.code = match language {
                Language::Rust => format!("for _ in 0..{times} {{\n{body_code}}}\n"),
                Language::C => format!(
                    "for (unsigned long long nexusflow_repeat_{repeat_id} = 0; nexusflow_repeat_{repeat_id} < {times}; ++nexusflow_repeat_{repeat_id}) {{\n{body_code}}}\n"
                ),
                Language::Python => {
                    let indented = body_code
                        .lines()
                        .map(|line| format!("    {line}\n"))
                        .collect::<String>();
                    format!(
                        "for _nexusflow_repeat_{repeat_id} in range({times}):\n{}",
                        if indented.is_empty() {
                            "    pass\n".into()
                        } else {
                            indented
                        }
                    )
                }
            };
            "codeNode"
        }
        Block::CommandBlock { command, .. } => {
            data.executable = "bash".into();
            data.args = vec!["-lc".into(), command.clone()];
            "processNode"
        }
        Block::BashBlock { script, .. } => {
            data.executable = "bash".into();
            data.args = vec![
                "-euo".into(),
                "pipefail".into(),
                "-c".into(),
                script.clone(),
            ];
            "processNode"
        }
        Block::RustBlock { code, .. } => {
            data.code = if matches!(language, Language::Rust) {
                code.clone()
            } else {
                transpile_blocks(std::slice::from_ref(block), language)?
            };
            "codeNode"
        }
        Block::CBlock { code, .. } => {
            data.code = if matches!(language, Language::C) {
                code.clone()
            } else {
                transpile_blocks(std::slice::from_ref(block), language)?
            };
            "codeNode"
        }
        Block::PythonBlock { code, .. } => {
            data.code = if matches!(language, Language::Python) {
                code.clone()
            } else {
                transpile_blocks(std::slice::from_ref(block), language)?
            };
            "codeNode"
        }
        Block::NoteBlock { text, .. } => {
            data.note = text.clone();
            "noteNode"
        }
    };
    Ok(WorkflowNode {
        id: block.id().into(),
        kind: kind.into(),
        data,
    })
}

pub fn run_blocks_live(
    program: &BlockProgram,
    language: Language,
    tx: &Sender<StreamEvent>,
) -> Result<crate::RunResult, String> {
    run_workflow_live(program.workflow_request(language)?, tx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        process::Command,
        sync::mpsc,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn nested_repeat_transpiles_float_delays_with_indentation() {
        let program = BlockProgram {
            blocks: vec![Block::Repeat {
                id: "repeat-1".into(),
                times: 2,
                body: vec![Block::Delay {
                    id: "delay-1".into(),
                    seconds: 1.0,
                }],
            }],
        };
        assert_eq!(
            transpile_blocks_to_rust(&program.blocks, 0).unwrap(),
            "for _ in 0..2 {\n    std::thread::sleep(std::time::Duration::from_secs_f64(1.0));\n}\n"
        );
    }

    #[test]
    fn nesting_removal_and_history_preserve_the_block_tree() {
        let mut editor = BlockEditor::default();
        editor
            .append_block(Block::Repeat {
                id: "repeat".into(),
                times: 2,
                body: Vec::new(),
            })
            .unwrap();
        editor
            .insert_into_repeat(
                "repeat",
                Block::RustBlock {
                    id: "code".into(),
                    code: "println!(\"nested\");".into(),
                },
            )
            .unwrap();
        editor
            .insert_into_repeat(
                "repeat",
                Block::Delay {
                    id: "wait".into(),
                    seconds: 0.0,
                },
            )
            .unwrap();
        assert!(editor.remove_block("code"));
        assert!(!editor.remove_block("missing"));
        assert!(editor.undo());
        let Block::Repeat { body, .. } = &editor.program.blocks[0] else {
            panic!("expected repeat block");
        };
        assert_eq!(body.len(), 2);
        assert!(editor.redo());
        assert!(editor.remove_block("repeat"));
        assert!(editor.program.blocks.is_empty());
    }

    #[test]
    fn payload_edits_are_nested_validated_and_undoable() {
        let mut editor = BlockEditor::default();
        editor
            .append_block(Block::Repeat {
                id: "repeat".into(),
                times: 2,
                body: vec![
                    Block::Delay {
                        id: "delay".into(),
                        seconds: 1.0,
                    },
                    Block::CommandBlock {
                        id: "command".into(),
                        command: "echo old".into(),
                    },
                    Block::BashBlock {
                        id: "bash".into(),
                        script: "echo old".into(),
                    },
                    Block::RustBlock {
                        id: "rust".into(),
                        code: "println!(\"old\");".into(),
                    },
                    Block::CBlock {
                        id: "c".into(),
                        code: "puts(\"old\");".into(),
                    },
                    Block::PythonBlock {
                        id: "python".into(),
                        code: "print(\"old\")".into(),
                    },
                    Block::NoteBlock {
                        id: "note".into(),
                        text: "old".into(),
                    },
                ],
            })
            .unwrap();

        assert!(editor.update_block_payload("repeat", "3", None).unwrap());
        assert!(editor.update_block_payload("delay", "1.5", None).unwrap());
        assert!(editor.update_block_payload("delay", "", Some(2.5)).unwrap());
        assert!(editor
            .update_block_payload("command", "echo updated", None)
            .unwrap());
        assert!(editor
            .update_block_payload("bash", "echo updated script", None)
            .unwrap());
        assert!(editor
            .update_block_payload("rust", "println!(\"updated\");", None)
            .unwrap());
        assert!(editor
            .update_block_payload("c", "puts(\"updated\");", None)
            .unwrap());
        assert!(editor
            .update_block_payload("python", "print(\"updated\")", None)
            .unwrap());
        assert!(editor
            .update_block_payload("note", "updated note", None)
            .unwrap());

        let before_invalid = editor.program.clone();
        assert!(editor.update_block_payload("delay", "NaN", None).is_err());
        assert!(editor.update_block_payload("repeat", "1.5", None).is_err());
        assert!(!editor
            .update_block_payload("missing", "no-op", None)
            .unwrap());
        assert_eq!(editor.program, before_invalid);

        assert!(editor.undo());
        let Block::Repeat { body, .. } = &editor.program.blocks[0] else {
            panic!("expected repeat block");
        };
        assert_eq!(
            body.last(),
            Some(&Block::NoteBlock {
                id: "note".into(),
                text: "old".into(),
            })
        );
    }

    #[test]
    fn rejects_invalid_ids_nesting_and_repeat_counts() {
        let mut editor = BlockEditor::default();
        editor
            .append_block(Block::Delay {
                id: "wait".into(),
                seconds: 0.5,
            })
            .unwrap();
        assert!(editor
            .append_block(Block::NoteBlock {
                id: "wait".into(),
                text: "duplicate".into(),
            })
            .is_err());
        assert!(!editor
            .insert_into_repeat(
                "missing",
                Block::NoteBlock {
                    id: "note".into(),
                    text: String::new(),
                },
            )
            .unwrap());
        assert!(format_f64_literal("1").unwrap().1 == "1.0");
        assert!(format_f64_literal("NaN").is_err());
        assert!(transpile_blocks(
            &[Block::Repeat {
                id: "repeat".into(),
                times: 1_000_001,
                body: Vec::new(),
            }],
            Language::Rust
        )
        .is_err());
    }

    #[test]
    fn workflow_request_preserves_block_order_and_executes_nested_repeat_live() {
        for (language, kind, code) in [
            (Language::Rust, "rust", "println!(\"nested-output\");"),
            (Language::C, "c", "puts(\"nested-output\");"),
            (Language::Python, "python", "print(\"nested-output\")"),
        ] {
            let nested = match kind {
                "rust" => Block::RustBlock {
                    id: "nested-code".into(),
                    code: code.into(),
                },
                "c" => Block::CBlock {
                    id: "nested-code".into(),
                    code: code.into(),
                },
                "python" => Block::PythonBlock {
                    id: "nested-code".into(),
                    code: code.into(),
                },
                _ => unreachable!(),
            };
            let program = BlockProgram {
                blocks: vec![Block::Repeat {
                    id: "repeat".into(),
                    times: 2,
                    body: vec![nested],
                }],
            };
            let request = program.workflow_request(language).unwrap();
            assert_eq!(request.nodes.len(), 1);
            assert!(request.nodes[0].data.code.contains("for "));

            let (tx, rx) = mpsc::channel();
            let result = run_blocks_live(&program, language, &tx).unwrap();
            drop(tx);
            let events: Vec<_> = rx.into_iter().collect();
            assert_eq!(
                events
                    .iter()
                    .filter(|event| matches!(
                        event,
                        StreamEvent::OutputLine {
                            stream: "stdout",
                            line
                        } if line == "nested-output"
                    ))
                    .count(),
                2
            );
            assert!(matches!(events.last(), Some(StreamEvent::WorkflowFinished)));
            fs::remove_dir_all(result.workspace).unwrap();
        }
    }

    #[test]
    fn command_and_bash_blocks_emit_rust_calls_and_stream_live_output() {
        let program = BlockProgram {
            blocks: vec![
                Block::CommandBlock {
                    id: "command".into(),
                    command: "printf 'command-out\\n'; printf 'command-err\\n' >&2".into(),
                },
                Block::Repeat {
                    id: "repeat".into(),
                    times: 2,
                    body: vec![Block::BashBlock {
                        id: "bash".into(),
                        script: "printf 'bash-out\\n'\nprintf 'bash-err\\n' >&2".into(),
                    }],
                },
            ],
        };
        let rust = transpile_blocks_to_rust(&program.blocks, 0).unwrap();
        assert!(rust.contains("Command::new(\"bash\").args([\"-lc\","));
        assert!(rust.contains("Command::new(\"bash\").args([\"-euo\", \"pipefail\", \"-c\","));
        assert!(rust.contains("for _ in 0..2"));

        for language in [Language::Rust, Language::C, Language::Python] {
            let request = program.workflow_request(language).unwrap();
            assert_eq!(request.nodes[0].kind, "processNode");
            assert_eq!(request.nodes[1].kind, "codeNode");
            let (tx, rx) = mpsc::channel();
            let result = run_blocks_live(&program, language, &tx).unwrap();
            drop(tx);
            let events: Vec<_> = rx.into_iter().collect();
            for (stream, line, expected_count) in [
                ("stdout", "command-out", 1),
                ("stderr", "command-err", 1),
                ("stdout", "bash-out", 2),
                ("stderr", "bash-err", 2),
            ] {
                assert_eq!(
                    events
                        .iter()
                        .filter(|event| matches!(
                            event,
                            StreamEvent::OutputLine {
                                stream: actual_stream,
                                line: actual_line,
                            } if *actual_stream == stream && actual_line == line
                        ))
                        .count(),
                    expected_count,
                    "unexpected {stream} count for {line} in {language:?}"
                );
            }
            assert!(matches!(events.last(), Some(StreamEvent::WorkflowFinished)));
            fs::remove_dir_all(result.workspace).unwrap();
        }
    }

    #[test]
    fn bash_block_propagates_pipefail_errors() {
        let program = BlockProgram {
            blocks: vec![Block::BashBlock {
                id: "failing-bash".into(),
                script: "false | true".into(),
            }],
        };
        let (tx, rx) = mpsc::channel();
        assert!(run_blocks_live(&program, Language::Rust, &tx).is_err());
        drop(tx);
        assert!(rx
            .into_iter()
            .any(|event| matches!(event, StreamEvent::WorkflowFailed { .. })));
    }

    #[test]
    fn workflow_json_roundtrips_and_exported_rust_compiles() {
        let directory = std::env::temp_dir().join(format!(
            "nexusflow-export-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let program = BlockProgram {
            blocks: vec![
                Block::Delay {
                    id: "delay".into(),
                    seconds: 0.0,
                },
                Block::CommandBlock {
                    id: "command".into(),
                    command: "printf 'export works\\n'".into(),
                },
            ],
        };
        let json_path = directory.join("workflow.nf.json");
        save_program_json(&program, &json_path).unwrap();
        assert_eq!(load_program_json(&json_path).unwrap(), program);

        let rust_path = directory.join("exported_flow.rs");
        let source = export_rust_file(&program.blocks, &rust_path).unwrap();
        assert!(source.starts_with("// Generated by NexusFlow\nfn main()"));
        let compiled = Command::new("rustc")
            .args(["--edition", "2021"])
            .arg(&rust_path)
            .arg("-o")
            .arg(directory.join("exported_flow"))
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "exported Rust failed to compile:\n{}",
            String::from_utf8_lossy(&compiled.stderr)
        );

        let mut editor = BlockEditor::default();
        editor
            .append_block(Block::NoteBlock {
                id: "before-load".into(),
                text: "undo target".into(),
            })
            .unwrap();
        editor
            .replace_program(load_program_json(&json_path).unwrap())
            .unwrap();
        assert_eq!(editor.program, program);
        assert!(editor.undo());
        assert!(matches!(
            editor.program.blocks.first(),
            Some(Block::NoteBlock { id, .. }) if id == "before-load"
        ));
        fs::remove_dir_all(directory).unwrap();
    }
}
