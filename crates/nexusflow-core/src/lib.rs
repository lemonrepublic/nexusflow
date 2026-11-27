use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    env,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    sync::mpsc::{self, Sender, SyncSender},
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub mod block;
pub mod catalog;
pub mod dag;
pub use block::{
    export_rust_file, format_f64_literal, load_program_json, render_standalone_rust,
    run_blocks_live, save_program_json, transpile_blocks, transpile_blocks_to_rust, Block,
    BlockEditor, BlockProgram,
};
pub use catalog::{all_block_presets, BlockCategory, BlockPreset, PresetKind};
pub use dag::{DagEditor, GraphState};

static RUN_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    C,
    Python,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorkflowRequest {
    pub language: Language,
    pub nodes: Vec<WorkflowNode>,
    #[serde(default)]
    pub edges: Vec<WorkflowEdge>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorkflowNode {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub data: NodeData,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeData {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub variable_name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub condition_value: String,
    #[serde(default = "default_operator")]
    pub operator: String,
    #[serde(default)]
    pub then_code: String,
    #[serde(default)]
    pub else_code: String,
    #[serde(default)]
    pub start: i64,
    #[serde(default = "default_loop_end")]
    pub end: i64,
    #[serde(default)]
    pub body_code: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub append: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub note: String,
}

fn default_operator() -> String {
    "equals".into()
}

fn default_loop_end() -> i64 {
    3
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorkflowEdge {
    pub source: String,
    pub target: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunResult {
    pub message: String,
    pub workspace: String,
}

#[derive(Clone, Debug)]
pub enum StreamEvent {
    NodeStarted {
        id: String,
        label: String,
    },
    OutputLine {
        stream: &'static str,
        line: String,
    },
    NodeFinished {
        id: String,
        elapsed_ms: u128,
    },
    NodeFailed {
        id: String,
        elapsed_ms: u128,
        message: String,
    },
    WorkflowFinished,
    WorkflowFailed {
        message: String,
    },
}

struct PreparedWorkflow {
    workspace: PathBuf,
    executable: PathBuf,
    language: Language,
}

fn prepare_workflow(
    request: &WorkflowRequest,
    marker_prefix: Option<&str>,
) -> Result<(PreparedWorkflow, Vec<(String, String)>), String> {
    if request.nodes.is_empty() {
        return Err("Add at least one block before running the workflow.".into());
    }

    let ordered = topological_order(&request.nodes, &request.edges)?;
    let node_labels = ordered
        .iter()
        .map(|node| (node.id.clone(), node.data.label.clone()))
        .collect();
    let source = match marker_prefix {
        Some(prefix) => generate_source_with_markers(request.language, &ordered, prefix)?,
        None => generate_source(request.language, &ordered)?,
    };
    let workspace = create_workspace()?;
    let (source_path, executable, compile_args, runner) = match request.language {
        Language::Rust => (
            workspace.join("main.rs"),
            workspace.join("workflow-bin"),
            vec![
                "main.rs".to_string(),
                "-o".to_string(),
                "workflow-bin".to_string(),
            ],
            "rustc",
        ),
        Language::C => (
            workspace.join("main.c"),
            workspace.join("workflow-bin"),
            vec![
                "main.c".to_string(),
                "-o".to_string(),
                "workflow-bin".to_string(),
            ],
            "gcc",
        ),
        Language::Python => (
            workspace.join("main.py"),
            workspace.join("main.py"),
            Vec::new(),
            "python3",
        ),
    };

    write_restricted(&source_path, source.as_bytes())?;

    if !compile_args.is_empty() {
        let output = Command::new(runner)
            .args(&compile_args)
            .current_dir(&workspace)
            .output()
            .map_err(|error| {
                format!(
                    "Could not start {runner}. Install the selected toolchain and retry: {error}"
                )
            })?;
        if !output.status.success() {
            let _ = fs::remove_dir_all(&workspace);
            return Err(format!(
                "{runner} failed:\n{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
    }

    Ok((
        PreparedWorkflow {
            workspace,
            executable,
            language: request.language,
        },
        node_labels,
    ))
}

pub fn run_workflow(request: WorkflowRequest) -> Result<RunResult, String> {
    let (prepared, _) = prepare_workflow(&request, None)?;
    let terminal = find_terminal().ok_or_else(|| {
        format!(
            "No supported terminal found. Install alacritty, kitty, gnome-terminal, or xterm. Workflow files are in {}",
            prepared.workspace.display()
        )
    })?;
    launch_terminal(
        &terminal,
        &prepared.workspace,
        &prepared.executable,
        matches!(prepared.language, Language::Python),
    )?;

    Ok(RunResult {
        message: format!("Workflow launched in {}.", terminal.name),
        workspace: prepared.workspace.display().to_string(),
    })
}

pub fn run_workflow_live(
    request: WorkflowRequest,
    tx: &Sender<StreamEvent>,
) -> Result<RunResult, String> {
    let result = run_workflow_live_inner(request, tx);
    match &result {
        Ok(_) => {
            let _ = tx.send(StreamEvent::WorkflowFinished);
        }
        Err(message) => {
            let _ = tx.send(StreamEvent::WorkflowFailed {
                message: message.clone(),
            });
        }
    }
    result
}

fn run_workflow_live_inner(
    request: WorkflowRequest,
    tx: &Sender<StreamEvent>,
) -> Result<RunResult, String> {
    let marker_prefix = format!(
        "__NEXUSFLOW_{}_{}_EVENT__",
        std::process::id(),
        RUN_ID.fetch_add(1, Ordering::Relaxed)
    );
    let (prepared, node_labels) = prepare_workflow(&request, Some(&marker_prefix))?;
    let mut command = match prepared.language {
        Language::Python => {
            let python = find_in_path("python3")
                .ok_or_else(|| "Could not find python3 on PATH.".to_string())?;
            let mut command = Command::new(python);
            command.arg(&prepared.executable);
            command
        }
        Language::Rust | Language::C => Command::new(&prepared.executable),
    };
    let mut child = command
        .current_dir(&prepared.workspace)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start workflow process: {error}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Could not capture workflow stdout.".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Could not capture workflow stderr.".to_string())?;
    let (output_tx, output_rx) = mpsc::sync_channel(256);
    let stdout_reader = spawn_output_reader(stdout, "stdout", output_tx.clone());
    let stderr_reader = spawn_output_reader(stderr, "stderr", output_tx.clone());
    drop(output_tx);

    let mut active_node: Option<(usize, Instant)> = None;
    for (stream, line) in output_rx {
        if stream == "stdout" {
            if let Some((kind, index)) = parse_marker(&line, &marker_prefix) {
                let Some((id, label)) = node_labels.get(index) else {
                    let _ = tx.send(StreamEvent::OutputLine {
                        stream: "stderr",
                        line: format!("Ignored invalid workflow marker index {index}."),
                    });
                    continue;
                };
                match kind {
                    MarkerKind::Start => {
                        active_node = Some((index, Instant::now()));
                        let _ = tx.send(StreamEvent::NodeStarted {
                            id: id.clone(),
                            label: label.clone(),
                        });
                    }
                    MarkerKind::Finish => {
                        if let Some((active_index, started)) = active_node.take() {
                            if active_index == index {
                                let _ = tx.send(StreamEvent::NodeFinished {
                                    id: id.clone(),
                                    elapsed_ms: started.elapsed().as_millis(),
                                });
                            } else {
                                active_node = Some((active_index, started));
                                let _ = tx.send(StreamEvent::OutputLine {
                                    stream: "stderr",
                                    line: format!(
                                        "Workflow marker order mismatch: expected block {}, received {index}.",
                                        active_index + 1
                                    ),
                                });
                            }
                        }
                    }
                }
                continue;
            }
        }
        let _ = tx.send(StreamEvent::OutputLine { stream, line });
    }

    let stdout_result = stdout_reader
        .join()
        .map_err(|_| "Workflow stdout reader stopped unexpectedly.".to_string())?;
    let stderr_result = stderr_reader
        .join()
        .map_err(|_| "Workflow stderr reader stopped unexpectedly.".to_string())?;
    stdout_result?;
    stderr_result?;

    let status = child
        .wait()
        .map_err(|error| format!("Could not wait for workflow process: {error}"))?;
    if let Some((index, started)) = active_node {
        if let Some((id, _)) = node_labels.get(index) {
            let message = if status.success() {
                "Workflow exited before the block reported completion.".to_string()
            } else {
                format!("Workflow process exited with status {status}.")
            };
            let _ = tx.send(StreamEvent::NodeFailed {
                id: id.clone(),
                elapsed_ms: started.elapsed().as_millis(),
                message: message.clone(),
            });
        }
    }
    if !status.success() {
        return Err(format!("Workflow process failed with status {status}."));
    }
    if active_node.is_some() {
        return Err("Workflow exited before the active block completed.".into());
    }

    Ok(RunResult {
        message: "Workflow completed.".into(),
        workspace: prepared.workspace.display().to_string(),
    })
}

#[derive(Clone, Copy)]
enum MarkerKind {
    Start,
    Finish,
}

fn parse_marker(line: &str, prefix: &str) -> Option<(MarkerKind, usize)> {
    let marker = line.strip_prefix(prefix)?;
    let (kind, index) = marker.split_once(':')?;
    let kind = match kind {
        "START" => MarkerKind::Start,
        "FINISH" => MarkerKind::Finish,
        _ => return None,
    };
    Some((kind, index.parse().ok()?))
}

fn spawn_output_reader<R>(
    reader: R,
    stream: &'static str,
    tx: SyncSender<(&'static str, String)>,
) -> thread::JoinHandle<Result<(), String>>
where
    R: std::io::Read + Send + 'static,
{
    thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            let line =
                line.map_err(|error| format!("Could not read workflow {stream}: {error}"))?;
            tx.send((stream, line))
                .map_err(|_| format!("Workflow {stream} receiver disconnected."))?;
        }
        Ok(())
    })
}

fn topological_order<'a>(
    nodes: &'a [WorkflowNode],
    edges: &[WorkflowEdge],
) -> Result<Vec<&'a WorkflowNode>, String> {
    let mut by_id = HashMap::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        if by_id.insert(node.id.as_str(), index).is_some() {
            return Err(format!("Duplicate block id: {}", node.id));
        }
    }

    let mut outgoing = vec![Vec::new(); nodes.len()];
    let mut indegree = vec![0usize; nodes.len()];
    for edge in edges {
        let source = *by_id
            .get(edge.source.as_str())
            .ok_or_else(|| format!("Connection references missing block {}.", edge.source))?;
        let target = *by_id
            .get(edge.target.as_str())
            .ok_or_else(|| format!("Connection references missing block {}.", edge.target))?;
        outgoing[source].push(target);
        indegree[target] += 1;
    }

    let mut ready: VecDeque<usize> = indegree
        .iter()
        .enumerate()
        .filter_map(|(index, degree)| (*degree == 0).then_some(index))
        .collect();
    let mut ordered = Vec::with_capacity(nodes.len());
    while let Some(index) = ready.pop_front() {
        ordered.push(&nodes[index]);
        for &target in &outgoing[index] {
            indegree[target] -= 1;
            if indegree[target] == 0 {
                ready.push_back(target);
            }
        }
    }
    if ordered.len() != nodes.len() {
        return Err(
            "Workflow connections contain a cycle. Remove a connection and try again.".into(),
        );
    }
    Ok(ordered)
}

fn generate_source(language: Language, nodes: &[&WorkflowNode]) -> Result<String, String> {
    generate_source_inner(language, nodes, None)
}

fn generate_source_with_markers(
    language: Language,
    nodes: &[&WorkflowNode],
    marker_prefix: &str,
) -> Result<String, String> {
    generate_source_inner(language, nodes, Some(marker_prefix))
}

fn generate_source_inner(
    language: Language,
    nodes: &[&WorkflowNode],
    marker_prefix: Option<&str>,
) -> Result<String, String> {
    let mut body = String::new();
    let mut variables = std::collections::HashSet::new();
    for (index, node) in nodes.iter().enumerate() {
        let fields = [
            node.data.code.as_str(),
            node.data.variable_name.as_str(),
            node.data.value.as_str(),
            node.data.condition_value.as_str(),
            node.data.then_code.as_str(),
            node.data.else_code.as_str(),
            node.data.body_code.as_str(),
            node.data.path.as_str(),
            node.data.content.as_str(),
            node.data.title.as_str(),
            node.data.message.as_str(),
            node.data.executable.as_str(),
            node.data.note.as_str(),
        ];
        if fields.iter().any(|field| field.contains('\0'))
            || node.data.args.iter().any(|arg| arg.contains('\0'))
        {
            return Err(format!("Block {} contains a NUL character.", node.id));
        }
        if let Some(prefix) = marker_prefix {
            append_execution_marker(&mut body, language, prefix, index, MarkerKind::Start);
        }
        match node.kind.as_str() {
            "codeNode" => {
                if !node.data.code.trim().is_empty() {
                    body.push_str(&node.data.code);
                    body.push('\n');
                }
            }
            "delayNode" => {
                if !node.data.seconds.is_finite() || !(0.0..=86_400.0).contains(&node.data.seconds)
                {
                    return Err(format!(
                        "Delay block {} must be between 0 and 86400 seconds.",
                        node.id
                    ));
                }
                let seconds = node.data.seconds;
                match language {
                    Language::Rust => body.push_str(&format!(
                        "std::thread::sleep(std::time::Duration::from_secs_f64({seconds:?}));\n"
                    )),
                    Language::C => {
                        body.push_str(&format!("usleep((useconds_t)({seconds} * 1000000));\n"))
                    }
                    Language::Python => body.push_str(&format!("time.sleep({seconds})\n")),
                }
            }
            "variableNode" => {
                let name = validate_identifier(&node.data.variable_name, &node.id)?;
                let literal = string_literal(language, &node.data.value);
                let first_definition = variables.insert(name.to_string());
                match language {
                    Language::Rust => {
                        if first_definition {
                            body.push_str(&format!("let mut {name} = {literal}.to_string();\n"));
                        } else {
                            body.push_str(&format!("{name} = {literal}.to_string();\n"));
                        }
                    }
                    Language::C => {
                        if first_definition {
                            body.push_str(&format!("char *{name} = strdup({literal});\n"));
                        } else {
                            body.push_str(&format!("free({name}); {name} = strdup({literal});\n"));
                        }
                    }
                    Language::Python => body.push_str(&format!("{name} = {literal}\n")),
                }
            }
            "ifNode" => {
                let name = validate_identifier(&node.data.variable_name, &node.id)?;
                if !variables.contains(name) {
                    return Err(format!(
                        "If block {} references undefined variable '{name}'.",
                        node.id
                    ));
                }
                let value = string_literal(language, &node.data.condition_value);
                let condition = match (language, node.data.operator.as_str()) {
                    (_, "truthy") => match language {
                        Language::Rust => format!("!{name}.is_empty()"),
                        Language::C => format!("{name}[0] != '\\0'"),
                        Language::Python => name.to_string(),
                    },
                    (Language::Rust, "equals") => format!("{name} == {value}"),
                    (Language::Rust, "notEquals") => format!("{name} != {value}"),
                    (Language::Rust, "contains") => format!("{name}.contains({value})"),
                    (Language::C, "equals") => format!("strcmp({name}, {value}) == 0"),
                    (Language::C, "notEquals") => format!("strcmp({name}, {value}) != 0"),
                    (Language::C, "contains") => format!("strstr({name}, {value}) != NULL"),
                    (Language::Python, "equals") => format!("{name} == {value}"),
                    (Language::Python, "notEquals") => format!("{name} != {value}"),
                    (Language::Python, "contains") => format!("{value} in {name}"),
                    _ => return Err(format!("If block {} has an unsupported operator.", node.id)),
                };
                match language {
                    Language::Rust | Language::C => {
                        body.push_str(&format!("if ({condition}) {{\n"));
                        append_indented(&mut body, &node.data.then_code, 4, language);
                        if !node.data.else_code.trim().is_empty() {
                            body.push_str("} else {\n");
                            append_indented(&mut body, &node.data.else_code, 4, language);
                        }
                        body.push_str("}\n");
                    }
                    Language::Python => {
                        body.push_str(&format!("if {condition}:\n"));
                        append_indented(&mut body, &node.data.then_code, 4, language);
                        if !node.data.else_code.trim().is_empty() {
                            body.push_str("else:\n");
                            append_indented(&mut body, &node.data.else_code, 4, language);
                        }
                    }
                }
            }
            "loopNode" => {
                let name = validate_identifier(&node.data.variable_name, &node.id)?;
                if node
                    .data
                    .end
                    .checked_sub(node.data.start)
                    .is_none_or(|length| length > 1_000_000 || length < 0)
                {
                    return Err(format!(
                        "Loop block {} must have a range no larger than one million.",
                        node.id
                    ));
                }
                match language {
                    Language::Rust => body.push_str(&format!(
                        "for {name} in {}..{} {{\n",
                        node.data.start, node.data.end
                    )),
                    Language::C => body.push_str(&format!(
                        "for (long {name} = {}; {name} < {}; ++{name}) {{\n",
                        node.data.start, node.data.end
                    )),
                    Language::Python => body.push_str(&format!(
                        "for {name} in range({}, {}):\n",
                        node.data.start, node.data.end
                    )),
                }
                append_indented(&mut body, &node.data.body_code, 4, language);
                if matches!(language, Language::Rust | Language::C) {
                    body.push_str("}\n");
                }
            }
            "readFileNode" => {
                let name = validate_identifier(&node.data.variable_name, &node.id)?;
                validate_path(&node.data.path, &node.id)?;
                let path = string_literal(language, &node.data.path);
                let first_definition = variables.insert(name.to_string());
                match language {
                    Language::Rust => {
                        if first_definition {
                            body.push_str(&format!("let mut {name} = std::fs::read_to_string({path}).expect(\"read file\");\n"));
                        } else {
                            body.push_str(&format!(
                                "{name} = std::fs::read_to_string({path}).expect(\"read file\");\n"
                            ));
                        }
                    }
                    Language::C => {
                        if first_definition {
                            body.push_str(&format!("char *{name} = read_file({path});\n"));
                        } else {
                            body.push_str(&format!("free({name}); {name} = read_file({path});\n"));
                        }
                    }
                    Language::Python => body.push_str(&format!(
                        "{name} = open({path}, encoding=\"utf-8\").read()\n"
                    )),
                }
            }
            "writeFileNode" => {
                validate_path(&node.data.path, &node.id)?;
                let path = string_literal(language, &node.data.path);
                let content = string_literal(language, &node.data.content);
                match language {
                    Language::Rust if node.data.append => body.push_str(&format!(
                        "{{ use std::io::Write as _; let mut f = std::fs::OpenOptions::new().create(true).append(true).open({path}).expect(\"open file\"); f.write_all({content}.as_bytes()).expect(\"append file\"); }}\n"
                    )),
                    Language::Rust => body.push_str(&format!("std::fs::write({path}, {content}).expect(\"write file\");\n")),
                    Language::C => body.push_str(&format!(
                        "write_file({path}, {content}, {});\n",
                        if node.data.append { "1" } else { "0" }
                    )),
                    Language::Python => body.push_str(&format!(
                        "with open({path}, \"{}\", encoding=\"utf-8\") as f: f.write({content})\n",
                        if node.data.append { "a" } else { "w" }
                    )),
                }
            }
            "notifyNode" => {
                if node.data.title.is_empty() {
                    return Err(format!("Notification block {} needs a title.", node.id));
                }
                body.push_str(&process_source(
                    language,
                    "notify-send",
                    &[node.data.title.clone(), node.data.message.clone()],
                ));
            }
            "processNode" => {
                if node.data.executable.is_empty() || node.data.executable.contains('\0') {
                    return Err(format!(
                        "Process block {} needs a valid executable.",
                        node.id
                    ));
                }
                body.push_str(&process_source(
                    language,
                    &node.data.executable,
                    &node.data.args,
                ));
            }
            "noteNode" => match language {
                Language::Rust => body.push_str(&format!(
                    "let _ = {}.to_string();\n",
                    string_literal(language, &node.data.note)
                )),
                Language::C => body.push_str("(void)0;\n"),
                Language::Python => body.push_str("pass\n"),
            },
            kind => {
                return Err(format!(
                    "Block type '{kind}' is not supported by this MVP yet."
                ))
            }
        }
        if let Some(prefix) = marker_prefix {
            append_execution_marker(&mut body, language, prefix, index, MarkerKind::Finish);
        }
    }
    if body.trim().is_empty() {
        return Err("Add code or a delay block before running the workflow.".into());
    }

    Ok(match language {
        Language::Rust => format!("fn main() {{\n{body}\n}}\n"),
        Language::C => format!(
            "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n#include <unistd.h>\n#include <sys/wait.h>\n\n{C_HELPERS}\nint main(void) {{\n{body}\n    return 0;\n}}\n"
        ),
        Language::Python => format!("import time\nimport subprocess\n\n{body}"),
    })
}

fn append_execution_marker(
    body: &mut String,
    language: Language,
    prefix: &str,
    index: usize,
    kind: MarkerKind,
) {
    let name = match kind {
        MarkerKind::Start => "START",
        MarkerKind::Finish => "FINISH",
    };
    let marker = format!("{prefix}{name}:{index}");
    match language {
        Language::Rust => {
            body.push_str("{ use std::io::Write as _; println!(");
            body.push_str(&format!("{marker:?}"));
            body.push_str("); std::io::stdout().flush().expect(\"flush workflow marker\"); }\n");
        }
        Language::C => {
            body.push_str("printf(\"%s\\n\", ");
            body.push_str(&string_literal(language, &marker));
            body.push_str("); fflush(stdout);\n");
        }
        Language::Python => {
            body.push_str("print(");
            body.push_str(&string_literal(language, &marker));
            body.push_str(", flush=True)\n");
        }
    }
}

const C_HELPERS: &str = r#"static int run_command(char **argv) {
    pid_t pid = fork();
    if (pid < 0) { perror("fork"); exit(1); }
    if (pid == 0) { execvp(argv[0], argv); perror("execvp"); _exit(127); }
    int status;
    if (waitpid(pid, &status, 0) < 0) { perror("waitpid"); exit(1); }
    return WIFEXITED(status) ? WEXITSTATUS(status) : 128;
}
static char *read_file(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) { perror("fopen"); exit(1); }
    if (fseek(f, 0, SEEK_END) != 0) { perror("fseek"); exit(1); }
    long size = ftell(f);
    if (size < 0 || fseek(f, 0, SEEK_SET) != 0) { perror("ftell"); exit(1); }
    char *data = malloc((size_t)size + 1);
    if (!data) { perror("malloc"); exit(1); }
    size_t read_count = fread(data, 1, (size_t)size, f);
    if (read_count != (size_t)size || ferror(f)) { perror("fread"); exit(1); }
    data[read_count] = '\0';
    fclose(f);
    return data;
}
static void write_file(const char *path, const char *content, int append) {
    FILE *f = fopen(path, append ? "ab" : "wb");
    if (!f) { perror("fopen"); exit(1); }
    size_t len = strlen(content);
    if (fwrite(content, 1, len, f) != len || fclose(f) != 0) { perror("fwrite"); exit(1); }
}"#;

fn validate_identifier<'a>(name: &'a str, node_id: &str) -> Result<&'a str, String> {
    let mut chars = name.chars();
    if !chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        || !chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
    {
        return Err(format!(
            "Block {node_id} needs a variable name starting with a letter or underscore."
        ));
    }
    const RESERVED: &[&str] = &[
        "and", "as", "assert", "async", "await", "auto", "bool", "break", "case", "char", "class",
        "const", "continue", "def", "del", "do", "double", "dyn", "else", "enum", "except",
        "extern", "false", "finally", "float", "fn", "for", "from", "global", "if", "impl",
        "import", "in", "int", "is", "lambda", "let", "long", "loop", "match", "mod", "move",
        "mut", "None", "nonlocal", "not", "or", "pass", "pub", "raise", "ref", "register",
        "restrict", "return", "self", "Self", "short", "signed", "sizeof", "static", "struct",
        "super", "switch", "trait", "true", "try", "type", "typedef", "union", "unsigned",
        "unsafe", "use", "void", "volatile", "where", "while", "with", "yield",
    ];
    if RESERVED.contains(&name) {
        return Err(format!(
            "Block {node_id} uses reserved word '{name}' as a variable name."
        ));
    }
    Ok(name)
}

fn validate_path(path: &str, node_id: &str) -> Result<(), String> {
    if path.trim().is_empty() || path.contains('\0') {
        return Err(format!("File block {node_id} needs a valid path."));
    }
    Ok(())
}

fn string_literal(language: Language, value: &str) -> String {
    match language {
        Language::Rust => format!("{value:?}"),
        Language::C => {
            let mut quoted = String::from("\"");
            for byte in value.bytes() {
                match byte {
                    b'"' => quoted.push_str("\\\""),
                    b'\\' => quoted.push_str("\\\\"),
                    b'\n' => quoted.push_str("\\n"),
                    b'\r' => quoted.push_str("\\r"),
                    b'\t' => quoted.push_str("\\t"),
                    0x20..=0x7e => quoted.push(byte as char),
                    _ => quoted.push_str(&format!("\\{byte:03o}")),
                }
            }
            quoted.push('"');
            quoted
        }
        Language::Python => {
            let mut quoted = String::from("\"");
            for ch in value.chars() {
                match ch {
                    '"' => quoted.push_str("\\\""),
                    '\\' => quoted.push_str("\\\\"),
                    '\n' => quoted.push_str("\\n"),
                    '\r' => quoted.push_str("\\r"),
                    '\t' => quoted.push_str("\\t"),
                    ch if ch.is_control() => quoted.push_str(&format!("\\u{:04x}", ch as u32)),
                    ch => quoted.push(ch),
                }
            }
            quoted.push('"');
            quoted
        }
    }
}

fn append_indented(target: &mut String, code: &str, spaces: usize, language: Language) {
    if code.trim().is_empty() {
        if matches!(language, Language::Python) {
            target.push_str(&" ".repeat(spaces));
            target.push_str("pass\n");
        }
        return;
    }
    for line in code.lines() {
        target.push_str(&" ".repeat(spaces));
        target.push_str(line);
        target.push('\n');
    }
}

pub(crate) fn process_source(language: Language, executable: &str, args: &[String]) -> String {
    let values = std::iter::once(executable).chain(args.iter().map(String::as_str));
    match language {
        Language::Rust => {
            let args = args
                .iter()
                .map(|arg| format!("{arg:?}"))
                .collect::<Vec<_>>()
                .join(", ");
            let args = if args.is_empty() {
                "&[] as &[&str]".to_string()
            } else {
                format!("[{args}]")
            };
            format!("{{ let status = std::process::Command::new({executable:?}).args({args}).status().expect(\"start process\"); if !status.success() {{ std::process::exit(status.code().unwrap_or(1)); }} }}\n")
        }
        Language::C => {
            let argv = values
                .map(|arg| string_literal(Language::C, arg))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{ char *argv[] = {{{argv}, NULL}}; int status = run_command(argv); if (status != 0) return status; }}\n")
        }
        Language::Python => {
            let argv = values
                .map(|arg| string_literal(Language::Python, arg))
                .collect::<Vec<_>>()
                .join(", ");
            format!("subprocess.run([{argv}], check=True)\n")
        }
    }
}

struct Terminal {
    name: &'static str,
    path: PathBuf,
}

fn find_terminal() -> Option<Terminal> {
    [
        ("alacritty", "alacritty"),
        ("kitty", "kitty"),
        ("gnome-terminal", "gnome-terminal"),
        ("xterm", "xterm"),
    ]
    .into_iter()
    .find_map(|(name, executable)| find_in_path(executable).map(|path| Terminal { name, path }))
}

fn find_in_path(executable: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|directory| directory.join(executable))
        .find(|path| path.is_file())
}

fn launch_terminal(
    terminal: &Terminal,
    workspace: &Path,
    executable: &Path,
    is_python: bool,
) -> Result<(), String> {
    let command = if is_python {
        let python =
            find_in_path("python3").ok_or_else(|| "Could not find python3 on PATH.".to_string())?;
        format!(
            "{} {}",
            shell_quote(&python.display().to_string()),
            shell_quote(&executable.display().to_string())
        )
    } else {
        "./workflow-bin".to_string()
    };
    let script = format!(
        "cd {} && {command}; status=$?; printf '\\nWorkflow exited with code %s. Press Enter to close.' \"$status\"; read -r _",
        shell_quote(&workspace.display().to_string())
    );
    let mut process = Command::new(&terminal.path);
    match terminal.name {
        "alacritty" | "kitty" => {
            process.args(["-e", "sh", "-lc", &script]);
        }
        "gnome-terminal" => {
            process.args(["--", "sh", "-lc", &script]);
        }
        "xterm" => {
            process.args(["-e", "sh", "-lc", &script]);
        }
        _ => return Err("Unsupported terminal configuration.".into()),
    }
    process
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Failed to launch {}: {error}", terminal.name))
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn create_workspace() -> Result<PathBuf, String> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock error: {error}"))?
        .as_nanos();
    let path = env::temp_dir().join(format!(
        "nexusflow-{}-{timestamp}-{}",
        std::process::id(),
        RUN_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).map_err(|error| format!("Could not create workspace: {error}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("Could not secure workspace permissions: {error}"))?;
    }
    Ok(path)
}

fn write_restricted(path: &Path, contents: &[u8]) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not create workflow source file: {error}"))?;
    file.write_all(contents)
        .map_err(|error| format!("Could not write workflow source file: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, kind: &str, code: &str, seconds: f64) -> WorkflowNode {
        WorkflowNode {
            id: id.into(),
            kind: kind.into(),
            data: NodeData {
                label: kind.into(),
                code: code.into(),
                seconds,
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
            },
        }
    }

    #[test]
    fn orders_blocks_by_connections() {
        let nodes = [
            node("last", "codeNode", "println!(\"last\");", 0.0),
            node("first", "codeNode", "println!(\"first\");", 0.0),
        ];
        let edges = [WorkflowEdge {
            source: "first".into(),
            target: "last".into(),
        }];

        let ordered = topological_order(&nodes, &edges).unwrap();
        assert_eq!(
            ordered
                .iter()
                .map(|block| block.id.as_str())
                .collect::<Vec<_>>(),
            ["first", "last"]
        );
    }

    #[test]
    fn rejects_cycles() {
        let nodes = [
            node("a", "codeNode", "a();", 0.0),
            node("b", "codeNode", "b();", 0.0),
        ];
        let edges = [
            WorkflowEdge {
                source: "a".into(),
                target: "b".into(),
            },
            WorkflowEdge {
                source: "b".into(),
                target: "a".into(),
            },
        ];

        assert!(topological_order(&nodes, &edges).is_err());
    }

    #[test]
    fn generates_language_specific_workflow_source() {
        let code = node("code", "codeNode", "println!(\"hello\");", 0.0);
        let delay = node("wait", "delayNode", "", 0.5);
        let nodes = [&code, &delay];

        let rust = generate_source(Language::Rust, &nodes).unwrap();
        assert!(rust.contains("fn main()"));
        assert!(rust.contains("Duration::from_secs_f64(0.5)"));

        let python = generate_source(Language::Python, &nodes).unwrap();
        assert!(python.contains("import time"));
        assert!(python.contains("time.sleep(0.5)"));
    }

    #[test]
    fn generates_valid_rust_float_literal_for_whole_second_delay() {
        let delay = node("wait", "delayNode", "", 1.0);
        let rust = generate_source(Language::Rust, &[&delay]).unwrap();

        assert!(rust.contains("Duration::from_secs_f64(1.0)"));
    }

    #[test]
    fn rejects_invalid_delay_values() {
        let delay = node("wait", "delayNode", "", f64::NAN);
        assert!(generate_source(Language::Python, &[&delay]).is_err());
    }

    #[test]
    fn generates_variables_branches_loops_and_file_actions() {
        let mut variable = node("value", "variableNode", "", 0.0);
        variable.data.variable_name = "greeting".into();
        variable.data.value = "hello".into();

        let mut branch = node("branch", "ifNode", "", 0.0);
        branch.data.variable_name = "greeting".into();
        branch.data.condition_value = "hello".into();
        branch.data.then_code = "print(greeting)".into();
        branch.data.else_code = "print('other')".into();

        let mut loop_block = node("loop", "loopNode", "", 0.0);
        loop_block.data.variable_name = "index".into();
        loop_block.data.start = 1;
        loop_block.data.end = 4;
        loop_block.data.body_code = "print(index)".into();

        let mut write = node("write", "writeFileNode", "", 0.0);
        write.data.path = "/tmp/nexusflow-test.txt".into();
        write.data.content = "quoted \"text\"".into();
        write.data.append = true;

        let nodes = [&variable, &branch, &loop_block, &write];
        let python = generate_source(Language::Python, &nodes).unwrap();
        assert!(python.contains("greeting = \"hello\""));
        assert!(python.contains("if greeting == \"hello\":"));
        assert!(python.contains("for index in range(1, 4):"));
        assert!(python.contains("open(\"/tmp/nexusflow-test.txt\", \"a\""));
        assert!(python.contains("quoted \\\"text\\\""));

        let rust = generate_source(Language::Rust, &nodes).unwrap();
        assert!(rust.contains("let mut greeting = \"hello\".to_string()"));
        assert!(rust.contains("for index in 1..4"));

        let c = generate_source(Language::C, &nodes).unwrap();
        assert!(c.contains("strcmp(greeting, \"hello\") == 0"));
        assert!(c.contains("for (long index = 1; index < 4; ++index)"));
        assert!(c.contains("write_file(\"/tmp/nexusflow-test.txt\""));
    }

    #[test]
    fn process_arguments_are_generated_without_a_shell() {
        let mut process = node("proc", "processNode", "", 0.0);
        process.data.executable = "printf".into();
        process.data.args = vec!["%s".into(), "argument with spaces".into()];
        let source = generate_source(Language::Python, &[&process]).unwrap();
        assert!(source.contains(
            "subprocess.run([\"printf\", \"%s\", \"argument with spaces\"], check=True)"
        ));
        assert!(!source.contains("shell=True"));

        let rust = generate_source(Language::Rust, &[&process]).unwrap();
        assert!(rust.contains("Command::new(\"printf\").args([\"%s\", \"argument with spaces\"])"));
    }

    #[test]
    fn live_execution_streams_output_and_node_lifecycle() {
        let code = node(
            "code",
            "codeNode",
            "println!(\"live-stdout\"); eprintln!(\"live-stderr\");",
            0.0,
        );
        let delay = node("delay", "delayNode", "", 0.0);
        let request = WorkflowRequest {
            language: Language::Rust,
            nodes: vec![code, delay],
            edges: vec![WorkflowEdge {
                source: "code".into(),
                target: "delay".into(),
            }],
        };
        let (tx, rx) = mpsc::channel();
        let result = run_workflow_live(request, &tx).unwrap();
        drop(tx);

        let events: Vec<_> = rx.into_iter().collect();
        assert!(events.iter().any(|event| matches!(
            event,
            StreamEvent::OutputLine {
                stream: "stdout",
                line
            } if line == "live-stdout"
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            StreamEvent::OutputLine {
                stream: "stderr",
                line
            } if line == "live-stderr"
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            StreamEvent::NodeStarted { id, .. } if id == "code"
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            StreamEvent::NodeFinished { id, .. } if id == "delay"
        )));
        assert!(matches!(events.last(), Some(StreamEvent::WorkflowFinished)));
        fs::remove_dir_all(result.workspace).unwrap();
    }

    #[test]
    fn live_execution_supports_c_and_python_runners() {
        for (language, compiler, code) in [
            (Language::C, "gcc", "puts(\"live-c-output\");"),
            (Language::Python, "python3", "print(\"live-python-output\")"),
        ] {
            if find_in_path(compiler).is_none() {
                continue;
            }
            let request = WorkflowRequest {
                language,
                nodes: vec![node("code", "codeNode", code, 0.0)],
                edges: Vec::new(),
            };
            let (tx, rx) = mpsc::channel();
            let result = run_workflow_live(request, &tx).unwrap();
            drop(tx);
            let events: Vec<_> = rx.into_iter().collect();
            let expected = match language {
                Language::C => "live-c-output",
                Language::Python => "live-python-output",
                Language::Rust => unreachable!(),
            };
            assert!(events.iter().any(|event| matches!(
                event,
                StreamEvent::OutputLine {
                    stream: "stdout",
                    line
                } if line == expected
            )));
            assert!(events.iter().any(|event| matches!(
                event,
                StreamEvent::NodeFinished { id, .. } if id == "code"
            )));
            fs::remove_dir_all(result.workspace).unwrap();
        }
    }

    #[test]
    fn rejects_invalid_variable_references_and_paths() {
        let mut branch = node("branch", "ifNode", "", 0.0);
        branch.data.variable_name = "missing".into();
        assert!(generate_source(Language::Python, &[&branch]).is_err());

        let mut file = node("file", "writeFileNode", "", 0.0);
        file.data.path = String::new();
        assert!(generate_source(Language::Python, &[&file]).is_err());

        let mut invalid_name = node("value", "variableNode", "", 0.0);
        invalid_name.data.variable_name = "fn".into();
        assert!(generate_source(Language::Rust, &[&invalid_name]).is_err());
    }

    #[test]
    fn generated_actions_compile_for_available_toolchains() {
        let mut variable = node("value", "variableNode", "", 0.0);
        variable.data.variable_name = "greeting".into();
        variable.data.value = "hello".into();

        let mut branch = node("branch", "ifNode", "", 0.0);
        branch.data.variable_name = "greeting".into();
        branch.data.condition_value = "hello".into();
        branch.data.else_code = String::new();
        let mut loop_block = node("loop", "loopNode", "", 0.0);
        loop_block.data.variable_name = "index".into();
        loop_block.data.end = 2;

        let mut file = node("write", "writeFileNode", "", 0.0);
        file.data.content = "hello".into();

        let mut read = node("read", "readFileNode", "", 0.0);
        read.data.variable_name = "read_text".into();
        let mut process = node("process", "processNode", "", 0.0);
        process.data.executable = "true".into();

        for (language, compiler, source_name, output_name) in [
            (Language::Rust, "rustc", "main.rs", "workflow-bin"),
            (Language::C, "gcc", "main.c", "workflow-bin"),
            (Language::Python, "python3", "main.py", "main.py"),
        ] {
            let Some(compiler) = find_in_path(compiler) else {
                continue;
            };
            let workspace = create_workspace().unwrap();
            let written_path = workspace.join("output.txt").display().to_string();
            file.data.path = written_path.clone();
            read.data.path = written_path;
            match language {
                Language::Rust => {
                    branch.data.then_code = "println!(\"condition\");".into();
                    loop_block.data.body_code = "println!(\"{index}\");".into();
                }
                Language::C => {
                    branch.data.then_code = "puts(\"condition\");".into();
                    loop_block.data.body_code = "printf(\"%ld\\\\n\", index);".into();
                }
                Language::Python => {
                    branch.data.then_code = "print(\"condition\")".into();
                    loop_block.data.body_code = "print(index)".into();
                }
            }
            let nodes = [&variable, &branch, &loop_block, &file, &read, &process];
            let source = generate_source(language, &nodes).unwrap();
            fs::write(workspace.join(source_name), source).unwrap();
            let mut command = Command::new(&compiler);
            match language {
                Language::Rust | Language::C => {
                    command.args([source_name, "-o", output_name]);
                }
                Language::Python => {
                    command.args(["-m", "py_compile", source_name]);
                }
            }
            let output = command.current_dir(&workspace).output().unwrap();
            assert!(
                output.status.success(),
                "{} source did not compile:\n{}",
                source_name,
                String::from_utf8_lossy(&output.stderr)
            );

            let output = match language {
                Language::Rust | Language::C => Command::new(workspace.join(output_name))
                    .current_dir(&workspace)
                    .output()
                    .unwrap(),
                Language::Python => Command::new(&compiler)
                    .args([source_name])
                    .current_dir(&workspace)
                    .output()
                    .unwrap(),
            };
            assert!(
                output.status.success(),
                "{} workflow did not run:\n{}",
                source_name,
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(fs::read_to_string(&file.data.path).unwrap(), "hello");
            let _ = fs::remove_dir_all(&workspace);
        }
    }
}
