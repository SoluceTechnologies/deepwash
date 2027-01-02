pub const WIDTH: usize = 100;
pub const HEIGHT: usize = 30;

pub struct Screen {
    lines: Vec<Vec<char>>,
    line: usize,
    column: usize,
}

impl Screen {
    pub fn read(written: &[u8]) -> Self {
        let text = String::from_utf8_lossy(written);
        let mut screen = Self {
            lines: vec![vec![' '; WIDTH]; HEIGHT],
            line: 0,
            column: 0,
        };
        let mut letters = text.chars().peekable();
        while let Some(letter) = letters.next() {
            match letter {
                '\u{1b}' if letters.next_if_eq(&'[').is_some() => {
                    let mut parameters = String::new();
                    while let Some(letter) = letters.next_if(|letter| !('@'..='~').contains(letter))
                    {
                        parameters.push(letter);
                    }
                    if let Some(command) = letters.next() {
                        screen.obey(command, &parameters);
                    }
                }
                '\u{1b}' => {}
                '\r' => screen.column = 0,
                '\n' => screen.line = (screen.line + 1).min(HEIGHT - 1),
                letter => screen.put(letter),
            }
        }
        screen
    }

    fn obey(&mut self, command: char, parameters: &str) {
        let mut numbers = parameters
            .split(';')
            .map(|number| number.parse().unwrap_or(1));
        match command {
            'H' => {
                self.line = (numbers.next().unwrap_or(1).max(1) - 1).min(HEIGHT - 1);
                self.column = (numbers.next().unwrap_or(1).max(1) - 1).min(WIDTH - 1);
            }
            'J' => self.lines = vec![vec![' '; WIDTH]; HEIGHT],
            _ => {}
        }
    }

    fn put(&mut self, letter: char) {
        if let Some(cell) = self.lines[self.line].get_mut(self.column) {
            *cell = letter;
            self.column += 1;
        }
    }

    pub fn write(&self) -> String {
        let lines = self.lines.iter();
        let lines = lines.map(|line| line.iter().collect::<String>().trim_end().to_string());
        lines.collect::<Vec<_>>().join("\n")
    }
}
