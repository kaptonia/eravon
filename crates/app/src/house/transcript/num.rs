use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Big(Vec<u32>);

impl Big {
    fn trim(mut self) -> Big {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }

    pub fn zero(&self) -> bool {
        self.0.iter().all(|x| *x == 0)
    }

    pub fn small(v: u32) -> Big {
        Big(vec![v]).trim()
    }

    fn mul_small(&self, m: u32, add: u32) -> Big {
        let mut out = Vec::with_capacity(self.0.len() + 1);
        let mut carry = u64::from(add);
        for x in &self.0 {
            let t = u64::from(*x) * u64::from(m) + carry;
            out.push(t as u32);
            carry = t >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Big(out).trim()
    }

    fn div_small(&self, d: u32) -> (Big, u32) {
        let mut out = vec![0u32; self.0.len()];
        let mut rem = 0u64;
        for i in (0..self.0.len()).rev() {
            let cur = (rem << 32) | u64::from(self.0[i]);
            out[i] = (cur / u64::from(d)) as u32;
            rem = cur % u64::from(d);
        }
        (Big(out).trim(), rem as u32)
    }

    pub fn dec(s: &str) -> Option<Big> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut v = Big(Vec::new());
        for b in s.bytes() {
            v = v.mul_small(10, u32::from(b - b'0'));
        }
        Some(v)
    }

    pub fn to_dec(&self) -> String {
        if self.zero() {
            return "0".to_string();
        }
        let mut digits = Vec::new();
        let mut cur = self.clone();
        while !cur.zero() {
            let (q, r) = cur.div_small(10);
            digits.push(char::from(b'0' + r as u8));
            cur = q;
        }
        digits.iter().rev().collect()
    }

    pub fn mul(&self, o: &Big) -> Big {
        let mut out = vec![0u64; self.0.len() + o.0.len() + 1];
        for (i, a) in self.0.iter().enumerate() {
            let mut carry = 0u64;
            for (j, b) in o.0.iter().enumerate() {
                let t = out[i + j] + u64::from(*a) * u64::from(*b) + carry;
                out[i + j] = t & 0xFFFF_FFFF;
                carry = t >> 32;
            }
            let mut k = i + o.0.len();
            while carry != 0 {
                let t = out[k] + carry;
                out[k] = t & 0xFFFF_FFFF;
                carry = t >> 32;
                k += 1;
            }
        }
        Big(out.into_iter().map(|x| x as u32).collect()).trim()
    }

    pub fn pow10(n: usize) -> Big {
        let mut v = Big::small(1);
        for _ in 0..n {
            v = v.mul_small(10, 0);
        }
        v
    }

    fn bits(&self) -> usize {
        match self.0.last() {
            None => 0,
            Some(top) => (self.0.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }

    fn bit(&self, i: usize) -> bool {
        self.0.get(i / 32).is_some_and(|w| (w >> (i % 32)) & 1 == 1)
    }

    fn cmp_big(&self, o: &Big) -> Ordering {
        let (a, b) = (self.clone().trim(), o.clone().trim());
        a.0.len().cmp(&b.0.len()).then_with(|| a.0.iter().rev().cmp(b.0.iter().rev()))
    }

    fn sub(&self, o: &Big) -> Big {
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = 0i64;
        for i in 0..self.0.len() {
            let mut d = i64::from(self.0[i]) - i64::from(*o.0.get(i).unwrap_or(&0)) - borrow;
            borrow = 0;
            if d < 0 {
                d += 1 << 32;
                borrow = 1;
            }
            out.push(d as u32);
        }
        Big(out).trim()
    }

    pub fn div(&self, d: &Big) -> Option<Big> {
        if d.zero() {
            return None;
        }
        let n = self.bits();
        let mut q = vec![0u32; self.0.len().max(1)];
        let mut r = Big(Vec::new());
        for i in (0..n).rev() {
            r = r.mul_small(2, u32::from(self.bit(i)));
            if r.cmp_big(d) != Ordering::Less {
                r = r.sub(d);
                q[i / 32] |= 1 << (i % 32);
            }
        }
        Some(Big(q).trim())
    }
}

#[cfg(test)]
mod tests {
    use super::Big;

    #[test]
    fn long_division_holds_past_the_machine_word() {
        let a = Big::dec("123456789012345678901234567890123456789012").expect("dec");
        let b = Big::dec("98765432109876543210").expect("dec");
        let q = a.div(&b).expect("divides");
        assert_eq!(q.to_dec(), "1249999988609375000154");
        assert_eq!(Big::dec("0").expect("dec").to_dec(), "0");
        assert!(a.div(&Big::dec("0").expect("dec")).is_none());
        assert_eq!(Big::dec("12").expect("dec").mul(&Big::dec("12").expect("dec")).to_dec(), "144");
    }
}
