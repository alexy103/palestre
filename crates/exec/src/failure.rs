//! Pourquoi un échange avec le client a échoué, et ce que le serveur doit en faire (D-013, D-015).

use crate::error::{ErrorCode, ProtocolError};
use crate::frame::FrameError;

/// La cause de l'échec d'une requête ou d'un rappel. Dans tous les cas, aucun `RESULT` n'est émis (K.6).
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// Connexion coupée ou panne réseau : fermer **sans** `ERROR` (K.8).
    Lost,
    /// Refus du protocole : envoyer cet `ERROR`, puis fermer.
    Protocol(ProtocolError),
    /// Un message du serveur n'a pas pu être écrit : ne peut pas arriver, fermer sans `ERROR`.
    Internal(String),
}

impl From<ProtocolError> for Failure {
    fn from(error: ProtocolError) -> Failure {
        Failure::Protocol(error)
    }
}

/// Une erreur de **lecture** d'une trame du client (K.2, K.8).
impl From<FrameError> for Failure {
    fn from(error: FrameError) -> Failure {
        match error {
            FrameError::Closed | FrameError::Io(_) => Failure::Lost,
            FrameError::BadType(_) | FrameError::TooLong { .. } => {
                Failure::Protocol(ProtocolError::new(ErrorCode::BadFrame, error.to_string()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn une_coupure_ou_une_panne_ferme_sans_erreur() {
        assert_eq!(Failure::from(FrameError::Closed), Failure::Lost);
        let io_error = FrameError::Io(io::Error::from(io::ErrorKind::ConnectionReset));
        assert_eq!(Failure::from(io_error), Failure::Lost);
    }

    #[test]
    fn une_trame_invalide_est_un_bad_frame() {
        let bad_type = Failure::from(FrameError::BadType(0x99));
        let too_long = Failure::from(FrameError::TooLong { len: 5, max: 1 });
        for failure in [bad_type, too_long] {
            assert!(matches!(
                failure,
                Failure::Protocol(ProtocolError {
                    code: ErrorCode::BadFrame,
                    ..
                })
            ));
        }
    }

    #[test]
    fn un_refus_du_protocole_garde_son_code() {
        let error = ProtocolError::new(ErrorCode::UnexpectedMessage, "x");
        assert_eq!(Failure::from(error.clone()), Failure::Protocol(error));
    }
}
