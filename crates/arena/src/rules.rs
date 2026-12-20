//! Les paramètres d'une partie, regroupés en un seul endroit (D-004) : quand la version 2 de la spécification
//! changera une valeur (H.2), c'est ici et nulle part ailleurs.

/// Paramètres d'une partie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// Nombre total de tours prévu (E.5, `SENSE 12`). Défaut de la spécification : `500`.
    pub turns_max: u32,
    /// Énergie gagnée par charge convertie par `EAT` (E.4). Défaut de la spécification : `10`.
    pub eat_rate: i64,
    /// Budget de gaz d'un agent par tour (B.1, D.1). Valeur usuelle : `1000`.
    pub gas_budget: u16,
    /// Charges ramassées au plus par un `TAKE` (E.4) : `5`.
    pub take_max: i64,
    /// Énergie de chaque agent au début de la partie. **Non fixée par la spécification** : choix de D-004.
    pub initial_energy: i64,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            turns_max: 500,
            eat_rate: 10,
            gas_budget: 1000,
            take_max: 5,
            initial_energy: 100,
        }
    }
}
