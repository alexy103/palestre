//! Le type d'une trame (K.2, K.3) : un octet dans `0x11..=0x1D`.

/// Les 13 types de trame de la table K.3. Il n'existe pas d'autre valeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Open = 0x11,
    Ready = 0x12,
    Submit = 0x13,
    Session = 0x14,
    Exec = 0x15,
    Sense = 0x16,
    Sensed = 0x17,
    Act = 0x18,
    Acted = 0x19,
    Rand = 0x1A,
    Drew = 0x1B,
    Result = 0x1C,
    Error = 0x1D,
}

impl FrameKind {
    /// Le type correspondant à un octet, ou `None` hors de `0x11..=0x1D` (K.2).
    pub fn from_byte(byte: u8) -> Option<FrameKind> {
        match byte {
            0x11 => Some(FrameKind::Open),
            0x12 => Some(FrameKind::Ready),
            0x13 => Some(FrameKind::Submit),
            0x14 => Some(FrameKind::Session),
            0x15 => Some(FrameKind::Exec),
            0x16 => Some(FrameKind::Sense),
            0x17 => Some(FrameKind::Sensed),
            0x18 => Some(FrameKind::Act),
            0x19 => Some(FrameKind::Acted),
            0x1A => Some(FrameKind::Rand),
            0x1B => Some(FrameKind::Drew),
            0x1C => Some(FrameKind::Result),
            0x1D => Some(FrameKind::Error),
            _ => None,
        }
    }

    /// L'octet qui représente ce type sur le fil.
    pub fn byte(self) -> u8 {
        self as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_octets_suivent_la_table_k3() {
        let table = [
            (FrameKind::Open, 0x11),
            (FrameKind::Ready, 0x12),
            (FrameKind::Submit, 0x13),
            (FrameKind::Session, 0x14),
            (FrameKind::Exec, 0x15),
            (FrameKind::Sense, 0x16),
            (FrameKind::Sensed, 0x17),
            (FrameKind::Act, 0x18),
            (FrameKind::Acted, 0x19),
            (FrameKind::Rand, 0x1A),
            (FrameKind::Drew, 0x1B),
            (FrameKind::Result, 0x1C),
            (FrameKind::Error, 0x1D),
        ];
        for (kind, byte) in table {
            assert_eq!(kind.byte(), byte);
            assert_eq!(FrameKind::from_byte(byte), Some(kind));
        }
    }

    #[test]
    fn seuls_les_octets_11_a_1d_sont_des_types() {
        for byte in 0..=u8::MAX {
            let is_kind = FrameKind::from_byte(byte).is_some();
            assert_eq!(is_kind, (0x11..=0x1D).contains(&byte), "octet {byte:#04x}");
        }
    }
}
