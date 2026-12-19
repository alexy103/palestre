//! Les erreurs de lecture et d'écriture d'une trame.

use std::io;

use thiserror::Error;

/// Pourquoi une trame n'a pas pu être lue ou écrite.
///
/// Chaque cas appelle un traitement différent plus haut (K.8) :
/// - `Closed` : la connexion est close, sans `ERROR` ;
/// - `BadType` et `TooLong` : `ERROR bad_frame`, puis fermeture ;
/// - `Io` : une vraie panne du réseau.
#[derive(Debug, Error)]
pub enum FrameError {
    #[error("connexion fermée avant la fin d'une trame")]
    Closed,
    #[error("type de trame inconnu : {0:#04x}")]
    BadType(u8),
    #[error("longueur {len} au-delà de la borne {max}")]
    TooLong { len: u64, max: u32 },
    #[error("erreur d'entrée/sortie : {0}")]
    Io(io::Error),
}

impl From<io::Error> for FrameError {
    /// Une fin de flux prématurée est une coupure (`Closed`), toute autre erreur est une panne (`Io`).
    fn from(error: io::Error) -> FrameError {
        match error.kind() {
            io::ErrorKind::UnexpectedEof => FrameError::Closed,
            _ => FrameError::Io(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_fin_de_flux_est_une_coupure() {
        let error = io::Error::from(io::ErrorKind::UnexpectedEof);
        assert!(matches!(FrameError::from(error), FrameError::Closed));
    }

    #[test]
    fn une_autre_erreur_reste_une_panne() {
        let error = io::Error::from(io::ErrorKind::ConnectionReset);
        assert!(matches!(FrameError::from(error), FrameError::Io(_)));
    }
}
