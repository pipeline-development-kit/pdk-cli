//! Byte-exact comparison of file trees (golden helpers).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

/// A set of files keyed by their `/`-separated path relative to a root.
/// Directories are implied by the paths; empty directories do not exist in a tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileTree {
    files: BTreeMap<String, Vec<u8>>,
}

impl FileTree {
    /// An empty tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces the file at `path`.
    pub fn insert(&mut self, path: impl Into<String>, contents: impl Into<Vec<u8>>) {
        let _ = (path.into(), contents.into());
        todo!()
    }

    /// Reads every file under `root`, recursively.
    pub fn read(root: &Path) -> std::io::Result<Self> {
        let _ = root;
        todo!()
    }

    /// Writes every file under `root`, creating directories as needed.
    pub fn write(&self, root: &Path) -> std::io::Result<()> {
        let _ = root;
        todo!()
    }

    /// The files, in path order.
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// The differences between `expected` and `actual`.
    pub fn diff(expected: &FileTree, actual: &FileTree) -> TreeDiff {
        let _ = (expected, actual);
        todo!()
    }
}

/// The differences between an expected and an actual [`FileTree`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeDiff {
    /// Paths in the expected tree but not the actual one.
    pub missing: Vec<String>,
    /// Paths in the actual tree but not the expected one.
    pub extra: Vec<String>,
    /// Paths in both trees whose bytes differ, with a description of the first difference.
    pub changed: Vec<(String, String)>,
}

impl TreeDiff {
    /// True when the trees are byte-identical.
    pub fn is_empty(&self) -> bool {
        todo!()
    }
}

impl fmt::Display for TreeDiff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!()
    }
}

/// Panics with the diff unless `actual` is byte-identical to `expected`.
#[track_caller]
pub fn assert_tree_eq(expected: &FileTree, actual: &FileTree) {
    let _ = (expected, actual);
    todo!()
}
