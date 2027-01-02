use deepwash_core::exec::{PolicyChange, TouchId};
use deepwash_core::sanitize::clean_text;

use super::Painter;
use super::painter::Colour;
use crate::commands::TouchIdReport;

const WHERE_IT_WORKS: &str = "Touch ID is asked only in a session of the desktop. Anywhere else, such as over ssh, and when Touch ID fails, sudo asks for the password. The module of Apple decides that:
https://github.com/apple-oss-distributions/pam_modules/blob/main/modules/pam_tid/pam_tid.c
";

pub fn describe_touch_id(report: &TouchIdReport, painter: Painter) -> String {
    let state = match report.state {
        TouchId::Off => "off",
        TouchId::On => "on, written by Deepwash in /etc/pam.d/sudo_local",
        TouchId::OnByHand => "on, but not written by Deepwash, in /etc/pam.d/sudo_local",
        TouchId::OnInSudoItself => {
            "on, in /etc/pam.d/sudo, which an update of macOS may write again"
        }
    };
    let change = report.change.as_ref();
    let change = change.map(|change| describe_change(change, painter));
    format!(
        "Touch ID for sudo: {state}\n\n{}{WHERE_IT_WORKS}\n",
        change.unwrap_or_default()
    )
}

fn describe_change(change: &PolicyChange, painter: Painter) -> String {
    let file = clean_text(change.file.as_os_str());
    let title = format!("The whole new file {file}:");
    let mut text = format!("{}\n", painter.paint(Colour::Bold, &title));
    for line in change.contents.lines() {
        let line = line.replace('\t', "    ");
        text.push_str(&format!("  {}\n", clean_text(line.as_ref())));
    }
    if change.contents.is_empty() {
        text.push_str("  (empty, which has the same effect as no file)\n");
    }
    text.push_str("\nOnly the administrator can change it. These commands write it:\n");
    for command in &change.commands {
        text.push_str(&format!("  {}\n", clean_text(command.as_ref())));
    }
    text.push('\n');
    text
}
