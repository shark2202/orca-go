//! Element interaction via CDP (click, type, fill).
//!
//! These operations target elements by their `backend_node_id` obtained from
//! a snapshot. The caller resolves `element_ref → backend_node_id` via
//! [`resolve_backend_node_id`].

use chromiumoxide::cdp::browser_protocol::dom::{
    BackendNodeId, FocusParams, GetBoxModelParams,
};
use chromiumoxide::cdp::browser_protocol::input::{
    DispatchMouseEventParams, DispatchMouseEventType, InsertTextParams, MouseButton,
};

use crate::error::BrowserError;
use crate::page::Page;
use crate::snapshot::Snapshot;

/// Resolve an `element_ref` (1-based) from a snapshot to its `backend_node_id`.
///
/// Returns `Err(InteractionError)` if the ref is out of range or the node
/// has no backend DOM node ID (e.g. it is a virtual/a11y-only node).
pub fn resolve_backend_node_id(snapshot: &Snapshot, element_ref: usize) -> Result<i64, BrowserError> {
    // element_ref is 1-based; find the node with matching element_ref
    let node = snapshot
        .nodes
        .iter()
        .find(|n| n.element_ref == Some(element_ref))
        .ok_or_else(|| {
            BrowserError::InteractionError(format!(
                "element_ref {} not found in snapshot",
                element_ref
            ))
        })?;

    node.backend_node_id.ok_or_else(|| {
        BrowserError::InteractionError(format!(
            "element_ref {} has no backend DOM node ID",
            element_ref
        ))
    })
}

/// Click an element at the center of its bounding box.
///
/// Uses `DOM.getBoxModel` to compute the click point, then dispatches
/// `mousePressed` + `mouseReleased` events via CDP.
pub async fn click(page: &Page, backend_node_id: i64) -> Result<(), BrowserError> {
    let cdp_page = page.inner().lock().await;

    let node_id = BackendNodeId::new(backend_node_id);

    // Get bounding box
    let box_model = cdp_page
        .execute(GetBoxModelParams::builder().backend_node_id(node_id).build())
        .await
        .map_err(|e| BrowserError::InteractionError(format!("DOM.getBoxModel failed: {}", e)))?;

    // The content quad is [x1,y1, x2,y2, x3,y3, x4,y4] (4 corners, clockwise)
    let content_quad = box_model.result.model.content.inner();
    if content_quad.len() < 8 {
        return Err(BrowserError::InteractionError(
            "box model content quad has fewer than 4 points".into(),
        ));
    }

    // Compute center of the content quad
    let x = (content_quad[0] + content_quad[2] + content_quad[4] + content_quad[6]) / 4.0;
    let y = (content_quad[1] + content_quad[3] + content_quad[5] + content_quad[7]) / 4.0;

    // Dispatch mousePressed
    cdp_page
        .execute(
            DispatchMouseEventParams::builder()
                .r#type(DispatchMouseEventType::MousePressed)
                .x(x)
                .y(y)
                .button(MouseButton::Left)
                .click_count(1)
                .build()
                .map_err(|e| BrowserError::InteractionError(e))?,
        )
        .await
        .map_err(|e| BrowserError::InteractionError(format!("mousePressed failed: {}", e)))?;

    // Dispatch mouseReleased
    cdp_page
        .execute(
            DispatchMouseEventParams::builder()
                .r#type(DispatchMouseEventType::MouseReleased)
                .x(x)
                .y(y)
                .button(MouseButton::Left)
                .click_count(1)
                .build()
                .map_err(|e| BrowserError::InteractionError(e))?,
        )
        .await
        .map_err(|e| BrowserError::InteractionError(format!("mouseReleased failed: {}", e)))?;

    Ok(())
}

/// Type text into a focused element.
///
/// First focuses the element via `DOM.focus`, then inserts text character
/// by character using `Input.insertText`.
pub async fn type_text(page: &Page, backend_node_id: i64, text: &str) -> Result<(), BrowserError> {
    let cdp_page = page.inner().lock().await;

    // Focus the element
    cdp_page
        .execute(FocusParams::builder().backend_node_id(BackendNodeId::new(backend_node_id)).build())
        .await
        .map_err(|e| BrowserError::InteractionError(format!("DOM.focus failed: {}", e)))?;

    // Insert text
    cdp_page
        .execute(InsertTextParams::builder().text(text).build().map_err(|e| BrowserError::InteractionError(e))?)
        .await
        .map_err(|e| BrowserError::InteractionError(format!("Input.insertText failed: {}", e)))?;

    Ok(())
}

/// Fill a form field: clear existing value then type new text.
///
/// This is a convenience wrapper that:
/// 1. Focuses the element
/// 2. Selects all existing text (Ctrl+A via JS)
/// 3. Inserts the new text
pub async fn fill(page: &Page, backend_node_id: i64, value: &str) -> Result<(), BrowserError> {
    let cdp_page = page.inner().lock().await;

    // Focus the element
    cdp_page
        .execute(FocusParams::builder().backend_node_id(BackendNodeId::new(backend_node_id)).build())
        .await
        .map_err(|e| BrowserError::InteractionError(format!("DOM.focus failed: {}", e)))?;

    // Select all existing text then replace with new value
    // We use insertText which replaces selection, but first we need to select all
    // Using triple-click simulation to select all, or just use JS:
    // document.execCommand('selectAll') then insertText replaces the selection
    cdp_page
        .execute(
            DispatchMouseEventParams::builder()
                .r#type(DispatchMouseEventType::MousePressed)
                .x(0.0)
                .y(0.0)
                .button(MouseButton::Left)
                .click_count(3)
                .build()
                .map_err(|e| BrowserError::InteractionError(e))?,
        )
        .await
        .map_err(|e| BrowserError::InteractionError(format!("triple-click failed: {}", e)))?;

    cdp_page
        .execute(
            DispatchMouseEventParams::builder()
                .r#type(DispatchMouseEventType::MouseReleased)
                .x(0.0)
                .y(0.0)
                .button(MouseButton::Left)
                .click_count(3)
                .build()
                .map_err(|e| BrowserError::InteractionError(e))?,
        )
        .await
        .map_err(|e| BrowserError::InteractionError(format!("mouseReleased failed: {}", e)))?;

    // Insert the new value (replaces selection)
    cdp_page
        .execute(InsertTextParams::builder().text(value).build().map_err(|e| BrowserError::InteractionError(e))?)
        .await
        .map_err(|e| BrowserError::InteractionError(format!("Input.insertText failed: {}", e)))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{SnapshotNode, SnapshotOptions};

    fn make_snapshot_node(element_ref: Option<usize>, backend_node_id: Option<i64>) -> SnapshotNode {
        SnapshotNode {
            element_ref,
            role: Some("button".into()),
            name: Some("test".into()),
            value: None,
            ignored: false,
            backend_node_id,
            child_refs: vec![],
        }
    }

    #[test]
    fn resolve_finds_backend_node_id() {
        let snap = Snapshot {
            nodes: vec![
                make_snapshot_node(Some(1), Some(42)),
                make_snapshot_node(Some(2), Some(99)),
            ],
            total_nodes: 2,
            truncated: false,
            url: None,
            title: None,
        };
        assert_eq!(resolve_backend_node_id(&snap, 1).unwrap(), 42);
        assert_eq!(resolve_backend_node_id(&snap, 2).unwrap(), 99);
    }

    #[test]
    fn resolve_returns_error_for_missing_ref() {
        let snap = Snapshot {
            nodes: vec![make_snapshot_node(Some(1), Some(42))],
            total_nodes: 1,
            truncated: false,
            url: None,
            title: None,
        };
        assert!(resolve_backend_node_id(&snap, 99).is_err());
    }

    #[test]
    fn resolve_returns_error_for_no_backend_id() {
        let snap = Snapshot {
            nodes: vec![make_snapshot_node(Some(1), None)],
            total_nodes: 1,
            truncated: false,
            url: None,
            title: None,
        };
        assert!(resolve_backend_node_id(&snap, 1).is_err());
    }

    // ── Edge-case tests ──

    #[test]
    fn test_edge_resolve_empty_snapshot_nodes() {
        // Snapshot with zero nodes: any element_ref should fail
        let snap = Snapshot {
            nodes: vec![],
            total_nodes: 0,
            truncated: false,
            url: None,
            title: None,
        };
        assert!(resolve_backend_node_id(&snap, 1).is_err());
        assert!(resolve_backend_node_id(&snap, 0).is_err());
    }

    #[test]
    fn test_edge_resolve_element_ref_zero_is_invalid() {
        // element_ref is 1-based; ref 0 should not match any node
        let snap = Snapshot {
            nodes: vec![make_snapshot_node(Some(1), Some(42))],
            total_nodes: 1,
            truncated: false,
            url: None,
            title: None,
        };
        assert!(resolve_backend_node_id(&snap, 0).is_err());
    }

    #[test]
    fn test_edge_resolve_ignored_node_has_no_element_ref() {
        // An ignored node should have element_ref=None and not be resolvable
        let ignored_node = SnapshotNode {
            element_ref: None, // ignored nodes get no element_ref
            role: Some("generic".into()),
            name: None,
            value: None,
            ignored: true,
            backend_node_id: Some(42),
            child_refs: vec![],
        };
        let snap = Snapshot {
            nodes: vec![ignored_node],
            total_nodes: 1,
            truncated: false,
            url: None,
            title: None,
        };
        assert!(resolve_backend_node_id(&snap, 1).is_err());
    }

    #[test]
    fn test_edge_resolve_large_element_ref_out_of_range() {
        // Very large element_ref that doesn't exist
        let snap = Snapshot {
            nodes: vec![make_snapshot_node(Some(1), Some(42))],
            total_nodes: 1,
            truncated: false,
            url: None,
            title: None,
        };
        assert!(resolve_backend_node_id(&snap, usize::MAX).is_err());
    }
}
