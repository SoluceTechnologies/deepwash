use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fs, io};

use clap::{Parser, Subcommand};
use deepwash_bench::{
    TreeSpec, compare_with_one_thread, explore_folder, generate, measure_folder, measure_listing,
    measure_program, measure_project_scan, measure_sampling,
};

#[cfg(target_env = "musl")]
#[global_allocator]
static FAST_WITH_MANY_THREADS: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[derive(Parser)]
#[command(about = "Test data and speed measurements for deepwash")]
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
        #[arg(
            long,
            default_value_t = 0,
            help = "Files of 1 to 4 kB added to one more cache folder, on top of --files"
        )]
        small_files: u64,
        #[arg(value_name = "DIR", help = "Missing or empty folder")]
        folder: PathBuf,
    },
    #[command(about = "Measure PATH without changing it, and print totals, times and memory")]
    Measure {
        #[arg(value_name = "PATH")]
        path: PathBuf,
        #[arg(long, value_parser = parse_positive, help = "One per core by default")]
        threads: Option<usize>,
        #[arg(long, value_parser = parse_positive, default_value = "5")]
        runs: usize,
    },
    #[command(
        about = "Keep the size of every folder of PATH without changing it, and print totals, times and memory"
    )]
    Explore {
        #[arg(value_name = "PATH")]
        path: PathBuf,
        #[arg(long, value_parser = parse_positive, help = "One per core by default")]
        threads: Option<usize>,
        #[arg(long, value_parser = parse_positive, default_value = "5")]
        runs: usize,
    },
    #[command(
        about = "Look for project build output in PATH, treated as a home folder, and time it"
    )]
    Projects {
        #[arg(value_name = "PATH")]
        path: PathBuf,
        #[arg(long, value_parser = parse_positive, help = "One per core by default")]
        threads: Option<usize>,
        #[arg(long, value_parser = parse_positive, default_value = "5")]
        runs: usize,
    },
    #[command(about = "Time the ways of listing the folders of a temporary tree")]
    Listing {
        #[arg(long, help = "Number of regular files in the temporary tree")]
        files: u64,
    },
    #[command(
        about = "Measure the processor time of the state of the computer, read once each second"
    )]
    Sampling {
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..), default_value = "60")]
        seconds: u64,
        #[arg(
            long,
            value_name = "NUMBER",
            help = "Measure this running program instead, such as 'deepwash status' in another terminal. Linux only"
        )]
        program: Option<u32>,
    },
    #[command(
        about = "Compare the parallel walk of a temporary tree with one thread, and fail if it is too slow"
    )]
    Speedup {
        #[arg(long, help = "Number of regular files in the temporary tree")]
        files: u64,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> io::Result<()> {
    match command {
        Command::Generate {
            files,
            seed,
            small_files,
            folder,
        } => {
            let spec = TreeSpec {
                files,
                seed,
                small_files,
            };
            write_tree_and_truth(&folder, &spec)
        }
        Command::Measure {
            path,
            threads,
            runs,
        } => {
            println!("{}", measure_folder(&path, threads, runs)?);
            Ok(())
        }
        Command::Explore {
            path,
            threads,
            runs,
        } => {
            println!("{}", explore_folder(&path, threads, runs)?);
            Ok(())
        }
        Command::Projects {
            path,
            threads,
            runs,
        } => {
            println!("{}", measure_project_scan(&path, threads, runs)?);
            Ok(())
        }
        Command::Listing { files } => measure_listing(files, &mut |part| println!("{part}")),
        Command::Sampling { seconds, program } => {
            let measured = match program {
                Some(number) => measure_program(number, seconds),
                None => measure_sampling(seconds),
            };
            println!("{}", measured?);
            Ok(())
        }
        Command::Speedup { files } => {
            compare_with_one_thread(files, &mut |round| println!("{round}"))
        }
    }
}

fn write_tree_and_truth(folder: &Path, spec: &TreeSpec) -> io::Result<()> {
    let truth = generate(folder, spec)?;
    let truth_path = std::path::absolute(folder)?.with_file_name("truth.json");
    fs::write(truth_path, serde_json::to_vec_pretty(&truth)?)
}

fn parse_positive(text: &str) -> Result<usize, String> {
    match text.parse() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err("expected a whole number of at least 1".to_string()),
    }
}
