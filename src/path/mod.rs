//! Path text: lexical normalisation, the resolution of include paths, and
//! glob patterns.
//!
//! Include paths are text joined as Python's `os.path` joins POSIX paths,
//! never normalised: the text reaches the output through
//! `xacro.abs_filename`, and upstream xacro writes it as it joins it.

use crate::ExpandError;
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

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

/// The directory relative include paths resolve against when the file being
/// expanded is `top` (`None` for string input), as text: `.` for string
/// input, else the directory part of `top`, empty when it has none.
///
/// # Errors
///
/// [`ExpandError::NonUtf8Path`] when `top` is not valid UTF-8.
pub(crate) fn base_of(top: Option<&Path>) -> Result<String, ExpandError> {
    let Some(top) = top else {
        return Ok(".".into());
    };
    let text = top.to_str().ok_or_else(|| ExpandError::NonUtf8Path {
        path: top.to_path_buf(),
    })?;
    Ok(dirname(text).into())
}

/// `spec` as an include resolves it in the file `top` (`None` for string
/// input): itself when it is absolute (starts with `/`), else joined to the
/// directory [`base_of`] names, so `spec` alone when that is empty.
///
/// # Errors
///
/// [`ExpandError::NonUtf8Path`] when `spec` is relative and `top` is not
/// valid UTF-8.
pub(crate) fn resolve(
    spec: &str,
    top: Option<&Path>,
) -> Result<String, ExpandError> {
    if spec.starts_with('/') {
        Ok(spec.into())
    } else {
        Ok(join(&base_of(top)?, spec))
    }
}

/// The directory part of `path`: everything before its last `/`, without
/// trailing slashes unless it is made of slashes only; empty when `path`
/// has no `/`.
fn dirname(path: &str) -> &str {
    let head = path
        .rfind('/')
        .and_then(|at| path.get(..=at))
        .unwrap_or_default();
    let trimmed = head.trim_end_matches('/');
    if trimmed.is_empty() { head } else { trimmed }
}

/// `name` appended to `dir` with one `/` between them unless `dir` is
/// empty or already ends with one.
fn join(
    dir: &str,
    name: &str,
) -> String {
    if dir.is_empty() || dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// Whether `text` holds a glob wildcard: `*`, `?` or `[`.
pub(crate) fn has_wildcard(text: &str) -> bool {
    text.contains(['*', '?', '['])
}

/// The paths, as text, that the glob `pattern` below the literal directory
/// text `dir` matches, sorted by their UTF-8 bytes; `open` turns path text
/// into the path to read.
///
/// `dir` is empty when `pattern` is absolute, or when the file being
/// expanded has no directory part; entries are then listed in `.` and named
/// without it. The part of `pattern` before the `/` that precedes its first
/// wildcard is literal too; after it, each `/`-separated component with a
/// wildcard matches the directory entries [`matches()`] accepts, and each
/// without one names an entry that must exist. An entry whose name starts
/// with `.` matches only a component that starts with `.`; `**` is two `*`,
/// not a recursive wildcard; an entry whose name is not valid UTF-8 never
/// matches; empty components are skipped, except that a `pattern` ending in
/// `/` matches only directories, each with a `/` appended. A directory that
/// does not exist or is not a directory holds no entries.
///
/// # Errors
///
/// [`ExpandError::Io`] when a directory cannot be listed for any other
/// reason.
pub(crate) fn glob(
    dir: &str,
    pattern: &str,
    open: &dyn Fn(&str) -> PathBuf,
) -> Result<Vec<String>, ExpandError> {
    let full = join(dir, pattern);
    let wildcard =
        full.len() - pattern.len() + pattern.find(['*', '?', '[']).unwrap_or(pattern.len());
    let split = full
        .get(..wildcard)
        .and_then(|before| before.rfind('/'))
        .map_or(0, |at| at + 1);
    let (literal, rest) = full.split_at_checked(split).unwrap_or(("", &full));
    let literal = match literal.trim_end_matches('/') {
        "" => literal,
        trimmed => trimmed,
    };
    let components: Vec<&str> = rest.split('/').filter(|part| !part.is_empty()).collect();
    let mut found = vec![literal.to_owned()];
    for (index, component) in components.iter().enumerate() {
        let last = index + 1 == components.len();
        let mut next = Vec::new();
        for parent in &found {
            if has_wildcard(component) {
                let listed = if parent.is_empty() { "." } else { parent };
                for name in entries(&open(listed), !last)? {
                    if (component.starts_with('.') || !name.starts_with('.'))
                        && matches(component, &name)
                    {
                        next.push(join(parent, &name));
                    }
                }
            } else {
                let path = join(parent, component);
                if fs::symlink_metadata(open(&path)).is_ok() {
                    next.push(path);
                }
            }
        }
        found = next;
    }
    if pattern.ends_with('/') {
        found.retain(|path| fs::metadata(open(path)).is_ok_and(|meta| meta.is_dir()));
        for path in &mut found {
            path.push('/');
        }
    }
    found.sort_unstable();
    Ok(found)
}

/// The UTF-8 names of the entries of the directory `path` (only of those
/// that are directories, following symbolic links, when `directories`).
///
/// # Errors
///
/// [`ExpandError::Io`] when `path` exists as a directory but cannot be
/// listed.
fn entries(
    path: &Path,
    directories: bool,
) -> Result<Vec<String>, ExpandError> {
    let io = |error: io::Error| ExpandError::Io {
        path: path.to_path_buf(),
        kind: error.kind(),
    };
    let listing = match fs::read_dir(path) {
        Ok(listing) => listing,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(Vec::new());
        }
        Err(error) => return Err(io(error)),
    };
    let mut names = Vec::new();
    for entry in listing {
        let entry = entry.map_err(io)?;
        if directories && !fs::metadata(entry.path()).is_ok_and(|meta| meta.is_dir()) {
            continue;
        }
        if let Ok(name) = entry.file_name().into_string() {
            names.push(name);
        }
    }
    Ok(names)
}

/// One element of a glob pattern component.
#[derive(Debug, PartialEq, Eq)]
enum Token {
    /// `*`: any run of characters, the empty run included.
    Star,
    /// `?`: any one character.
    Any,
    /// `[…]`: one character in the set, or not in it when negated.
    Set {
        /// Whether the set began with `!`.
        negated: bool,
        /// Inclusive code point ranges; a single character is a range of
        /// one.
        ranges: Vec<(char, char)>,
    },
    /// Any other character, matching itself.
    Literal(char),
}

/// Whether the file name `name` matches the glob pattern component
/// `pattern`, case-sensitively.
///
/// `*` matches any run of characters, `?` any one character, and `[…]` one
/// character of a set: `!` first negates it, a `]` first (after any `!`) is
/// a member, `a-z` is an inclusive range (matching nothing when reversed),
/// and a `-` first or last is a member. A `[` without a closing `]` is a
/// literal `[`.
pub(crate) fn matches(
    pattern: &str,
    name: &str,
) -> bool {
    let tokens = tokens(pattern);
    let name: Vec<char> = name.chars().collect();
    // Greedy matching with backtracking to the last `*`: each `*` extends
    // its run only when what follows fails, so the time is quadratic at
    // worst.
    let (mut t, mut n) = (0, 0);
    let mut backtrack: Option<(usize, usize)> = None;
    loop {
        match (tokens.get(t), name.get(n)) {
            (Some(Token::Star), _) => {
                backtrack = Some((t, n));
                t += 1;
            }
            (Some(token), Some(&c)) if token_matches(token, c) => {
                t += 1;
                n += 1;
            }
            (None, None) => return true,
            _ => match backtrack {
                Some((star, start)) if start < name.len() => {
                    backtrack = Some((star, start + 1));
                    t = star + 1;
                    n = start + 1;
                }
                _ => return false,
            },
        }
    }
}

/// Whether the token `token`, which is not [`Token::Star`], matches `c`.
fn token_matches(
    token: &Token,
    c: char,
) -> bool {
    match token {
        Token::Star | Token::Any => true,
        Token::Literal(literal) => *literal == c,
        Token::Set { negated, ranges } => {
            ranges.iter().any(|(low, high)| (*low..=*high).contains(&c)) != *negated
        }
    }
}

/// The tokens of the glob pattern component `pattern`.
fn tokens(pattern: &str) -> Vec<Token> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        at += 1;
        match c {
            '*' => tokens.push(Token::Star),
            '?' => tokens.push(Token::Any),
            '[' => match set(chars.get(at..).unwrap_or_default()) {
                Some((token, used)) => {
                    tokens.push(token);
                    at += used;
                }
                None => tokens.push(Token::Literal('[')),
            },
            _ => tokens.push(Token::Literal(c)),
        }
    }
    tokens
}

/// The set whose text, after its `[`, starts `chars`, and the number of
/// characters it takes up to and including its `]`; `None` without a
/// closing `]`.
fn set(chars: &[char]) -> Option<(Token, usize)> {
    let negated = chars.first() == Some(&'!');
    let start = usize::from(negated);
    // A `]` right after `[` or `[!` is a member, so the search starts past it.
    let first = start + usize::from(chars.get(start) == Some(&']'));
    let close = first + chars.get(first..)?.iter().position(|&c| c == ']')?;
    let members = chars.get(start..close)?;
    let mut ranges = Vec::new();
    let mut at = 0;
    while let Some(&low) = members.get(at) {
        if let (Some('-'), Some(&high)) = (members.get(at + 1), members.get(at + 2)) {
            ranges.push((low, high));
            at += 3;
        } else {
            ranges.push((low, low));
            at += 1;
        }
    }
    Some((Token::Set { negated, ranges }, close + 1))
}

#[cfg(test)]
mod tests;
