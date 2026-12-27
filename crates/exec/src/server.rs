//! Le serveur TCP (K.0, sujet §2, D-016) : une connexion après l'autre, sur un seul thread.
//!
//! Un second client attend que le premier ferme sa connexion. Rien n'est partagé entre connexions : chacune a ses
//! propres sessions. Il n'y a pas de délai de lecture.

#[cfg(test)]
mod tests;

use std::io;
use std::net::{TcpListener, TcpStream};

use thiserror::Error;

use crate::connection::Connection;
use crate::machine::Runner;

/// Pourquoi le serveur n'a pas pu démarrer.
#[derive(Debug, Error)]
pub enum ServerError {
    #[error("impossible d'écouter sur {address} : {source}")]
    Bind { address: String, source: io::Error },
}

/// Ouvre le port d'écoute, par exemple `127.0.0.1:9000`.
pub fn bind(address: &str) -> Result<TcpListener, ServerError> {
    TcpListener::bind(address).map_err(|source| ServerError::Bind {
        address: address.to_owned(),
        source,
    })
}

/// Sert chaque connexion jusqu'à sa fermeture, puis passe à la suivante.
///
/// `connections` est `listener.incoming()` en fonctionnement normal. Une connexion qui ne peut pas être acceptée est
/// signalée et n'arrête pas le serveur.
pub fn serve_connections<R: Runner>(
    connections: impl IntoIterator<Item = io::Result<TcpStream>>,
    runner: &R,
) {
    for connection in connections {
        match connection {
            Ok(stream) => serve_connection(stream, runner),
            Err(error) => eprintln!("connexion non acceptée : {error}"),
        }
    }
}

fn serve_connection<R: Runner>(mut stream: TcpStream, runner: &R) {
    // Les rappels sont des allers-retours de petits messages : sans ce réglage, TCP les retarde (algorithme de
    // Nagle). Un échec ne change que la vitesse, on sert quand même.
    let _ = stream.set_nodelay(true);
    Connection::new(&mut stream, runner).serve();
}
