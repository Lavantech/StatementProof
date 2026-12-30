use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use comrak::nodes::NodeValue;
use comrak::{Anchorizer, Arena, Options, parse_document};

struct Document {
    links: Vec<String>,
    anchors: BTreeSet<String>,
}

#[test]
fn every_link_between_the_documents_leads_somewhere() {
    let documents = documents();

    let broken: Vec<_> = documents
        .iter()
        .flat_map(|(path, document)| document.links.iter().map(move |link| (path, link)))
        .filter(|(path, link)| !leads_somewhere(&documents, path, link))
        .collect();

    assert!(broken.is_empty(), "broken links: {broken:#?}");
}

#[test]
fn the_start_page_names_every_guide() {
    let documents = documents();
    let start = Path::new("docs/README.md");
    let named: BTreeSet<_> = documents[start]
        .links
        .iter()
        .map(|link| target(start, link).0)
        .collect();

    let forgotten: Vec<_> = documents
        .keys()
        .filter(|path| path.starts_with("docs") && *path != start && !named.contains(*path))
        .collect();

    assert!(forgotten.is_empty(), "not on the start page: {forgotten:?}");
}

fn leads_somewhere(documents: &BTreeMap<PathBuf, Document>, from: &Path, link: &str) -> bool {
    let (path, anchor) = target(from, link);
    match (documents.get(&path), anchor) {
        (Some(document), Some(anchor)) => document.anchors.contains(&anchor),
        (_, None) => root().join(path).exists(),
        (None, Some(_)) => false,
    }
}

fn target(from: &Path, link: &str) -> (PathBuf, Option<String>) {
    let (path, anchor) = match link.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.to_owned())),
        None => (link, None),
    };
    if path.is_empty() {
        return (from.to_owned(), anchor);
    }
    let mut target = from.parent().unwrap().to_owned();
    for step in Path::new(path).components() {
        match step {
            Component::ParentDir => assert!(target.pop(), "{link} leaves the repository"),
            step => target.push(step),
        }
    }
    (target, anchor)
}

fn documents() -> BTreeMap<PathBuf, Document> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root().join("docs"), root().join(".github")];
    let mut files = entries(&root());
    while let Some(folder) = folders.pop() {
        for entry in entries(&folder) {
            if entry.is_dir() {
                folders.push(entry);
            } else {
                files.push(entry);
            }
        }
    }
    for file in files {
        if file.extension().is_some_and(|extension| extension == "md") {
            let path = file.strip_prefix(root()).unwrap().to_owned();
            found.insert(path, read(&fs::read_to_string(&file).unwrap()));
        }
    }
    assert!(found.contains_key(Path::new("README.md")));
    found
}

fn read(text: &str) -> Document {
    let mut options = Options::default();
    options.extension.table = true;
    let arena = Arena::new();
    let mut anchorizer = Anchorizer::new();
    let mut document = Document {
        links: Vec::new(),
        anchors: BTreeSet::new(),
    };
    for node in parse_document(&arena, text, &options).descendants() {
        match &node.data().value {
            NodeValue::Heading(_) => {
                document
                    .anchors
                    .insert(anchorizer.anchorize(&node.collect_text()));
            }
            NodeValue::Link(link) | NodeValue::Image(link) if !link.url.contains("://") => {
                document.links.push(link.url.clone());
            }
            _ => {}
        }
    }
    document
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}
