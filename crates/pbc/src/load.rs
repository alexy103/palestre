//! Chargement d'un fichier `.pbc` (A.1) : en-tête, table des constantes, code.
//!
//! Toute violation de A.1 est un refus : une [`LoadError`], qui dit quelle règle est violée, et dont la faute
//! normative est toujours `BadHeader` (A.2). Un [`Program`] ne s'obtient que par [`load`] : il est donc toujours valide.

use thiserror::Error;

use crate::bytes::{read_i64, read_u8, read_u16, read_u32};
use crate::fault::Fault;
use crate::{MAGIC, VERSION};

/// Nombre maximal de constantes (A.1 : `const_count` dans `0..=4095`).
pub const MAX_CONSTANTS: u16 = 4095;

/// Taille maximale du code (A.1 : `code_len` dans `1..=65535`).
pub const MAX_CODE_LEN: u32 = 65535;

/// Taille de la partie fixe de l'en-tête : `magic` (4), `version` (1), `flags` (1), `const_count` (2).
const HEADER_LEN: usize = 8;

/// Taille d'une constante `i64`, et du champ `code_len`.
const CONSTANT_LEN: usize = 8;
const CODE_LEN_FIELD: usize = 4;

/// Pourquoi un fichier est refusé. Pour la spécification, tous ces cas sont la même faute : `BadHeader`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LoadError {
    #[error("le fichier s'arrête avant la fin de l'en-tête")]
    MissingHeader,
    #[error("nombre magique invalide (attendu \"PBC1\")")]
    BadMagic,
    #[error("version {0} non prise en charge (attendu 1)")]
    BadVersion(u8),
    #[error("flags {0:#04x} non nuls")]
    BadFlags(u8),
    #[error("{0} constantes annoncées, au plus {MAX_CONSTANTS}")]
    TooManyConstants(u16),
    #[error("code_len {0} hors de 1..={MAX_CODE_LEN}")]
    BadCodeLen(u32),
    #[error("le fichier fait {actual} octets, ses champs en annoncent {expected}")]
    WrongSize { expected: usize, actual: usize },
}

impl LoadError {
    /// La faute de B.5 correspondante : toujours `BadHeader` (A.2).
    pub fn fault(&self) -> Fault {
        Fault::BadHeader
    }
}

/// Un programme chargé et valide : sa table de constantes et son code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    constants: Vec<i64>,
    code: Vec<u8>,
}

impl Program {
    /// Les octets d'instructions.
    pub fn code(&self) -> &[u8] {
        &self.code
    }

    /// La taille du code, entre 1 et 65535 (A.1).
    pub fn code_len(&self) -> usize {
        self.code.len()
    }

    /// La constante d'index `k`, ou `None` si `k < 0` ou `k >= const_count` : la VM lève alors `BadConst` (B.3).
    /// `k` est un `i64` pour servir aussi à `CONSTX`, dont l'index est dépilé et peut être négatif.
    pub fn constant(&self, k: i64) -> Option<i64> {
        let index = match usize::try_from(k) {
            Ok(index) => index,
            Err(_) => return None, // k négatif
        };
        self.constants.get(index).copied()
    }
}

/// Charge un fichier `.pbc`. Ne panique sur aucune entrée, et ne réserve de mémoire qu'après avoir vérifié que le
/// fichier fait exactement la taille annoncée par ses champs (A.2).
pub fn load(bytes: &[u8]) -> Result<Program, LoadError> {
    let const_count = check_header(bytes)?;

    // Position du champ `code_len` : juste après les constantes.
    let constants_len = CONSTANT_LEN * usize::from(const_count);
    let code_len_at = HEADER_LEN + constants_len;
    let code_len = match read_u32(bytes, code_len_at) {
        Some(code_len) => code_len,
        None => return Err(LoadError::MissingHeader),
    };
    if code_len == 0 || code_len > MAX_CODE_LEN {
        return Err(LoadError::BadCodeLen(code_len));
    }

    // Taille exacte du fichier : ni octet manquant, ni octet en trop (A.1).
    let code_at = code_len_at + CODE_LEN_FIELD;
    let expected = code_at + code_len as usize;
    if bytes.len() != expected {
        return Err(LoadError::WrongSize {
            expected,
            actual: bytes.len(),
        });
    }

    // La taille est vérifiée : les lectures ci-dessous ne peuvent plus manquer d'octets.
    let constants = read_constants(bytes, const_count)?;
    let code = match bytes.get(code_at..expected) {
        Some(code) => code.to_vec(),
        None => return Err(LoadError::MissingHeader),
    };
    Ok(Program { constants, code })
}

/// Vérifie `magic`, `version`, `flags` et `const_count`, et rend `const_count`.
fn check_header(bytes: &[u8]) -> Result<u16, LoadError> {
    if bytes.len() < HEADER_LEN {
        return Err(LoadError::MissingHeader);
    }
    if bytes.get(0..4) != Some(MAGIC.as_slice()) {
        return Err(LoadError::BadMagic);
    }

    // Les 8 octets sont là (vérifié ci-dessus) : les `unwrap_or(0)` ne servent jamais, ils évitent un `unwrap`.
    let version = read_u8(bytes, 4).unwrap_or(0);
    if version != VERSION {
        return Err(LoadError::BadVersion(version));
    }
    let flags = read_u8(bytes, 5).unwrap_or(0);
    if flags != 0 {
        return Err(LoadError::BadFlags(flags));
    }
    let const_count = read_u16(bytes, 6).unwrap_or(0);
    if const_count > MAX_CONSTANTS {
        return Err(LoadError::TooManyConstants(const_count));
    }
    Ok(const_count)
}

/// Lit les `const_count` constantes qui suivent l'en-tête.
fn read_constants(bytes: &[u8], const_count: u16) -> Result<Vec<i64>, LoadError> {
    let mut constants = Vec::with_capacity(usize::from(const_count));
    for k in 0..usize::from(const_count) {
        match read_i64(bytes, HEADER_LEN + CONSTANT_LEN * k) {
            Some(value) => constants.push(value),
            None => return Err(LoadError::MissingHeader),
        }
    }
    Ok(constants)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construit un fichier `.pbc` à partir de ses constantes et de son code.
    fn pbc(constants: &[i64], code: &[u8]) -> Vec<u8> {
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

    #[test]
    fn charge_un_programme_minimal() {
        let program = load(&pbc(&[], &[0x00])).unwrap();
        assert_eq!(program.code(), &[0x00]);
        assert_eq!(program.code_len(), 1);
        assert_eq!(program.constant(0), None);
    }

    #[test]
    fn lit_les_constantes_en_gros_boutiste() {
        let program = load(&pbc(&[7, -1, i64::MIN], &[0x00])).unwrap();
        assert_eq!(program.constant(0), Some(7));
        assert_eq!(program.constant(1), Some(-1));
        assert_eq!(program.constant(2), Some(i64::MIN));
    }

    #[test]
    fn une_constante_hors_table_rend_none() {
        let program = load(&pbc(&[7], &[0x00])).unwrap();
        assert_eq!(program.constant(1), None);
        assert_eq!(program.constant(-1), None); // CONSTX peut dépiler un index négatif
        assert_eq!(program.constant(i64::MAX), None);
    }

    #[test]
    fn accepte_les_bornes_de_a1() {
        let constants = vec![0; MAX_CONSTANTS as usize];
        let code = vec![0x00; MAX_CODE_LEN as usize];
        let program = load(&pbc(&constants, &code)).unwrap();
        assert_eq!(program.code_len(), 65535);
        assert_eq!(program.constant(4094), Some(0));
    }

    #[test]
    fn refuse_un_mauvais_magic() {
        let mut bytes = pbc(&[], &[0x00]);
        bytes[3] = b'2';
        assert_eq!(load(&bytes), Err(LoadError::BadMagic));
    }

    #[test]
    fn refuse_une_autre_version() {
        let mut bytes = pbc(&[], &[0x00]);
        bytes[4] = 2;
        assert_eq!(load(&bytes), Err(LoadError::BadVersion(2)));
    }

    #[test]
    fn refuse_des_flags_non_nuls() {
        let mut bytes = pbc(&[], &[0x00]);
        bytes[5] = 0x01;
        assert_eq!(load(&bytes), Err(LoadError::BadFlags(1)));
    }

    #[test]
    fn refuse_plus_de_4095_constantes() {
        let mut bytes = pbc(&[], &[0x00]);
        bytes[6..8].copy_from_slice(&4096u16.to_be_bytes());
        assert_eq!(load(&bytes), Err(LoadError::TooManyConstants(4096)));
    }

    #[test]
    fn refuse_un_code_vide() {
        assert_eq!(load(&pbc(&[], &[])), Err(LoadError::BadCodeLen(0)));
    }

    #[test]
    fn refuse_un_code_de_plus_de_65535_octets() {
        let code = vec![0x00; 65536];
        assert_eq!(load(&pbc(&[], &code)), Err(LoadError::BadCodeLen(65536)));
    }

    #[test]
    fn refuse_un_octet_en_trop() {
        let mut bytes = pbc(&[], &[0x00]);
        bytes.push(0x00);
        assert_eq!(
            load(&bytes),
            Err(LoadError::WrongSize {
                expected: 13,
                actual: 14
            })
        );
    }

    #[test]
    fn refuse_un_octet_manquant() {
        let mut bytes = pbc(&[], &[0x00, 0x00]);
        bytes.pop();
        assert_eq!(
            load(&bytes),
            Err(LoadError::WrongSize {
                expected: 14,
                actual: 13
            })
        );
    }

    #[test]
    fn refuse_toute_troncature() {
        // Chaque préfixe strict d'un fichier valide est refusé, sans panique (A.2).
        let bytes = pbc(&[1, 2], &[0x02, 0x00, 0x05, 0x00]);
        for len in 0..bytes.len() {
            let result = load(&bytes[..len]);
            assert!(result.is_err(), "préfixe de {len} octets accepté");
        }
    }

    #[test]
    fn un_code_len_enorme_ne_reserve_rien() {
        // Le fichier annonce 65535 octets de code mais n'en contient qu'un : refusé sur la taille, avant toute
        // réservation (A.2).
        let mut bytes = pbc(&[], &[0x00]);
        bytes[8..12].copy_from_slice(&65535u32.to_be_bytes());
        assert!(matches!(load(&bytes), Err(LoadError::WrongSize { .. })));
    }

    #[test]
    fn tout_refus_est_bad_header() {
        let erreurs = [
            LoadError::MissingHeader,
            LoadError::BadMagic,
            LoadError::BadVersion(2),
            LoadError::BadFlags(1),
            LoadError::TooManyConstants(4096),
            LoadError::BadCodeLen(0),
            LoadError::WrongSize {
                expected: 1,
                actual: 2,
            },
        ];
        for erreur in erreurs {
            assert_eq!(erreur.fault(), Fault::BadHeader);
            assert_eq!(erreur.fault().name(), "BadHeader");
        }
    }
}
