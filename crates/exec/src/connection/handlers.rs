//! Les trois requêtes du client : `OPEN`, `SUBMIT`, `EXEC` (K.3, K.4, D-015).
//!
//! Chaque gestionnaire rend `Result<(), Failure>` : il ne décide ni d'envoyer un `ERROR` ni de fermer, c'est `serve`.

use std::io::{Read, Write};

use super::{Connection, State};
use crate::digest::sha256_hex;
use crate::error::{ErrorCode, ProtocolError};
use crate::failure::Failure;
use crate::frame::FrameKind;
use crate::machine::Runner;
use crate::message::{self, Exec, ExecResult, Open, Ready, Session, SessionId, parse};
use crate::remote_env::RemoteEnv;
use crate::wire::send;

use super::sessions::SESSIONS_MAX;

impl<S: Read + Write, R: Runner> Connection<'_, S, R> {
    /// `OPEN` : vérifie la version du protocole, répond `READY` et passe en `Idle`.
    pub(super) fn on_open(&mut self, payload: &[u8]) -> Result<(), Failure> {
        let open: Open = parse(payload)?;
        message::proto(open.proto)?;
        send(self.stream, FrameKind::Ready, &Ready::new(SESSIONS_MAX))?;
        self.state = State::Idle;
        Ok(())
    }

    /// `SUBMIT` : vérifie la place, charge le programme, l'enregistre et répond `SESSION`.
    ///
    /// La place est vérifiée avant le chargement : si les deux refus s'appliquent, c'est `too_many_sessions` (D-012).
    pub(super) fn on_submit(&mut self, payload: &[u8]) -> Result<(), Failure> {
        self.sessions.check_room()?;
        let program = pbc::load(payload)
            .map_err(|error| ProtocolError::new(ErrorCode::BadProgram, error.to_string()))?;

        let code_len = u32::try_from(program.code_len())
            .map_err(|_| Failure::Internal("code_len au-delà d'un u32".to_owned()))?;
        let session = self.sessions.add(program)?;
        let reply = Session {
            session,
            pbc_sha256: sha256_hex(payload),
            code_len,
        };
        send(self.stream, FrameKind::Session, &reply)
    }

    /// `EXEC` : vérifie la demande, exécute le tour avec des rappels au client, puis répond `RESULT`.
    ///
    /// Ordre des vérifications (D-011) : session, session inconnue, mémoire, budget. Si un rappel échoue, aucun
    /// `RESULT` n'est envoyé (K.6) : l'échec remonte à `serve`.
    pub(super) fn on_exec(&mut self, payload: &[u8]) -> Result<(), Failure> {
        let exec: Exec = parse(payload)?;
        let id = SessionId::parse(&exec.session)?;
        let program = self.sessions.get(&id)?;
        let mut cells = message::memory(&exec.mem)?;
        let gas_budget = message::budget(exec.budget)?;

        let mut env = RemoteEnv::new(self.stream);
        let outcome = self.runner.run(program, &mut cells, gas_budget, &mut env);
        let act = env.finish()?;

        let result = ExecResult {
            mem: cells.to_vec(),
            gas_used: outcome.gas_used,
            fault: outcome.fault.map(|fault| fault.name().to_owned()),
            act,
            trace: outcome.trace,
        };
        send(self.stream, FrameKind::Result, &result)
    }
}
