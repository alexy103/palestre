//! Ce à quoi la VM pose ses questions pendant un tour (D-010, K.6).
//!
//! La VM ne connaît ni l'arène ni le réseau : l'appelant lui passe un [`Environment`], qui répond tout de suite.

use pbc::Fault;

/// Genre d'action de `ACT k` (E.4), dans l'ordre des valeurs de `k`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Move,
    Take,
    Drop,
    Eat,
}

impl ActionKind {
    /// Le genre d'action de `ACT k`, ou `BadAction` si `k` est hors de `0..=3` (E.4).
    pub fn from_k(k: u8) -> Result<ActionKind, Fault> {
        match k {
            0 => Ok(ActionKind::Move),
            1 => Ok(ActionKind::Take),
            2 => Ok(ActionKind::Drop),
            3 => Ok(ActionKind::Eat),
            _ => Err(Fault::BadAction),
        }
    }

    /// Le nom normatif de l'action (K.3).
    pub fn name(self) -> &'static str {
        match self {
            ActionKind::Move => "MOVE",
            ActionKind::Take => "TAKE",
            ActionKind::Drop => "DROP",
            ActionKind::Eat => "EAT",
        }
    }
}

/// Réponse « ce capteur n'existe pas » (E.3) : la VM lève alors `Fault::BadSensor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadSensor;

/// Les trois rappels de la machine.
pub trait Environment {
    /// `SENSE k` (E.3).
    fn sense(&mut self, k: u8) -> Result<i64, BadSensor>;
    /// `ACT` (E.4) : tente l'action et rend son issue (`true` = réussite).
    fn act(&mut self, kind: ActionKind, arg: i64) -> bool;
    /// `RAND` : une valeur tirée par l'environnement.
    fn rand(&mut self) -> i64;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_actions_ont_leur_nom_normatif() {
        assert_eq!(ActionKind::Move.name(), "MOVE");
        assert_eq!(ActionKind::Take.name(), "TAKE");
        assert_eq!(ActionKind::Drop.name(), "DROP");
        assert_eq!(ActionKind::Eat.name(), "EAT");
    }

    #[test]
    fn seuls_les_genres_0_a_3_existent() {
        assert_eq!(ActionKind::from_k(0), Ok(ActionKind::Move));
        assert_eq!(ActionKind::from_k(1), Ok(ActionKind::Take));
        assert_eq!(ActionKind::from_k(2), Ok(ActionKind::Drop));
        assert_eq!(ActionKind::from_k(3), Ok(ActionKind::Eat));
        assert_eq!(ActionKind::from_k(4), Err(Fault::BadAction));
        assert_eq!(ActionKind::from_k(255), Err(Fault::BadAction));
    }
}
