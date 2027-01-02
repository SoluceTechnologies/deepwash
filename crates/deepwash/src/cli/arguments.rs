use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;
use deepwash_core::model::Filters;

use super::values::{read_folder_name, read_size};
use super::{
    AnalyzeArgs, CleanArgs, DockerArgs, InstallerArgs, RulesAction, StatusArgs, UninstallArgs,
};

#[derive(Debug, Parser)]
#[command(
    name = "deepwash",
    version,
    about = "Free disk space by removing what can be rebuilt",
    after_help = "Without a command, deepwash shows an overview of what each tool could free. In a terminal, it opens an interface, as 'clean', 'docker', 'purge', 'installer', 'uninstall', 'analyze' and 'status' do. The interface removes only what was reviewed and confirmed there. As text, nothing is ever removed without --apply. Ctrl-C stops after the items being removed, and a second one leaves at once, without the JSON document."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    #[command(flatten)]
    pub global: Global,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(
        about = "List the caches of your applications and developer tools, or remove them with --apply"
    )]
    Clean(CleanArgs),
    #[command(about = "List the build output of your projects, or remove it with --apply")]
    Purge(PurgeArgs),
    #[command(
        about = "List the unused containers, images and build cache of Docker and Podman, or remove them with --apply"
    )]
    Docker(DockerArgs),
    #[command(
        about = "List the old installers in your download folders, or move them to the Trash with --apply"
    )]
    Installer(InstallerArgs),
    #[command(
        about = "List your applications and what they leave behind, or uninstall the ones you name with --apply"
    )]
    Uninstall(UninstallArgs),
    #[command(about = "Show where the space of a folder goes")]
    Analyze(AnalyzeArgs),
    #[command(about = "Show the state of the computer and what costs it points")]
    Status(StatusArgs),
    #[command(about = "List the caches that Deepwash knows, or explain one of its rules")]
    Rules {
        #[command(subcommand)]
        action: Option<RulesAction>,
    },
    #[command(about = "Show what the previous runs removed")]
    History,
    #[command(about = "Print the completion script of a shell")]
    Completion {
        #[arg(help = "Shell to print the script for")]
        shell: Shell,
    },
    #[command(about = "Show the config file, its problems and the values in use")]
    Config,
    #[command(
        hide = true,
        about = "Remove one thing as the administrator. 'deepwash clean' starts this itself"
    )]
    Elevated {
        #[arg(value_name = "RULE")]
        rule: String,
        #[arg(long, value_name = "FINGERPRINT")]
        expect: String,
    },
}

impl Command {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Clean(_) => "clean",
            Self::Purge(_) => "purge",
            Self::Docker(_) => "docker",
            Self::Installer(_) => "installer",
            Self::Uninstall(_) => "uninstall",
            Self::Analyze(_) => "analyze",
            Self::Status(_) => "status",
            Self::Rules { .. } => "rules",
            Self::History => "history",
            Self::Completion { .. } => "completion",
            Self::Config => "config",
            Self::Elevated { .. } => "elevated",
        }
    }
}

#[derive(Debug, Default, Clone, Args)]
#[command(
    after_help = "The build output of a project in which a program works is left alone. Only programs of your own account are seen: a project used by a web server or by a container looks unused, so add it to the keep list."
)]
pub struct PurgeArgs {
    #[arg(
        help = "Folder to scan [default: 'purge_paths' of the config, or the project folders of your home]"
    )]
    pub path: Option<PathBuf>,
    #[arg(
        long,
        value_name = "NAME",
        value_parser = read_folder_name,
        help = "Also offer folders with this name. In a Git repository, only those that Git ignores. Can be repeated"
    )]
    pub name: Vec<String>,
    #[command(flatten)]
    pub choice: ItemChoice,
}

#[derive(Debug, Default, Clone, Args)]
pub struct ItemChoice {
    #[arg(
        long,
        value_name = "ID,...",
        help = "Select these items too. Give the full path of each item, or its identifier in the JSON document. Can be repeated"
    )]
    pub select: Vec<String>,
    #[arg(
        long,
        value_name = "ID,...",
        help = "Never remove these items, nor anything inside them. Wins over --select. Can be repeated"
    )]
    pub exclude: Vec<String>,
    #[arg(
        long,
        value_name = "SIZE",
        value_parser = read_size,
        help = "Leave out items smaller than this, such as 500M or 1G"
    )]
    pub min_size: Option<u64>,
    #[arg(
        long,
        value_name = "DAYS",
        help = "Leave out items changed more recently than this"
    )]
    pub older_than: Option<u32>,
    #[arg(skip)]
    pub only: Vec<String>,
}

impl ItemChoice {
    pub fn read_filters(&self) -> Filters {
        Filters {
            min_size: self.min_size,
            older_than: self.older_than,
        }
    }
}

#[derive(Debug, Default, Args)]
pub struct Global {
    #[arg(
        long,
        global = true,
        help = "Print one JSON document on standard output"
    )]
    pub json: bool,
    #[arg(
        long,
        global = true,
        help = "Print text instead of opening the interface"
    )]
    pub no_tui: bool,
    #[arg(
        long,
        global = true,
        help = "Only show what would be removed, even with --apply"
    )]
    pub dry_run: bool,
    #[arg(
        long,
        global = true,
        help = "Remove the selected items. It asks first in a terminal, and removes without a question where no terminal can ask, such as in a script"
    )]
    pub apply: bool,
    #[arg(
        short,
        long,
        global = true,
        help = "Do not ask before removing, only with --apply"
    )]
    pub yes: bool,
    #[arg(
        long,
        global = true,
        help = "Remove even when the journal cannot be written, or when the disk is too full to lock the run"
    )]
    pub no_journal: bool,
    #[arg(
        long,
        global = true,
        help = "Print details about the run on standard error, after the interface was left"
    )]
    pub debug: bool,
    #[arg(long, global = true, help = "Print without colours")]
    pub no_color: bool,
}

impl Global {
    pub fn may_remove(&self) -> bool {
        self.apply && !self.dry_run
    }
}
