//! `lsdocs-transform-nav`: the plugin as an executable (`run-plugin`).

use std::process::ExitCode;

fn main() -> ExitCode {
    lsdocs_plugin_sdk::main(lsdocs_transform_nav::plugin())
}
