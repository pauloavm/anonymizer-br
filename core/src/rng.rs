//! Gerador pseudoaleatório determinístico (SplitMix64) semeado por SHA-256.
//! O mesmo valor + mesma semente sempre dá o mesmo resultado, o que mantém
//! relações entre tabelas (o mesmo CPF vira sempre o mesmo CPF falso).

use sha2::{Digest, Sha256};

pub struct Rng(u64);

impl Rng {
    pub fn from_str_seed(seed: u64, text: &str) -> Self {
        let mut h = Sha256::new();
        h.update(seed.to_le_bytes());
        h.update(text.as_bytes());
        let d = h.finalize();
        Rng(u64::from_le_bytes(d[..8].try_into().unwrap()))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}
