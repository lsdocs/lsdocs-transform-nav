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

## Known limitations

- Each page's `nav` metadata holds the whole site's tree (the tree itself
  is built once, by the project hook `tree`, and delivered once as the
  export `nav-tree`).
- The first-heading title is read by the `headings` hook, which reads
  `heading` and `text`, so it runs after the hooks that write `text` (or
  `any`). A hook that changes the text of headings while declaring only
  other inline kinds (say, writes `inline_code` alone) is not ordered
  against it.
