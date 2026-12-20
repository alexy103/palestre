//! Sous-commande `palestre match a.pbc b.pbc` : un match entre deux agents dans l'arène locale (D-009).
//!
//! Étapes : lire la carte, lire les deux programmes, en faire deux machines, jouer la partie en affichant la grille,
//! puis afficher le bilan et le vainqueur.

use std::fs;
use std::path::Path;

use arena::{DEFAULT_MAP, Game, Machine, Map, Rules, World};

/// Les options de la commande.
pub struct MatchOptions<'a> {
    /// Programme de l'agent A (identifiant 0).
    pub agent_a: &'a Path,
    /// Programme de l'agent B (identifiant 1).
    pub agent_b: &'a Path,
    /// Fichier de carte ; la carte par défaut de l'arène si absent.
    pub map: Option<&'a Path>,
    /// Graine des tirages de `RAND`.
    pub seed: u64,
    /// Afficher la grille tous les `every` tours ; `0` pour ne l'afficher qu'au début et à la fin.
    pub every: u32,
}

/// Lance la commande. Rend un message d'erreur lisible si quelque chose empêche le match.
pub fn run(options: &MatchOptions) -> Result<(), String> {
    // 1. La carte.
    let map_text = match options.map {
        Some(path) => read_text(path)?,
        None => DEFAULT_MAP.to_string(),
    };
    let map = match Map::parse(&map_text) {
        Ok(map) => map,
        Err(error) => return Err(format!("carte invalide : {error}")),
    };

    // 2. Les deux programmes.
    let program_a = read_bytes(options.agent_a)?;
    let program_b = read_bytes(options.agent_b)?;

    // 3. Une machine par agent.
    let machine_a = machine_from_pbc(&program_a)?;
    let machine_b = machine_from_pbc(&program_b)?;

    // 4. La partie.
    let world = World::new(&map, Rules::default());
    let mut game = Game::new(world, vec![machine_a, machine_b], options.seed)?;
    play_and_print(&mut game, options.every);
    Ok(())
}

/// Transforme un programme `.pbc` en machine capable de jouer les tours de l'agent.
///
/// C'est ici que se branchera la VM du projet (crate `vm`), par un adaptateur vers le trait `arena::Machine`.
/// Tant qu'elle n'existe pas, la commande s'arrête ici avec un message clair.
fn machine_from_pbc(_program: &[u8]) -> Result<Box<dyn Machine>, String> {
    Err(
        "la VM n'est pas encore branchée : impossible d'exécuter un programme .pbc pour l'instant"
            .to_string(),
    )
}

/// Joue la partie jusqu'au bout en affichant la grille, puis le bilan. Rend le vainqueur (`None` : match nul).
fn play_and_print(game: &mut Game, every: u32) -> Option<usize> {
    println!("Tour 0\n{}", game.world);
    while !game.is_over() {
        game.play_turn();
        let show = every > 0 && game.turn % every == 0;
        if show || game.is_over() {
            println!("Tour {}\n{}", game.turn, game.world);
        }
    }

    for agent in &game.world.agents {
        let state = if agent.alive { "vivant" } else { "mort" };
        println!(
            "Agent {} : carried {}, energy {}, {state}",
            agent.id, agent.carried, agent.energy
        );
    }
    let winner = game.winner();
    match winner {
        Some(id) => println!("Vainqueur : agent {id} après {} tours", game.turn),
        None => println!("Match nul après {} tours", game.turn),
    }
    winner
}

fn read_text(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) => Err(format!("{} : {error}", path.display())),
    }
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) => Err(format!("{} : {error}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena::{Harvester, Idler};
    use std::path::PathBuf;

    /// Chemin d'un fichier depuis la racine du dépôt.
    fn repo(path: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path)
    }

    fn options<'a>(a: &'a Path, b: &'a Path, map: Option<&'a Path>) -> MatchOptions<'a> {
        MatchOptions {
            agent_a: a,
            agent_b: b,
            map,
            seed: 7,
            every: 0,
        }
    }

    #[test]
    fn un_fichier_absent_donne_une_erreur_lisible() {
        let missing = repo("agents/n-existe-pas.pbc");
        let idler = repo("agents/idler.pbc");
        let error = run(&options(&missing, &idler, None)).unwrap_err();
        assert!(error.contains("n-existe-pas.pbc"), "{error}");
    }

    #[test]
    fn une_carte_invalide_donne_une_erreur_lisible() {
        let idler = repo("agents/idler.pbc");
        let bad_map = repo("Cargo.toml"); // un fichier qui n'est pas une carte
        let error = run(&options(&idler, &idler, Some(&bad_map))).unwrap_err();
        assert!(error.starts_with("carte invalide"), "{error}");
    }

    #[test]
    fn sans_vm_la_commande_l_annonce_clairement() {
        let idler = repo("agents/idler.pbc");
        let harvester = repo("agents/harvester.pbc");
        let error = run(&options(&harvester, &idler, None)).unwrap_err();
        assert!(error.contains("VM"), "{error}");
    }

    #[test]
    fn le_deroulement_est_affiche_jusqu_au_vainqueur() {
        // Avec les agents Rust, en attendant la VM : même match que la démonstration de l'arène.
        let map = Map::parse(DEFAULT_MAP).unwrap();
        let world = World::new(&map, Rules::default());
        let mut game = Game::new(world, vec![Box::new(Harvester), Box::new(Idler)], 7).unwrap();
        assert_eq!(play_and_print(&mut game, 25), Some(0));
        assert!(game.is_over());
    }
}
