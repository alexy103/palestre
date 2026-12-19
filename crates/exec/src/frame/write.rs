//! Écrire une trame (K.2).

use std::io::Write;

use super::{FrameError, FrameKind, HEADER_LEN};

/// Écrit une trame entière. `max_len` est la borne de `len` pour le sens d'écriture (K.2) : une trame trop grande
/// n'est jamais émise.
///
/// L'en-tête et le payload sont assemblés dans un seul tampon, pour un seul `write_all`.
pub fn write_frame(
    writer: &mut impl Write,
    kind: FrameKind,
    payload: &[u8],
    max_len: u32,
) -> Result<(), FrameError> {
    let len = checked_len(payload.len(), max_len)?;

    let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
    bytes.push(kind.byte());
    bytes.extend_from_slice(&len.to_be_bytes());
    bytes.extend_from_slice(payload);

    writer.write_all(&bytes)?;
    writer.flush()?;
    Ok(())
}

/// Vérifie la taille du payload contre la borne et la convertit en `len` de l'en-tête.
fn checked_len(size: usize, max_len: u32) -> Result<u32, FrameError> {
    match u32::try_from(size) {
        Ok(len) if len <= max_len => Ok(len),
        _ => Err(FrameError::TooLong {
            len: u64::try_from(size).unwrap_or(u64::MAX),
            max: max_len,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::MAX_CLIENT_LEN;

    fn write(kind: FrameKind, payload: &[u8], max_len: u32) -> (Result<(), FrameError>, Vec<u8>) {
        let mut out = Vec::new();
        let result = write_frame(&mut out, kind, payload, max_len);
        (result, out)
    }

    #[test]
    fn ecrit_les_octets_de_k2() {
        let (result, out) = write(FrameKind::Ready, b"{}", MAX_CLIENT_LEN);
        result.unwrap();
        assert_eq!(out, vec![0x12, 0, 0, 0, 2, b'{', b'}']);
    }

    #[test]
    fn len_est_en_gros_boutiste() {
        let payload = vec![7u8; 256];
        let (result, out) = write(FrameKind::Exec, &payload, MAX_CLIENT_LEN);
        result.unwrap();
        assert_eq!(out.get(..5), Some(&[0x15, 0, 0, 1, 0][..]));
        assert_eq!(out.len(), 5 + 256);
    }

    #[test]
    fn ecrit_un_payload_vide() {
        let (result, out) = write(FrameKind::Rand, &[], MAX_CLIENT_LEN);
        result.unwrap();
        assert_eq!(out, vec![0x1A, 0, 0, 0, 0]);
    }

    #[test]
    fn accepte_un_payload_egal_a_la_borne() {
        let payload = vec![0u8; MAX_CLIENT_LEN as usize];
        let (result, out) = write(FrameKind::Submit, &payload, MAX_CLIENT_LEN);
        result.unwrap();
        assert_eq!(out.len(), 5 + MAX_CLIENT_LEN as usize);
    }

    #[test]
    fn refuse_un_payload_trop_grand_sans_rien_ecrire() {
        let payload = vec![0u8; MAX_CLIENT_LEN as usize + 1];
        let (result, out) = write(FrameKind::Submit, &payload, MAX_CLIENT_LEN);
        assert!(matches!(
            result,
            Err(FrameError::TooLong {
                len: 98_308,
                max: 98_307
            })
        ));
        assert!(out.is_empty());
    }
}
