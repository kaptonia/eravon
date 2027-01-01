pub const LEN: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Shape,
    AllSame,
    Run,
    DateLike,
}

impl Trouble {
    pub fn as_str(self) -> &'static str {
        match self {
            Trouble::Shape => "shape",
            Trouble::AllSame => "all-same",
            Trouble::Run => "run",
            Trouble::DateLike => "date-like",
        }
    }
}

fn a_day(y: u32, m: u32, d: u32) -> bool {
    if !(1900..=2199).contains(&y) || !(1..=12).contains(&m) || d == 0 {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    d <= days[(m - 1) as usize]
}

pub fn shaped(typed: &str) -> bool {
    typed.len() == LEN && typed.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub fn trouble(typed: &str) -> Option<Trouble> {
    if !shaped(typed) {
        return Some(Trouble::Shape);
    }
    let cs = typed.as_bytes();
    if cs.iter().all(|c| *c == cs[0]) {
        return Some(Trouble::AllSame);
    }
    if !cs.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let b: Vec<u32> = cs.iter().map(|c| u32::from(c - b'0')).collect();
    let up = b.windows(2).all(|w| w[1] == (w[0] + 1) % 10);
    let down = b.windows(2).all(|w| w[0] == (w[1] + 1) % 10);
    if up || down {
        return Some(Trouble::Run);
    }
    let n = |i: usize, len: usize| b[i..i + len].iter().fold(0, |n, d| n * 10 + d);
    if a_day(n(0, 4), n(4, 2), n(6, 2)) || a_day(n(4, 4), n(2, 2), n(0, 2)) || a_day(n(4, 4), n(0, 2), n(2, 2)) {
        return Some(Trouble::DateLike);
    }
    None
}
