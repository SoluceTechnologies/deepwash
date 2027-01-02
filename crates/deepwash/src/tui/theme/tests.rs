use deepwash_core::config::{Config, ThemeChoice};
use ratatui::style::Color;

use super::palette::{CURSOR, ON_BOTH, ON_CURSOR, ON_DARK, ON_LIGHT, Shade, Shades};
use super::{Theme, ThemeClues};

const READABLE: f64 = 4.5;
const READABLE_IN_256_COLOURS: f64 = 3.9;
const BLACK: u32 = 0;
const WHITE: u32 = 0xff_ffff;

fn measure_light(colour: u32) -> f64 {
    let channels = [colour >> 16, colour >> 8, colour].map(|channel| {
        let channel = f64::from(channel & 0xff) / 255.0;
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2]
}

fn compare(first: u32, second: u32) -> f64 {
    let (first, second) = (measure_light(first), measure_light(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

fn mix_indexed(index: u8) -> u32 {
    let index = u32::from(index);
    if index >= 232 {
        return (8 + 10 * (index - 232)) * 0x01_0101;
    }
    let level = |step: u32| if step == 0 { 0 } else { 55 + 40 * step };
    let place = index - 16;
    (level(place / 36) << 16) | (level(place / 6 % 6) << 8) | level(place % 6)
}

fn list_shades(shades: Shades) -> [Shade; 5] {
    [
        shades.accent,
        shades.size,
        shades.danger,
        shades.success,
        shades.faint,
    ]
}

#[test]
fn every_colour_can_be_read_on_its_background() {
    let cases = [
        (ON_DARK, vec![BLACK, 0x28_2c34]),
        (ON_LIGHT, vec![WHITE, 0xfd_f6e3]),
        (ON_BOTH, vec![BLACK, WHITE]),
    ];
    for (shades, backgrounds) in cases {
        for (shade, background) in list_shades(shades)
            .into_iter()
            .flat_map(|shade| backgrounds.iter().map(move |colour| (shade, *colour)))
        {
            let exact = compare(shade.red_green_blue, background);
            assert!(exact >= READABLE, "{shade:x?} on {background:x}: {exact}");
            let indexed = compare(mix_indexed(shade.index), background);
            assert!(
                indexed >= READABLE_IN_256_COLOURS,
                "{shade:x?} on {background:x}: {indexed}"
            );
        }
    }
    let on_cursor = compare(CURSOR.red_green_blue, ON_CURSOR.red_green_blue);
    let on_indexed_cursor = compare(mix_indexed(CURSOR.index), mix_indexed(ON_CURSOR.index));
    assert!(on_cursor >= READABLE && on_indexed_cursor >= READABLE);
}

fn choose(change: impl FnOnce(&mut ThemeClues)) -> Theme {
    let mut clues = ThemeClues {
        terminal: "xterm-256color".into(),
        character_set: "en_GB.UTF-8".into(),
        ..ThemeClues::default()
    };
    change(&mut clues);
    clues.choose_theme(&Config::default())
}

#[test]
fn the_terminal_chooses_the_colours() {
    let find = |theme: Theme| theme.palette.accent.fg;
    assert_eq!(find(choose(|_| {})), Some(Color::Indexed(30)));
    let exact = choose(|clues| clues.colour_support = "truecolor".into());
    assert_eq!(find(exact), Some(Color::Rgb(0, 0x84, 0x84)));
    let plain = choose(|clues| clues.terminal = "xterm".into());
    assert_eq!(find(plain), Some(Color::Cyan));
    let refused = choose(|clues| clues.is_colour_refused = true);
    assert_eq!(find(refused.clone()), None);
    assert!(!refused.is_animated);
    let windows = choose(|clues| {
        clues.is_windows = true;
        clues.character_set = String::new();
    });
    assert!(matches!(find(windows.clone()), Some(Color::Rgb(..))));
    assert!(!windows.symbols.is_ascii);
}

#[test]
fn the_background_is_guessed_or_taken_from_the_config() {
    let find = |clues: ThemeClues, theme| {
        let config = Config {
            theme,
            ..Config::default()
        };
        clues.choose_theme(&config).palette.accent.fg
    };
    let clues = |colours: &str| ThemeClues {
        terminal: "xterm-256color".into(),
        foreground_and_background: colours.into(),
        ..ThemeClues::default()
    };
    let (dark, light) = (Some(Color::Indexed(80)), Some(Color::Indexed(24)));
    assert_eq!(find(clues("15;0"), ThemeChoice::Auto), dark);
    assert_eq!(find(clues("0;default;15"), ThemeChoice::Auto), light);
    assert_eq!(find(clues("15;0"), ThemeChoice::Light), light);
    assert_eq!(find(clues(""), ThemeChoice::Dark), dark);
}

#[test]
fn a_locale_that_is_not_utf_8_gets_ascii() {
    for (locale, is_ascii) in [
        ("fr_FR.UTF-8", false),
        ("C.utf8", false),
        ("C", true),
        ("", true),
        ("en_US.ISO-8859-1", true),
    ] {
        let theme = choose(|clues| clues.character_set = locale.into());
        assert_eq!(theme.symbols.is_ascii, is_ascii, "{locale}");
    }
}

#[test]
fn reduced_motion_stops_the_animation() {
    let clues = ThemeClues {
        terminal: "xterm-256color".into(),
        ..ThemeClues::default()
    };
    let config = Config {
        reduced_motion: true,
        ..Config::default()
    };
    assert!(!clues.choose_theme(&config).is_animated);
    assert!(clues.choose_theme(&Config::default()).is_animated);
}

#[test]
fn sixteen_colours_on_a_light_background_use_no_pale_one() {
    let choose_for = |theme| {
        let clues = ThemeClues {
            terminal: "xterm".into(),
            ..ThemeClues::default()
        };
        let config = Config {
            theme,
            ..Config::default()
        };
        clues.choose_theme(&config).palette
    };
    let light = choose_for(ThemeChoice::Light);
    let pale = [Color::Yellow, Color::Cyan, Color::Green];
    for style in [light.accent, light.title, light.size, light.success] {
        assert!(
            style.fg.is_none_or(|colour| !pale.contains(&colour)),
            "{style:?}"
        );
    }
    assert_eq!(choose_for(ThemeChoice::Dark).size.fg, Some(Color::Yellow));
}
