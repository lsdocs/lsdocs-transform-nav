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
- The `entries` hook falls back to a page's first heading for its title,
  but does not declare reading `heading` (or the inline kinds in it):
  naming a node kind in `reads` would stop the host from sending it
  documents without one, and those pages would drop out of the
  navigation. A hook unrelated to the nav that rewrites heading text is
  therefore not ordered against `entries`.

## TODO

- [ ] Declare reads `documents` on `entries` and `apply` once the SDK's
  `Hook` builder can, so generated documents (sphinx-addons' `genindex`)
  keep reaching them after sphinx-addons is ported. Today they do only
  because sphinx-addons' legacy hooks relate to every hook.
