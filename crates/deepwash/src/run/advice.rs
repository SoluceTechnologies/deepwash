use deepwash_core::exec::EngineError;
use deepwash_core::providers::docker::EngineKind;

use super::EngineSummary;
use crate::exit::NOT_AVAILABLE;

pub const NOT_RUNNING: &str = "not running";
const RUNTIME_FOLDER_OF_A_USER: &str = "/run/user/";

pub fn explain_problem(error: &EngineError, engine: &EngineSummary, system: &str) -> String {
    let advice = match error {
        EngineError::NotRunning { .. } if engine.is_local => {
            format!(
                ". Deepwash never starts an engine: {}",
                advise_to_start(engine, system)
            )
        }
        EngineError::NotRunning { .. } => {
            ". This engine is on another computer: check the address, and that it runs there".into()
        }
        EngineError::PermissionDenied { .. } if engine.is_local && system != "windows" => {
            advise_to_use_sudo(system)
        }
        _ => String::new(),
    };
    let problem = format!("{error}{advice}");
    if engine.name == engine.address {
        problem
    } else {
        format!("{}: {problem}", engine.describe())
    }
}

pub fn say_in_short(error: &EngineError) -> &'static str {
    match error {
        EngineError::NotRunning { .. } => NOT_RUNNING,
        EngineError::PermissionDenied { .. } => "no permission",
        EngineError::TooSlow { .. } => "does not answer",
        _ => NOT_AVAILABLE,
    }
}

pub fn say_all_in_short(problems: &[&'static str]) -> &'static str {
    match problems {
        [first, others @ ..] if others.iter().all(|other| other == first) => first,
        _ => NOT_AVAILABLE,
    }
}

fn advise_to_use_sudo(system: &str) -> String {
    let settings = if system == "linux" {
        ". There it reads the settings and contexts of root, not yours, so give your ages with --stopped-older-than and --cache-older-than"
    } else {
        ""
    };
    format!(
        ". To use it only this time, run 'sudo deepwash docker', and see what it removed with 'sudo deepwash history'{settings}"
    )
}

pub fn advise_to_start_any(system: &str) -> &'static str {
    match system {
        "linux" => {
            "start Docker with 'sudo systemctl start docker', or Podman with 'systemctl --user start podman.socket'"
        }
        "macos" => {
            "open Docker Desktop or OrbStack, or run 'colima start' or 'podman machine start'"
        }
        _ => "open Docker Desktop, or run 'podman machine start'",
    }
}

fn advise_to_start(engine: &EngineSummary, system: &str) -> &'static str {
    let address = engine.address.as_str();
    let belongs_to_a_user = address.contains(RUNTIME_FOLDER_OF_A_USER);
    match (system, engine.kind) {
        _ if address.contains("/.colima/") => "run 'colima start'",
        _ if address.contains("/.orbstack/") => "open OrbStack",
        ("linux", _) if address.contains("/.docker/desktop/") => {
            "run 'systemctl --user start docker-desktop'"
        }
        ("linux", EngineKind::Podman) if belongs_to_a_user => {
            "run 'systemctl --user start podman.socket'"
        }
        ("linux", EngineKind::Podman) => "run 'sudo systemctl start podman.socket'",
        ("linux", EngineKind::Docker) if belongs_to_a_user => "run 'systemctl --user start docker'",
        ("linux", EngineKind::Docker) => "run 'sudo systemctl start docker'",
        (_, EngineKind::Podman) => "run 'podman machine start'",
        ("macos", EngineKind::Docker) => advise_to_start_any(system),
        (_, EngineKind::Docker) => "open Docker Desktop",
    }
}

pub fn explain_disk_file(engine: &EngineSummary, system: &str) -> Option<String> {
    let address = engine.address.as_str();
    let is_lima = ["/.colima/", "/.lima/"].iter();
    let is_lima = is_lima.into_iter().any(|folder| address.contains(folder));
    let is_desktop = address.contains("/.docker/desktop/");
    let runs_in_a_machine = system != "linux" || is_lima || is_desktop;
    if !engine.is_local || !runs_in_a_machine {
        return None;
    }
    let next_step = match (system, engine.kind) {
        _ if address.contains("/.colima/") => "'colima ssh -- sudo fstrim -a' gives it back",
        ("windows", _) => {
            "after 'wsl --shutdown', compact its virtual disk with 'Optimize-VHD' or 'diskpart'"
        }
        (_, EngineKind::Podman) => "'podman machine ssh sudo fstrim -a' gives it back",
        _ => "the disk settings of the program that runs the engine show its size",
    };
    Some(format!(
        "this engine runs in a virtual machine, so the file that holds its disk may not shrink by what is removed: {next_step}"
    ))
}
