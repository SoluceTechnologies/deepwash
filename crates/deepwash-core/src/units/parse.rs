use crate::sanitize::clean_text;

pub fn parse_size(text: &str) -> Result<u64, String> {
    let text = text.trim();
    let describe_invalid = || format!("invalid size '{}'", clean_text(text.as_ref()));
    let last_character = text.chars().last();
    let (number, factor) = match last_character.map(|suffix| suffix.to_ascii_uppercase()) {
        Some('K') => (&text[..text.len() - 1], 1e3),
        Some('M') => (&text[..text.len() - 1], 1e6),
        Some('G') => (&text[..text.len() - 1], 1e9),
        Some('T') => (&text[..text.len() - 1], 1e12),
        _ if text.ends_with('.') => return Err(describe_invalid()),
        _ => (text, 1.0),
    };
    let value: f64 = number.parse().map_err(|_| describe_invalid())?;
    if !value.is_finite() || value < 0.0 {
        return Err(describe_invalid());
    }
    let saturated_bytes = (value * factor) as u64;
    Ok(saturated_bytes)
}

#[cfg(test)]
mod tests;
