//! Moteur d'exécution `PBC v1` (annexes B et D).
//!
//! Responsable : Riad (B).
//!
//! # Règles propres à ce crate
//!
//! - Monotâche par construction : une boucle, un compteur ordinal, aucune concurrence.
//! - Aucune allocation dans la boucle d'un tour : pile, mémoire et pile d'appels sont des tableaux de taille fixe.
//! - Le gaz suit exactement le cycle de B.2 et la table de D.1 ; il ne dépend que des instructions exécutées
//!   (invariant 6).
//! - Les fautes forment la liste fermée de B.5 (16 fautes), avec leurs noms exacts : un `enum`, pas des chaînes.
//! - Les sauts suivent B.4 à la lettre (base du calcul) : c'est la source de divergence la plus fréquente.
//! - Les rappels `SENSE` / `ACT` / `RAND` sont délégués à l'extérieur : la VM ne connaît ni le réseau ni l'arène.
//! - Pas de `serde` ici.
//!
//! # Ce que le crate expose (D-010)
//!
//! - [`run_turn`] : exécute un tour d'un programme et rend un [`TurnResult`].
//! - [`Environment`] : ce que l'appelant fournit pour répondre à `SENSE`, `ACT` et `RAND`.
//! - [`Fault`], [`Program`], [`LoadError`] et [`load`] : ceux de `pbc`, réexportés.
//!
//! # Organisation (D-017)
//!
//! - `environment.rs` : le trait des rappels et ses types ;
//! - `stack.rs` : la pile de données ;
//! - `gas.rs` : le coût de chaque instruction ;
//! - `arith.rs` : division, reste et décalages ;
//! - `memory.rs` : lire et écrire une cellule ;
//! - `jump.rs` : cibles de saut et pile d'appels ;
//! - `turn.rs` : la boucle de B.2.
#![forbid(unsafe_code)]

mod arith;
mod environment;
mod gas;
mod jump;
mod memory;
mod stack;
mod turn;

pub use environment::{ActionKind, BadSensor, Environment};
pub use pbc::{Fault, LoadError, Program, load};
pub use turn::{TurnResult, run_turn};

/// Nombre de cellules de mémoire persistante d'un agent (indices `0..=255`, B.1).
pub const MEM_CELLS: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memoire_de_256_cellules() {
        assert_eq!(MEM_CELLS, 256);
    }
}
