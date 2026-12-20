//! Les messages JSON du protocole (K.3, K.4, K.8).
//!
//! Cette couche est au-dessus de `frame` (D-007, D-011) : elle ne connaît pas le TCP, seulement des payloads. Elle lit
//! un message du client, vérifie ses champs, et écrit les messages du serveur.

mod request;
mod response;
mod session_id;
mod validate;
mod version;

pub use request::{Acted, Drew, Exec, Open, Sensed};
pub use response::{Act, ActRecord, ErrorBody, ExecResult, Rand, Ready, Sense, Session};
pub use session_id::SessionId;
pub use validate::{SenseAnswer, budget, memory, proto, sense_answer};
pub use version::{PROTO, SPEC, SPEC_VERSION};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{ErrorCode, ProtocolError};

/// Lit le JSON d'un payload. Du JSON invalide, un champ manquant ou d'un mauvais type est un `bad_frame` (K.8).
pub fn parse<T: DeserializeOwned>(payload: &[u8]) -> Result<T, ProtocolError> {
    serde_json::from_slice(payload).map_err(|error| {
        ProtocolError::new(ErrorCode::BadFrame, format!("JSON invalide : {error}"))
    })
}

/// Écrit un message en JSON compact, prêt à devenir le payload d'une trame.
pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_bad_frame<T: std::fmt::Debug>(result: Result<T, ProtocolError>) -> bool {
        matches!(result, Err(error) if error.code == ErrorCode::BadFrame)
    }

    #[test]
    fn lit_un_open_avec_ou_sans_nom() {
        let with_name: Open = parse(br#"{"proto":1,"client":"cli"}"#).unwrap();
        assert_eq!(with_name.proto, 1);
        assert_eq!(with_name.client.as_deref(), Some("cli"));

        let without_name: Open = parse(br#"{"proto":1}"#).unwrap();
        assert_eq!(without_name.client, None);
    }

    #[test]
    fn lit_un_exec() {
        let exec: Exec = parse(br#"{"session":"1","mem":[0,-5],"budget":1000}"#).unwrap();
        assert_eq!(exec.session, "1");
        assert_eq!(exec.mem, vec![0, -5]);
        assert_eq!(exec.budget, 1000);
    }

    #[test]
    fn lit_les_reponses_aux_rappels() {
        let sensed: Sensed = parse(br#"{"value":-1}"#).unwrap();
        assert_eq!(sensed.value, Some(-1));
        let acted: Acted = parse(br#"{"ok":false}"#).unwrap();
        assert!(!acted.ok);
        let drew: Drew = parse(br#"{"value":42}"#).unwrap();
        assert_eq!(drew.value, 42);
    }

    #[test]
    fn ignore_un_champ_inconnu() {
        let open: Open = parse(br#"{"proto":1,"extra":[1,2]}"#).unwrap();
        assert_eq!(open.proto, 1);
    }

    #[test]
    fn refuse_un_json_invalide() {
        for payload in [&b""[..], b"{", b"not json", b"[1]", b"null"] {
            assert!(is_bad_frame(parse::<Open>(payload)), "{payload:?}");
        }
    }

    #[test]
    fn refuse_un_champ_manquant_ou_d_un_mauvais_type() {
        assert!(is_bad_frame(parse::<Open>(br#"{}"#)));
        assert!(is_bad_frame(parse::<Open>(br#"{"proto":"1"}"#)));
        assert!(is_bad_frame(parse::<Exec>(
            br#"{"session":"1","mem":[0],"budget":1.5}"#
        )));
        assert!(is_bad_frame(parse::<Exec>(
            br#"{"session":1,"mem":[0],"budget":10}"#
        )));
        assert!(is_bad_frame(parse::<Drew>(br#"{"value":1.5}"#)));
    }

    #[test]
    fn encode_ecrit_du_json_compact() {
        let payload = encode(&Ready::new(16)).unwrap();
        assert_eq!(
            payload,
            br#"{"proto":1,"spec":"PBC1","spec_version":"1.9.0","sessions_max":16}"#.to_vec()
        );
    }

    #[test]
    fn un_result_a_256_cellules_garde_l_ordre_des_champs() {
        let result = ExecResult {
            mem: vec![0; 256],
            gas_used: 1,
            fault: None,
            act: None,
            trace: vec![],
        };
        let text = String::from_utf8(encode(&result).unwrap()).unwrap();

        let keys = [
            "\"mem\"",
            "\"gas_used\"",
            "\"fault\"",
            "\"act\"",
            "\"trace\"",
        ];
        let positions: Vec<usize> = keys.iter().map(|key| text.find(key).unwrap()).collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
