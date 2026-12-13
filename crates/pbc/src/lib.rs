//! Format `PBC v1` (annexe A) : chargement, validation et décodage du bytecode.
//!
//! Responsable : Florian (A).
//!
//! # Règles propres à ce crate
//!
//! - Toute suite d'octets, même aléatoire, tronquée ou hostile, donne une erreur typée : jamais de `panic`
//!   (invariant 5). Pas d'indexation `[i]` sur les octets d'entrée : utiliser `get()`.
//! - Aucune allocation dont la taille vient du fichier sans l'avoir bornée et vérifiée d'abord (A.2).
//! - Les erreurs de chargement sont celles de A.2 / B.5, avec leurs noms exacts.
//! - Ce crate ne dépend d'aucun autre crate du projet.
#![forbid(unsafe_code)]

/// Nombre magique en tête de tout fichier `.pbc` (A.1).
pub const MAGIC: [u8; 4] = *b"PBC1";

/// Version du format prise en charge (A.1).
pub const VERSION: u8 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_est_pbc1() {
        assert_eq!(&MAGIC, b"PBC1");
        assert_eq!(VERSION, 1);
    }
}
