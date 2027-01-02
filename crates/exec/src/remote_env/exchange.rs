//! Un aller-retour avec le client : une question, puis la réplique exacte attendue (K.4, K.6).

use std::io::{Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::Failure;
use crate::error::{ErrorCode, ProtocolError};
use crate::frame::{Frame, FrameKind};
use crate::message::parse;
use crate::wire::{receive, send};

/// Envoie `body` dans une trame de type `question`, lit la trame suivante, vérifie que son type est `reply`, puis
/// lit son JSON. C'est le même aller-retour pour `SENSE`, `ACT` et `RAND`.
pub fn ask<S, Q, A>(
    stream: &mut S,
    question: FrameKind,
    body: &Q,
    reply: FrameKind,
) -> Result<A, Failure>
where
    S: Read + Write,
    Q: Serialize,
    A: DeserializeOwned,
{
    send(stream, question, body)?;
    let frame = receive(stream)?;
    expect_kind(&frame, reply)?;
    Ok(parse(&frame.payload)?)
}

/// Le genre se vérifie avant d'inspecter le JSON (K.3).
fn expect_kind(frame: &Frame, expected: FrameKind) -> Result<(), Failure> {
    if frame.kind == expected {
        return Ok(());
    }
    Err(Failure::Protocol(ProtocolError::new(
        ErrorCode::UnexpectedMessage,
        format!("attendu {expected:?}, reçu {:?}", frame.kind),
    )))
}
