#[derive(Debug, Default)]
pub struct Notes {
    pub texts: Vec<String>,
    pub is_incomplete: bool,
}

impl Notes {
    pub fn tell(&mut self, text: impl Into<String>) {
        self.texts.push(text.into());
    }

    pub fn tell_what_is_missing(&mut self, text: impl Into<String>) {
        self.is_incomplete = true;
        self.tell(text);
    }
}
