//! The `pdk` command-line tool.

use clap::Parser;

/// Compile pipeline code to an engine-neutral IR, check it and generate the engine files.
#[derive(Debug, Parser)]
#[command(name = "pdk", version)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
