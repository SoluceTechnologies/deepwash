use std::cmp::Ordering;
use std::fmt::{self, Display, Formatter};

const START_OF_A_BETA: &str = "beta.";
const MOST_DIGITS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    numbers: [u32; 3],
    beta: Option<u32>,
}

impl Version {
    pub fn read(text: &str) -> Option<Self> {
        let (numbers, beta) = match text.split_once('-') {
            Some((numbers, beta)) => (numbers, Some(beta)),
            None => (text, None),
        };
        let mut parts = numbers.split('.').map(read_number);
        let numbers = [parts.next()??, parts.next()??, parts.next()??];
        if parts.next().is_some() {
            return None;
        }
        let beta = match beta {
            Some(beta) => Some(read_number(beta.strip_prefix(START_OF_A_BETA)?)?),
            None => None,
        };
        Some(Self { numbers, beta })
    }

    pub fn is_a_beta(&self) -> bool {
        self.beta.is_some()
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let rank = |version: &Self| (version.numbers, version.beta.unwrap_or(u32::MAX));
        rank(self).cmp(&rank(other))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Display for Version {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(formatter, "{major}.{minor}.{patch}")?;
        match self.beta {
            Some(beta) => write!(formatter, "-{START_OF_A_BETA}{beta}"),
            None => Ok(()),
        }
    }
}

fn read_number(text: &str) -> Option<u32> {
    let is_plain = !text.is_empty()
        && text.len() <= MOST_DIGITS
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    text.parse().ok().filter(|_| is_plain)
}
