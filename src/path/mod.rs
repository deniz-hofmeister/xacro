//! Lexical path operations.

use std::path::{Component, Path, PathBuf};

/// The absolute `path` with `.` components dropped, `..` components
/// resolved against the preceding component, repeated separators collapsed
/// and any trailing separator removed, without touching the file system.
///
/// `..` directly below the root stays at the root, so `/..` is `/`.
pub(crate) fn normalise(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                out.push(component);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
