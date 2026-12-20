//! Frontière entre l'arène et la machine (D-005).
//!
//! L'arène ne sait pas exécuter de bytecode : elle confie chaque tour d'un agent à une [`Machine`]. La machine, elle,
//! ne connaît pas le monde : quand le programme exécute `SENSE`, `ACT` ou `RAND`, elle pose la question à
//! l'[`Environment`] que l'arène lui passe — exactement comme le serveur de l'annexe K la pose à son client (K.1).
//!
//! La VM du projet s'y branchera par un adaptateur ; en attendant, les tests utilisent des agents écrits en Rust.

use crate::MEM_CELLS;

/// Genre d'action de `ACT k` (E.4), dans l'ordre des valeurs de `k`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Move,
    Take,
    Drop,
    Eat,
}

impl ActionKind {
    /// Le genre d'action de `ACT k`, ou `None` pour un `k` hors de `0..=3` (la machine lève alors `BadAction`).
    pub fn from_k(k: u8) -> Option<ActionKind> {
        match k {
            0 => Some(ActionKind::Move),
            1 => Some(ActionKind::Take),
            2 => Some(ActionKind::Drop),
            3 => Some(ActionKind::Eat),
            _ => None,
        }
    }

    /// Le nom normatif de l'action (K.3 : `"MOVE"`, `"TAKE"`, `"DROP"`, `"EAT"`).
    pub fn name(self) -> &'static str {
        match self {
            ActionKind::Move => "MOVE",
            ActionKind::Take => "TAKE",
            ActionKind::Drop => "DROP",
            ActionKind::Eat => "EAT",
        }
    }
}

/// Le capteur demandé n'existe pas (E.3) : la machine doit lever `BadSensor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadSensor;

/// Ce à quoi la machine pose ses rappels pendant un tour.
pub trait Environment {
    /// `SENSE k` (E.3).
    fn sense(&mut self, k: u8) -> Result<i64, BadSensor>;
    /// `ACT` (E.4) : tente l'action et rend son issue (`true` = réussite).
    fn act(&mut self, kind: ActionKind, arg: i64) -> bool;
    /// `RAND` : une valeur tirée par le monde.
    fn rand(&mut self) -> i64;
}

/// Ce que la machine rend à la fin d'un tour.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TurnResult {
    /// Gaz consommé (B.2).
    pub gas_used: u64,
    /// Faute qui a interrompu le tour : une chaîne exacte de B.5, ou `None` si le tour s'est fini par `HALT`.
    pub fault: Option<String>,
    /// Valeurs passées à `TRACE`, dans l'ordre.
    pub trace: Vec<i64>,
}

/// Une machine qui exécute le programme d'un agent, un tour à la fois.
pub trait Machine {
    /// Exécute un tour. `mem` est la mémoire de l'agent : la machine y écrit directement, et l'arène se charge de
    /// l'annuler si le tour faute (E.2). La pile, la pile d'appels et `pc` repartent de zéro à chaque appel (B.1).
    fn run_turn(
        &mut self,
        mem: &mut [i64; MEM_CELLS],
        gas_budget: u16,
        env: &mut dyn Environment,
    ) -> TurnResult;
}
