//! La table des sessions d'une connexion (K.4, K.7).

use crate::error::{ErrorCode, ProtocolError};
use crate::message::SessionId;

/// Nombre maximal de sessions ouvertes sur une connexion, annoncé dans `READY` (K.3, K.7).
pub const SESSIONS_MAX: u32 = 16;

/// Les programmes chargés sur une connexion. `P` est le programme chargé : la table ne regarde jamais dedans (D-012).
///
/// Une session vit jusqu'à la fermeture de la connexion (K.4, K.9) : on n'en retire jamais.
#[derive(Debug)]
pub struct Sessions<P> {
    entries: Vec<(SessionId, P)>,
    next_number: u32,
}

impl<P> Sessions<P> {
    pub fn new() -> Sessions<P> {
        Sessions {
            entries: Vec::new(),
            next_number: 1,
        }
    }

    /// Vérifie qu'il reste de la place ; sinon `too_many_sessions`, qui ne ferme pas la connexion (K.8).
    pub fn check_room(&self) -> Result<(), ProtocolError> {
        let used = u32::try_from(self.entries.len()).unwrap_or(u32::MAX);
        if used < SESSIONS_MAX {
            Ok(())
        } else {
            Err(ProtocolError::new(
                ErrorCode::TooManySessions,
                format!("{SESSIONS_MAX} sessions déjà ouvertes sur cette connexion"),
            ))
        }
    }

    /// Enregistre un programme chargé et rend l'identifiant de sa session : `"1"`, puis `"2"`, etc.
    pub fn add(&mut self, program: P) -> Result<SessionId, ProtocolError> {
        self.check_room()?;
        let id = SessionId::from_counter(self.next_number);
        self.next_number = self.next_number.saturating_add(1);
        self.entries.push((id.clone(), program));
        Ok(id)
    }

    /// Le programme d'une session, ou `no_such_session` si cette connexion ne la connaît pas (K.8).
    pub fn get(&self, id: &SessionId) -> Result<&P, ProtocolError> {
        for (entry_id, program) in &self.entries {
            if entry_id == id {
                return Ok(program);
            }
        }
        Err(ProtocolError::new(
            ErrorCode::NoSuchSession,
            format!("session inconnue sur cette connexion : {}", id.as_str()),
        ))
    }
}

impl<P> Default for Sessions<P> {
    fn default() -> Sessions<P> {
        Sessions::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> SessionId {
        SessionId::parse(text).unwrap()
    }

    fn code<T: std::fmt::Debug>(result: Result<T, ProtocolError>) -> ErrorCode {
        result.unwrap_err().code
    }

    #[test]
    fn les_identifiants_sont_1_2_3() {
        let mut sessions = Sessions::new();
        assert_eq!(sessions.add("a").unwrap().as_str(), "1");
        assert_eq!(sessions.add("b").unwrap().as_str(), "2");
        assert_eq!(sessions.add("c").unwrap().as_str(), "3");
    }

    #[test]
    fn chaque_connexion_repart_de_1() {
        let mut first = Sessions::new();
        let mut second = Sessions::new();
        first.add(0).unwrap();
        first.add(0).unwrap();
        assert_eq!(second.add(0).unwrap().as_str(), "1");
    }

    #[test]
    fn get_rend_le_programme_de_la_session() {
        let mut sessions = Sessions::new();
        let first = sessions.add("premier").unwrap();
        let second = sessions.add("second").unwrap();
        assert_eq!(sessions.get(&first).unwrap(), &"premier");
        assert_eq!(sessions.get(&second).unwrap(), &"second");
    }

    #[test]
    fn deux_programmes_identiques_donnent_deux_sessions() {
        let mut sessions = Sessions::new();
        let first = sessions.add("meme").unwrap();
        let second = sessions.add("meme").unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn une_session_inconnue_est_refusee() {
        let mut sessions = Sessions::new();
        sessions.add("a").unwrap();
        assert_eq!(code(sessions.get(&id("2"))), ErrorCode::NoSuchSession);
        assert_eq!(code(sessions.get(&id("abc"))), ErrorCode::NoSuchSession);
    }

    #[test]
    fn la_comparaison_est_exacte() {
        let mut sessions = Sessions::new();
        sessions.add("a").unwrap();
        assert_eq!(code(sessions.get(&id("01"))), ErrorCode::NoSuchSession);
    }

    #[test]
    fn une_table_vide_ne_connait_rien() {
        let sessions: Sessions<u8> = Sessions::new();
        assert_eq!(code(sessions.get(&id("1"))), ErrorCode::NoSuchSession);
    }

    #[test]
    fn seize_sessions_passent_la_dix_septieme_est_refusee() {
        let mut sessions = Sessions::new();
        for number in 1..=SESSIONS_MAX {
            assert_eq!(sessions.add(number).unwrap().as_str(), number.to_string());
        }
        assert_eq!(code(sessions.check_room()), ErrorCode::TooManySessions);
        assert_eq!(code(sessions.add(99)), ErrorCode::TooManySessions);
    }

    #[test]
    fn apres_le_refus_les_sessions_existantes_restent_utilisables() {
        let mut sessions = Sessions::new();
        let first = sessions.add(1).unwrap();
        for number in 2..=SESSIONS_MAX {
            sessions.add(number).unwrap();
        }
        assert!(sessions.add(99).is_err());

        assert_eq!(sessions.get(&first).unwrap(), &1);
        assert_eq!(code(sessions.get(&id("17"))), ErrorCode::NoSuchSession);
    }

    #[test]
    fn check_room_ne_consomme_rien() {
        let mut sessions: Sessions<u8> = Sessions::new();
        sessions.check_room().unwrap();
        sessions.check_room().unwrap();
        assert_eq!(sessions.add(0).unwrap().as_str(), "1");
    }
}
