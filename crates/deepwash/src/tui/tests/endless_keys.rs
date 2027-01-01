use std::thread;
use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::person::Person;
use super::random_events::{RandomNumbers, choose_msg};
use crate::tui::message::{Effect, Message, Screen, Stage};

const WALKS: u64 = 8;
const STEPS_OF_A_WALK: usize = 12_500;

#[derive(Default)]
struct Witness {
    reviewed: Vec<String>,
    confirmed: Vec<String>,
}

impl Witness {
    fn look(&mut self, person: &Person) {
        let Some(removal) = &person.app.removal else {
            self.reviewed.clear();
            self.confirmed.clear();
            return;
        };
        let ticked = removal.approved.findings.iterate_ticked();
        let ticked: Vec<String> = ticked.map(|item| format!("{:?}", item.target)).collect();
        match person.app.stage {
            _ if person.app.is_too_small() => {}
            Stage::Review => {
                self.reviewed = ticked;
                self.confirmed.clear();
            }
            Stage::Confirm if self.reviewed == ticked => self.confirmed = ticked,
            _ => {}
        }
    }

    fn check(&self, effects: &[Effect], key: Option<KeyEvent>) -> bool {
        let [Effect::Apply(approved)] = effects else {
            assert!(
                !effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Apply(_)))
            );
            return false;
        };
        let ticked = approved.findings.iterate_ticked();
        let has_data = approved
            .findings
            .selection
            .has_data(&approved.findings.plan);
        let ticked: Vec<String> = ticked.map(|item| format!("{:?}", item.target)).collect();
        assert!(!ticked.is_empty());
        assert_eq!(self.confirmed, ticked);
        let code = key.expect("only a key removes").code;
        let is_right_key = code == KeyCode::Char('y') || (code == KeyCode::Enter && !has_data);
        assert!(is_right_key, "{code:?}");
        true
    }
}

#[test]
fn no_sequence_of_keys_and_events_breaks_the_way_to_a_removal() {
    let removals: usize = thread::scope(|scope| {
        let start = |seed| scope.spawn(move || walk(seed));
        let walks: Vec<_> = (0..WALKS).map(start).collect();
        walks.into_iter().map(|walk| walk.join().unwrap()).sum()
    });
    assert!(removals > 100, "{removals}");
}

fn walk(seed: u64) -> usize {
    let mut random = RandomNumbers(seed);
    let start = random.choose(&Screen::ALL);
    let mut person = Person::open(start);
    let mut witness = Witness::default();
    let mut removals = 0;
    for _ in 0..STEPS_OF_A_WALK {
        let pause = random.choose(&[0, 20, 400, 1_500, 3_000]);
        person.wait(Duration::from_millis(pause));
        let message = choose_msg(&mut random, &person);
        let key = match &message {
            Message::Key(key, _) => Some(*key),
            _ => None,
        };
        let effects = person.app.update(message);
        removals += usize::from(witness.check(&effects, key));
        witness.look(&person);
        person.draw();
    }
    removals
}
