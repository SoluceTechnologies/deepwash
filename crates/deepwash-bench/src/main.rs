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
    /// Fill DIR with a fake home folder and write truth.json beside it
    Generate {
        /// Exact number of regular files
        #[arg(long)]
        files: u64,
        #[arg(long)]
        seed: u64,
        /// Missing or empty folder
        dir: PathBuf,
    },
}

fn main() -> io::Result<()> {
    let Command::Generate { files, seed, dir } = Cli::parse().command;
    let truth = generate(&dir, &TreeSpec { files, seed })?;
    // Absolute, so that `.` has a parent too.
    let beside = std::path::absolute(&dir)?.with_file_name("truth.json");
    fs::write(beside, serde_json::to_vec_pretty(&truth)?)
}
