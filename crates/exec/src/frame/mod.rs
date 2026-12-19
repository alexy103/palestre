//! La trame du protocole d'exécution distante (K.2) : `type (1 octet) + len (4 octets, gros-boutiste) + payload`.
//!
//! Cette couche est la plus basse (D-007, D-008) : elle ne connaît ni le JSON ni le TCP, seulement des octets lus
//! depuis un [`std::io::Read`] et écrits dans un [`std::io::Write`]. Elle est publique pour qu'un client (le banc de
//! conformité) parle les mêmes trames que le serveur.

mod error;
mod kind;
mod read;
mod write;

pub use error::FrameError;
pub use kind::FrameKind;
pub use read::read_frame;
pub use write::write_frame;

/// Taille de l'en-tête : un octet de type et quatre octets de `len` (K.2).
pub const HEADER_LEN: usize = 5;

/// Borne de `len` du client vers le serveur : la taille maximale d'un `.pbc`, `8 + 8 × 4095 + 4 + 65535` (K.2).
pub const MAX_CLIENT_LEN: u32 = 98_307;

/// Borne de `len` du serveur vers le client : un `RESULT` porte au plus `256 + 65535` entiers en JSON (K.2).
pub const MAX_SERVER_LEN: u32 = 4_194_304;

/// Une trame lue : son type et son payload (du JSON, ou les octets bruts d'un `SUBMIT`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: FrameKind,
    pub payload: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_bornes_de_k2() {
        assert_eq!(u64::from(MAX_CLIENT_LEN), 8 + 8 * 4095 + 4 + 65535);
        assert_eq!(MAX_SERVER_LEN, 4 * 1024 * 1024);
    }

    #[test]
    fn ce_qui_est_ecrit_se_relit_pour_chaque_type() {
        let payloads: [&[u8]; 3] = [&[], b"{\"k\":7}", &[0, 255, 0x43, 0x11]];
        let kinds = (0..=u8::MAX).filter_map(FrameKind::from_byte);

        for kind in kinds {
            for payload in payloads {
                let mut wire = Vec::new();
                write_frame(&mut wire, kind, payload, MAX_CLIENT_LEN).unwrap();

                let frame = read_frame(&mut &wire[..], MAX_CLIENT_LEN).unwrap();
                assert_eq!(frame.kind, kind);
                assert_eq!(frame.payload, payload);
            }
        }
    }
}
