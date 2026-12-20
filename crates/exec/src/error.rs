//! Les erreurs du protocole : les codes de K.8 et l'erreur que les validations rendent.

use serde::Serialize;
use thiserror::Error;

/// Les huit codes d'erreur de K.8, écrits en `snake_case` dans le JSON de `ERROR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadFrame,
    BadProto,
    BadProgram,
    TooManySessions,
    NoSuchSession,
    BadMemory,
    BadBudget,
    UnexpectedMessage,
}

impl ErrorCode {
    /// Vrai si la connexion doit être fermée après l'`ERROR` (K.8).
    ///
    /// `too_many_sessions` et `no_such_session` refusent une demande précise : la connexion reste utilisable.
    pub fn closes_connection(self) -> bool {
        !matches!(self, ErrorCode::TooManySessions | ErrorCode::NoSuchSession)
    }
}

/// Une demande refusée par le protocole : le code à renvoyer au client et un message lisible.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{code:?} : {message}")]
pub struct ProtocolError {
    pub code: ErrorCode,
    pub message: String,
}

impl ProtocolError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> ProtocolError {
        ProtocolError {
            code,
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_codes_s_ecrivent_comme_dans_k8() {
        let codes = [
            (ErrorCode::BadFrame, "bad_frame"),
            (ErrorCode::BadProto, "bad_proto"),
            (ErrorCode::BadProgram, "bad_program"),
            (ErrorCode::TooManySessions, "too_many_sessions"),
            (ErrorCode::NoSuchSession, "no_such_session"),
            (ErrorCode::BadMemory, "bad_memory"),
            (ErrorCode::BadBudget, "bad_budget"),
            (ErrorCode::UnexpectedMessage, "unexpected_message"),
        ];
        for (code, text) in codes {
            let json = serde_json::to_string(&code).unwrap();
            assert_eq!(json, format!("\"{text}\""));
        }
    }

    #[test]
    fn seuls_deux_codes_laissent_la_connexion_ouverte() {
        assert!(!ErrorCode::TooManySessions.closes_connection());
        assert!(!ErrorCode::NoSuchSession.closes_connection());

        let closing = [
            ErrorCode::BadFrame,
            ErrorCode::BadProto,
            ErrorCode::BadProgram,
            ErrorCode::BadMemory,
            ErrorCode::BadBudget,
            ErrorCode::UnexpectedMessage,
        ];
        for code in closing {
            assert!(code.closes_connection(), "{code:?}");
        }
    }
}
