//! Les vérifications de K.3, K.4 et K.8, une petite fonction par règle.
//!
//! Chaque fonction rend le code d'erreur de K.8 qui correspond. Le gestionnaire d'`EXEC` les appelle dans l'ordre
//! décidé par D-009 : session, session inconnue, mémoire, budget.

use vm::MEM_CELLS;

use super::request::Sensed;
use super::version::PROTO;
use crate::error::{ErrorCode, ProtocolError};

/// La réponse du client à un `SENSE`, une fois vérifiée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SenseAnswer {
    Value(i64),
    /// Le capteur n'existe pas pour le client : la machine lève `BadSensor` (K.3).
    BadSensor,
}

/// `OPEN.proto` doit valoir la version gérée ; sinon `bad_proto` (K.8).
pub fn proto(version: i64) -> Result<(), ProtocolError> {
    if version == PROTO {
        Ok(())
    } else {
        Err(ProtocolError::new(
            ErrorCode::BadProto,
            format!("version de protocole non gérée : {version}"),
        ))
    }
}

/// `EXEC.mem` doit avoir exactement 256 valeurs ; sinon `bad_memory` (K.8, B.1).
pub fn memory(values: &[i64]) -> Result<[i64; MEM_CELLS], ProtocolError> {
    <[i64; MEM_CELLS]>::try_from(values).map_err(|_| {
        ProtocolError::new(
            ErrorCode::BadMemory,
            format!(
                "mem doit avoir exactement {MEM_CELLS} valeurs, pas {}",
                values.len()
            ),
        )
    })
}

/// `EXEC.budget` doit être dans `1..=65535` ; sinon `bad_budget` (K.8, B.1).
pub fn budget(value: i64) -> Result<u16, ProtocolError> {
    match u16::try_from(value) {
        Ok(budget) if budget >= 1 => Ok(budget),
        _ => Err(ProtocolError::new(
            ErrorCode::BadBudget,
            format!("budget hors de 1..=65535 : {value}"),
        )),
    }
}

/// `SENSED` porte `value` **ou** `fault`, jamais les deux (K.3). Seule la faute `BadSensor` est acceptée (D-009).
pub fn sense_answer(sensed: &Sensed) -> Result<SenseAnswer, ProtocolError> {
    match (sensed.value, sensed.fault.as_deref()) {
        (Some(value), None) => Ok(SenseAnswer::Value(value)),
        (None, Some("BadSensor")) => Ok(SenseAnswer::BadSensor),
        (None, Some(other)) => Err(bad_sensed(format!(
            "faute non acceptée dans SENSED : {other}"
        ))),
        (Some(_), Some(_)) => Err(bad_sensed("SENSED porte value et fault".to_owned())),
        (None, None) => Err(bad_sensed("SENSED ne porte ni value ni fault".to_owned())),
    }
}

fn bad_sensed(message: String) -> ProtocolError {
    ProtocolError::new(ErrorCode::BadFrame, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code<T: std::fmt::Debug>(result: Result<T, ProtocolError>) -> ErrorCode {
        result.unwrap_err().code
    }

    fn sensed(value: Option<i64>, fault: Option<&str>) -> Sensed {
        Sensed {
            value,
            fault: fault.map(str::to_owned),
        }
    }

    #[test]
    fn proto_accepte_seulement_1() {
        assert!(proto(1).is_ok());
        for version in [0, 2, -1, i64::MAX] {
            assert_eq!(code(proto(version)), ErrorCode::BadProto);
        }
    }

    #[test]
    fn memory_exige_exactement_256_valeurs() {
        assert!(memory(&[0; 256]).is_ok());
        for len in [0, 1, 255, 257, 1000] {
            assert_eq!(code(memory(&vec![0; len])), ErrorCode::BadMemory, "{len}");
        }
    }

    #[test]
    fn memory_conserve_les_valeurs_et_leur_ordre() {
        let mut values = vec![0i64; 256];
        values[0] = i64::MIN;
        values[100] = 42;
        values[255] = i64::MAX;

        let cells = memory(&values).unwrap();
        assert_eq!(cells[0], i64::MIN);
        assert_eq!(cells[100], 42);
        assert_eq!(cells[255], i64::MAX);
        assert_eq!(cells[1], 0);
    }

    #[test]
    fn budget_accepte_de_1_a_65535() {
        assert_eq!(budget(1).unwrap(), 1);
        assert_eq!(budget(1000).unwrap(), 1000);
        assert_eq!(budget(65535).unwrap(), 65535);
    }

    #[test]
    fn budget_refuse_zero_et_les_valeurs_hors_bornes() {
        for value in [0, -1, 65536, i64::MAX, i64::MIN] {
            assert_eq!(code(budget(value)), ErrorCode::BadBudget, "{value}");
        }
    }

    #[test]
    fn sense_answer_rend_la_valeur() {
        let answer = sense_answer(&sensed(Some(-1), None)).unwrap();
        assert_eq!(answer, SenseAnswer::Value(-1));
    }

    #[test]
    fn sense_answer_ne_confond_pas_zero_et_absence() {
        let answer = sense_answer(&sensed(Some(0), None)).unwrap();
        assert_eq!(answer, SenseAnswer::Value(0));
    }

    #[test]
    fn sense_answer_accepte_la_faute_bad_sensor() {
        let answer = sense_answer(&sensed(None, Some("BadSensor"))).unwrap();
        assert_eq!(answer, SenseAnswer::BadSensor);
    }

    #[test]
    fn sense_answer_refuse_toute_autre_faute() {
        for fault in ["BadHeader", "OutOfGas", "DivByZero", "badsensor", ""] {
            let result = sense_answer(&sensed(None, Some(fault)));
            assert_eq!(code(result), ErrorCode::BadFrame, "{fault:?}");
        }
    }

    #[test]
    fn sense_answer_refuse_value_et_fault_ensemble_ou_aucun() {
        let both = sense_answer(&sensed(Some(1), Some("BadSensor")));
        let neither = sense_answer(&sensed(None, None));
        assert_eq!(code(both), ErrorCode::BadFrame);
        assert_eq!(code(neither), ErrorCode::BadFrame);
    }
}
