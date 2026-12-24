use super::Size::{self, *};

#[test]
fn sizes_add_to_weakest_certainty() {
    for (left, right, sum) in [
        (Exact(1), Exact(2), Exact(3)),
        (Exact(1), AtLeast(2), AtLeast(3)),
        (Exact(1), Estimated(2), Estimated(3)),
        (Estimated(1), Estimated(2), Estimated(3)),
        (AtLeast(1), Estimated(2), AtLeast(3)),
        (AtLeast(1), AtLeast(2), AtLeast(3)),
        (Exact(5), Unknown, AtLeast(5)),
        (AtLeast(5), Unknown, AtLeast(5)),
        (Estimated(5), Unknown, AtLeast(5)),
        (Unknown, Unknown, Unknown),
        (Exact(u64::MAX), Exact(1), Exact(u64::MAX)),
    ] {
        let both_orders: [Size; 2] = [left + right, right + left];
        assert_eq!(both_orders, [sum, sum], "{left:?} and {right:?}");
    }
}

#[test]
fn leaving_something_out_keeps_the_certainty() {
    for (whole, rest) in [
        (Exact(10), Exact(7)),
        (AtLeast(10), AtLeast(7)),
        (Estimated(10), Estimated(7)),
        (Exact(2), Exact(0)),
        (Unknown, Unknown),
    ] {
        assert_eq!(whole.leave_out(3), rest, "{whole:?}");
    }
}

#[test]
fn an_estimate_of_an_exact_size_is_not_exact_any_more() {
    let sizes = [Exact(1), AtLeast(1), Estimated(1), Unknown];
    let expected = [Estimated(1), AtLeast(1), Estimated(1), Unknown];
    assert_eq!(sizes.map(Size::as_estimate), expected);
}
