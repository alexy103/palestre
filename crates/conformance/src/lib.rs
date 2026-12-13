//! Banc de conformité : charge les cas du corpus (`corpus/`, voir `corpus/FORMAT.md`) et les rejoue contre
//! n'importe quel exécuteur, puis compare le résultat à celui attendu.
//!
//! Responsable : Alexy (D). Décision : `journal/D-003-banc-de-conformite.md`.
//!
//! # Règles propres à ce crate
//!
//! - Ce crate ne dépend d'aucun autre crate du projet : il définit sa propre interface [`Executor`]. La VM (directement)
//!   et le serveur réseau (via l'annexe K) s'y brancheront chacun par un petit adaptateur.
//! - Les fautes et les actions sont manipulées comme des chaînes : ce sont les chaînes exactes de B.5 et E.4, qui
//!   font foi dans `expected.json` comme sur le réseau.
//! - La comparaison suit l'ordre de `corpus/FORMAT.md` et s'arrête à la première différence : rappels, `gas_used`,
//!   `fault`, `act`, `trace`, puis `mem`.
#![forbid(unsafe_code)]

mod case;
mod replay;
mod toml;

pub use case::{
    Act, Answer, Case, CaseError, DEFAULT_BUDGET, ExecInput, Expectation, ExpectedCall,
    ExpectedExec, ExpectedResult, SenseAnswer, load_corpus,
};
pub use replay::{
    Call, CallView, CaseReport, Divergence, Environment, Executor, Load, Outcome, Reply, replay,
};

/// Nombre de cellules de la mémoire d'un agent (B.1).
pub const MEM_CELLS: usize = 256;
