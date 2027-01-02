use std::collections::VecDeque;
use std::io;

use super::fixtures::{EVERYTHING, ONLY_AN_ERROR, encode_entry};
use crate::platform::bulk_listing::visit::{BulkOutcome, visit_entries};

type Answer = Result<Vec<Vec<u8>>, io::ErrorKind>;

fn visit_answers(answers: Vec<Answer>) -> (io::Result<BulkOutcome>, Vec<String>) {
    let mut answers = VecDeque::from(answers);
    let mut names = Vec::new();
    let outcome = visit_entries(
        &mut |buffer| {
            let entries = answers.pop_front().expect("the listing was over")?;
            let bytes = entries.concat();
            buffer[..bytes.len()].copy_from_slice(&bytes);
            Ok(entries.len())
        },
        &mut |entry| names.push(String::from_utf8(entry.name.to_vec()).unwrap()),
    );
    assert!(outcome.is_err() || answers.is_empty());
    (outcome, names)
}

#[test]
fn a_listing_goes_on_until_the_system_has_nothing_left() {
    let (outcome, names) = visit_answers(vec![
        Ok(vec![
            encode_entry("first-name", &EVERYTHING),
            encode_entry("second", &ONLY_AN_ERROR),
        ]),
        Ok(vec![encode_entry("third", &EVERYTHING)]),
        Ok(Vec::new()),
    ]);
    assert_eq!(outcome.unwrap(), BulkOutcome::Complete);
    assert_eq!(names, ["first-name", "second", "third"]);
}

#[test]
fn an_empty_folder_is_complete() {
    let (outcome, names) = visit_answers(vec![Ok(Vec::new())]);
    assert_eq!(outcome.unwrap(), BulkOutcome::Complete);
    assert!(names.is_empty());
}

#[test]
fn a_refused_first_call_lists_nothing() {
    for error in [
        io::ErrorKind::Unsupported,
        io::ErrorKind::InvalidInput,
        io::ErrorKind::PermissionDenied,
    ] {
        let (outcome, names) = visit_answers(vec![Err(error)]);
        assert_eq!(outcome.unwrap(), BulkOutcome::NotStarted);
        assert!(names.is_empty());
    }
}

#[test]
fn a_failure_in_the_middle_is_not_the_end() {
    for error in [io::ErrorKind::Unsupported, io::ErrorKind::Other] {
        let (outcome, names) = visit_answers(vec![
            Ok(vec![encode_entry("first", &EVERYTHING)]),
            Err(error),
        ]);
        assert_eq!(outcome.unwrap_err().kind(), error);
        assert_eq!(names, ["first"]);
    }
}

fn answer_with_a_damaged_entry() -> Answer {
    Ok(vec![encode_entry("lost", &EVERYTHING), vec![0; 32]])
}

#[test]
fn a_damaged_first_answer_lists_nothing() {
    let (outcome, names) = visit_answers(vec![answer_with_a_damaged_entry()]);
    assert_eq!(outcome.unwrap(), BulkOutcome::NotStarted);
    assert!(names.is_empty());
}

#[test]
fn a_damaged_later_answer_is_an_error() {
    let (outcome, names) = visit_answers(vec![
        Ok(vec![encode_entry("first", &EVERYTHING)]),
        answer_with_a_damaged_entry(),
    ]);
    assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(names, ["first"]);
}

#[test]
fn the_folder_itself_and_its_parent_are_left_out() {
    let (_, names) = visit_answers(vec![
        Ok([".", "..", "...", ".hidden"]
            .map(|name| encode_entry(name, &EVERYTHING))
            .to_vec()),
        Ok(Vec::new()),
    ]);
    assert_eq!(names, ["...", ".hidden"]);
}
