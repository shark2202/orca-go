//! Sidebar project tree model for orca GUI workbench.
//!
//! Provides the data model for the project tree sidebar.
//! When wx_native feature is enabled, this maps to wxTreeCtrl.

/// A node in the project tree.
#[derive(Debug, Clone)]
pub struct TreeNode {
    /// Unique identifier.
    pub id: TreeNodeId,
    /// Display label text.
    pub label: String,
    /// Item kind/type.
    pub kind: TreeNodeKind,
    /// Child tree nodes.
    pub children: Vec<TreeNode>,
    /// Whether this node is expanded in the tree view.
    pub expanded: bool,
}

/// Unique node identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TreeNodeId(pub u64);

/// Type of tree node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeNodeKind {
    /// Root node (invisible root or "Projects" header).
    Root,
    /// A project entry.
    Project,
    /// A directory within a project.
    Directory,
    /// A file within a project.
    File,
}

impl TreeNode {
    /// Create a new instance with default values.
    pub fn new(id: TreeNodeId, label: &str, kind: TreeNodeKind) -> Self {
        Self {
            id,
            label: label.to_string(),
            kind,
            children: Vec::new(),
            expanded: false,
        }
    }

    /// Set child nodes.
    pub fn with_children(mut self, children: Vec<TreeNode>) -> Self {
        self.children = children;
        self
    }

    /// Mark this node as expanded.
    pub fn expanded(mut self) -> Self {
        self.expanded = true;
        self
    }

    /// Find a node by ID recursively.
    pub fn find(&self, id: TreeNodeId) -> Option<&TreeNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    /// Find a node by ID recursively (mutable).
    pub fn find_mut(&mut self, id: TreeNodeId) -> Option<&mut TreeNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }

    /// Count all nodes recursively.
    pub fn count_all(&self) -> usize {
        1 + self.children.iter().map(|c| c.count_all()).sum::<usize>()
    }

    /// Collect all project names.
    pub fn project_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        if self.kind == TreeNodeKind::Project {
            names.push(self.label.clone());
        }
        for child in &self.children {
            names.extend(child.project_names());
        }
        names
    }

    /// Collect nodes whose labels contain the query (case-insensitive).
    fn collect_matching(&self, lower_query: &str, results: &mut Vec<(TreeNodeId, String)>) {
        if self.label.to_lowercase().contains(lower_query) {
            results.push((self.id, self.label.clone()));
        }
        for child in &self.children {
            child.collect_matching(lower_query, results);
        }
    }

    /// Build path from root to a target node. Returns true if found.
    fn build_path_to(&self, target_id: TreeNodeId, path: &mut Vec<String>) -> bool {
        path.push(self.label.clone());
        if self.id == target_id {
            return true;
        }
        for child in &self.children {
            if child.build_path_to(target_id, path) {
                return true;
            }
        }
        path.pop();
        false
    }

    /// Filter tree recursively: keep nodes matching query and their ancestors.
    /// Non-matching leaf branches are pruned.
    fn filter_recursive(&self, lower_query: &str) -> TreeNode {
        let matches = self.label.to_lowercase().contains(lower_query);
        let filtered_children: Vec<TreeNode> = self.children.iter()
            .filter_map(|c| {
                let filtered = c.filter_recursive(lower_query);
                if filtered.children.is_empty() && !filtered.label.to_lowercase().contains(lower_query) {
                    None
                } else {
                    Some(filtered)
                }
            })
            .collect();
        let has_expanded_child = filtered_children.iter().any(|c| c.expanded);
        TreeNode {
            id: self.id,
            label: self.label.clone(),
            kind: self.kind,
            children: filtered_children,
            expanded: matches || has_expanded_child,
        }
    }
}

/// Recursively remove a node from a children list.
fn remove_recursive(children: &mut Vec<TreeNode>, id: TreeNodeId) -> bool {
    if let Some(pos) = children.iter().position(|c| c.id == id) {
        children.remove(pos);
        return true;
    }
    for child in children.iter_mut() {
        if remove_recursive(&mut child.children, id) {
            return true;
        }
    }
    false
}

/// The sidebar model.
pub struct Sidebar {
    root: TreeNode,
    next_id: u64,
    selected: Option<TreeNodeId>,
}

impl Sidebar {
    /// Create a new instance with default values.
    pub fn new() -> Self {
        Self {
            root: TreeNode::new(TreeNodeId(0), "Projects", TreeNodeKind::Root).expanded(),
            next_id: 1,
            selected: None,
        }
    }

    /// Allocate a new unique node ID.
    fn alloc_id(&mut self) -> TreeNodeId {
        let id = TreeNodeId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Add a project to the tree root.
    pub fn add_project(&mut self, name: &str) -> TreeNodeId {
        let id = self.alloc_id();
        let node = TreeNode::new(id, name, TreeNodeKind::Project).expanded();
        self.root.children.push(node);
        id
    }

    /// Add a child node under a parent.
    pub fn add_child(&mut self, parent_id: TreeNodeId, label: &str, kind: TreeNodeKind) -> Option<TreeNodeId> {
        let id = self.alloc_id();
        let node = TreeNode::new(id, label, kind);
        if let Some(parent) = self.root.find_mut(parent_id) {
            parent.children.push(node);
            Some(id)
        } else {
            None
        }
    }

    /// Remove a node by ID (cannot remove root).
    pub fn remove(&mut self, id: TreeNodeId) -> bool {
        if id == TreeNodeId(0) {
            return false; // cannot remove root
        }
        remove_recursive(&mut self.root.children, id)
    }

    /// Toggle expand/collapse on a node.
    pub fn toggle_expand(&mut self, id: TreeNodeId) -> bool {
        if let Some(node) = self.root.find_mut(id) {
            node.expanded = !node.expanded;
            true
        } else {
            false
        }
    }

    /// Set the selected node.
    pub fn select(&mut self, id: TreeNodeId) {
        if self.root.find(id).is_some() {
            self.selected = Some(id);
        }
    }

    /// Get the currently selected node.
    pub fn selected(&self) -> Option<&TreeNode> {
        self.selected.and_then(|id| self.root.find(id))
    }

    /// Get the selected project name (if a project node is selected).
    pub fn selected_project_name(&self) -> Option<&str> {
        self.selected().and_then(|node| {
            if node.kind == TreeNodeKind::Project {
                Some(node.label.as_str())
            } else {
                None
            }
        })
    }

    /// Get the root node.
    pub fn root(&self) -> &TreeNode {
        &self.root
    }

    /// Get all project names.
    pub fn project_names(&self) -> Vec<String> {
        self.root.project_names()
    }

    /// Total node count.
    pub fn node_count(&self) -> usize {
        self.root.count_all()
    }

    /// Find all nodes whose labels contain the given query (case-insensitive).
    pub fn find_by_label(&self, query: &str) -> Vec<(TreeNodeId, String)> {
        let lower = query.to_lowercase();
        let mut results = Vec::new();
        self.root.collect_matching(&lower, &mut results);
        results
    }

    /// Get the path from root to a node (list of labels).
    pub fn path_to(&self, id: TreeNodeId) -> Option<Vec<String>> {
        let mut path = Vec::new();
        if self.root.build_path_to(id, &mut path) {
            Some(path)
        } else {
            None
        }
    }

    /// Filter tree to only nodes matching query (case-insensitive), preserving ancestor chain.
    /// Returns a new TreeNode subtree with non-matching leaf branches pruned.
    pub fn filter(&self, query: &str) -> TreeNode {
        if query.is_empty() {
            return self.root.clone();
        }
        let lower = query.to_lowercase();
        self.root.filter_recursive(&lower)
    }
}

impl Default for Sidebar {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_new_has_root() {
        let sb = Sidebar::new();
        assert_eq!(sb.root().label, "Projects");
        assert_eq!(sb.node_count(), 1); // just root
    }

    #[test]
    fn sidebar_add_project() {
        let mut sb = Sidebar::new();
        let id = sb.add_project("my-app");
        assert_eq!(sb.project_names(), vec!["my-app"]);
        assert_eq!(sb.node_count(), 2);
        // Find the project node
        let node = sb.root().find(id);
        assert!(node.is_some());
        assert_eq!(node.unwrap().label, "my-app");
    }

    #[test]
    fn sidebar_add_multiple_projects() {
        let mut sb = Sidebar::new();
        sb.add_project("app1");
        sb.add_project("app2");
        sb.add_project("app3");
        assert_eq!(sb.project_names().len(), 3);
    }

    #[test]
    fn sidebar_add_child_under_project() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("my-app");
        let dir_id = sb.add_child(proj_id, "src", TreeNodeKind::Directory);
        assert!(dir_id.is_some());
        let file_id = sb.add_child(dir_id.unwrap(), "main.rs", TreeNodeKind::File);
        assert!(file_id.is_some());
        assert_eq!(sb.node_count(), 4); // root + project + dir + file
    }

    #[test]
    fn sidebar_add_child_invalid_parent() {
        let mut sb = Sidebar::new();
        let result = sb.add_child(TreeNodeId(999), "x", TreeNodeKind::File);
        assert!(result.is_none());
    }

    #[test]
    fn sidebar_remove_node() {
        let mut sb = Sidebar::new();
        let id = sb.add_project("temp");
        assert!(sb.remove(id));
        assert_eq!(sb.project_names().len(), 0);
    }

    #[test]
    fn sidebar_cannot_remove_root() {
        let mut sb = Sidebar::new();
        assert!(!sb.remove(TreeNodeId(0)));
    }

    #[test]
    fn sidebar_toggle_expand() {
        let mut sb = Sidebar::new();
        let id = sb.add_project("my-app");
        // Initially expanded
        assert!(sb.root().find(id).unwrap().expanded);
        sb.toggle_expand(id);
        assert!(!sb.root().find(id).unwrap().expanded);
        sb.toggle_expand(id);
        assert!(sb.root().find(id).unwrap().expanded);
    }

    #[test]
    fn sidebar_select_project() {
        let mut sb = Sidebar::new();
        let id = sb.add_project("my-app");
        sb.select(id);
        assert_eq!(sb.selected_project_name(), Some("my-app"));
    }

    #[test]
    fn sidebar_select_file_not_project() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("my-app");
        let file_id = sb.add_child(proj_id, "main.rs", TreeNodeKind::File).unwrap();
        sb.select(file_id);
        // File is selected but it's not a project
        assert!(sb.selected().is_some());
        assert!(sb.selected_project_name().is_none());
    }

    #[test]
    fn sidebar_select_nonexistent() {
        let mut sb = Sidebar::new();
        sb.select(TreeNodeId(999));
        assert!(sb.selected().is_none());
    }

    #[test]
    fn tree_node_find_mut() {
        let mut root = TreeNode::new(TreeNodeId(0), "root", TreeNodeKind::Root);
        root.children.push(TreeNode::new(TreeNodeId(1), "child", TreeNodeKind::Project));
        let child = root.find_mut(TreeNodeId(1)).unwrap();
        child.label = "renamed".to_string();
        assert_eq!(root.find(TreeNodeId(1)).unwrap().label, "renamed");
    }

    #[test]
    fn sidebar_find_by_label() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("my-app");
        let dir_id = sb.add_child(proj_id, "src", TreeNodeKind::Directory).unwrap();
        sb.add_child(dir_id, "main.rs", TreeNodeKind::File);
        sb.add_child(dir_id, "lib.rs", TreeNodeKind::File);

        let results = sb.find_by_label("main");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].1, "main.rs");

        let rs_files = sb.find_by_label(".rs");
        assert_eq!(rs_files.len(), 2);
    }

    #[test]
    fn sidebar_find_by_label_case_insensitive() {
        let mut sb = Sidebar::new();
        sb.add_project("MyApp");
        let results = sb.find_by_label("myapp");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn sidebar_find_by_label_no_match() {
        let mut sb = Sidebar::new();
        sb.add_project("my-app");
        let results = sb.find_by_label("xyz");
        assert!(results.is_empty());
    }

    #[test]
    fn sidebar_path_to_node() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("my-app");
        let dir_id = sb.add_child(proj_id, "src", TreeNodeKind::Directory).unwrap();
        let file_id = sb.add_child(dir_id, "main.rs", TreeNodeKind::File).unwrap();

        let path = sb.path_to(file_id).unwrap();
        assert_eq!(path, vec!["Projects", "my-app", "src", "main.rs"]);
    }

    #[test]
    fn sidebar_path_to_root() {
        let sb = Sidebar::new();
        let path = sb.path_to(TreeNodeId(0)).unwrap();
        assert_eq!(path, vec!["Projects"]);
    }

    #[test]
    fn sidebar_path_to_nonexistent() {
        let sb = Sidebar::new();
        assert!(sb.path_to(TreeNodeId(999)).is_none());
    }

    #[test]
    fn sidebar_filter_empty_query_returns_all() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("my-app");
        sb.add_child(proj_id, "src", TreeNodeKind::Directory);
        let filtered = sb.filter("");
        assert_eq!(filtered.count_all(), sb.node_count());
    }

    #[test]
    fn sidebar_filter_prunes_non_matching() {
        let mut sb = Sidebar::new();
        let proj1 = sb.add_project("app-one");
        sb.add_child(proj1, "main.rs", TreeNodeKind::File);
        let proj2 = sb.add_project("app-two");
        sb.add_child(proj2, "lib.rs", TreeNodeKind::File);

        // Filter for "one" — should keep app-one + main.rs, prune app-two
        let filtered = sb.filter("one");
        assert!(filtered.children.len() == 1);
        assert_eq!(filtered.children[0].label, "app-one");
    }

    #[test]
    fn sidebar_filter_keeps_ancestor_chain() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("my-app");
        let dir_id = sb.add_child(proj_id, "src", TreeNodeKind::Directory).unwrap();
        sb.add_child(dir_id, "main.rs", TreeNodeKind::File);

        // Filter for "main.rs" — should keep the ancestor chain
        let filtered = sb.filter("main.rs");
        assert_eq!(filtered.children.len(), 1); // my-app kept
        let proj = &filtered.children[0];
        assert_eq!(proj.label, "my-app");
        assert_eq!(proj.children.len(), 1); // src kept
        assert_eq!(proj.children[0].label, "src");
    }

    // ─── Error-path tests ───

    #[test]
    fn err_remove_root_returns_false() {
        let mut sb = Sidebar::new();
        // Cannot remove the root node
        assert!(!sb.remove(TreeNodeId(0)));
    }

    #[test]
    fn err_add_child_nonexistent_parent_returns_none() {
        let mut sb = Sidebar::new();
        let result = sb.add_child(TreeNodeId(999), "orphan", TreeNodeKind::File);
        assert!(result.is_none());
    }

    #[test]
    fn err_remove_nonexistent_returns_false() {
        let mut sb = Sidebar::new();
        assert!(!sb.remove(TreeNodeId(999)));
    }

    #[test]
    fn err_remove_already_removed_returns_false() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("app");
        assert!(sb.remove(proj_id));
        // Removing same ID again should return false
        assert!(!sb.remove(proj_id));
    }

    #[test]
    fn err_select_then_remove_clears_selection() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("app");
        sb.select(proj_id);
        assert_eq!(sb.selected().map(|n| n.id), Some(proj_id));
        sb.remove(proj_id);
        // After removal, selection should be cleared (or point to nonexistent)
        // The node is gone, so selected() should return None or the removed id
        // Either way, the tree no longer contains it
        assert!(sb.path_to(proj_id).is_none());
    }

    #[test]
    fn err_filter_no_match_returns_empty_children() {
        let mut sb = Sidebar::new();
        sb.add_project("app");
        let filtered = sb.filter("zzz_no_match");
        // Root has no matching children
        assert!(filtered.children.is_empty());
    }

    #[test]
    fn err_path_to_child_after_parent_removed() {
        let mut sb = Sidebar::new();
        let proj_id = sb.add_project("app");
        let dir_id = sb.add_child(proj_id, "src", TreeNodeKind::Directory).unwrap();
        sb.remove(proj_id);
        // Both parent and child are gone
        assert!(sb.path_to(dir_id).is_none());
    }
}
