//! Générateur pseudo-aléatoire pour les réponses à `RAND` (D-004).
//!
//! La machine ne tire jamais de hasard elle-même : elle le demande au monde (B.3, K.1). Pour qu'un match soit
//! rejouable à l'identique, l'arène tire ses valeurs d'un générateur **à graine explicite** : même graine, même
//! suite de valeurs, sur toute machine. Algorithme : SplitMix64 (quelques lignes, entièrement déterministe).

/// Générateur SplitMix64.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng { state: seed }
    }

    /// Valeur suivante, sur les 64 bits d'un `i64`.
    pub fn next_i64(&mut self) -> i64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meme_graine_meme_suite() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_i64(), b.next_i64());
        }
    }

    #[test]
    fn graines_differentes_suites_differentes() {
        assert_ne!(Rng::new(1).next_i64(), Rng::new(2).next_i64());
    }

    #[test]
    fn valeur_de_reference() {
        // Valeur publiée de SplitMix64 pour la graine 0 : la protège contre une modification involontaire.
        assert_eq!(Rng::new(0).next_i64() as u64, 0xE220_A839_7B1D_CDAF);
    }
}
