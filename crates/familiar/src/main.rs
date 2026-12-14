use anyhow::Context;
use clap::Parser;
use familiar::cli::{Cli, run};

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let output = run(cli).context("familiar falló")?;
    print!("{output}");
    Ok(())
}
