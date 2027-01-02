use super::{LeftAlone, Leftover, Leftovers};

#[derive(Default)]
pub(super) struct Findings {
    leftovers: Leftovers,
    mentions: Vec<LeftAlone>,
}

impl Findings {
    pub fn offer(&mut self, leftover: Leftover) {
        let is_known = |known: &Leftover| known.path == leftover.path;
        let is_refused = |refused: &LeftAlone| refused.path == leftover.path;
        let found = &mut self.leftovers.found;
        if !found.iter().any(is_known) && !self.leftovers.left_alone.iter().any(is_refused) {
            found.push(leftover);
        }
    }

    pub fn refuse(&mut self, place: LeftAlone) {
        let found = &mut self.leftovers.found;
        found.retain(|offered| offered.path != place.path);
        add(&mut self.leftovers.left_alone, place);
    }

    pub fn mention(&mut self, place: LeftAlone) {
        add(&mut self.mentions, place);
    }

    pub fn finish(mut self) -> Leftovers {
        for place in self.mentions {
            let mut found = self.leftovers.found.iter();
            if !found.any(|offered| offered.path == place.path) {
                add(&mut self.leftovers.left_alone, place);
            }
        }
        self.leftovers
    }
}

fn add(places: &mut Vec<LeftAlone>, place: LeftAlone) {
    if !places.iter().any(|known| known.path == place.path) {
        places.push(place);
    }
}
