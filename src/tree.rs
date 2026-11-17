use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Metadata {
    pub atime: i64,
    pub mtime: i64,
}

impl Metadata {
    /// Builds metadata with both times rounded down to a whole minute.
    #[must_use]
    pub fn rounded_to_minute(atime: i64, mtime: i64) -> Self {
        Self {
            atime: 60 * (atime / 60),
            mtime: 60 * (mtime / 60),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TreeNode {
    File(Metadata),
    Directory {
        metadata: Metadata,
        children: BTreeMap<String, TreeNode>,
    },
}

impl TreeNode {
    /// Returns `"file"` or `"directory"`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::File(_) => "file",
            Self::Directory { .. } => "directory",
        }
    }

    /// Returns the node's own metadata.
    #[must_use]
    pub fn metadata(&self) -> Metadata {
        match self {
            Self::File(metadata) | Self::Directory { metadata, .. } => *metadata,
        }
    }

    /// Returns whether this node is a directory without children.
    #[must_use]
    pub fn is_empty_directory(&self) -> bool {
        matches!(self, Self::Directory { children, .. } if children.is_empty())
    }
}

/// Logs `tree` at `info` level under `title`, drawn with box characters.
pub fn log_tree(title: &str, tree: &TreeNode, show_leaf_metadata: bool) {
    tracing::info!("{title}");
    log_tree_inner(tree, &[], show_leaf_metadata);
}

fn log_tree_inner(tree: &TreeNode, finals: &[bool], show_leaf_metadata: bool) {
    match tree {
        TreeNode::File(metadata) => {
            let prefix = prefix(finals);
            if show_leaf_metadata {
                tracing::info!("{prefix}: ({}, {})", metadata.atime, metadata.mtime);
            } else {
                tracing::info!("{prefix}");
            }
        }
        TreeNode::Directory { children, .. } => {
            let len = children.len();
            for (index, (name, child)) in children.iter().enumerate() {
                let mut child_finals = finals.to_vec();
                child_finals.push(index + 1 == len);
                let branch = prefix(&child_finals);
                tracing::info!("{branch}{name}");
                log_tree_inner(child, &child_finals, show_leaf_metadata);
            }
        }
    }
}

fn prefix(finals: &[bool]) -> String {
    let Some((last, ancestors)) = finals.split_last() else {
        return String::new();
    };
    let mut rendered = String::new();
    for final_branch in ancestors {
        rendered.push_str(if *final_branch { " " } else { "│" });
    }
    rendered.push_str(if *last { "└" } else { "├" });
    rendered
}
