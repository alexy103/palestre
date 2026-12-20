//! Les messages envoyés par le serveur (K.3).
//!
//! L'ordre des champs de chaque structure est celui de K.3 : serde écrit les champs dans l'ordre de la déclaration, ce
//! qui garde le JSON identique octet pour octet d'une exécution à l'autre (K.5).

use serde::Serialize;

use super::session_id::SessionId;
use super::version::{PROTO, SPEC, SPEC_VERSION};
use crate::error::{ErrorCode, ProtocolError};

/// `READY` : réponse à `OPEN`.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Ready {
    pub proto: i64,
    pub spec: &'static str,
    pub spec_version: &'static str,
    pub sessions_max: u32,
}

impl Ready {
    pub fn new(sessions_max: u32) -> Ready {
        Ready {
            proto: PROTO,
            spec: SPEC,
            spec_version: SPEC_VERSION,
            sessions_max,
        }
    }
}

/// `SESSION` : réponse à `SUBMIT`. `pbc_sha256` et `code_len` sont un checksum de conformité, pas l'identifiant (K.4).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Session {
    pub session: SessionId,
    pub pbc_sha256: String,
    pub code_len: u32,
}

/// `SENSE` : rappel au client, capteur `k` (E.3).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Sense {
    pub k: u8,
}

/// `ACT` : rappel au client, action `kind` (`"MOVE"`, `"TAKE"`, `"DROP"` ou `"EAT"`) et son argument (E.4).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Act {
    pub kind: &'static str,
    pub arg: i64,
}

/// `RAND` : rappel au client, sans champ (`{}`, K.6).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Rand {}

/// L'action tentée pendant l'exécution, dans `RESULT` (K.3).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ActRecord {
    pub kind: &'static str,
    pub arg: i64,
    pub ok: bool,
}

/// `RESULT` : fin de l'exécution. `fault` est une chaîne exacte de B.5, ou `null`.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ExecResult {
    pub mem: Vec<i64>,
    pub gas_used: u64,
    pub fault: Option<String>,
    pub act: Option<ActRecord>,
    pub trace: Vec<i64>,
}

/// `ERROR` : un code de K.8 et un message lisible.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
}

impl From<&ProtocolError> for ErrorBody {
    fn from(error: &ProtocolError) -> ErrorBody {
        ErrorBody {
            code: error.code,
            message: error.message.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json<T: Serialize>(message: &T) -> String {
        serde_json::to_string(message).unwrap()
    }

    #[test]
    fn ready_annonce_les_versions() {
        assert_eq!(
            json(&Ready::new(16)),
            r#"{"proto":1,"spec":"PBC1","spec_version":"1.9.0","sessions_max":16}"#
        );
    }

    #[test]
    fn session_s_ecrit_comme_dans_k3() {
        let session = Session {
            session: SessionId::parse("1").unwrap(),
            pbc_sha256: "ab".repeat(32),
            code_len: 42,
        };
        let expected = format!(
            r#"{{"session":"1","pbc_sha256":"{}","code_len":42}}"#,
            "ab".repeat(32)
        );
        assert_eq!(json(&session), expected);
    }

    #[test]
    fn les_rappels_s_ecrivent_comme_dans_k3() {
        assert_eq!(json(&Sense { k: 7 }), r#"{"k":7}"#);
        assert_eq!(
            json(&Act {
                kind: "MOVE",
                arg: 0
            }),
            r#"{"kind":"MOVE","arg":0}"#
        );
        assert_eq!(json(&Rand {}), "{}");
    }

    #[test]
    fn result_s_ecrit_comme_dans_k3() {
        let result = ExecResult {
            mem: vec![0, 98, -1],
            gas_used: 137,
            fault: None,
            act: Some(ActRecord {
                kind: "MOVE",
                arg: 0,
                ok: true,
            }),
            trace: vec![1, 7],
        };
        assert_eq!(
            json(&result),
            r#"{"mem":[0,98,-1],"gas_used":137,"fault":null,"act":{"kind":"MOVE","arg":0,"ok":true},"trace":[1,7]}"#
        );
    }

    #[test]
    fn result_sans_action_ecrit_null_et_garde_la_faute() {
        let result = ExecResult {
            mem: vec![],
            gas_used: 0,
            fault: Some("OutOfGas".to_owned()),
            act: None,
            trace: vec![],
        };
        assert_eq!(
            json(&result),
            r#"{"mem":[],"gas_used":0,"fault":"OutOfGas","act":null,"trace":[]}"#
        );
    }

    #[test]
    fn error_porte_le_code_et_le_message() {
        let error = ProtocolError::new(ErrorCode::BadFrame, "JSON invalide");
        assert_eq!(
            json(&ErrorBody::from(&error)),
            r#"{"code":"bad_frame","message":"JSON invalide"}"#
        );
    }
}
