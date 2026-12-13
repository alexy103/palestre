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
/// 3. sinon, il se déplace vers une ressource voisine ;
/// 4. sinon, s'il lui reste au moins 50 d'énergie, il part dans une direction au hasard ; en dessous, il attend
///    pour économiser son énergie (un déplacement coûte 1 d'énergie en plus de celle du tour).
///
/// C'est la même stratégie que `agents/harvester.pbc`.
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

/// Choisit une direction de déplacement (0 nord, 1 est, 2 sud, 3 ouest), ou `None` pour rester sur place.
fn choose_direction(env: &mut dyn Environment) -> Option<i64> {
    // 1. Une case voisine porte une ressource (`SENSE 9`) : on y va. On teste nord, est, sud puis ouest.
    let food = sense(env, 9);
    for dir in 0..4 {
        if food & (1 << dir) != 0 {
            return Some(dir);
        }
    }

    // 2. Rien en vue et peu d'énergie : on reste sur place pour l'économiser.
    if sense(env, 2) < 50 {
        return None;
    }

    // 3. Sinon, une direction au hasard. `& 3` garde les deux derniers bits du tirage : un nombre de 0 à 3.
    // Si la case est un mur ou le bord, le déplacement échoue simplement.
    Some(env.rand() & 3)
}
