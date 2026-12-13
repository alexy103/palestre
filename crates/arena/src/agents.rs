//! Deux agents écrits en Rust, utilisés par la démonstration et les tests en attendant que la VM exécute de vrais
//! agents `.pbc`. Ils parlent à l'arène exactement comme le fera la VM : par `SENSE`, `ACT` et `RAND`.

use crate::MEM_CELLS;
use crate::machine::{ActionKind, Environment, Machine, TurnResult};

/// L'agent inerte du sujet (`idler`) : il ne fait rien. En bytecode, ce serait un simple `HALT`.
pub struct Idler;

impl Machine for Idler {
    fn run_turn(
        &mut self,
        _mem: &mut [i64; MEM_CELLS],
        _gas_budget: u16,
        _env: &mut dyn Environment,
    ) -> TurnResult {
        TurnResult::default() // aucun gaz consommé, aucune faute, aucune trace
    }
}

/// Un récolteur simple. À chaque tour, dans cet ordre :
/// 1. s'il a peu d'énergie et porte des ressources, il en mange ;
/// 2. sinon, s'il est sur une ressource, il la ramasse ;
/// 3. sinon, il se déplace vers une ressource voisine, ou au hasard vers une case libre.
pub struct Harvester;

impl Machine for Harvester {
    fn run_turn(
        &mut self,
        _mem: &mut [i64; MEM_CELLS],
        _gas_budget: u16,
        env: &mut dyn Environment,
    ) -> TurnResult {
        let here = sense(env, 4);
        let energy = sense(env, 2);
        let carried = sense(env, 3);

        if energy < 30 && carried > 0 {
            env.act(ActionKind::Eat, 2);
        } else if here > 0 {
            env.act(ActionKind::Take, 0);
        } else if let Some(dir) = choose_direction(env) {
            env.act(ActionKind::Move, dir);
        }
        TurnResult::default()
    }
}

/// Lit un capteur ; `0` si le capteur n'existe pas.
fn sense(env: &mut dyn Environment, k: u8) -> i64 {
    env.sense(k).unwrap_or(0)
}

/// Choisit une direction de déplacement (0 nord, 1 est, 2 sud, 3 ouest), ou `None` si l'agent est coincé.
fn choose_direction(env: &mut dyn Environment) -> Option<i64> {
    // Une direction est bloquée par un mur, le bord (`SENSE 8`) ou l'autre agent (`SENSE 13`).
    let blocked = sense(env, 8) | sense(env, 13);
    let food = sense(env, 9);

    // 1. Une direction libre qui mène à une ressource.
    for dir in 0..4 {
        let bit = 1 << dir;
        if blocked & bit == 0 && food & bit != 0 {
            return Some(dir);
        }
    }

    // 2. Sinon, une direction libre tirée au hasard.
    let mut free = Vec::new();
    for dir in 0..4 {
        if blocked & (1 << dir) == 0 {
            free.push(dir);
        }
    }
    if free.is_empty() {
        return None;
    }
    let index = env.rand().rem_euclid(free.len() as i64) as usize;
    free.get(index).copied()
}
