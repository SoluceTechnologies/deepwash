const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const FILLER: char = '=';
const BYTES_OF_A_GROUP: usize = 3;
const LETTERS_OF_A_GROUP: usize = 4;

pub fn write_for_the_clipboard(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", encode(text.as_bytes()))
}

fn encode(bytes: &[u8]) -> String {
    bytes
        .chunks(BYTES_OF_A_GROUP)
        .flat_map(encode_group)
        .collect()
}

fn encode_group(group: &[u8]) -> [char; LETTERS_OF_A_GROUP] {
    let byte = |index: usize| u32::from(group.get(index).copied().unwrap_or_default());
    let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
    std::array::from_fn(|index| {
        if index > group.len() {
            return FILLER;
        }
        let place = bits >> (6 * (LETTERS_OF_A_GROUP - 1 - index)) & 0b11_1111;
        char::from(LETTERS[place as usize])
    })
}

#[cfg(test)]
mod tests;
