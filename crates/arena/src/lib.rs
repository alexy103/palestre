//! Arène locale (annexe E) : grille, ressources, murs, déroulement des tours (E.2), capteurs (E.3), actions (E.4) et
//! fin de partie (E.5).
//!
//! Responsable : Alexy (D). Décisions : `journal/D-004-mise-en-place-du-monde.md`,
//! `journal/D-005-architecture-de-l-arene.md`.
//!
//! # Règles propres à ce crate
//!
//! - L'arène joue le rôle du « monde » : elle répond aux rappels de la machine, comme le client distant de l'annexe K.
//!   Elle n'exécute pas de bytecode : elle confie chaque tour à une [`Machine`].
//! - L'atomicité du tour (E.2) est appliquée ici : sur une faute, la mémoire de l'agent et le monde sont restaurés ;
//!   le gaz, la trace et l'action tentée ne le sont pas.
//! - Le déroulement d'un match est entièrement déterministe : même carte, mêmes agents, même graine ⇒ même partie.
//!   Le hasard ne vient que des réponses à `RAND`, tirées d'un générateur à graine explicite.
//! - Les paramètres de partie sont tous dans [`Rules`] : une seule place à modifier pour la version 2 (H.2).
#![forbid(unsafe_code)]

mod agents;
mod game;
mod machine;
mod map;
mod rng;
mod rules;
mod world;

pub use agents::{Harvester, Idler};
pub use game::{Attempt, Game, Outcome, TurnRecord};
pub use machine::{ActionKind, BadSensor, Environment, Machine, TurnResult};
pub use map::{DEFAULT_MAP, MAX_SIDE, Map, MapError};
pub use rng::Rng;
pub use rules::Rules;
pub use world::{Agent, World};

/// Nombre de cellules de la mémoire d'un agent (B.1).
pub const MEM_CELLS: usize = 256;
