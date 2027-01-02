use super::{Colour, ColourClues, Painter};

const WELCOMING: ColourClues = ColourClues {
    is_terminal: true,
    understands_colours: true,
    is_refused_by_option: false,
    is_refused_by_environment: false,
};

fn paint(clues: ColourClues) -> String {
    Painter::choose(clues).paint(Colour::Green, "text")
}

#[test]
fn only_a_terminal_that_nobody_refused_gets_colours() {
    assert_eq!(paint(WELCOMING), "\x1b[32mtext\x1b[0m");
    for clues in [
        ColourClues {
            is_terminal: false,
            ..WELCOMING
        },
        ColourClues {
            understands_colours: false,
            ..WELCOMING
        },
        ColourClues {
            is_refused_by_option: true,
            ..WELCOMING
        },
        ColourClues {
            is_refused_by_environment: true,
            ..WELCOMING
        },
    ] {
        assert_eq!(paint(clues), "text", "{clues:?}");
    }
}
