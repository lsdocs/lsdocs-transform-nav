# lsdocs-transform-nav

Part of [lsdocs](https://github.com/lsdocs), a documentation processor
built on an LSP-style protocol, whose parsers, transformers and renderers
are plugins.

`crates/transform-nav` (`lsdocs-transform-nav`, builtin `transform-nav`):
each page's navigation tree (from the source directories, `nav_title`,
`nav_order`, `nav_exclude`, `nav_children` front matter) and
previous/next links, in its `nav` metadata.

Its settings and behavior are described in the lsdocs documentation
(https://lsdocs.github.io, "transform-nav").

## The executable

lsdocs has the plugin built in. The `lsdocs-transform-nav` executable is the same
plugin on its own, for a version other than the one built into lsdocs:
install it with `cargo binstall lsdocs-transform-nav`, `pip install lsdocs-transform-nav` or
`npm install -g @lsdocs/transform-nav`, then use it in place of the
built-in with

```toml
[[plugins]]
name = "transform-nav"
command = ["lsdocs-transform-nav", "run-plugin"]
```

It has no commands of its own; `--version` prints the plugin's version
and protocol version.

## Known limitations

- Each page's `nav` metadata holds the whole site's tree (the tree itself
  is built once, by the project hook `tree`, and delivered once as the
  collection `nav-tree`).
- The first-heading title is read by the `headings` hook, which reads
  `heading` and the inline kinds the title text comes from (`text`,
  `inline_code`, `image`), so it runs after the hooks that write them (or
  every node). A hook that changes heading text through other nodes without
  declaring any of these kinds is not ordered against it.
- The collections `nav-entries`, `nav-headings` and `nav-tree` are
  global to the project: two configured instances of the plugin would
  write to the same ones (the first entry for a page, and the first tree,
  is used), and both would write the metadata `nav` anyway.
