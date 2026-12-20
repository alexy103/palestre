//! Démonstration d'un match dans l'arène, avec deux agents écrits en Rust en attendant la VM :
//! un récolteur (A) contre l'agent inerte `idler` (B).
//!
//! ```bash
//! cargo run -p arena --example demo
//! ```

use arena::{DEFAULT_MAP, Game, Harvester, Idler, Machine, Map, Rules, World};

fn main() {
    // 1. Le monde : la carte par défaut et les règles par défaut.
    let map = match Map::parse(DEFAULT_MAP) {
        Ok(map) => map,
        Err(error) => {
            eprintln!("carte invalide : {error}");
            return;
        }
    };
    let world = World::new(&map, Rules::default());

    // 2. Les deux agents, dans l'ordre des identifiants : A (0) puis B (1).
    let machines: Vec<Box<dyn Machine>> = vec![Box::new(Harvester), Box::new(Idler)];

    // 3. La partie, avec la graine 7 pour les tirages de `RAND`.
    let mut game = match Game::new(world, machines, 7) {
        Ok(game) => game,
        Err(error) => {
            eprintln!("{error}");
            return;
        }
    };

    // 4. On joue tour par tour, en affichant la grille tous les 25 tours et à la fin.
    println!("Tour 0\n{}", game.world);
    while !game.is_over() {
        game.play_turn();
        if game.turn % 25 == 0 || game.is_over() {
            println!("Tour {}\n{}", game.turn, game.world);
        }
    }

    // 5. Le bilan.
    for agent in &game.world.agents {
        let state = if agent.alive { "vivant" } else { "mort" };
        println!(
            "Agent {} : carried {}, energy {}, {state}",
            agent.id, agent.carried, agent.energy
        );
    }
    match game.winner() {
        Some(id) => println!("Vainqueur : agent {id} après {} tours", game.turn),
        None => println!("Match nul après {} tours", game.turn),
    }
}
