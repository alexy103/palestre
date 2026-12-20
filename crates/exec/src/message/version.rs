//! Les versions annoncées dans `READY` (K.3, H.1).
//!
//! H.2 demande que le numéro de la spécification n'existe qu'à **un seul endroit** du code : c'est ici. Quand le crate
//! `pbc` existera, `SPEC_VERSION` y sera déplacée et ce fichier la lira.

/// Version du cadrage et de l'alphabet du protocole (K.3). Distincte de `SPEC_VERSION`.
pub const PROTO: i64 = 1;

/// Nom du format de bytecode (K.3).
pub const SPEC: &str = "PBC1";

/// Version des règles d'exécution (H.1).
pub const SPEC_VERSION: &str = "1.9.0";
