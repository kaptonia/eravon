#[derive(Clone, Copy)]
pub struct Host {
    pub random: fn(usize) -> Option<Vec<u8>>,
    pub room: fn(usize) -> bool,
}

pub fn room(bytes: usize) -> bool {
    let mut v: Vec<u8> = Vec::new();
    v.try_reserve_exact(bytes).is_ok()
}

pub(crate) fn drawn(buf: &mut [u8]) -> bool {
    match eravon_galeed::words::random_bytes(buf.len()) {
        Some(b) if b.len() == buf.len() => {
            buf.copy_from_slice(&b);
            true
        }
        _ => false,
    }
}

impl Host {
    pub fn real() -> Host {
        Host { random: eravon_galeed::words::random_bytes, room }
    }

    pub fn bytes<const N: usize>(&self) -> Option<[u8; N]> {
        (self.random)(N)?.try_into().ok()
    }
}
