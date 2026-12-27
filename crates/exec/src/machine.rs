//! La prise vers la VM : ce dont le serveur a besoin pour exécuter un tour (D-010, D-015).
//!
//! Le chargement n'a pas besoin de prise : le serveur appelle directement `pbc::load`. Pour l'exécution, `vm::run_turn`
//! (décidé dans D-010) n'existe pas encore : le serveur est donc générique sur [`Runner`], et les tests utilisent une
//! fausse machine. Quand la VM existera, un petit adaptateur (convertir [`RemoteEnv`] en `vm::Environment`, appeler
//! `run_turn`) implémentera ce trait.

use std::io::{Read, Write};

use pbc::{Fault, Program};
use vm::MEM_CELLS;

use crate::remote_env::RemoteEnv;

/// Ce qu'un tour a produit (B.2, B.3) : le gaz consommé, la faute éventuelle, et les valeurs passées à `TRACE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnOutcome {
    pub gas_used: u64,
    /// `None` : le tour s'est fini par `HALT`.
    pub fault: Option<Fault>,
    pub trace: Vec<i64>,
}

/// Une machine qui exécute un tour d'un programme chargé.
pub trait Runner {
    /// Exécute un tour. `mem` est modifiée en place : sur une faute, les écritures déjà faites restent (FORMAT.md).
    /// Les rappels `SENSE`, `ACT` et `RAND` passent par `env`.
    fn run<S: Read + Write>(
        &self,
        program: &Program,
        mem: &mut [i64; MEM_CELLS],
        gas_budget: u16,
        env: &mut RemoteEnv<'_, S>,
    ) -> TurnOutcome;
}
