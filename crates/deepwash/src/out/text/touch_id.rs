use std::path::Path;

use deepwash_core::sanitize::clean_text;
use deepwash_core::touch_id::{Managed, TouchId, TouchIdState};

use super::Painter;
use super::painter::Colour;

const WHERE_IT_WORKS: &str = "Touch ID is asked only in a session of the desktop. Anywhere else, such as over ssh, and when Touch ID fails, sudo asks for the password.\n";
const KEEP_A_ROOT_SHELL: &str = "Open a second terminal, run 'sudo -s' there and keep it open. One wrong line stops sudo for everybody, and this shell can then still correct it.";
const TRY_IT: &str =
    "In the first terminal, run 'sudo -k true'. It must ask, and accept your answer.";

pub fn describe_touch_id(found: &TouchId, painter: Painter) -> String {
    let (sudo, local) = (show(&found.sudo), show(&found.local));
    let state = match &found.state {
        TouchIdState::Off => "off".into(),
        TouchIdState::On => format!("on, in {local}"),
        TouchIdState::OnByAnotherLine(line) => format!(
            "on, in {local}, by a line that is not the one of Apple:\n  {}",
            clean_text(line.as_ref())
        ),
        TouchIdState::OnInSudoItself => {
            format!("on, in {sudo}, which an update of macOS may write again")
        }
    };
    let mut text = format!("Touch ID for sudo: {state}\n{}", list_warnings(found));
    let steps = match &found.state {
        _ if found.managed == Managed::Yes => Vec::new(),
        TouchIdState::Off => list_steps_to_switch_on(found),
        TouchIdState::On => list_steps_to_switch_off(found),
        TouchIdState::OnByAnotherLine(_) | TouchIdState::OnInSudoItself => Vec::new(),
    };
    if !steps.is_empty() {
        let title = match found.state {
            TouchIdState::Off => "To switch it on yourself:",
            _ => "To switch it off yourself:",
        };
        text.push_str(&format!("\n{}\n", painter.paint(Colour::Bold, title)));
    }
    for (index, step) in steps.iter().enumerate() {
        text.push_str(&format!("  {}. {step}\n", index + 1));
    }
    text.push_str(&format!("\n{WHERE_IT_WORKS}Deepwash changed nothing.\n"));
    text
}

fn list_warnings(found: &TouchId) -> String {
    let managed = match found.managed {
        Managed::Yes => {
            "An organisation manages how sudo asks on this Mac. Its own files count, and not the ones named here: ask your administrator."
        }
        Managed::NotKnown => {
            "It is not known whether an organisation manages how sudo asks on this Mac, because its folder cannot be read. If one does, its own files count."
        }
        Managed::No => "",
    };
    let other_rules = format!(
        "{} holds rules that Apple did not write, maybe a second factor. A finger that is accepted skips them all.",
        show(&found.sudo)
    );
    let other_rules = found.skips_other_rules.then_some(other_rules.as_str());
    let warnings = [managed].into_iter().chain(other_rules);
    let warnings = warnings.filter(|warning| !warning.is_empty());
    warnings
        .map(|warning| format!("\nwarning: {warning}\n"))
        .collect()
}

fn list_steps_to_switch_on(found: &TouchId) -> Vec<String> {
    let (local, line) = (show(&found.local), clean_text(found.line_of_apple.as_ref()));
    let active = line.trim_start_matches('#');
    let copy = (!found.is_local_there)
        .then(|| format!("There, run: sudo cp {} {local}", show(&found.template)));
    let edit = if found.has_line_to_uncomment {
        format!(
            "There, open {local} in an editor and take only the '#' away from this line:\n       {line}"
        )
    } else {
        format!(
            "There, open {local} in an editor and add this line at the end, alone on its line:\n       {active}"
        )
    };
    let end = if found.is_local_there {
        "When it works, close the root shell. When it does not, undo the change in the root shell first."
            .to_string()
    } else {
        format!("When it works, close the root shell. When it does not, run there: rm {local}")
    };
    let steps = [
        Some(KEEP_A_ROOT_SHELL.into()),
        copy,
        Some(edit),
        Some(TRY_IT.into()),
        Some(end),
    ];
    steps.into_iter().flatten().collect()
}

fn list_steps_to_switch_off(found: &TouchId) -> Vec<String> {
    let (local, line) = (show(&found.local), clean_text(found.line_of_apple.as_ref()));
    vec![
        KEEP_A_ROOT_SHELL.into(),
        format!("There, open {local} in an editor and put a '#' before the line, so that it reads:\n       {line}"),
        TRY_IT.into(),
        "When it works, close the root shell. When it does not, undo the change in the root shell first.".into(),
    ]
}

fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}
