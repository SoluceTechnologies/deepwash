use super::CancelToken;

#[test]
fn cancel_is_seen_by_clones_on_other_threads() {
    let token = CancelToken::new();
    let clone = token.clone();
    assert!(!token.is_cancelled());
    std::thread::spawn(move || clone.cancel()).join().unwrap();
    assert!(token.is_cancelled());
}
