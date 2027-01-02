//! Tests de propriétés du chargeur et du décodeur (D-014) : invariant 5 (aucune panique) et A.2 (aucune lecture hors
//! limites, aucune allocation non bornée), éprouvés sur des entrées générées au hasard par `proptest`.
//!
//! Chaque bloc `proptest!` se lit comme un `#[test]` ordinaire, dont les paramètres sont tirés au hasard : par défaut
//! 256 tirages par test. Si un tirage échoue, `proptest` le réduit au plus petit contre-exemple et l'affiche.
//! Pour en essayer davantage : `PROPTEST_CASES=100000 cargo test -p pbc --test robustness`.

// Fichier de tests : indexation tolérée (sujet §3), y compris dans les fonctions générées par `proptest!`.
#![allow(clippy::indexing_slicing)]

use pbc::{Fault, decode, load};
use proptest::collection::vec;
use proptest::prelude::*;

/// Construit un fichier `.pbc` valide à partir de ses constantes et de son code (A.1).
fn pbc_file(constants: &[i64], code: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"PBC1");
    bytes.push(1); // version
    bytes.push(0); // flags
    bytes.extend_from_slice(&(constants.len() as u16).to_be_bytes());
    for value in constants {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.extend_from_slice(&(code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(code);
    bytes
}

proptest! {
    /// Des octets quelconques : jamais de panique, et un programme accepté est cohérent.
    #[test]
    fn load_ne_panique_sur_aucun_octet(bytes in vec(any::<u8>(), 0..512)) {
        if let Ok(program) = load(&bytes) {
            prop_assert!(program.code_len() >= 1 && program.code_len() <= 65535);
            prop_assert!(program.code_len() < bytes.len());
        }
    }

    /// Le même, mais derrière un début d'en-tête valide : des octets purement aléatoires ne passent presque jamais
    /// le nombre magique, ceux-ci vont plus loin dans `load`.
    #[test]
    fn load_ne_panique_pas_apres_un_en_tete_valide(tail in vec(any::<u8>(), 0..512)) {
        let mut bytes = b"PBC1\x01\x00".to_vec();
        bytes.extend_from_slice(&tail);
        let _ = load(&bytes);
    }

    /// Un fichier valide se recharge à l'identique : mêmes constantes, même code.
    #[test]
    fn un_fichier_valide_se_recharge_a_l_identique(
        constants in vec(any::<i64>(), 0..32),
        code in vec(any::<u8>(), 1..256),
    ) {
        let program = match load(&pbc_file(&constants, &code)) {
            Ok(program) => program,
            Err(error) => return Err(TestCaseError::fail(format!("fichier valide refusé : {error}"))),
        };
        prop_assert_eq!(program.code(), &code[..]);
        for (k, value) in constants.iter().enumerate() {
            prop_assert_eq!(program.constant(k as i64), Some(*value));
        }
        prop_assert_eq!(program.constant(constants.len() as i64), None);
    }

    /// A.1 : la taille est exacte. Un fichier valide coupé n'importe où est refusé.
    #[test]
    fn un_fichier_coupe_est_refuse(
        constants in vec(any::<i64>(), 0..8),
        code in vec(any::<u8>(), 1..64),
        cut in any::<usize>(),
    ) {
        let mut bytes = pbc_file(&constants, &code);
        let new_len = cut % bytes.len(); // strictement plus court
        bytes.truncate(new_len);
        let result = load(&bytes);
        prop_assert!(result.is_err());
        if let Err(error) = result {
            prop_assert_eq!(error.fault(), Fault::BadHeader);
        }
    }

    /// A.1 : un fichier valide suivi d'octets en trop est refusé.
    #[test]
    fn un_fichier_rallonge_est_refuse(
        constants in vec(any::<i64>(), 0..8),
        code in vec(any::<u8>(), 1..64),
        extra in vec(any::<u8>(), 1..32),
    ) {
        let mut bytes = pbc_file(&constants, &code);
        bytes.extend_from_slice(&extra);
        prop_assert!(load(&bytes).is_err());
    }

    /// A.2 : un en-tête qui annonce n'importe quels `const_count` et `code_len`, suivi de peu d'octets, ne fait ni
    /// paniquer ni réserver de mémoire à la taille annoncée. S'il est accepté, la taille du fichier est exactement
    /// celle que ses champs annoncent.
    #[test]
    fn des_tailles_annoncees_quelconques_ne_font_pas_paniquer(
        const_count in any::<u16>(),
        code_len in any::<u32>(),
        body in vec(any::<u8>(), 0..64),
    ) {
        let mut bytes = b"PBC1\x01\x00".to_vec();
        bytes.extend_from_slice(&const_count.to_be_bytes());
        bytes.extend_from_slice(&code_len.to_be_bytes());
        bytes.extend_from_slice(&body);
        if let Ok(program) = load(&bytes) {
            let expected = 8 + 8 * usize::from(const_count) + 4 + program.code_len();
            prop_assert_eq!(bytes.len(), expected);
        }
    }

    /// B.2, étapes 1 à 3 : `decode` ne panique pour aucun code ni aucun `pc`, rend `PcOutOfRange` exactement quand
    /// `pc >= code_len`, ne rend jamais d'autre faute que les trois du décodage, et une instruction décodée tient
    /// entièrement dans le code.
    #[test]
    fn decode_ne_panique_a_aucun_pc(code in vec(any::<u8>(), 0..64), pc in 0usize..80) {
        match decode(&code, pc) {
            Ok(instruction) => prop_assert!(pc + instruction.size() <= code.len()),
            Err(Fault::PcOutOfRange) => prop_assert!(pc >= code.len()),
            Err(Fault::BadOpcode) | Err(Fault::Truncated) => prop_assert!(pc < code.len()),
            Err(other) => prop_assert!(false, "faute inattendue au décodage : {}", other.name()),
        }
    }
}
