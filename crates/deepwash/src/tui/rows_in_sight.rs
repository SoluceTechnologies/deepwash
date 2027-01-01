pub fn move_cursor(cursor: usize, distance: isize, count: usize) -> usize {
    let last = count.saturating_sub(1);
    cursor.saturating_add_signed(distance).min(last)
}

pub fn find_first_row(first_row: usize, cursor: usize, count: usize, height: usize) -> usize {
    let highest = count.saturating_sub(height);
    let lowest = (cursor + 1).saturating_sub(height);
    first_row.max(lowest).min(cursor).min(highest)
}
