use std::path::Path;
use std::time::{Duration, Instant};

use super::files::{find_value, list_sorted, read_line, read_number};
use super::rest::Rest;
use crate::metrics::{Graphics, Missing, Part, Percent};
use crate::platform::keeper::Keeper;
use crate::sanitize::clean_text;

const CARD: &str = "card";

#[derive(Default)]
pub struct GraphicsReader {
    kept: Keeper<(Graphics, Vec<Missing>)>,
}

impl GraphicsReader {
    pub fn read(
        &mut self,
        folder: &Path,
        now: Instant,
        missing: &mut Vec<Missing>,
    ) -> Vec<Graphics> {
        let entries = list_sorted(folder).unwrap_or_default();
        let cards = entries.iter().filter(|entry| is_card(entry));
        cards
            .map(|card| {
                let (graphics, reasons) = self.kept.read(card, now, || {
                    let rest = Rest::of(&card.join("device"));
                    let mut reasons = Vec::new();
                    let graphics = read_card(card, rest, &mut reasons);
                    ((graphics, reasons), rest.choose_lifetime(Duration::ZERO))
                });
                missing.extend(reasons);
                graphics
            })
            .collect()
    }
}

fn is_card(entry: &Path) -> bool {
    let name = entry.file_name().unwrap_or_default().to_string_lossy();
    let number = name.strip_prefix(CARD);
    number.is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|character| character.is_ascii_digit())
    })
}

fn read_card(card: &Path, rest: Rest, missing: &mut Vec<Missing>) -> Graphics {
    let device = card.join("device");
    let description = read_line(&device.join("uevent")).unwrap_or_default();
    let driver = find_value(&description, "DRIVER").map(|driver| clean_text(driver.as_ref()));
    let name = driver.unwrap_or_else(|| clean_text(card.file_name().unwrap_or_default()));
    if rest == Rest::Asleep {
        let why = format!("The graphics card '{name}' is asleep, and a question would wake it");
        missing.push(Missing::without_failure(Part::Graphics, why));
        return Graphics {
            name,
            busy: None,
            memory_total: None,
            memory_used: None,
        };
    }
    let busy = read_number(&device.join("gpu_busy_percent")).and_then(Percent::new);
    let memory_total = read_number(&device.join("mem_info_vram_total"));
    let memory_used = read_number(&device.join("mem_info_vram_used"));
    if busy.is_none() || memory_total.is_none() || memory_used.is_none() {
        let why = format!("The driver '{name}' does not tell everything about its graphics card");
        missing.push(Missing::new(Part::Graphics, why));
    }
    Graphics {
        name,
        busy,
        memory_total,
        memory_used,
    }
}
