use std::{
    io::{self, Read},
    process,
};

use clap::{ArgGroup, Parser};
use kum::{run_script, run_script_with_delimiter};

#[derive(Debug, Parser)]
#[command(
    name = "kum",
    about = "Run a kum script for each row read from standard input.",
    group(ArgGroup::new("script_input").required(true).args(["script", "script_flag"]))
)]
struct Cli {
    /// Script to execute.
    #[arg(value_name = "SCRIPT")]
    script: Option<String>,

    /// Provide the script using a flag instead of a positional argument.
    #[arg(short = 'e', long = "script", value_name = "SCRIPT")]
    script_flag: Option<String>,

    /// Field delimiter (defaults to whitespace).
    #[arg(short, long, value_name = "CHAR", value_parser = clap::value_parser!(char))]
    delimiter: Option<char>,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("kum: {error}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let script = cli
        .script
        .as_deref()
        .or(cli.script_flag.as_deref())
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "a script argument is required")
        })?;
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;

    let result = match cli.delimiter {
        Some(delimiter) => run_script_with_delimiter(script, &input, delimiter),
        None => run_script(script, &input),
    }
    .map_err(|error| io::Error::other(format!("{error:?}")))?;
    for line in result.output {
        println!("{line}");
    }
    Ok(())
}
