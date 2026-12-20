//! L'identifiant de session (K.4).

use serde::Serialize;

use crate::error::{ErrorCode, ProtocolError};

/// Longueur maximale d'un identifiant, en octets (K.4).
pub const MAX_LEN: usize = 64;

/// Un identifiant de session valide : 1 à 64 caractères dans `[A-Za-z0-9_-]` (K.4).
///
/// Il est opaque et se compare octet pour octet. On ne peut en construire un qu'avec [`SessionId::parse`] : un
/// identifiant mal formé n'existe donc jamais une fois lu.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct SessionId(String);

impl SessionId {
    /// Vérifie le texte reçu ; un champ hors des bornes ou du jeu de caractères est un `bad_frame` (K.4).
    pub fn parse(text: &str) -> Result<SessionId, ProtocolError> {
        let length_ok = (1..=MAX_LEN).contains(&text.len());
        let chars_ok = text.bytes().all(is_allowed);
        if length_ok && chars_ok {
            Ok(SessionId(text.to_owned()))
        } else {
            Err(ProtocolError::new(
                ErrorCode::BadFrame,
                "session hors des bornes ou du jeu de caractères autorisé (K.4)",
            ))
        }
    }

    /// L'identifiant décimal d'un compteur (`"1"`, `"2"`…) : des chiffres seulement, donc toujours valide (K.4).
    pub fn from_counter(number: u32) -> SessionId {
        SessionId(number.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_allowed(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_refused(text: &str) -> bool {
        matches!(
            SessionId::parse(text),
            Err(ProtocolError {
                code: ErrorCode::BadFrame,
                ..
            })
        )
    }

    #[test]
    fn accepte_les_longueurs_de_1_a_64() {
        assert!(SessionId::parse("1").is_ok());
        assert!(SessionId::parse(&"a".repeat(64)).is_ok());
    }

    #[test]
    fn refuse_une_longueur_de_0_ou_de_65() {
        assert!(is_refused(""));
        assert!(is_refused(&"a".repeat(65)));
    }

    #[test]
    fn accepte_tout_le_jeu_de_caracteres() {
        let all = "abcxyzABCXYZ0189_-";
        assert_eq!(SessionId::parse(all).unwrap().as_str(), all);
    }

    #[test]
    fn refuse_les_caracteres_hors_du_jeu() {
        for text in ["a b", "a.b", "a/b", "a=b", "é", "a\n", "a\0", "日本"] {
            assert!(is_refused(text), "{text:?}");
        }
    }

    #[test]
    fn la_casse_est_conservee() {
        assert_ne!(
            SessionId::parse("Abc").unwrap(),
            SessionId::parse("abc").unwrap()
        );
    }

    #[test]
    fn un_compteur_donne_toujours_un_identifiant_valide() {
        for number in [0, 1, 9, 10, 16, u32::MAX] {
            let id = SessionId::from_counter(number);
            assert_eq!(id.as_str(), number.to_string());
            assert_eq!(SessionId::parse(id.as_str()).unwrap(), id);
        }
    }

    #[test]
    fn s_ecrit_comme_une_chaine_json() {
        let id = SessionId::parse("s-1").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"s-1\"");
    }
}
