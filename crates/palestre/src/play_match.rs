//! Sous-commande `palestre match a.pbc b.pbc` : un match entre deux agents dans l'arène locale (D-009).
//!
//! Étapes : lire la carte, lire les deux programmes, en faire deux machines, jouer la partie en affichant la grille,
//! puis afficher le bilan et le vainqueur.

use std::fs;
use std::path::Path;

use arena::{DEFAULT_MAP, Game, Map, Rules, World};

use crate::vm_machine::VmMachine;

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

    // 2. Une machine par agent : la VM, avec son programme.
    let machine_a = load_agent(options.agent_a)?;
    let machine_b = load_agent(options.agent_b)?;

    // 3. La partie.
    let world = World::new(&map, Rules::default());
    let mut game = Game::new(
        world,
        vec![Box::new(machine_a), Box::new(machine_b)],
        options.seed,
    )?;
    play_and_print(&mut game, options.every);
    Ok(())
}

/// Lit un fichier `.pbc` et prépare la VM qui jouera les tours de cet agent.
fn load_agent(path: &Path) -> Result<VmMachine, String> {
    let bytes = read_bytes(path)?;
    match VmMachine::from_bytes(&bytes) {
        Ok(machine) => Ok(machine),
        Err(error) => Err(format!("{} : programme refusé, {error}", path.display())),
    }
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
        // Le gaz et les fautes de tous les tours de cet agent, lus dans le journal de la partie.
        let mut gas = 0;
        let mut faults = 0;
        for record in &game.log {
            if record.agent == agent.id {
                gas += record.gas_used;
                if record.fault.is_some() {
                    faults += 1;
                }
            }
        }
        println!(
            "Agent {} : carried {}, energy {}, {state}, gaz consommé {gas}, fautes {faults}",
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

    /// Joue une partie complète entre deux programmes et rend la partie terminée.
    fn play_pbc(agent_a: &str, agent_b: &str, seed: u64) -> Game {
        let world = World::new(&Map::parse(DEFAULT_MAP).unwrap(), Rules::default());
        let a = load_agent(&repo(agent_a)).unwrap();
        let b = load_agent(&repo(agent_b)).unwrap();
        let mut game = Game::new(world, vec![Box::new(a), Box::new(b)], seed).unwrap();
        game.play();
        game
    }

    #[test]
    fn les_agents_pbc_jouent_un_match_complet() {
        let harvester = repo("agents/harvester.pbc");
        let idler = repo("agents/idler.pbc");
        assert_eq!(run(&options(&harvester, &idler, None)), Ok(()));
    }

    #[test]
    fn les_agents_pbc_jouent_comme_les_agents_rust() {
        for seed in 0..20 {
            let pbc = play_pbc("agents/harvester.pbc", "agents/idler.pbc", seed);

            let world = World::new(&Map::parse(DEFAULT_MAP).unwrap(), Rules::default());
            let mut rust =
                Game::new(world, vec![Box::new(Harvester), Box::new(Idler)], seed).unwrap();
            rust.play();

            // Mêmes actions à chaque tour, et même monde à la fin.
            assert_eq!(pbc.log.len(), rust.log.len(), "graine {seed}");
            for i in 0..pbc.log.len() {
                assert_eq!(pbc.log[i].act, rust.log[i].act, "graine {seed}, entrée {i}");
            }
            assert_eq!(pbc.world, rust.world, "graine {seed}");
        }
    }

    #[test]
    fn une_faute_de_la_vm_arrive_dans_le_journal_de_l_arene() {
        // Un programme du corpus qui divise par zéro : il faute à chaque tour, et la partie continue.
        let game = play_pbc(
            "corpus/edge/014-arith-div-by-zero/program.pbc",
            "agents/idler.pbc",
            7,
        );
        assert_eq!(game.log[0].fault.as_deref(), Some("DivByZero"));
        assert_eq!(game.log[0].gas_used, 9);
        assert_eq!(game.turn, 100);
    }

    #[test]
    fn un_pbc_invalide_donne_une_erreur_lisible() {
        let idler = repo("agents/idler.pbc");
        let broken = repo("corpus/edge/001-header-bad-magic/program.pbc");
        let error = run(&options(&broken, &idler, None)).unwrap_err();
        assert!(error.contains("BadHeader"), "{error}");
    }
}
