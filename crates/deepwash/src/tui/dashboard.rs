use crate::commands::Sample;

#[derive(Debug, Default)]
pub struct Dashboard {
    pub latest: Option<Sample>,
    pub first_line: usize,
}

impl Dashboard {
    pub fn take(&mut self, sample: Sample) {
        if sample.snapshot.is_complete {
            self.latest = Some(sample);
        }
    }

    pub fn scroll(&mut self, distance: isize) {
        self.first_line = self.first_line.saturating_add_signed(distance);
    }
}
