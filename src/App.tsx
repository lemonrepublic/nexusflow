import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  addEdge,
  Background,
  BackgroundVariant,
  Controls,
  Handle,
  MiniMap,
  Position,
  ReactFlow,
  useEdgesState,
  useNodesState,
  type Connection,
  type NodeProps,
} from "@xyflow/react";
import {
  Braces,
  ChevronDown,
  Clock3,
  Code2,
  FileArchive,
  FileInput,
  FileOutput,
  FileCode2,
  GitBranch,
  Globe2,
  Hash,
  HardDrive,
  IterationCw,
  MonitorCog,
  MessageSquareText,
  PackageOpen,
  Play,
  Plus,
  Radio,
  Search,
  Server,
  Trash2,
  Terminal,
  X,
  Zap,
} from "lucide-react";
import type { BlockData, Language, RunResult, WorkflowEdge, WorkflowNode } from "./types";

const starterCode: Record<Language, string> = {
  rust: 'println!("Hello from NexusFlow!");',
  c: 'printf("Hello from NexusFlow!\\n");',
  python: 'print("Hello from NexusFlow!")',
};

function isLanguage(value: string): value is Language {
  return value === "rust" || value === "c" || value === "python";
}

const initialNodes: WorkflowNode[] = [
  {
    id: "code-1",
    type: "codeNode",
    position: { x: 180, y: 120 },
    data: {
      label: "Code block",
      code: starterCode.python,
    },
  },
];

function CodeNode({ id, data, selected }: NodeProps<WorkflowNode>) {
  return (
    <div className={`workflow-node code-node${selected ? " selected" : ""}`}>
      <Handle type="target" position={Position.Left} />
      <div className="node-topline">
        <span className="node-icon violet"><Braces size={15} /></span>
        <span className="node-kind">CODE BLOCK</span>
        <button className="node-delete nodrag" aria-label="Delete code block" title="Delete block" onClick={() => data.onDelete?.(id)}><Trash2 size={13} /></button>
      </div>
      <div className="node-title">{data.label}</div>
      <pre className="node-preview">{(data.code || "Click edit to add code").split("\n")[0]}</pre>
      <button className="node-edit nodrag" onClick={() => data.onEdit?.(id)}>Edit code <Code2 size={12} /></button>
      <Handle type="source" position={Position.Right} />
    </div>
  );
}

function DelayNode({ id, data, selected }: NodeProps<WorkflowNode>) {
  return (
    <div className={`workflow-node delay-node${selected ? " selected" : ""}`}>
      <Handle type="target" position={Position.Left} />
      <div className="node-topline">
        <span className="node-icon amber"><Clock3 size={15} /></span>
        <span className="node-kind">CONTROL FLOW</span>
        <button className="node-delete nodrag" aria-label="Delete delay block" title="Delete block" onClick={() => data.onDelete?.(id)}><Trash2 size={13} /></button>
      </div>
      <div className="node-title">{data.label}</div>
      <label className="delay-value">
        Wait
        <input
          className="nodrag"
          type="number"
          min="0"
          max="86400"
          step="0.1"
          value={data.seconds ?? 1}
          aria-label="Delay duration in seconds"
          onChange={(event) => data.onSecondsChange?.(id, Number(event.target.value))}
        />
        seconds
      </label>
      <Handle type="source" position={Position.Right} />
    </div>
  );
}

function ActionNode({
  id,
  data,
  selected,
  type,
}: NodeProps<WorkflowNode> & { type: string }) {
  const textField = (
    key: "variableName" | "value" | "conditionValue" | "path" | "content" | "title" | "message" | "executable" | "args",
    label: string,
    value: string | undefined,
    multiline = false,
  ) => {
    const control = multiline
      ? <textarea className="nodrag" value={value ?? ""} onChange={(event) => data.onPatch?.(id, { [key]: event.target.value })} />
      : <input className="nodrag" value={value ?? ""} onChange={(event) => data.onPatch?.(id, { [key]: event.target.value })} />;
    return (
      <label className="block-field">
        <span>{label}</span>
        {control}
      </label>
    );
  };
  const numberField = (key: "start" | "end", label: string, value: number) => (
    <label className="block-field">
      <span>{label}</span>
      <input className="nodrag" type="number" value={value} onChange={(event) => {
        const next = Number(event.target.value);
        data.onPatch?.(id, key === "start" ? { start: next } : { end: next });
      }} />
    </label>
  );
  const codeButton = (fieldName: "thenCode" | "elseCode" | "bodyCode", label: string) => (
    <button className="node-edit nodrag" onClick={() => data.onEdit?.(`${id}:${fieldName}`)}>{label} <Code2 size={12} /></button>
  );
  const title = data.label;
  const icon = type === "variableNode" ? <Hash size={15} /> :
    type === "ifNode" ? <GitBranch size={15} /> :
    type === "loopNode" ? <IterationCw size={15} /> :
    type === "readFileNode" ? <FileInput size={15} /> :
    type === "writeFileNode" ? <FileOutput size={15} /> :
    type === "notifyNode" ? <MessageSquareText size={15} /> : <Terminal size={15} />;
  const color = ["readFileNode", "writeFileNode"].includes(type) ? "blue" :
    type === "processNode" ? "amber" : type === "notifyNode" ? "green" :
    ["ifNode", "loopNode"].includes(type) ? "violet" : "blue";

  return (
    <div className={`workflow-node action-node ${color}${selected ? " selected" : ""}`}>
      <Handle type="target" position={Position.Left} />
      <div className="node-topline">
        <span className={`node-icon ${color}`}>{icon}</span>
        <span className="node-kind">{title.toUpperCase()}</span>
        <button className="node-delete nodrag" aria-label={`Delete ${title} block`} title="Delete block" onClick={() => data.onDelete?.(id)}><Trash2 size={13} /></button>
      </div>
      {type === "variableNode" && <>{textField("variableName", "Name", data.variableName)}{textField("value", "Text value", data.value)}</>}
      {type === "ifNode" && <>
        {textField("variableName", "Variable", data.variableName)}
        <label className="block-field"><span>Condition</span><select className="nodrag" value={data.operator ?? "equals"} onChange={(event) => data.onPatch?.(id, { operator: event.target.value as BlockData["operator"] })}><option value="equals">equals</option><option value="notEquals">does not equal</option><option value="contains">contains</option><option value="truthy">is not empty</option></select></label>
        {data.operator !== "truthy" && textField("conditionValue", "Value", data.conditionValue)}
        <div className="node-buttons">{codeButton("thenCode", "Edit true branch")}{codeButton("elseCode", "Edit false branch")}</div>
      </>}
      {type === "loopNode" && <>
        <div className="field-pair">{textField("variableName", "Index", data.variableName)}{numberField("start", "From", data.start ?? 0)}{numberField("end", "To", data.end ?? 3)}</div>
        {codeButton("bodyCode", "Edit loop body")}
      </>}
      {type === "readFileNode" && <>{textField("path", "File path", data.path)}{textField("variableName", "Store as", data.variableName)}</>}
      {type === "writeFileNode" && <>{textField("path", "File path", data.path)}{textField("content", "Text to write", data.content, true)}<label className="append-field"><input className="nodrag" type="checkbox" checked={data.append ?? false} onChange={(event) => data.onPatch?.(id, { append: event.target.checked })} /> Append instead of overwrite</label></>}
      {type === "notifyNode" && <>{textField("title", "Title", data.title)}{textField("message", "Message", data.message)}</>}
      {type === "processNode" && <>{textField("executable", "Program", data.executable)}{textField("args", "Arguments (one per line)", data.args, true)}</>}
      <Handle type="source" position={Position.Right} />
    </div>
  );
}

function makeId(prefix: string) {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
}

export default function App() {
  const [language, setLanguage] = useState<Language>("python");
  const [nodes, setNodes, onNodesChange] = useNodesState<WorkflowNode>(initialNodes);
  const [edges, setEdges, onEdgesChange] = useEdgesState<WorkflowEdge>([]);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingField, setEditingField] = useState<"code" | "thenCode" | "elseCode" | "bodyCode">("code");
  const [codeDraft, setCodeDraft] = useState("");
  const [blockSearch, setBlockSearch] = useState("");
  const [running, setRunning] = useState(false);
  const [notice, setNotice] = useState<{ kind: "success" | "error"; text: string } | null>(null);

  const openEditor = useCallback((idAndField: string) => {
    const [id, field] = idAndField.includes(":") ? idAndField.split(":") : [idAndField, undefined];
    const node = nodes.find((item) => item.id === id);
    if (!node) return;
    const sourceField = field ?? "code";
    if (!["code", "thenCode", "elseCode", "bodyCode"].includes(sourceField)) return;
    setEditingField(sourceField as typeof editingField);
    setCodeDraft((node.data[sourceField as keyof BlockData] as string | undefined) ?? "");
    setEditingId(id);
  }, [nodes]);

  const updateDelay = useCallback((id: string, seconds: number) => {
    setNodes((current) => current.map((node) =>
      node.id === id ? { ...node, data: { ...node.data, seconds } } : node,
    ));
  }, [setNodes]);

  const patchNode = useCallback((id: string, patch: Partial<BlockData>) => {
    setNodes((current) => current.map((node) =>
      node.id === id ? { ...node, data: { ...node.data, ...patch } } : node,
    ));
  }, [setNodes]);

  const deleteNode = useCallback((id: string) => {
    setNodes((current) => current.filter((node) => node.id !== id));
    setEdges((current) => current.filter((edge) => edge.source !== id && edge.target !== id));
    setEditingId((current) => current === id ? null : current);
  }, [setEdges, setNodes]);

  const deleteSelected = useCallback(() => {
    const selectedNodeIds = new Set(nodes.filter((node) => node.selected).map((node) => node.id));
    const selectedEdgeIds = new Set(edges.filter((edge) => edge.selected).map((edge) => edge.id));
    if (selectedNodeIds.size === 0 && selectedEdgeIds.size === 0) return;
    setNodes((current) => current.filter((node) => !selectedNodeIds.has(node.id)));
    setEdges((current) => current.filter((edge) =>
      !selectedEdgeIds.has(edge.id) &&
      !selectedNodeIds.has(edge.source) &&
      !selectedNodeIds.has(edge.target),
    ));
    setEditingId((current) => current && selectedNodeIds.has(current) ? null : current);
  }, [edges, nodes, setEdges, setNodes]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (editingId || event.defaultPrevented || (event.key !== "Delete" && event.key !== "Backspace")) return;
      if (event.target instanceof HTMLElement && (
        event.target.isContentEditable ||
        event.target.matches("input, textarea, select, [role='textbox']")
      )) return;
      event.preventDefault();
      deleteSelected();
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [deleteSelected, editingId]);

  const changeLanguage = (next: Language) => {
    setLanguage(next);
    setNodes((current) => current.map((node) =>
      node.id === "code-1" && node.data.code === starterCode[language]
        ? { ...node, data: { ...node.data, code: starterCode[next] } }
        : node,
    ));
  };

  const nodeTypes = useMemo(() => ({
    codeNode: CodeNode,
    delayNode: DelayNode,
    variableNode: (props: NodeProps<WorkflowNode>) => <ActionNode {...props} type="variableNode" />,
    ifNode: (props: NodeProps<WorkflowNode>) => <ActionNode {...props} type="ifNode" />,
    loopNode: (props: NodeProps<WorkflowNode>) => <ActionNode {...props} type="loopNode" />,
    readFileNode: (props: NodeProps<WorkflowNode>) => <ActionNode {...props} type="readFileNode" />,
    writeFileNode: (props: NodeProps<WorkflowNode>) => <ActionNode {...props} type="writeFileNode" />,
    notifyNode: (props: NodeProps<WorkflowNode>) => <ActionNode {...props} type="notifyNode" />,
    processNode: (props: NodeProps<WorkflowNode>) => <ActionNode {...props} type="processNode" />,
  }), []);

  const addCode = () => {
    const id = makeId("code");
    setNodes((current) => [...current, {
      id,
      type: "codeNode",
      position: { x: 180 + (current.length % 3) * 70, y: 250 + current.length * 38 },
      data: { label: "Code block", code: "" },
    }]);
  };

  const addDelay = () => {
    const id = makeId("delay");
    setNodes((current) => [...current, {
      id,
      type: "delayNode",
      position: { x: 500, y: 200 + current.length * 45 },
      data: { label: "Wait", seconds: 1 },
    }]);
  };

  const addAction = (type: string, label: string, data: Partial<BlockData> = {}) => {
    const id = makeId(type);
    setNodes((current) => [...current, {
      id,
      type,
      position: { x: 460 + (current.length % 2) * 90, y: 120 + current.length * 52 },
      data: { label, ...data },
    }]);
  };

  const selectedCount = nodes.filter((node) => node.selected).length + edges.filter((edge) => edge.selected).length;
  const normalizedSearch = blockSearch.trim().toLowerCase();
  const isVisible = (name: string, description: string) =>
    !normalizedSearch || `${name} ${description}`.toLowerCase().includes(normalizedSearch);

  const connectNodes = useCallback((connection: Connection) => {
    setEdges((current) => addEdge({ ...connection, type: "smoothstep", animated: true }, current));
  }, [setEdges]);

  const saveCode = () => {
    if (!editingId) return;
    setNodes((current) => current.map((node) =>
      node.id === editingId ? { ...node, data: { ...node.data, [editingField]: codeDraft } } : node,
    ));
    setEditingId(null);
  };

  const runWorkflow = async () => {
    setRunning(true);
    setNotice(null);
    try {
      const payloadNodes = nodes.map(({ id, type, data }) => ({
        id,
        type: type ?? "codeNode",
        data: {
          ...data,
          code: data.code ?? "",
          seconds: data.seconds ?? 0,
          args: typeof data.args === "string" ? data.args.split("\n").filter((arg) => arg.length > 0) : [],
        },
      }));
      const result = await invoke<RunResult>("run_workflow", {
        request: { language, nodes: payloadNodes, edges },
      });
      setNotice({ kind: "success", text: result.message });
    } catch (error) {
      setNotice({ kind: "error", text: String(error) });
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand">
          <div className="brand-mark"><Zap size={17} fill="currentColor" /></div>
          <span>NEXUS<span className="brand-light">FLOW</span></span>
          <span className="workspace-pill">WORKSPACE <ChevronDown size={11} /></span>
        </div>
        <div className="topbar-right">
          <span className="saved-status"><span /> Changes in memory</span>
          <button className="run-button" onClick={runWorkflow} disabled={running}>
            {running ? <span className="spinner" /> : <Play size={14} fill="currentColor" />}
            {running ? "RUNNING" : "RUN WORKFLOW"}
          </button>
          <div className="avatar">N</div>
        </div>
      </header>

      <div className="main-layout">
        <aside className="sidebar">
          <div className="sidebar-heading">BLOCK LIBRARY <button aria-label="Add code block" onClick={addCode}><Plus size={14} /></button></div>
          <label className="searchbox"><Search size={14} /><input aria-label="Search blocks" placeholder="Search blocks..." value={blockSearch} onChange={(event) => setBlockSearch(event.target.value)} /></label>

          <details className="block-category" open={normalizedSearch ? true : undefined}>
            <summary><span className="category-dot purple" /> CUSTOM CODE <span className="count">2</span><ChevronDown size={13} className="category-chevron" /></summary>
            {isVisible(`${language} block`, "Write custom code") && <button className="library-item" onClick={addCode}><span className="item-icon violet"><Braces size={15} /></span><span><b>{language[0].toUpperCase() + language.slice(1)} block</b><small>Write custom code</small></span><Plus size={14} className="item-add" /></button>}
            <div className="language-picker"><label htmlFor="language">Target language</label><select id="language" value={language} onChange={(event) => { if (isLanguage(event.target.value)) changeLanguage(event.target.value); }}><option value="rust">Rust</option><option value="c">C</option><option value="python">Python</option></select></div>
            {isVisible("HTTP request API", "Send GET POST request parse JSON") && <button className="library-item planned-item" disabled title="Planned for a future release"><span className="item-icon slate"><Globe2 size={15} /></span><span><b>HTTP request</b><small>Planned</small></span></button>}
          </details>

          <details className="block-category" open={normalizedSearch ? true : undefined}>
            <summary><span className="category-dot amber-dot" /> LOGIC & CONTROL <span className="count">5</span><ChevronDown size={13} className="category-chevron" /></summary>
            {isVisible("Delay", "Pause execution") && <button className="library-item" onClick={addDelay}><span className="item-icon amber"><Clock3 size={15} /></span><span><b>Delay</b><small>Pause execution</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("Set variable", "Store text between blocks") && <button className="library-item" onClick={() => addAction("variableNode", "Set variable", { variableName: "value", value: "" })}><span className="item-icon blue"><Hash size={15} /></span><span><b>Set variable</b><small>Store text between blocks</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("If else", "Branch on a variable condition") && <button className="library-item" onClick={() => addAction("ifNode", "If / else", { variableName: "value", operator: "equals", conditionValue: "", thenCode: "", elseCode: "" })}><span className="item-icon violet"><GitBranch size={15} /></span><span><b>If / else</b><small>Branch on a variable</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("For loop", "Repeat over a number range") && <button className="library-item" onClick={() => addAction("loopNode", "For loop", { variableName: "index", start: 0, end: 3, bodyCode: "" })}><span className="item-icon violet"><IterationCw size={15} /></span><span><b>For loop</b><small>Repeat over a number range</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("Try catch error handling", "Handle errors") && <button className="library-item planned-item" disabled title="Planned for a future release"><span className="item-icon slate"><MonitorCog size={15} /></span><span><b>Try / catch</b><small>Planned</small></span></button>}
          </details>

          <details className="block-category" open={normalizedSearch ? true : undefined}>
            <summary><span className="category-dot blue-dot" /> FILE I/O & DATA <span className="count">5</span><ChevronDown size={13} className="category-chevron" /></summary>
            {isVisible("Read file", "Store UTF-8 text in a variable") && <button className="library-item" onClick={() => addAction("readFileNode", "Read file", { path: "", variableName: "file_text" })}><span className="item-icon blue"><FileInput size={15} /></span><span><b>Read file</b><small>Store UTF-8 text in a variable</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("Write file", "Write append text") && <button className="library-item" onClick={() => addAction("writeFileNode", "Write file", { path: "", content: "", append: false })}><span className="item-icon blue"><FileOutput size={15} /></span><span><b>Write file</b><small>Write or append text</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("Watch directory", "Monitor files created modified deleted") && <button className="library-item planned-item" disabled title="Planned for a future release"><span className="item-icon slate"><Radio size={15} /></span><span><b>Watch directory</b><small>Planned</small></span></button>}
            {isVisible("Compress batch rename archive", "tar gz rename regex") && <button className="library-item planned-item" disabled title="Planned for a future release"><span className="item-icon slate"><FileArchive size={15} /></span><span><b>Batch rename / compress</b><small>Planned</small></span></button>}
            {isVisible("JSON YAML parser", "Parse structured data") && <button className="library-item planned-item" disabled title="Planned for a future release"><span className="item-icon slate"><PackageOpen size={15} /></span><span><b>JSON / YAML parser</b><small>Planned</small></span></button>}
          </details>

          <details className="block-category" open={normalizedSearch ? true : undefined}>
            <summary><span className="category-dot slate" /> SYSTEM & OS <span className="count">7</span><ChevronDown size={13} className="category-chevron" /></summary>
            {isVisible("Notification", "Send a desktop alert") && <button className="library-item" onClick={() => addAction("notifyNode", "Notification", { title: "NexusFlow", message: "" })}><span className="item-icon green"><MessageSquareText size={15} /></span><span><b>Notification</b><small>Send a desktop alert</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("Run program", "Execute without a shell") && <button className="library-item" onClick={() => addAction("processNode", "Run program", { executable: "", args: "" })}><span className="item-icon amber"><Terminal size={15} /></span><span><b>Run program</b><small>Execute without a shell</small></span><Plus size={14} className="item-add" /></button>}
            {isVisible("Execute shell command bash", "Raw shell command") && <button className="library-item planned-item" disabled title="Shell execution is not implemented"><span className="item-icon slate"><Terminal size={15} /></span><span><b>Shell command</b><small>Planned · not executable</small></span></button>}
            {isVisible("Service manager OpenRC runit s6", "Start stop restart service") && <button className="library-item planned-item" disabled title="Privileged service management is deferred"><span className="item-icon slate"><Server size={15} /></span><span><b>Service manager</b><small>Planned · privileged</small></span></button>}
            {isVisible("Kill process PID application", "Terminate process") && <button className="library-item planned-item" disabled title="Process termination is deferred"><span className="item-icon slate"><X size={15} /></span><span><b>Kill process</b><small>Planned · privileged</small></span></button>}
            {isVisible("Mount unmount drive", "Mount network storage") && <button className="library-item planned-item" disabled title="Drive mounting is deferred"><span className="item-icon slate"><HardDrive size={15} /></span><span><b>Mount drive</b><small>Planned · privileged</small></span></button>}
            {isVisible("Clipboard monitor", "Trigger workflow on clipboard changes") && <button className="library-item planned-item" disabled title="Clipboard monitoring is not implemented"><span className="item-icon slate"><MonitorCog size={15} /></span><span><b>Clipboard monitor</b><small>Planned</small></span></button>}
          </details>
          <div className="sidebar-bottom">
            <div className="status-card"><span className="status-led" /><span><b>Local engine</b><small>Ready to execute</small></span></div>
            <div className="version">NexusFlow <span>v0.1.0</span></div>
          </div>
        </aside>

        <main className="studio">
          <div className="canvas-toolbar">
            <div className="breadcrumb"><span>My workflows</span><span className="crumb-slash">/</span><b>Untitled workflow</b><span className="edit-pencil">✎</span></div>
            <div className="canvas-actions"><span className="canvas-hint">Drag blocks to arrange · Connect ports to define order</span><button className="delete-selected" onClick={deleteSelected} disabled={selectedCount === 0} title="Delete selected nodes and connections (Delete / Backspace)"><Trash2 size={13} /> Delete{selectedCount ? ` (${selectedCount})` : ""}</button><button aria-label="Canvas options">···</button></div>
          </div>
          <div className="canvas-area">
            <ReactFlow
              nodes={nodes.map((node) => {
                if (node.type === "codeNode") return { ...node, data: { ...node.data, onEdit: openEditor, onDelete: deleteNode } };
                if (node.type === "delayNode") return { ...node, data: { ...node.data, onSecondsChange: updateDelay, onDelete: deleteNode } };
                if (node.type !== undefined) return { ...node, data: { ...node.data, onPatch: patchNode, onEdit: openEditor, onDelete: deleteNode } };
                return node;
              })}
              edges={edges}
              onNodesChange={onNodesChange}
              onEdgesChange={onEdgesChange}
              onConnect={connectNodes}
              nodeTypes={nodeTypes}
              deleteKeyCode={null}
              fitView
              fitViewOptions={{ padding: 0.3 }}
              defaultEdgeOptions={{ type: "smoothstep", animated: true }}
              minZoom={0.25}
              maxZoom={1.8}
              proOptions={{ hideAttribution: true }}
            >
              <Background variant={BackgroundVariant.Dots} gap={22} size={1} color="#27292f" />
              <Controls />
              <MiniMap pannable zoomable nodeColor={(node) => node.type === "delayNode" ? "#e5aa54" : "#8b74e8"} />
            </ReactFlow>
            {nodes.length === 0 && <div className="empty-canvas"><FileCode2 size={27} /><b>Your canvas is ready</b><span>Add a block from the library to get started.</span><button onClick={addCode}><Plus size={14} /> Add code block</button></div>}
          </div>
          <footer className="canvas-footer">
            <span><span className="footer-dot" /> CANVAS READY</span>
            <span>{nodes.length} BLOCK{nodes.length === 1 ? "" : "S"} <i /> {edges.length} CONNECTION{edges.length === 1 ? "" : "S"}</span>
            <span className="zoom-label">100%</span>
          </footer>
        </main>
      </div>

      <div className="disclaimer"><Code2 size={12} /> Generated code runs as your local user and is not sandboxed. Only run code you trust.</div>

      {notice && (
        <div className={`toast ${notice.kind}`} role="status">
          <span>{notice.kind === "success" ? "✓" : "!"}</span>
          <p>{notice.text}</p>
          <button aria-label="Dismiss notification" onClick={() => setNotice(null)}><X size={15} /></button>
        </div>
      )}

      {editingId && (
        <div className="modal-backdrop" onMouseDown={(event) => event.target === event.currentTarget && setEditingId(null)}>
          <section className="code-modal" role="dialog" aria-modal="true" aria-labelledby="modal-title">
            <header><div><span className="item-icon violet"><Braces size={15} /></span><div><h2 id="modal-title">Edit code block</h2><p>Code runs locally with your user permissions.</p></div></div><button onClick={() => setEditingId(null)} aria-label="Close editor"><X size={17} /></button></header>
            <div className="editor-label"><span>{editingField === "code" ? "MAIN.SOURCE" : editingField.toUpperCase()}</span><span>{language.toUpperCase()}</span></div>
            <textarea autoFocus spellCheck={false} value={codeDraft} onChange={(event) => setCodeDraft(event.target.value)} />
            <footer><span>Use valid {language} statements. A main function is provided for Rust and C.</span><div><button className="cancel-button" onClick={() => setEditingId(null)}>Cancel</button><button className="save-button" onClick={saveCode}>Save changes</button></div></footer>
          </section>
        </div>
      )}
    </div>
  );
}
