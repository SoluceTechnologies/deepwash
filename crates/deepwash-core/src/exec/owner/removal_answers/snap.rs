use crate::exec::owner::answer::{Going, list_lines_of_snap};

pub(super) fn read(text: &str, wanted: &str) -> Result<Vec<Going>, &'static str> {
    let (lines, told) = list_lines_of_snap(text, wanted)?;
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![Going {
        values: vec![wanted.to_string()],
        compared: lines.join("\n"),
        told,
    }])
}
