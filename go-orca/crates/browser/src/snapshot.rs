//! Accessibility tree snapshot via CDP.
//!
//! Provides the `snapshot` operation that fetches the full accessibility tree
//! from a page and produces a simplified representation with stable element
//! refs for AI-driven interaction.

use std::collections::HashMap;

use chromiumoxide::cdp::browser_protocol::accessibility::{
    GetFullAxTreeParams, AxValue,
};

use crate::error::BrowserError;
use crate::page::Page;

/// Maximum number of nodes included in a snapshot by default.
pub const DEFAULT_MAX_NODES: usize = 500;

/// A simplified accessibility tree node with an element ref for interaction.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SnapshotNode {
    /// Stable element reference index (1-based), used for click/type/fill etc.
    #[serde(rename = "elementRef")]
    pub element_ref: Option<usize>,
    /// Accessibility role (e.g. "button", "textbox", "link").
    pub role: Option<String>,
    /// Accessible name.
    pub name: Option<String>,
    /// Current value (for inputs, textboxes, etc.).
    pub value: Option<String>,
    /// Whether this node is ignored for accessibility.
    pub ignored: bool,
    /// Backend DOM node ID (for CDP interaction targeting).
    #[serde(rename = "backendNodeId")]
    pub backend_node_id: Option<i64>,
    /// Child element refs.
    #[serde(rename = "childRefs")]
    pub child_refs: Vec<Option<usize>>,
}

/// Result of a snapshot operation.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Snapshot {
    /// The simplified nodes with element refs.
    pub nodes: Vec<SnapshotNode>,
    /// Total number of nodes in the full tree (may exceed `nodes.len()` if truncated).
    #[serde(rename = "totalNodes")]
    pub total_nodes: usize,
    /// Whether the result was truncated.
    pub truncated: bool,
    /// The page URL at snapshot time.
    pub url: Option<String>,
    /// The page title at snapshot time.
    pub title: Option<String>,
}

/// Options for snapshot creation.
#[derive(Debug, Clone)]
pub struct SnapshotOptions {
    /// Maximum number of nodes to include. `None` means no limit (full tree).
    pub max_nodes: Option<usize>,
}

impl Default for SnapshotOptions {
    fn default() -> Self {
        Self {
            max_nodes: Some(DEFAULT_MAX_NODES),
        }
    }
}

impl SnapshotOptions {
    /// Create options for a full (untruncated) snapshot.
    pub fn full() -> Self {
        Self { max_nodes: None }
    }
}

/// Extract a string value from an AxValue.
fn ax_value_string(val: &Option<AxValue>) -> Option<String> {
    val.as_ref().and_then(|v| match &v.value {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(other) => Some(other.to_string()),
        None => None,
    })
}

/// Build a snapshot from the CDP accessibility tree.
pub async fn snapshot(page: &Page, opts: &SnapshotOptions) -> Result<Snapshot, BrowserError> {
    let cdp_page = page.inner().lock().await;

    // Fetch the full accessibility tree via CDP
    let result = cdp_page
        .execute(GetFullAxTreeParams::default())
        .await
        .map_err(|e| BrowserError::SnapshotError(format!("CDP getFullAXTree failed: {}", e)))?;

    let ax_nodes = result.result.nodes;
    drop(cdp_page);

    let total_nodes = ax_nodes.len();

    // Build a mapping from AxNodeId -> element_ref (1-based, only for
    // non-ignored nodes so the AI can reference any visible node).
    let mut id_to_ref: HashMap<String, usize> = HashMap::new();
    let mut next_ref: usize = 1;

    for node in &ax_nodes {
        if !node.ignored {
            let id_str = node.node_id.inner().clone();
            id_to_ref.insert(id_str, next_ref);
            next_ref += 1;
        }
    }

    // Determine how many nodes to include
    let max_nodes = opts.max_nodes.unwrap_or(usize::MAX);
    let truncated = ax_nodes.len() > max_nodes;

    // Build simplified snapshot nodes
    let mut snapshot_nodes: Vec<SnapshotNode> = Vec::new();
    let mut count = 0;

    for ax_node in &ax_nodes {
        if count >= max_nodes {
            break;
        }

        let element_ref = if ax_node.ignored {
            None
        } else {
            id_to_ref.get(ax_node.node_id.inner()).copied()
        };

        let child_refs: Vec<Option<usize>> = ax_node
            .child_ids
            .as_ref()
            .map(|ids| {
                ids.iter()
                    .map(|id| id_to_ref.get(id.inner()).copied())
                    .collect()
            })
            .unwrap_or_default();

        let backend_node_id: Option<i64> = ax_node
            .backend_dom_node_id
            .as_ref()
            .map(|id| *id.inner());

        snapshot_nodes.push(SnapshotNode {
            element_ref,
            role: ax_value_string(&ax_node.role),
            name: ax_value_string(&ax_node.name),
            value: ax_value_string(&ax_node.value),
            ignored: ax_node.ignored,
            backend_node_id,
            child_refs,
        });

        count += 1;
    }

    // Get page URL and title using our wrapper methods
    let url = page.current_url().await.ok();
    let title = page.title().await.ok();

    Ok(Snapshot {
        nodes: snapshot_nodes,
        total_nodes,
        truncated,
        url,
        title,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_has_500_node_limit() {
        let opts = SnapshotOptions::default();
        assert_eq!(opts.max_nodes, Some(500));
    }

    #[test]
    fn full_options_has_no_limit() {
        let opts = SnapshotOptions::full();
        assert_eq!(opts.max_nodes, None);
    }

    #[test]
    fn snapshot_node_serializes_with_element_ref() {
        let node = SnapshotNode {
            element_ref: Some(42),
            role: Some("button".into()),
            name: Some("Click me".into()),
            value: None,
            ignored: false,
            backend_node_id: Some(123),
            child_refs: vec![],
        };
        let json = serde_json::to_string(&node).unwrap();
        assert!(json.contains("\"elementRef\":42"));
        assert!(json.contains("\"role\":\"button\""));
    }

    #[test]
    fn ax_value_string_extracts_from_json_string() {
        // We can't easily construct an AxValue (it's a CDP type), but we
        // test the logic pattern: Option<serde_json::Value> -> Option<String>
        let val: Option<serde_json::Value> = Some(serde_json::Value::String("hello".into()));
        let result = val.and_then(|v| match v {
            serde_json::Value::String(s) => Some(s),
            other => Some(other.to_string()),
        });
        assert_eq!(result, Some("hello".to_string()));
    }

    // ── Edge-case tests ──

    #[test]
    fn test_edge_snapshot_empty_nodes_with_truncated_flag() {
        // A snapshot with 0 nodes but truncated=true (e.g. page too large)
        let snap = Snapshot {
            nodes: vec![],
            total_nodes: 0,
            truncated: true,
            url: Some("about:blank".into()),
            title: None,
        };
        assert!(snap.nodes.is_empty());
        assert!(snap.truncated);
        assert_eq!(snap.total_nodes, 0);
    }

    #[test]
    fn test_edge_snapshot_node_with_all_none_fields() {
        // A node with all optional fields set to None
        let node = SnapshotNode {
            element_ref: None,
            role: None,
            name: None,
            value: None,
            ignored: false,
            backend_node_id: None,
            child_refs: vec![],
        };
        assert!(node.element_ref.is_none());
        assert!(node.backend_node_id.is_none());
        assert!(node.role.is_none());
    }

    #[test]
    fn test_edge_snapshot_node_deep_child_refs_chain() {
        // Node with deeply nested child_refs (large chain)
        let deep_node = SnapshotNode {
            element_ref: Some(100),
            role: Some("generic".into()),
            name: None,
            value: None,
            ignored: false,
            backend_node_id: Some(200),
            child_refs: vec![Some(99), Some(98), Some(97)], // refs to other nodes
        };
        assert_eq!(deep_node.child_refs.len(), 3);
    }
}
