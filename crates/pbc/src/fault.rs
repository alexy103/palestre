//! Les 16 fautes de la spécification (B.5), en liste fermée.
//!
//! Déclarées ici plutôt que dans `vm` parce que `pbc` en lève quatre lui-même (`BadHeader` au chargement,
//! `PcOutOfRange`, `BadOpcode` et `Truncated` au décodage) et ne peut pas dépendre de `vm` (D-001, D-010).

/// Une faute de B.5. Le nom normatif, celui qui circule dans `RESULT` (K.3), est donné par [`Fault::name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    BadHeader,
    BadConst,
    BadOpcode,
    Truncated,
    PcOutOfRange,
    BadJump,
    StackUnderflow,
    StackOverflow,
    CallStackOverflow,
    CallStackUnderflow,
    OutOfGas,
    DivByZero,
    OutOfBounds,
    BadSensor,
    BadAction,
    AlreadyActed,
}

impl Fault {
    /// La chaîne exacte de B.5, par exemple `"DivByZero"`.
    pub fn name(self) -> &'static str {
        match self {
            Fault::BadHeader => "BadHeader",
            Fault::BadConst => "BadConst",
            Fault::BadOpcode => "BadOpcode",
            Fault::Truncated => "Truncated",
            Fault::PcOutOfRange => "PcOutOfRange",
            Fault::BadJump => "BadJump",
            Fault::StackUnderflow => "StackUnderflow",
            Fault::StackOverflow => "StackOverflow",
            Fault::CallStackOverflow => "CallStackOverflow",
            Fault::CallStackUnderflow => "CallStackUnderflow",
            Fault::OutOfGas => "OutOfGas",
            Fault::DivByZero => "DivByZero",
            Fault::OutOfBounds => "OutOfBounds",
            Fault::BadSensor => "BadSensor",
            Fault::BadAction => "BadAction",
            Fault::AlreadyActed => "AlreadyActed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_seize_noms_sont_ceux_de_b5() {
        // Recopiés de B.5, dans l'ordre de la liste.
        let attendus = [
            (Fault::BadHeader, "BadHeader"),
            (Fault::BadConst, "BadConst"),
            (Fault::BadOpcode, "BadOpcode"),
            (Fault::Truncated, "Truncated"),
            (Fault::PcOutOfRange, "PcOutOfRange"),
            (Fault::BadJump, "BadJump"),
            (Fault::StackUnderflow, "StackUnderflow"),
            (Fault::StackOverflow, "StackOverflow"),
            (Fault::CallStackOverflow, "CallStackOverflow"),
            (Fault::CallStackUnderflow, "CallStackUnderflow"),
            (Fault::OutOfGas, "OutOfGas"),
            (Fault::DivByZero, "DivByZero"),
            (Fault::OutOfBounds, "OutOfBounds"),
            (Fault::BadSensor, "BadSensor"),
            (Fault::BadAction, "BadAction"),
            (Fault::AlreadyActed, "AlreadyActed"),
        ];
        for (fault, nom) in attendus {
            assert_eq!(fault.name(), nom);
        }
    }
}
