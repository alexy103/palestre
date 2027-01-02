//! Écrire et lire un message complet sur le fil : un message JSON dans une trame, une trame du client (D-015).
//!
//! C'est la jonction entre `frame` (les octets) et `message` (le JSON), partagée par la connexion et par les rappels.

use std::io::{Read, Write};

use serde::Serialize;

use crate::failure::Failure;
use crate::frame::{
    Frame, FrameError, FrameKind, MAX_CLIENT_LEN, MAX_SERVER_LEN, read_frame, write_frame,
};
use crate::message::encode;

/// Écrit `body` en JSON dans une trame de type `kind`.
///
/// Une coupure ou une panne d'écriture est `Lost`. Un message impossible à écrire, ou trop grand pour la borne du
/// serveur (K.2), ne peut pas arriver : c'est `Internal`.
pub fn send<S: Write, B: Serialize>(
    stream: &mut S,
    kind: FrameKind,
    body: &B,
) -> Result<(), Failure> {
    let payload = encode(body).map_err(|error| Failure::Internal(error.to_string()))?;
    match write_frame(stream, kind, &payload, MAX_SERVER_LEN) {
        Ok(()) => Ok(()),
        Err(error @ FrameError::TooLong { .. }) => Err(Failure::Internal(error.to_string())),
        Err(_) => Err(Failure::Lost),
    }
}

/// Lit la trame suivante du client, avec la borne de K.2 pour ce sens.
pub fn receive<S: Read>(stream: &mut S) -> Result<Frame, Failure> {
    Ok(read_frame(stream, MAX_CLIENT_LEN)?)
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::error::{ErrorCode, ProtocolError};
    use crate::message::Sense;

    struct BrokenPipe;

    impl Write for BrokenPipe {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn send_ecrit_le_json_dans_une_trame() {
        let mut out = Vec::new();
        send(&mut out, FrameKind::Sense, &Sense { k: 7 }).unwrap();
        assert_eq!(out, [&[0x16, 0, 0, 0, 7][..], br#"{"k":7}"#].concat());
    }

    #[test]
    fn send_sur_un_flux_casse_est_une_coupure() {
        let result = send(&mut BrokenPipe, FrameKind::Rand, &Sense { k: 0 });
        assert_eq!(result, Err(Failure::Lost));
    }

    #[test]
    fn receive_lit_une_trame() {
        let mut input: &[u8] = &[0x1A, 0, 0, 0, 2, b'{', b'}'];
        let frame = receive(&mut input).unwrap();
        assert_eq!(frame.kind, FrameKind::Rand);
        assert_eq!(frame.payload, b"{}");
    }

    #[test]
    fn receive_traduit_les_erreurs_de_trame() {
        let mut closed: &[u8] = &[];
        assert_eq!(receive(&mut closed), Err(Failure::Lost));

        let mut bad_type: &[u8] = &[0x99, 0, 0, 0, 0];
        let failure = receive(&mut bad_type).unwrap_err();
        assert!(matches!(
            failure,
            Failure::Protocol(ProtocolError {
                code: ErrorCode::BadFrame,
                ..
            })
        ));
    }
}
