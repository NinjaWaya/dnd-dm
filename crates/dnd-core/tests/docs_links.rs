//! The README and the files in `docs/` point at things that exist: every
//! relative link and picture (`[text](docs/MAPS.md)`, `<img src="...">`,
//! `#a-heading`), and every repository path written in backticks
//! (`crates/dnd-core/src/sheet.rs` in "Where things live"), so moving or
//! renaming a file fails CI instead of leaving the docs pointing nowhere.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn markdown_files() -> Vec<PathBuf> {
    let mut out = vec![repo().join("README.md")];
    let mut docs: Vec<PathBuf> = std::fs::read_dir(repo().join("docs"))
        .expect("docs/ is missing")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "md").unwrap_or(false))
        .collect();
    docs.sort();
    out.extend(docs);
    out
}

/// The text of a markdown file with fenced code blocks blanked out (examples
/// in them aren't links), one entry per line, numbered from 1.
fn prose_lines(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push((i + 1, line.to_string()));
        }
    }
    out
}

/// GitHub's anchor for a heading: lower case, punctuation dropped, spaces to hyphens.
fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// Every anchor a markdown file has, with GitHub's -1, -2 for repeated headings.
fn anchors(path: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut out = BTreeSet::new();
    for (_, line) in prose_lines(&text) {
        let t = line.trim_start();
        if !t.starts_with('#') {
            continue;
        }
        let heading = t.trim_start_matches('#');
        if !heading.starts_with(' ') {
            continue;
        }
        let base = slug(&heading.replace('`', ""));
        let mut s = base.clone();
        let mut n = 0;
        while out.contains(&s) {
            n += 1;
            s = format!("{base}-{n}");
        }
        out.insert(s);
    }
    out
}

/// Link targets on a line: `](target)`, `src="target"` and `href="target"`.
fn targets(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(i) = rest.find("](") {
        rest = &rest[i + 2..];
        if let Some(end) = rest.find(')') {
            // `[x](path "title")`: the path is the first word
            out.push(rest[..end].split_whitespace().next().unwrap_or("").to_string());
            rest = &rest[end..];
        }
    }
    for attr in ["src=\"", "href=\""] {
        let mut rest = line;
        while let Some(i) = rest.find(attr) {
            rest = &rest[i + attr.len()..];
            if let Some(end) = rest.find('"') {
                out.push(rest[..end].to_string());
                rest = &rest[end..];
            }
        }
    }
    out
}

/// Inline code spans that name a file or folder in the repository.
fn code_paths(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let parts: Vec<&str> = line.split('`').collect();
    // odd-numbered pieces are inside backticks
    for code in parts.iter().skip(1).step_by(2) {
        let looks_like_path = ["crates/", "docs/", "content/"].iter().any(|p| code.starts_with(p))
            && code.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c));
        if looks_like_path {
            out.push(code.to_string());
        }
    }
    out
}

#[test]
fn docs_links_and_paths_point_at_files_that_exist() {
    let mut broken = Vec::new();
    for md in markdown_files() {
        let text = std::fs::read_to_string(&md).unwrap();
        let name = md.strip_prefix(repo()).unwrap_or(&md).display().to_string();
        let dir = md.parent().unwrap().to_path_buf();
        for (n, line) in prose_lines(&text) {
            for t in targets(&line) {
                if t.is_empty() || t.contains("://") || t.starts_with("mailto:") {
                    continue;
                }
                let (file, anchor) = match t.split_once('#') {
                    Some((f, a)) => (f.to_string(), Some(a.to_string())),
                    None => (t.clone(), None),
                };
                let target = if file.is_empty() { md.clone() } else { dir.join(&file) };
                if !target.exists() {
                    broken.push(format!("{name}:{n}: {t} (no such file)"));
                    continue;
                }
                if let Some(a) = anchor {
                    let is_md = target.extension().map(|x| x == "md").unwrap_or(false);
                    if is_md && !anchors(&target).contains(&a) {
                        broken.push(format!("{name}:{n}: {t} (no heading with that anchor)"));
                    }
                }
            }
            for p in code_paths(&line) {
                if !repo().join(&p).exists() {
                    broken.push(format!("{name}:{n}: `{p}` (no such file or folder)"));
                }
            }
        }
    }
    assert!(broken.is_empty(), "the docs point at things that don't exist:\n{}", broken.join("\n"));
}

#[test]
fn slugs_match_github() {
    assert_eq!(slug("Try it"), "try-it");
    assert_eq!(slug("A practice table (playing a fight without a DM)"), "a-practice-table-playing-a-fight-without-a-dm");
    assert_eq!(slug("The look (both apps)"), "the-look-both-apps");
}
