#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub item: usize,
    pub line: usize,
}

pub struct Heights<Measure> {
    pub count: usize,
    pub room: usize,
    pub measure: Measure,
}

impl<Measure: Fn(usize) -> usize> Heights<Measure> {
    pub fn move_from(&self, place: Place, distance: isize) -> Place {
        let lines = distance.unsigned_abs();
        let last = self.find_last_place();
        match distance {
            ..0 if lines >= isize::MAX.unsigned_abs() => Place::default(),
            ..0 => self.go_up(place, lines).min(last),
            isize::MAX => last,
            _ => self.go_down(place, lines, last),
        }
    }

    fn go_up(&self, place: Place, mut lines: usize) -> Place {
        let Place { mut item, mut line } = place;
        while lines > line {
            if item == 0 {
                return Place::default();
            }
            lines -= line;
            item -= 1;
            line = (self.measure)(item);
        }
        line -= lines;
        Place { item, line }
    }

    fn go_down(&self, place: Place, lines: usize, last: Place) -> Place {
        let mut item = place.item;
        let mut line = place.line.saturating_add(lines);
        while item < last.item {
            let height = (self.measure)(item);
            if line < height {
                break;
            }
            line -= height;
            item += 1;
        }
        Place { item, line }.min(last)
    }

    fn find_last_place(&self) -> Place {
        let mut room = self.room;
        for item in (0..self.count).rev() {
            let height = (self.measure)(item);
            if height >= room {
                let line = height - room;
                return Place { item, line };
            }
            room -= height;
        }
        Place::default()
    }
}
