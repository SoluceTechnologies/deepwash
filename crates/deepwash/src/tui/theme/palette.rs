use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    None,
    Sixteen,
    Indexed,
    True,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    Dark,
    Light,
    Unknown,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Shade {
    pub(super) red_green_blue: u32,
    pub(super) index: u8,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Shades {
    pub(super) accent: Shade,
    pub(super) size: Shade,
    pub(super) danger: Shade,
    pub(super) success: Shade,
    pub(super) faint: Shade,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub accent: Style,
    pub title: Style,
    pub size: Style,
    pub danger: Style,
    pub success: Style,
    pub faint: Style,
    pub cursor: Style,
}

const fn mix(red_green_blue: u32, index: u8) -> Shade {
    Shade {
        red_green_blue,
        index,
    }
}

pub(super) const ON_DARK: Shades = Shades {
    accent: mix(0x4f_d1c5, 80),
    size: mix(0xf2_c14e, 221),
    danger: mix(0xff_7a70, 210),
    success: mix(0x7b_d88f, 114),
    faint: mix(0x9a_a5a8, 248),
};
pub(super) const ON_LIGHT: Shades = Shades {
    accent: mix(0x00_6d77, 24),
    size: mix(0x7a_5200, 94),
    danger: mix(0xb3_261e, 124),
    success: mix(0x1b_6e3c, 22),
    faint: mix(0x5c_6b6e, 240),
};
pub(super) const ON_BOTH: Shades = Shades {
    accent: mix(0x00_8484, 30),
    size: mix(0x98_6e09, 130),
    danger: mix(0xe1_2a30, 196),
    success: mix(0x2c_8453, 29),
    faint: mix(0x6a_787a, 243),
};
pub(super) const CURSOR: Shade = mix(0x0b_4f5c, 23);
pub(super) const ON_CURSOR: Shade = mix(0xff_ffff, 231);

impl Palette {
    pub fn choose(depth: Depth, background: Background) -> Self {
        let shades = match background {
            Background::Dark => ON_DARK,
            Background::Light => ON_LIGHT,
            Background::Unknown => ON_BOTH,
        };
        match depth {
            Depth::None => Self::without_colours(),
            Depth::Sixteen if background == Background::Light => Self::of_sixteen_on_light(),
            Depth::Sixteen => Self::of_sixteen_colours(),
            Depth::Indexed => Self::paint(shades, |shade| Color::Indexed(shade.index)),
            Depth::True => Self::paint(shades, |shade| Color::from_u32(shade.red_green_blue)),
        }
    }

    fn paint(shades: Shades, choose: impl Fn(Shade) -> Color) -> Self {
        let style = |shade| Style::new().fg(choose(shade));
        Self {
            accent: style(shades.accent),
            title: style(shades.accent).add_modifier(Modifier::BOLD),
            size: style(shades.size),
            danger: style(shades.danger).add_modifier(Modifier::BOLD),
            success: style(shades.success),
            faint: style(shades.faint),
            cursor: style(ON_CURSOR).bg(choose(CURSOR)),
        }
    }

    fn of_sixteen_colours() -> Self {
        let style = |colour| Style::new().fg(colour);
        Self {
            accent: style(Color::Cyan),
            title: style(Color::Cyan).add_modifier(Modifier::BOLD),
            size: style(Color::Yellow),
            danger: style(Color::Red).add_modifier(Modifier::BOLD),
            success: style(Color::Green),
            faint: Style::new(),
            cursor: style(Color::Black).bg(Color::Cyan),
        }
    }

    fn of_sixteen_on_light() -> Self {
        Self {
            danger: Self::of_sixteen_colours().danger,
            cursor: Self::of_sixteen_colours().cursor,
            ..Self::without_colours()
        }
    }

    fn without_colours() -> Self {
        let bold = Style::new().add_modifier(Modifier::BOLD);
        Self {
            accent: Style::new(),
            title: bold,
            size: Style::new(),
            danger: bold,
            success: Style::new(),
            faint: Style::new(),
            cursor: Style::new().add_modifier(Modifier::REVERSED),
        }
    }
}
