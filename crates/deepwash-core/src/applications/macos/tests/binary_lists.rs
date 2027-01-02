use std::time::{Duration, Instant};

use plist::{Dictionary, Value};

use crate::applications::macos::binary_list::TopDictionary;

fn write(list: &Value) -> Vec<u8> {
    let mut content = Vec::new();
    list.to_writer_binary(&mut content).unwrap();
    content
}

fn describe_draw() -> Vec<u8> {
    let mut list = Dictionary::new();
    list.insert("Other".into(), Value::Array(vec![1.into(), 2.into()]));
    let arguments = vec!["/draw".into(), "--quiet".into()];
    list.insert("Arguments".into(), Value::Array(arguments));
    let inner = Dictionary::from_iter([("/draw", 1)]);
    list.insert("Inner".into(), Value::Dictionary(inner));
    list.insert("Nothing".into(), Value::Array(Vec::new()));
    list.insert("CFBundleIdentifier".into(), "com.acme.draw".into());
    list.insert("Clé".into(), "wide".into());
    list.insert("Name".into(), "Éditeur très long, plus de quinze".into());
    write(&Value::Dictionary(list))
}

#[test]
fn texts_of_the_top_dictionary_are_found() {
    let content = describe_draw();
    let list = TopDictionary::read(&content).unwrap();
    let find = |name| list.find_text(name);
    assert_eq!(find("CFBundleIdentifier").as_deref(), Some("com.acme.draw"));
    assert_eq!(
        find("Name").as_deref(),
        Some("Éditeur très long, plus de quinze")
    );
    assert_eq!(find("Clé").as_deref(), Some("wide"));
    assert_eq!(find("Clè"), None);
    assert_eq!(find("Other"), None);
    assert_eq!(find("Missing"), None);
    let find_first = |name| list.find_first_text(name);
    assert_eq!(find_first("Arguments").as_deref(), Some("/draw"));
    for name in ["Nothing", "Inner", "Other", "Name", "Missing"] {
        assert_eq!(find_first(name), None, "{name}");
    }
}

#[test]
fn a_damaged_list_is_refused_and_never_stops_the_program() {
    let content = describe_draw();
    for length in 0..content.len() {
        if let Some(list) = TopDictionary::read(&content[..length]) {
            list.find_text("Name");
            list.find_first_text("Arguments");
        }
    }
    for place in 0..content.len() {
        for value in [0, 1, 0x1F, 0x6F, 0xDF, 0xFF] {
            let mut damaged = content.clone();
            damaged[place] = value;
            if let Some(list) = TopDictionary::read(&damaged) {
                list.find_text("Name");
                list.find_first_text("Arguments");
            }
        }
    }
    assert!(TopDictionary::read(&write(&Value::Array(Vec::new()))).is_none());
}

#[test]
fn a_list_that_repeats_itself_is_read_without_unfolding_it() {
    let depth: u8 = 100;
    let mut content = b"bplist00".to_vec();
    let mut places = vec![content.len() as u8];
    content.extend([0xD1, 1, 2]);
    places.push(content.len() as u8);
    content.extend([0x51, b'a']);
    for object in 2..depth {
        places.push(content.len() as u8);
        content.extend([0xA2, object + 1, object + 1]);
        if content.len() > 200 {
            break;
        }
    }
    places.push(content.len() as u8);
    content.extend([0x51, b'b']);
    let table = content.len() as u64;
    let count = places.len() as u64;
    content.extend(&places);
    content.extend([0, 0, 0, 0, 0, 0, 1, 1]);
    for number in [count, 0, table] {
        content.extend(number.to_be_bytes());
    }
    let list = TopDictionary::read(&content).unwrap();
    assert_eq!(list.find_text("a"), None);
}

#[test]
fn an_empty_array_has_no_first_text() {
    let content = |array: &[u8]| {
        let mut content = b"bplist00\xD1\x01\x02\x51a".to_vec();
        content.extend(array);
        let table = content.len() as u64;
        content.extend([8, 11, 13, 0, 0, 0, 0, 0, 0, 1, 1]);
        for number in [3, 0, table] {
            content.extend(number.to_be_bytes());
        }
        content
    };
    for (array, expected) in [([0xA1, 1], Some("a")), ([0xA0, 1], None)] {
        let content = content(&array);
        let list = TopDictionary::read(&content).unwrap();
        assert_eq!(list.find_first_text("a").as_deref(), expected);
    }
}

#[test]
fn many_keys_that_name_one_long_text_are_compared_without_copying_it() {
    const KEYS: usize = 200_000;
    const LENGTH: usize = 1_900_000;
    let mut content = b"bplist00".to_vec();
    let top = content.len() as u32;
    content.extend([0xDF, 0x12]);
    content.extend((KEYS as u32).to_be_bytes());
    content.extend(vec![1; 2 * KEYS]);
    let text = content.len() as u32;
    content.extend([0x5F, 0x12]);
    content.extend((LENGTH as u32).to_be_bytes());
    content.extend(vec![b'C'; LENGTH]);
    let table = content.len() as u64;
    content.extend([top.to_be_bytes(), text.to_be_bytes()].concat());
    content.extend([0, 0, 0, 0, 0, 0, 4, 1]);
    for number in [2, 0, table] {
        content.extend(number.to_be_bytes());
    }
    let started = Instant::now();
    let list = TopDictionary::read(&content).unwrap();
    assert_eq!(list.find_text("CFBundleIdentifier"), None);
    assert!(started.elapsed() < Duration::from_secs(1));
}
