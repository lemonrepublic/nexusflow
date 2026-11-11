import type { Edge, Node } from "@xyflow/react";

export type Language = "rust" | "c" | "python";

export type BlockData = {
  label: string;
  code?: string;
  seconds?: number;
  variableName?: string;
  value?: string;
  conditionValue?: string;
  operator?: "equals" | "notEquals" | "contains" | "truthy";
  thenCode?: string;
  elseCode?: string;
  start?: number;
  end?: number;
  bodyCode?: string;
  path?: string;
  content?: string;
  append?: boolean;
  title?: string;
  message?: string;
  executable?: string;
  args?: string;
  onEdit?: (id: string) => void;
  onDelete?: (id: string) => void;
  onSecondsChange?: (id: string, seconds: number) => void;
  onPatch?: (id: string, patch: Partial<BlockData>) => void;
};

export type WorkflowNode = Node<BlockData>;
export type WorkflowEdge = Edge;

export type RunResult = {
  message: string;
  workspace: string;
};
