use crate::desk::Keys;

pub struct Held {
    address: String,
    key: [u8; 32],
}

impl Held {
    pub fn new(address: &str, key: [u8; 32]) -> Held {
        Held { address: address.to_ascii_lowercase(), key }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.key.iter_mut().for_each(|b| *b = 0);
    }
}

impl Keys for Held {
    fn address(&self) -> String {
        self.address.clone()
    }

    fn derive(&self, info: &str) -> Option<[u8; 32]> {
        let mut out = [0u8; 32];
        hkdf::Hkdf::<sha2::Sha256>::new(None, &self.key).expand(info.as_bytes(), &mut out).ok()?;
        Some(out)
    }

    fn sign(&self, text: &str) -> Option<[u8; 65]> {
        let mut said = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
        said.extend_from_slice(text.as_bytes());
        let (r, s, v) = eravon::cryptox::sign_digest(&self.key, &eravon::cryptox::keccak256(&said))?;
        let mut out = [0u8; 65];
        out[..32].copy_from_slice(&r);
        out[32..64].copy_from_slice(&s);
        out[64] = v;
        Some(out)
    }
}
