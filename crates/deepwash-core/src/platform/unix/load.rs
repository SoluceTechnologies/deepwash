pub fn read_load() -> Option<[f64; 3]> {
    let mut averages = [0.0; 3];
    let count = unsafe { libc::getloadavg(averages.as_mut_ptr(), 3) };
    (count == 3).then_some(averages)
}
