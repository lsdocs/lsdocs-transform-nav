# lsdocs-transform-nav

First-party site navigation plugin. A plugin of [lsdocs](https://lsdocs.github.io), the documentation processor: what it does and its settings are in [Built-in plugins](https://lsdocs.github.io/plugins/#transform-nav).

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

Source: https://github.com/lsdocs/lsdocs-transform-nav. License: Apache-2.0 OR MIT.
