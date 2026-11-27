use crate::{topological_order, WorkflowEdge, WorkflowNode};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct GraphState {
    pub nodes: Vec<WorkflowNode>,
    #[serde(default)]
    pub edges: Vec<WorkflowEdge>,
}

#[derive(Debug, Default)]
pub struct DagEditor {
    pub current: GraphState,
    undo_stack: Vec<GraphState>,
    redo_stack: Vec<GraphState>,
}

impl DagEditor {
    pub fn add_node(&mut self, node: WorkflowNode) -> Result<(), String> {
        if self.current.nodes.iter().any(|existing| existing.id == node.id) {
            return Err(format!("Duplicate block id: {}", node.id));
        }

        self.snapshot();
        self.current.nodes.push(node);
        Ok(())
    }

    pub fn update_node(
        &mut self,
        node_id: &str,
        update: impl FnOnce(&mut WorkflowNode),
    ) -> bool {
        let Some(index) = self
            .current
            .nodes
            .iter()
            .position(|node| node.id == node_id)
        else {
            return false;
        };

        let before = self.current.clone();
        update(&mut self.current.nodes[index]);
        if self.current != before {
            self.undo_stack.push(before);
            self.redo_stack.clear();
        }
        true
    }

    pub fn connect(&mut self, source: &str, target: &str) -> Result<(), String> {
        if source == target {
            return Err("A block cannot connect to itself.".into());
        }
        if self
            .current
            .edges
            .iter()
            .any(|edge| edge.source == source && edge.target == target)
        {
            return Err("Those blocks are already connected.".into());
        }

        let mut next = self.current.clone();
        next.edges.push(WorkflowEdge {
            source: source.into(),
            target: target.into(),
        });
        topological_order(&next.nodes, &next.edges)?;

        self.snapshot();
        self.current = next;
        Ok(())
    }

    pub fn delete_node_with_reconnect(&mut self, node_id: &str) -> bool {
        if !self.current.nodes.iter().any(|node| node.id == node_id) {
            return false;
        }

        let incoming: Vec<String> = self
            .current
            .edges
            .iter()
            .filter(|edge| edge.target == node_id)
            .map(|edge| edge.source.clone())
            .collect();
        let outgoing: Vec<String> = self
            .current
            .edges
            .iter()
            .filter(|edge| edge.source == node_id)
            .map(|edge| edge.target.clone())
            .collect();

        self.snapshot();
        self.current.nodes.retain(|node| node.id != node_id);
        self.current
            .edges
            .retain(|edge| edge.source != node_id && edge.target != node_id);

        for source in incoming {
            for target in &outgoing {
                if source != *target
                    && !self
                        .current
                        .edges
                        .iter()
                        .any(|edge| edge.source == source && edge.target == *target)
                {
                    self.current.edges.push(WorkflowEdge {
                        source: source.clone(),
                        target: target.clone(),
                    });
                }
            }
        }
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(self.current.clone());
        self.current = previous;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(self.current.clone());
        self.current = next;
        true
    }

    fn snapshot(&mut self) {
        self.undo_stack.push(self.current.clone());
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NodeData;

    fn node(id: &str) -> WorkflowNode {
        WorkflowNode {
            id: id.into(),
            kind: "noteNode".into(),
            data: NodeData {
                label: id.into(),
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
                note: id.into(),
            },
        }
    }

    #[test]
    fn deleting_middle_node_reconnects_and_supports_undo_redo() {
        let mut editor = DagEditor::default();
        for id in ["A", "B", "C"] {
            editor.add_node(node(id)).unwrap();
        }
        editor.connect("A", "B").unwrap();
        editor.connect("B", "C").unwrap();

        assert!(editor.delete_node_with_reconnect("B"));
        assert_eq!(editor.current.nodes.len(), 2);
        assert_eq!(editor.current.edges.len(), 1);
        assert_eq!(editor.current.edges[0].source, "A");
        assert_eq!(editor.current.edges[0].target, "C");

        assert!(editor.undo());
        assert_eq!(editor.current.nodes.len(), 3);
        assert_eq!(editor.current.edges.len(), 2);
        assert!(editor.redo());
        assert_eq!(editor.current.nodes.len(), 2);
        assert_eq!(editor.current.edges.len(), 1);
    }

    #[test]
    fn connections_reject_missing_duplicate_and_cyclic_edges() {
        let mut editor = DagEditor::default();
        for id in ["A", "B", "C"] {
            editor.add_node(node(id)).unwrap();
        }

        assert!(editor.connect("A", "missing").is_err());
        editor.connect("A", "B").unwrap();
        assert!(editor.connect("A", "B").is_err());
        editor.connect("B", "C").unwrap();
        assert!(editor.connect("C", "A").is_err());
        assert_eq!(editor.current.edges.len(), 2);
    }

    #[test]
    fn updates_are_recorded_and_new_edits_clear_redo_history() {
        let mut editor = DagEditor::default();
        editor.add_node(node("A")).unwrap();
        editor
            .update_node("A", |node| node.data.label = "Edited".into());
        assert!(editor.undo());
        assert_eq!(editor.current.nodes[0].data.label, "A");
        assert!(editor.redo());
        assert_eq!(editor.current.nodes[0].data.label, "Edited");

        editor.add_node(node("B")).unwrap();
        assert!(!editor.redo());
    }
}
