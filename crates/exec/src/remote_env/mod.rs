//! Les rappels de la machine au client : `SENSE`, `ACT`, `RAND` (K.1, K.6, D-013).
//!
//! `RemoteEnv` est ce que la VM appelle pendant l'exécution. Il pose la question au client, attend la réplique exacte
//! (K.4) et rend la réponse. Il ne connaît pas le trait de la VM : un petit adaptateur fera le lien (D-013).
//!
//! **Après un échec** (client muet, trame invalide, mauvaise réplique), `RemoteEnv` note la cause et répond des valeurs
//! neutres sans toucher au réseau jusqu'à la fin du tour : le gaz borne ce temps. [`RemoteEnv::finish`] rend alors la
//! cause, et le serveur n'émet aucun `RESULT` (K.6).

mod exchange;
mod failure;

#[cfg(test)]
mod tests;

use std::io::{Read, Write};

use exchange::ask;
pub use failure::Failure;

use crate::frame::FrameKind;
use crate::message::{Act, ActRecord, Acted, Drew, Rand, Sense, SenseAnswer, Sensed, sense_answer};

pub struct RemoteEnv<'a, S: Read + Write> {
    stream: &'a mut S,
    failure: Option<Failure>,
    act: Option<ActRecord>,
}

impl<S: Read + Write> RemoteEnv<'_, S> {
    pub fn new(stream: &mut S) -> RemoteEnv<'_, S> {
        RemoteEnv {
            stream,
            failure: None,
            act: None,
        }
    }

    /// `SENSE k` (E.3). Après un échec : `Value(0)`.
    pub fn ask_sense(&mut self, k: u8) -> SenseAnswer {
        self.call(SenseAnswer::Value(0), |stream| {
            let sensed: Sensed = ask(stream, FrameKind::Sense, &Sense { k }, FrameKind::Sensed)?;
            Ok(sense_answer(&sensed)?)
        })
    }

    /// `ACT` (E.4) : rend l'issue de l'action et la note pour `RESULT`. Après un échec : `false`.
    pub fn ask_act(&mut self, kind: &'static str, arg: i64) -> bool {
        let ok = self.call(false, |stream| {
            let acted: Acted = ask(stream, FrameKind::Act, &Act { kind, arg }, FrameKind::Acted)?;
            Ok(acted.ok)
        });
        if self.failure.is_none() {
            self.act = Some(ActRecord { kind, arg, ok });
        }
        ok
    }

    /// `RAND` (K.6). Après un échec : `0`.
    pub fn ask_rand(&mut self) -> i64 {
        self.call(0, |stream| {
            let drew: Drew = ask(stream, FrameKind::Rand, &Rand {}, FrameKind::Drew)?;
            Ok(drew.value)
        })
    }

    /// Fin du tour : l'action tentée (`None` si aucune), ou la première cause d'échec.
    pub fn finish(self) -> Result<Option<ActRecord>, Failure> {
        match self.failure {
            Some(failure) => Err(failure),
            None => Ok(self.act),
        }
    }

    /// Fait l'aller-retour `exchange`, sauf si un échec a déjà eu lieu : alors rend `neutral`, sans toucher au flux.
    fn call<T>(&mut self, neutral: T, exchange: impl FnOnce(&mut S) -> Result<T, Failure>) -> T {
        if self.failure.is_some() {
            return neutral;
        }
        match exchange(self.stream) {
            Ok(value) => value,
            Err(failure) => {
                self.failure = Some(failure);
                neutral
            }
        }
    }
}
