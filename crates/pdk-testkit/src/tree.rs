//! Byte-exact comparison of file trees (golden helpers).

use std::collections::BTreeMap;
use std::fmt;
use std::io;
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
        self.files.insert(path.into(), contents.into());
    }

    /// Reads every file under `root`, recursively. Paths that are not UTF-8 are an error.
    pub fn read(root: &Path) -> io::Result<Self> {
        let mut tree = Self::new();
        read_into(root, "", &mut tree)?;
        Ok(tree)
    }

    /// Writes every file under `root`, creating directories as needed.
    pub fn write(&self, root: &Path) -> io::Result<()> {
        for (path, contents) in &self.files {
            let target = root.join(path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(target, contents)?;
        }
        Ok(())
    }

    /// The files, in path order.
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// The differences between `expected` and `actual`.
    pub fn diff(expected: &FileTree, actual: &FileTree) -> TreeDiff {
        let mut diff = TreeDiff::default();
        for (path, want) in &expected.files {
            match actual.files.get(path) {
                None => diff.missing.push(path.clone()),
                Some(got) if got != want => diff
                    .changed
                    .push((path.clone(), first_difference(want, got))),
                Some(_) => {}
            }
        }
        diff.extra = actual
            .files
            .keys()
            .filter(|p| !expected.files.contains_key(*p))
            .cloned()
            .collect();
        diff
    }
}

fn read_into(dir: &Path, prefix: &str, tree: &mut FileTree) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|name| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("path is not UTF-8: {name:?}"),
            )
        })?;
        let path = format!("{prefix}{name}");
        if entry.file_type()?.is_dir() {
            read_into(&entry.path(), &format!("{path}/"), tree)?;
        } else {
            tree.insert(path, std::fs::read(entry.path())?);
        }
    }
    Ok(())
}

/// Describes where `actual` first departs from `expected`.
fn first_difference(expected: &[u8], actual: &[u8]) -> String {
    let at = expected
        .iter()
        .zip(actual)
        .position(|(a, b)| a != b)
        .unwrap_or(expected.len().min(actual.len()));
    let line = 1 + expected[..at].iter().filter(|&&b| b == b'\n').count();
    let byte = |bytes: &[u8]| {
        bytes
            .get(at)
            .map_or("end of file".to_string(), |b| format!("{b:#04x}"))
    };
    format!(
        "first difference at byte {at} (line {line}): expected {}, actual {}; sizes {} and {} bytes",
        byte(expected),
        byte(actual),
        expected.len(),
        actual.len()
    )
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
        self.missing.is_empty() && self.extra.is_empty() && self.changed.is_empty()
    }
}

impl fmt::Display for TreeDiff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for path in &self.missing {
            writeln!(f, "missing: {path}")?;
        }
        for path in &self.extra {
            writeln!(f, "extra: {path}")?;
        }
        for (path, detail) in &self.changed {
            writeln!(f, "changed: {path}: {detail}")?;
        }
        Ok(())
    }
}

/// Panics with the diff unless `actual` is byte-identical to `expected`.
#[track_caller]
pub fn assert_tree_eq(expected: &FileTree, actual: &FileTree) {
    let diff = FileTree::diff(expected, actual);
    assert!(diff.is_empty(), "file trees differ:\n{diff}");
}
