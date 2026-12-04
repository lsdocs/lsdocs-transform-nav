//! First-party site navigation plugin.
//!
//! Three hooks, in stage `decorate`: `entries` records each document's
//! title and navigation settings (export `nav-entries`); `tree` builds the
//! site's navigation tree from them once (export `nav-tree`); `apply` gives
//! every document a `nav` metadata entry describing that tree from the
//! page's point of view, which page templates turn into a sidebar and
//! previous/next links:
//!
//! ```json
//! {
//!   "items": [
//!     {"title": "Home", "url": "../index.md"},
//!     {"title": "Guide", "open": true, "children": [
//!       {"title": "Install", "url": "install.md", "current": true}
//!     ]}
//!   ],
//!   "prev": {"title": "Home", "url": "../index.md"},
//!   "next": null
//! }
//! ```
//!
//! The tree follows the source directories. A directory's `index` page
//! (`index.md`, or any `index.*` document) titles and links its section;
//! without one the section is named after the directory. The site's root
//! `index` page comes first. Each linked item has the page's `source` path,
//! from which renderers build the link to its output (`render-html` has a
//! `page_url` template filter for this), and a `url` relative to the
//! current page that points at the source file.
//!
//! If the root `index` page lists its children (`nav_children`), the tree
//! follows those lists instead: the root's children, each page's own
//! children below it, and pages no list names left out. `sphinx-addons`
//! fills `nav_children` from toctrees; front matter can set it too.
//!
//! Front matter:
//!
//! | Key | Meaning |
//! |---|---|
//! | `nav_title` | Title in the navigation, instead of the page title. |
//! | `nav_order` | Sort key among siblings; pages without one come after, by file name. |
//! | `nav_exclude` | `true` leaves the page out of the navigation. |
//! | `nav_children` | The pages below this one, in order: source paths relative to it, or to the source directory with a leading `/`. |

use std::collections::{BTreeMap, BTreeSet};

use lsdocs_plugin_sdk::doctree::Document;
use lsdocs_plugin_sdk::hooks::{
    DocumentOutput, Hook, InspectDocument, PerDocument, ProjectOutput, RunProject, Whole,
};
use lsdocs_plugin_sdk::protocol::Stage;
use lsdocs_plugin_sdk::{Context, Plugin, PluginResult, relative_path};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Each document's navigation settings, written by `entries`.
const NAV_ENTRIES: PerDocument<Entry> = PerDocument::new("nav-entries");

/// The site's navigation tree, written by `tree`.
const NAV_TREE: Whole<Tree> = Whole::new("nav-tree");

/// The plugin, as registered with the host.
pub fn plugin() -> Plugin {
    Plugin::new("transform-nav", env!("CARGO_PKG_VERSION"))
        .hook(
            // The page's title (`nav_title`, else `title`, else its first
            // heading) and navigation settings. Reads `documents` so pages
            // other plugins generate (e.g. a genindex) are covered too.
            Hook::document("entries", Stage::Decorate)
                .reads_metadata(&[
                    "nav_title",
                    "title",
                    "nav_order",
                    "nav_exclude",
                    "nav_children",
                ])
                .reads_documents()
                .writes_export(&NAV_ENTRIES),
            Entries,
        )
        .hook(
            Hook::project("tree", Stage::Decorate)
                .reads_export(&NAV_ENTRIES)
                .writes_export(&NAV_TREE),
            BuildTree,
        )
        .hook(
            Hook::document("apply", Stage::Decorate)
                .reads_export(&NAV_TREE)
                .reads_documents()
                .writes_metadata(&["nav"]),
            Apply,
        )
        .cacheable()
}

/// One document's navigation settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    /// `nav_title`, else the page title, else the source path.
    title: String,
    /// `nav_order`, if it is a number.
    order: Option<f64>,
    /// `nav_exclude`.
    exclude: bool,
    /// `nav_children` as source paths, if it is a list.
    children: Option<Vec<String>>,
}

/// The navigation tree, the same from every page.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Tree {
    /// The site's root `index` page, which leads.
    home: Option<Item>,
    /// The items after it.
    items: Vec<Item>,
}

/// An item of the tree: a page, or a directory without an `index` page.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
    title: String,
    /// The page's source path; none for a directory without an `index`.
    source: Option<String>,
    /// A directory: open when it holds the current page, even without
    /// children. Other items are open only if they have children.
    section: bool,
    children: Vec<Item>,
}

/// Collects each document's [`Entry`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Entries;

impl InspectDocument for Entries {
    async fn run(
        &self,
        doc: &Document,
        out: &mut DocumentOutput,
        _ctx: &Context,
    ) -> PluginResult<()> {
        let meta = |key: &str| doc.metadata.get(key);
        let title = meta("nav_title")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| doc.title())
            .unwrap_or_else(|| doc.source.clone());
        let entry = Entry {
            title,
            order: meta("nav_order").and_then(Value::as_f64),
            exclude: meta("nav_exclude")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            children: meta("nav_children").and_then(Value::as_array).map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(|path| absolute(&doc.source, path))
                    .collect()
            }),
        };
        out.export(&NAV_ENTRIES, entry)
    }
}

/// Builds the [`Tree`] from every document's [`Entry`].
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildTree;

impl RunProject for BuildTree {
    async fn run(&self, out: &mut ProjectOutput, ctx: &Context) -> PluginResult<()> {
        let entries = ctx.read(&NAV_ENTRIES)?;
        out.export(&NAV_TREE, tree(&entries))
    }
}

/// Gives each document its `nav` metadata entry.
#[derive(Debug, Clone, Copy, Default)]
pub struct Apply;

impl InspectDocument for Apply {
    async fn run(
        &self,
        doc: &Document,
        out: &mut DocumentOutput,
        ctx: &Context,
    ) -> PluginResult<()> {
        let tree = ctx.read(&NAV_TREE)?;
        out.set_metadata("nav", nav(&tree, &doc.source))
    }
}

/// The tree of the pages in `entries`.
fn tree(entries: &BTreeMap<String, Entry>) -> Tree {
    let pages = entries
        .iter()
        .filter(|(_, entry)| !entry.exclude)
        .map(|(source, entry)| Page {
            source,
            title: &entry.title,
            order: entry.order,
        })
        .collect::<Vec<_>>();
    let root = Section::build(&pages);
    let listed = root.index.filter(|home| {
        entries
            .get(home.source)
            .and_then(|entry| entry.children.as_ref())
            .is_some_and(|children| !children.is_empty())
    });
    let items = match listed {
        Some(home) => {
            let by_source: BTreeMap<&str, &Page> = pages.iter().map(|p| (p.source, p)).collect();
            let mut seen = BTreeSet::from([home.source]);
            listed_items(home.source, entries, &by_source, &mut seen)
        }
        None => root.items(),
    };
    Tree {
        home: root.index.map(|home| home.item()),
        items,
    }
}

/// The `nav` metadata entry of the page `from`.
fn nav(tree: &Tree, from: &str) -> Value {
    let mut items: Vec<Value> = tree.items.iter().map(|item| render(item, from)).collect();
    // The root index page leads, as the site's home.
    if let Some(home) = &tree.home {
        items.insert(0, render(home, from));
    }
    let mut flat = Vec::new();
    flatten(&items, &mut flat);
    let at = flat.iter().position(|item| item["current"] == true);
    let neighbor = |i: Option<usize>| {
        i.and_then(|i| flat.get(i))
            .map(|item| json!({"title": item["title"], "url": item["url"], "source": item["source"]}))
            .unwrap_or(Value::Null)
    };
    json!({
        "items": items,
        "prev": neighbor(at.and_then(|i| i.checked_sub(1))),
        "next": neighbor(at.map(|i| i + 1)),
    })
}

/// The navigation item of `item`, seen from the page `from`.
fn render(item: &Item, from: &str) -> Value {
    let mut map = Map::new();
    map.insert("title".into(), json!(item.title));
    if let Some(source) = &item.source {
        map.insert("url".into(), json!(relative_path(from, source)));
        map.insert("source".into(), json!(source));
        if source == from {
            map.insert("current".into(), json!(true));
        }
    }
    let children: Vec<Value> = item
        .children
        .iter()
        .map(|child| render(child, from))
        .collect();
    if item.section || !children.is_empty() {
        if map.contains_key("current") || children.iter().any(contains_current) {
            map.insert("open".into(), json!(true));
        }
        if !children.is_empty() {
            map.insert("children".into(), Value::Array(children));
        }
    }
    Value::Object(map)
}

/// A document as the navigation sees it.
#[derive(Debug, Clone, Copy)]
struct Page<'a> {
    source: &'a str,
    title: &'a str,
    order: Option<f64>,
}

impl Page<'_> {
    /// The page's tree item, without children.
    fn item(&self) -> Item {
        Item {
            title: self.title.to_owned(),
            source: Some(self.source.to_owned()),
            section: false,
            children: Vec::new(),
        }
    }
}

/// A directory of the source tree.
#[derive(Debug, Default)]
struct Section<'a> {
    /// The directory's `index` page.
    index: Option<Page<'a>>,
    /// Other pages directly in the directory.
    pages: Vec<Page<'a>>,
    /// Subdirectories, by name.
    dirs: BTreeMap<&'a str, Section<'a>>,
}

impl<'a> Section<'a> {
    fn build(pages: &[Page<'a>]) -> Self {
        let mut root = Section::default();
        for page in pages {
            let mut parts: Vec<&str> = page.source.split('/').collect();
            let file = parts.pop().unwrap_or_default();
            let mut section = &mut root;
            for dir in parts {
                section = section.dirs.entry(dir).or_default();
            }
            let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
            if stem == "index" && section.index.is_none() {
                section.index = Some(*page);
            } else {
                section.pages.push(*page);
            }
        }
        root
    }

    fn order(&self) -> Option<f64> {
        self.index.and_then(|p| p.order)
    }

    /// The section's child items, sorted.
    fn items(&self) -> Vec<Item> {
        // (order, file or directory name, item)
        let mut entries: Vec<(Option<f64>, &str, Item)> = Vec::new();
        for page in &self.pages {
            let name = page.source.rsplit('/').next().unwrap_or(page.source);
            entries.push((page.order, name, page.item()));
        }
        for (name, dir) in &self.dirs {
            let children = dir.items();
            if children.is_empty() && dir.index.is_none() {
                continue;
            }
            let mut item = match &dir.index {
                Some(index) => index.item(),
                None => Item {
                    title: pretty(name),
                    source: None,
                    section: false,
                    children: Vec::new(),
                },
            };
            item.section = true;
            item.children = children;
            entries.push((dir.order(), name, item));
        }
        entries.sort_by(|a, b| {
            let key = |o: Option<f64>| (o.is_none(), o.unwrap_or(0.0));
            let (a_missing, a_order) = key(a.0);
            let (b_missing, b_order) = key(b.0);
            a_missing
                .cmp(&b_missing)
                .then(a_order.total_cmp(&b_order))
                .then(a.1.cmp(b.1))
        });
        entries.into_iter().map(|(_, _, item)| item).collect()
    }
}

/// The items of the pages `parent` lists in `nav_children`, each with the
/// pages it lists below it. A page is listed once, where it is first
/// named.
fn listed_items<'a>(
    parent: &str,
    entries: &'a BTreeMap<String, Entry>,
    pages: &BTreeMap<&'a str, &Page<'a>>,
    seen: &mut BTreeSet<&'a str>,
) -> Vec<Item> {
    let mut items = Vec::new();
    let children = entries
        .get(parent)
        .and_then(|entry| entry.children.as_deref())
        .unwrap_or_default();
    for child in children {
        let Some((&source, page)) = pages.get_key_value(child.as_str()) else {
            continue;
        };
        if !seen.insert(source) {
            continue;
        }
        let mut item = page.item();
        item.children = listed_items(source, entries, pages, seen);
        items.push(item);
    }
    items
}

/// `path` as a source path: relative to the page `from`, or to the source
/// directory with a leading `/`.
fn absolute(from: &str, path: &str) -> String {
    let joined = match path.strip_prefix('/') {
        Some(rest) => rest.to_owned(),
        None => match from.rsplit_once('/') {
            Some((dir, _)) => format!("{dir}/{path}"),
            None => path.to_owned(),
        },
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

fn contains_current(item: &Value) -> bool {
    item["current"] == true || item["open"] == true
}

/// Pages in display order, depth first.
fn flatten<'v>(items: &'v [Value], out: &mut Vec<&'v Value>) {
    for item in items {
        if item.get("url").is_some() {
            out.push(item);
        }
        if let Some(children) = item["children"].as_array() {
            flatten(children, out);
        }
    }
}

/// A directory name as a title: `getting-started` -> `Getting started`.
fn pretty(name: &str) -> String {
    let spaced = name.replace(['-', '_'], " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => spaced,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use lsdocs_plugin_sdk::doctree::{Document, Heading, Node, text};
    use lsdocs_plugin_sdk::testing;

    fn doc(source: &str, title: &str, front: Value) -> Document {
        let mut doc = Document::new(source);
        doc.children = vec![Node::Heading(Heading {
            level: 1,
            children: vec![text(title)],
            ..Heading::default()
        })];
        if let Value::Object(front) = front {
            doc.metadata.extend(front);
        }
        doc
    }

    /// The tree as `title(url)` lines, indented by depth, with `*` on the
    /// current page and `+` on open sections.
    fn outline(items: &Value, depth: usize, out: &mut Vec<String>) {
        for item in items.as_array().unwrap() {
            let mut line = format!("{}{}", "  ".repeat(depth), item["title"].as_str().unwrap());
            if let Some(url) = item["url"].as_str() {
                line.push_str(&format!("({url})"));
            }
            if item["current"] == true {
                line.push('*');
            }
            if item["open"] == true {
                line.push('+');
            }
            out.push(line);
            if let Some(children) = item.get("children") {
                outline(children, depth + 1, out);
            }
        }
    }

    /// The declaration as written down in the PR description: a later change
    /// shows as a diff here.
    #[test]
    fn declares_hooks() {
        let caps = plugin().capabilities();
        assert_eq!(
            serde_json::to_value(&caps.hooks).unwrap(),
            json!([
                {
                    "id": "entries",
                    "scope": "document",
                    "stage": "decorate",
                    "reads": [
                        { "metadata": "nav_title" },
                        { "metadata": "title" },
                        { "metadata": "nav_order" },
                        { "metadata": "nav_exclude" },
                        { "metadata": "nav_children" },
                        { "documents": {} },
                    ],
                    "writes": [{ "export": "nav-entries" }],
                },
                {
                    "id": "tree",
                    "scope": "project",
                    "stage": "decorate",
                    "reads": [{ "export": "nav-entries" }],
                    "writes": [{ "export": "nav-tree" }],
                },
                {
                    "id": "apply",
                    "scope": "document",
                    "stage": "decorate",
                    "reads": [{ "export": "nav-tree" }, { "documents": {} }],
                    "writes": [{ "metadata": "nav" }],
                },
            ])
        );
        assert_eq!(caps.defines, Default::default());
    }

    #[tokio::test]
    async fn builds_a_tree_per_page() {
        let docs = vec![
            doc("index.md", "Welcome", json!({"nav_title": "Home"})),
            doc("about.md", "About", json!({})),
            doc("guide/index.md", "The guide", json!({"nav_order": 1})),
            doc("guide/b-install.md", "Install", json!({"nav_order": 1})),
            doc("guide/a-usage.md", "Usage", json!({"nav_order": 2})),
            doc("guide/z-faq.md", "FAQ", json!({})),
            doc("reference/getting-started/cli.md", "CLI", json!({})),
            doc("secret.md", "Secret", json!({"nav_exclude": true})),
        ];
        let out = testing::run_hooks_in(
            &plugin(),
            &testing::context(&lsdocs_plugin_sdk::Setup::default()),
            docs,
        )
        .await
        .unwrap();
        let (install, _) = &out[3];
        let nav = &install.metadata["nav"];
        let mut lines = Vec::new();
        outline(&nav["items"], 0, &mut lines);
        assert_eq!(
            lines,
            [
                "Home(../index.md)",
                "The guide(index.md)+",
                "  Install(b-install.md)*",
                "  Usage(a-usage.md)",
                "  FAQ(z-faq.md)",
                "About(../about.md)",
                "Reference",
                "  Getting started",
                "    CLI(../reference/getting-started/cli.md)",
            ]
        );
        assert_eq!(
            nav["prev"],
            json!({"title": "The guide", "url": "index.md", "source": "guide/index.md"})
        );
        assert_eq!(nav["next"]["url"], "a-usage.md");

        let (home, _) = &out[0];
        assert_eq!(home.metadata["nav"]["prev"], Value::Null);
        assert_eq!(home.metadata["nav"]["items"][0]["current"], true);
        // Excluded pages still get the navigation, but are not in it.
        let (secret, _) = &out[7];
        assert!(!secret.metadata["nav"].to_string().contains("Secret"));
    }

    #[tokio::test]
    async fn listed_children_replace_the_directories() {
        let docs = vec![
            doc(
                "index.md",
                "Home",
                json!({"nav_children": ["guide/intro.md", "/about.md", "about.md"]}),
            ),
            doc("about.md", "About", json!({})),
            doc(
                "guide/intro.md",
                "Intro",
                json!({"nav_children": ["../ref/deep.md", "missing.md"]}),
            ),
            doc("ref/deep.md", "Deep", json!({})),
            doc("unlisted.md", "Unlisted", json!({})),
        ];
        let out = testing::run_hooks_in(
            &plugin(),
            &testing::context(&lsdocs_plugin_sdk::Setup::default()),
            docs,
        )
        .await
        .unwrap();
        let (deep, _) = &out[3];
        let mut lines = Vec::new();
        outline(&deep.metadata["nav"]["items"], 0, &mut lines);
        assert_eq!(
            lines,
            [
                "Home(../index.md)",
                "Intro(../guide/intro.md)+",
                "  Deep(deep.md)*",
                "About(../about.md)",
            ]
        );
        assert_eq!(deep.metadata["nav"]["prev"]["title"], "Intro");
        assert_eq!(deep.metadata["nav"]["next"]["title"], "About");
    }

    #[test]
    fn pretty_names() {
        assert_eq!(pretty("getting-started"), "Getting started");
        assert_eq!(pretty("api_ref"), "Api ref");
        assert_eq!(pretty("élan"), "Élan");
    }
}
