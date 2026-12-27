//! Lecture d'entiers gros-boutistes (§0) dans une suite d'octets, sans jamais paniquer.
//!
//! Chaque fonction rend `None` si les octets demandés dépassent la fin : c'est à l'appelant de dire quelle erreur
//! cela représente (`BadHeader` au chargement, `Truncated` au décodage).

/// Un `u8` à la position `at`.
pub fn read_u8(bytes: &[u8], at: usize) -> Option<u8> {
    // `get` rend une référence vers l'octet, `copied` en fait une copie.
    bytes.get(at).copied()
}

/// Un `u16` gros-boutiste sur les octets `at` et `at + 1`.
pub fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let high = read_u8(bytes, at)?;
    let low = read_u8(bytes, at + 1)?;
    Some(u16::from_be_bytes([high, low]))
}

/// Un `i16` gros-boutiste : les mêmes octets qu'un `u16`, lus en complément à deux.
pub fn read_i16(bytes: &[u8], at: usize) -> Option<i16> {
    let high = read_u8(bytes, at)?;
    let low = read_u8(bytes, at + 1)?;
    Some(i16::from_be_bytes([high, low]))
}

/// Un `u32` gros-boutiste sur les octets `at` à `at + 3`.
pub fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let mut four = [0u8; 4];
    for (i, slot) in four.iter_mut().enumerate() {
        *slot = read_u8(bytes, at + i)?;
    }
    Some(u32::from_be_bytes(four))
}

/// Un `i64` gros-boutiste sur les octets `at` à `at + 7`.
pub fn read_i64(bytes: &[u8], at: usize) -> Option<i64> {
    let mut eight = [0u8; 8];
    for (i, slot) in eight.iter_mut().enumerate() {
        *slot = read_u8(bytes, at + i)?;
    }
    Some(i64::from_be_bytes(eight))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_premier_octet_est_le_poids_fort() {
        assert_eq!(read_u16(&[0x01, 0x02], 0), Some(0x0102));
        assert_eq!(read_u32(&[0x00, 0x00, 0x01, 0x00], 0), Some(256));
        assert_eq!(read_i64(&[0, 0, 0, 0, 0, 0, 0, 42], 0), Some(42));
    }

    #[test]
    fn un_i16_est_signe() {
        assert_eq!(read_i16(&[0xFF, 0xFE], 0), Some(-2));
        assert_eq!(read_u16(&[0xFF, 0xFE], 0), Some(0xFFFE));
        assert_eq!(read_i64(&[0xFF; 8], 0), Some(-1));
    }

    #[test]
    fn lire_au_dela_de_la_fin_rend_none() {
        assert_eq!(read_u8(&[], 0), None);
        assert_eq!(read_u16(&[0x01], 0), None);
        assert_eq!(read_u32(&[1, 2, 3, 4], 1), None);
        assert_eq!(read_i64(&[0; 7], 0), None);
    }
}
