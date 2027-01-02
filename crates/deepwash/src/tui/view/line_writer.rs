use ratatui::text::Span;

pub struct LineWriter {
    pub room: usize,
    pub spans: Vec<Span<'static>>,
}

impl LineWriter {
    pub fn new(room: usize) -> Self {
        Self {
            room,
            spans: Vec::new(),
        }
    }

    pub fn push(&mut self, span: Span<'static>) {
        self.room = self.room.saturating_sub(span.width());
        self.spans.push(span);
    }
}
