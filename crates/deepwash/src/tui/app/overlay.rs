use super::App;
use super::keys::Action;
use crate::tui::view;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Help,
    Details,
    Messages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overlay {
    pub kind: OverlayKind,
    pub first_line: usize,
}

impl App {
    pub(super) fn open_overlay(&mut self, kind: OverlayKind) {
        self.overlay = Some(Overlay {
            kind,
            first_line: 0,
        });
    }

    pub(super) fn act_on_overlay(&mut self, action: Action) {
        let page = view::count_lines_of_a_page(self);
        let Some(overlay) = &mut self.overlay else {
            return;
        };
        match action.find_distance(page) {
            Some(distance) => {
                overlay.first_line = overlay.first_line.saturating_add_signed(distance);
            }
            None => {
                self.overlay = None;
                self.pace.note_new_page();
            }
        }
    }
}
