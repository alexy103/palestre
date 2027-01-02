//! Une connexion du serveur (K.4, D-015) : son état, sa boucle, et ses gestionnaires.
//!
//! La connexion lit une trame, la confie au gestionnaire de l'état courant, et décide seule des erreurs : un refus du
//! protocole est envoyé au client sous forme d'`ERROR`, puis la connexion se ferme ou non selon K.8 ; une coupure ou
//! une panne ferme sans rien dire.
//!
//! `Executing` (K.4) n'est pas un état stocké : c'est le fait d'être dans `on_exec`, qui bloque pendant que
//! `RemoteEnv` attend les réponses du client.

mod handlers;
pub mod sessions;

#[cfg(test)]
mod tests;

use std::io::{Read, Write};

use pbc::Program;
use sessions::Sessions;

use crate::error::{ErrorCode, ProtocolError};
use crate::failure::Failure;
use crate::frame::{Frame, FrameKind};
use crate::machine::Runner;
use crate::message::ErrorBody;
use crate::wire::{receive, send};

/// Ce que la connexion accepte, selon le dernier message traité (K.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Rien reçu : seul `OPEN` est admis.
    Greeting,
    /// `READY` envoyé : `SUBMIT` et `EXEC` sont admis.
    Idle,
}

pub struct Connection<'a, S: Read + Write, R: Runner> {
    stream: &'a mut S,
    runner: &'a R,
    state: State,
    sessions: Sessions<Program>,
}

impl<'a, S: Read + Write, R: Runner> Connection<'a, S, R> {
    pub fn new(stream: &'a mut S, runner: &'a R) -> Connection<'a, S, R> {
        Connection {
            stream,
            runner,
            state: State::Greeting,
            sessions: Sessions::new(),
        }
    }

    /// Sert la connexion jusqu'à sa fermeture.
    pub fn serve(mut self) {
        loop {
            match self.step() {
                Ok(()) => {}
                Err(Failure::Protocol(error)) => {
                    let sent = self.send_error(&error);
                    if sent.is_err() || error.code.closes_connection() {
                        return;
                    }
                }
                Err(Failure::Lost | Failure::Internal(_)) => return,
            }
        }
    }

    /// Lit une trame et la traite.
    fn step(&mut self) -> Result<(), Failure> {
        let frame = receive(self.stream)?;
        self.dispatch(frame)
    }

    /// Choisit le gestionnaire selon l'état et le genre de la trame (K.4).
    fn dispatch(&mut self, frame: Frame) -> Result<(), Failure> {
        match (self.state, frame.kind) {
            (State::Greeting, FrameKind::Open) => self.on_open(&frame.payload),
            (State::Idle, FrameKind::Submit) => self.on_submit(&frame.payload),
            (State::Idle, FrameKind::Exec) => self.on_exec(&frame.payload),
            (state, kind) => Err(not_allowed(state, kind)),
        }
    }

    fn send_error(&mut self, error: &ProtocolError) -> Result<(), Failure> {
        send(self.stream, FrameKind::Error, &ErrorBody::from(error))
    }
}

/// Une trame valide, mais interdite dans l'état courant (K.8).
fn not_allowed(state: State, kind: FrameKind) -> Failure {
    Failure::Protocol(ProtocolError::new(
        ErrorCode::UnexpectedMessage,
        format!("{kind:?} interdit dans l'état {state:?}"),
    ))
}
