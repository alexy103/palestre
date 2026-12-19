//! Lire une trame (K.2).

use std::io::Read;

use super::{Frame, FrameError, FrameKind, HEADER_LEN};

/// Lit une trame entière. `max_len` est la borne de `len` pour le sens de lecture (K.2).
///
/// Le tampon du payload n'est réservé qu'après avoir vérifié le type et la borne : un `len` énorme annoncé par
/// l'autre côté ne fait jamais allouer plus que `max_len` octets.
pub fn read_frame(reader: &mut impl Read, max_len: u32) -> Result<Frame, FrameError> {
    let (kind, size) = read_header(reader, max_len)?;
    let payload = read_payload(reader, size)?;
    Ok(Frame { kind, payload })
}

/// Lit les 5 octets d'en-tête et rend le type et la taille du payload, déjà vérifiés.
fn read_header(reader: &mut impl Read, max_len: u32) -> Result<(FrameKind, usize), FrameError> {
    let mut header = [0u8; HEADER_LEN];
    reader.read_exact(&mut header)?;
    let [type_byte, len0, len1, len2, len3] = header;

    let kind = FrameKind::from_byte(type_byte).ok_or(FrameError::BadType(type_byte))?;
    let len = u32::from_be_bytes([len0, len1, len2, len3]);
    let size = checked_size(len, max_len)?;
    Ok((kind, size))
}

/// Vérifie `len` contre la borne et le convertit en taille de tampon.
fn checked_size(len: u32, max_len: u32) -> Result<usize, FrameError> {
    let too_long = FrameError::TooLong {
        len: u64::from(len),
        max: max_len,
    };
    if len > max_len {
        return Err(too_long);
    }
    usize::try_from(len).map_err(|_| too_long)
}

fn read_payload(reader: &mut impl Read, size: usize) -> Result<Vec<u8>, FrameError> {
    let mut payload = vec![0u8; size];
    reader.read_exact(&mut payload)?;
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{MAX_CLIENT_LEN, MAX_SERVER_LEN};

    /// Les octets d'une trame : type, `len` en gros-boutiste, payload.
    fn bytes(kind: u8, len: u32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![kind];
        bytes.extend_from_slice(&len.to_be_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    fn read(input: &[u8], max_len: u32) -> Result<Frame, FrameError> {
        read_frame(&mut &input[..], max_len)
    }

    #[test]
    fn lit_une_trame() {
        let frame = read(&bytes(0x13, 3, &[1, 2, 3]), MAX_CLIENT_LEN).unwrap();
        assert_eq!(frame.kind, FrameKind::Submit);
        assert_eq!(frame.payload, vec![1, 2, 3]);
    }

    #[test]
    fn len_est_en_gros_boutiste() {
        // 0x00000100 = 256 en gros-boutiste ; en petit-boutiste, ce serait 65536.
        let payload = vec![7u8; 256];
        let frame = read(&bytes(0x15, 256, &payload), MAX_CLIENT_LEN).unwrap();
        assert_eq!(frame.payload.len(), 256);
    }

    #[test]
    fn accepte_un_payload_vide() {
        let frame = read(&bytes(0x1A, 0, &[]), MAX_CLIENT_LEN).unwrap();
        assert_eq!(frame.kind, FrameKind::Rand);
        assert!(frame.payload.is_empty());
    }

    #[test]
    fn lit_deux_trames_de_suite() {
        let mut input = bytes(0x11, 2, b"{}");
        input.extend(bytes(0x1A, 0, &[]));
        let mut reader = &input[..];

        let first = read_frame(&mut reader, MAX_CLIENT_LEN).unwrap();
        let second = read_frame(&mut reader, MAX_CLIENT_LEN).unwrap();
        assert_eq!(first.kind, FrameKind::Open);
        assert_eq!(second.kind, FrameKind::Rand);
    }

    #[test]
    fn refuse_un_type_hors_de_11_a_1d() {
        for type_byte in (0..=u8::MAX).filter(|byte| !(0x11..=0x1D).contains(byte)) {
            let result = read(&bytes(type_byte, 0, &[]), MAX_CLIENT_LEN);
            assert!(matches!(result, Err(FrameError::BadType(b)) if b == type_byte));
        }
    }

    #[test]
    fn refuse_un_len_trop_grand_avant_de_lire_le_payload() {
        // Le lecteur ne contient que l'en-tête : si le payload était lu, on obtiendrait `Closed`.
        let input = bytes(0x13, MAX_CLIENT_LEN + 1, &[]);
        let result = read(&input, MAX_CLIENT_LEN);
        assert!(matches!(
            result,
            Err(FrameError::TooLong {
                len: 98_308,
                max: 98_307
            })
        ));
    }

    #[test]
    fn refuse_le_plus_grand_len_possible() {
        let result = read(&bytes(0x13, u32::MAX, &[]), MAX_CLIENT_LEN);
        assert!(matches!(result, Err(FrameError::TooLong { .. })));
    }

    #[test]
    fn la_borne_est_incluse() {
        // len == borne passe le contrôle : l'erreur vient alors du payload absent (coupure), pas de la borne.
        let result = read(&bytes(0x13, MAX_CLIENT_LEN, &[]), MAX_CLIENT_LEN);
        assert!(matches!(result, Err(FrameError::Closed)));
    }

    #[test]
    fn la_borne_depend_du_sens() {
        let payload = vec![0u8; 100_000];
        let input = bytes(0x1C, 100_000, &payload);

        assert!(matches!(
            read(&input, MAX_CLIENT_LEN),
            Err(FrameError::TooLong { .. })
        ));
        assert_eq!(read(&input, MAX_SERVER_LEN).unwrap().payload.len(), 100_000);
    }

    #[test]
    fn une_connexion_fermee_est_une_coupure() {
        assert!(matches!(read(&[], MAX_CLIENT_LEN), Err(FrameError::Closed)));
    }

    #[test]
    fn un_en_tete_tronque_est_une_coupure() {
        let input = bytes(0x13, 3, &[1, 2, 3]);
        for cut in 1..HEADER_LEN {
            let result = read(&input[..cut], MAX_CLIENT_LEN);
            assert!(matches!(result, Err(FrameError::Closed)), "coupé à {cut}");
        }
    }

    #[test]
    fn un_payload_tronque_est_une_coupure() {
        let result = read(&bytes(0x13, 3, &[1, 2]), MAX_CLIENT_LEN);
        assert!(matches!(result, Err(FrameError::Closed)));
    }
}
