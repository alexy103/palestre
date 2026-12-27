//! Exécuteur distant : protocole de l'annexe K (`OPEN`, `SUBMIT`, `EXEC`, rappels `SENSE`/`ACT`/`RAND`).
//!
//! Responsable : Gobigan (C).
//!
//! # Règles propres à ce crate
//!
//! - Pas d'`async` : `std::net` uniquement. Un serveur séquentiel est conforme ; la concurrence est un bonus
//!   (`std::thread` seul, aucun état partagé entre connexions).
//! - Le cadrage et les messages suivent K.2 et K.3 octet pour octet ; les erreurs, K.8.
//! - Une trame malformée ou une coupure réseau ne fait jamais tomber le serveur : erreur rendue au client ou connexion
//!   fermée proprement.
//! - `serde` / `serde_json` restent dans ce crate, jamais dans la boucle de la VM.
#![forbid(unsafe_code)]

pub mod connection;
pub mod digest;
pub mod error;
pub mod failure;
pub mod frame;
pub mod machine;
pub mod message;
pub mod remote_env;
pub mod server;
pub mod wire;
