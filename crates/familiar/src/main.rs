use anyhow::Context;
use clap::Parser;
use familiar::cli::{Cli, run_with_io};
use std::io::Write;

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();
    run_with_io(cli, &mut input, &mut output).context("familiar falló")?;
    output.flush().context("no se pudo escribir la salida")?;
    Ok(())
}
