#[derive(Debug, Clone)]
pub(crate) struct NetworkCounter {
    pub name: String,
    pub received: u64,
    pub sent: u64,
    pub is_hardware: bool,
}
