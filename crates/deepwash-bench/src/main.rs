use clap::{Parser, Subcommand};
use deepwash_bench::{TreeSpec, generate};
use std::path::PathBuf;
use std::{fs, io};

#[derive(Parser)]
#[command(about = "Test data for deepwash")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Fill DIR with a fake home folder and write truth.json beside it")]
    Generate {
        #[arg(long, help = "Exact number of regular files")]
        files: u64,
        #[arg(long)]
        seed: u64,
        #[arg(value_name = "DIR", help = "Missing or empty folder")]
        folder: PathBuf,
    },
}

fn main() -> io::Result<()> {
    let Command::Generate {
        files,
        seed,
        folder,
    } = Cli::parse().command;
    let truth = generate(&folder, &TreeSpec { files, seed })?;
    let truth_path = std::path::absolute(&folder)?.with_file_name("truth.json");
    fs::write(truth_path, serde_json::to_vec_pretty(&truth)?)
}
