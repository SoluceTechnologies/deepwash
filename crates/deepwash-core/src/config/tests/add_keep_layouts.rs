use super::fixtures::{Sandbox, quote};
use crate::config::{add_keep, load};

const BYTE_ORDER_MARK: char = '\u{feff}';

const LAYOUTS: [&str; 17] = [
    "",
    "# only\n",
    "# only",
    "# top\n\n# second",
    "recent_days = 3",
    "recent_days = 3 # short",
    "# head\n[extra]\nvalue = 1\n",
    "recent_days = 3\n\n[extra]\nvalue = 1",
    "keep = [\n    FIRST,\n]\n",
    "keep = [\n    FIRST # client\n]",
    "keep = [ FIRST ] # client",
    "keep = []",
    "keep = [\n    # nothing yet\n]\n",
    "# head\r\nrecent_days = 3\r\n",
    "keep = [\r\n    FIRST, # client\r\n]\r\n",
    "\u{feff}# head",
    "\u{feff}recent_days = 3\r\nkeep = [FIRST]",
];

fn add_to_layout(layout: &str) -> (Sandbox, String) {
    let sandbox = Sandbox::new();
    let text = layout.replace("FIRST", &quote(&sandbox.path("first")));
    sandbox.write_config(&text);
    let before = load(&sandbox.dirs);
    assert!(before.broken.is_none(), "{layout:?}: {:?}", before.broken);
    let added = sandbox.path("added");

    add_keep(&sandbox.dirs, &added).unwrap();

    let after = load(&sandbox.dirs);
    assert!(after.broken.is_none(), "{layout:?}: {:?}", after.broken);
    let mut expected = before.config;
    expected.keep.push(added);
    assert_eq!(after.config, expected, "{layout:?}");
    assert_eq!(after.warnings, before.warnings, "{layout:?}");
    let written = sandbox.read_config();
    (sandbox, written)
}

#[test]
fn every_layout_gains_the_path_and_keeps_its_comments() {
    for layout in LAYOUTS {
        let (_sandbox, written) = add_to_layout(layout);

        for comment in layout.lines().filter_map(|line| line.split_once('#')) {
            let comment = format!("#{}", comment.1);
            assert!(written.contains(&comment), "{layout:?}: {written:?}");
        }
    }
}

#[test]
fn a_last_comment_without_a_newline_does_not_swallow_the_new_key() {
    let (_sandbox, written) = add_to_layout("# top\n\n# second");

    assert!(
        written.starts_with("# top\n\n# second\nkeep = ["),
        "{written:?}"
    );
}

#[test]
fn line_endings_and_byte_order_mark_are_kept() {
    for layout in LAYOUTS {
        let (_sandbox, written) = add_to_layout(layout);

        assert_eq!(
            written.starts_with(BYTE_ORDER_MARK),
            layout.starts_with(BYTE_ORDER_MARK),
            "{layout:?}: {written:?}"
        );
        let line_count = written.matches('\n').count();
        let windows_line_count = written.matches("\r\n").count();
        let expected_count = if layout.contains("\r\n") {
            line_count
        } else {
            0
        };
        assert_eq!(
            windows_line_count, expected_count,
            "{layout:?}: {written:?}"
        );
    }
}
