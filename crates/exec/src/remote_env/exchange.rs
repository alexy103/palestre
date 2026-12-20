//! Un aller-retour avec le client : une question, puis la réplique exacte attendue (K.4, K.6).

use std::io::{Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::Failure;
use crate::error::{ErrorCode, ProtocolError};
use crate::frame::{
    Frame, FrameError, FrameKind, MAX_CLIENT_LEN, MAX_SERVER_LEN, read_frame, write_frame,
};
use crate::message::{encode, parse};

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
    let frame = read_frame(stream, MAX_CLIENT_LEN)?;
    expect_kind(&frame, reply)?;
    Ok(parse(&frame.payload)?)
}

fn send<S: Write, Q: Serialize>(stream: &mut S, kind: FrameKind, body: &Q) -> Result<(), Failure> {
    let payload = encode(body).map_err(|error| Failure::Internal(error.to_string()))?;
    match write_frame(stream, kind, &payload, MAX_SERVER_LEN) {
        Ok(()) => Ok(()),
        Err(error @ FrameError::TooLong { .. }) => Err(Failure::Internal(error.to_string())),
        Err(_) => Err(Failure::Lost),
    }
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
