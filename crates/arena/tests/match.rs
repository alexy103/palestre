//! Matches complets entre agents de test écrits en Rust. Ils remplacent la VM le temps qu'elle existe : ce qui est
//! éprouvé ici, c'est l'arène (tours, atomicité, fin de partie), pas l'exécution du bytecode.

// Fichier de tests : unwrap et indexation y sont tolérés (sujet §3).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use arena::{
    ActionKind, BadSensor, DEFAULT_MAP, Environment, Game, Harvester, Idler, MEM_CELLS, Machine,
    Map, Rules, TurnResult, World,
};

/// Écrit en mémoire, ramasse, puis faute : tout doit être annulé sauf le gaz, la trace et l'action tentée.
struct Faulter;

impl Machine for Faulter {
    fn run_turn(
        &mut self,
        mem: &mut [i64; MEM_CELLS],
        _: u16,
        env: &mut dyn Environment,
    ) -> TurnResult {
        mem[0] = 42;
        env.act(ActionKind::Take, 0);
        TurnResult {
            gas_used: 33,
            fault: Some("DivByZero".into()),
            trace: vec![7],
        }
    }
}

/// Compte ses tours dans `mem[0]` : la mémoire doit persister d'un tour à l'autre.
struct Counter;

impl Machine for Counter {
    fn run_turn(
        &mut self,
        mem: &mut [i64; MEM_CELLS],
        _: u16,
        _: &mut dyn Environment,
    ) -> TurnResult {
        mem[0] += 1;
        TurnResult::default()
    }
}

/// Interroge un capteur inexistant, et faute comme le ferait une machine conforme si le monde refuse.
struct BadSensorProbe;

impl Machine for BadSensorProbe {
    fn run_turn(
        &mut self,
        _: &mut [i64; MEM_CELLS],
        _: u16,
        env: &mut dyn Environment,
    ) -> TurnResult {
        let fault = match env.sense(200) {
            Err(BadSensor) => Some("BadSensor".to_string()),
            Ok(_) => None,
        };
        TurnResult {
            fault,
            ..TurnResult::default()
        }
    }
}

fn game(map: &str, rules: Rules, a: Box<dyn Machine>, b: Box<dyn Machine>, seed: u64) -> Game {
    let world = World::new(&Map::parse(map).unwrap(), rules);
    Game::new(world, vec![a, b], seed).unwrap()
}

#[test]
fn deux_idlers_meurent_ensemble_et_font_match_nul() {
    let mut g = game(
        DEFAULT_MAP,
        Rules::default(),
        Box::new(Idler),
        Box::new(Idler),
        1,
    );
    let outcome = g.play();
    // 100 d'énergie, 1 de moins par tour : morts tous les deux au tour 100.
    assert_eq!(outcome.turns, 100);
    assert_eq!(outcome.winner, None);
    assert!(g.world.agents.iter().all(|a| !a.alive));
}

#[test]
fn un_match_recolteur_contre_idler_se_deroule_jusqu_au_bout() {
    // Le vainqueur dépend des tirages de `RAND` (D-006) : on vérifie le déroulement, pas le résultat.
    for seed in 0..20 {
        let mut g = game(
            DEFAULT_MAP,
            Rules::default(),
            Box::new(Harvester),
            Box::new(Idler),
            seed,
        );
        let resources_before = g.world.resources_left();
        let outcome = g.play();

        // La partie se termine, au plus tard quand l'idler meurt d'épuisement (tour 100).
        assert!(outcome.turns <= 100, "graine {seed}");
        // Aucun des deux agents ne faute.
        assert!(g.log.iter().all(|r| r.fault.is_none()), "graine {seed}");
        // Le récolteur a bien ramassé quelque chose : le plateau s'est vidé en partie.
        let took = g.log.iter().any(|r| {
            r.agent == 0 && matches!(&r.act, Some(a) if a.kind == ActionKind::Take && a.ok)
        });
        assert!(took, "graine {seed}");
        assert!(g.world.resources_left() < resources_before, "graine {seed}");
    }
}

#[test]
fn un_match_est_rejouable_a_l_identique() {
    let play = |seed| {
        let mut g = game(
            DEFAULT_MAP,
            Rules::default(),
            Box::new(Harvester),
            Box::new(Harvester),
            seed,
        );
        let outcome = g.play();
        (outcome, g.log, g.world)
    };
    assert_eq!(play(3), play(3));
}

#[test]
fn une_faute_annule_le_tour_sauf_gaz_trace_et_action() {
    let mut g = game(
        "5A\n..\n.B",
        Rules::default(),
        Box::new(Faulter),
        Box::new(Idler),
        1,
    );
    g.world.agents[0].x = 0; // sur la case qui porte 5
    g.play_turn();

    let agent = &g.world.agents[0];
    assert_eq!(agent.mem[0], 0, "écriture mémoire annulée");
    assert_eq!(agent.carried, 0, "ramassage annulé");
    assert_eq!(g.world.resource(0, 0), 5, "ressource rendue à la case");
    assert_eq!(
        agent.energy, 99,
        "l'énergie du tour est perdue même sur faute"
    );

    let record = &g.log[0];
    assert_eq!(record.fault.as_deref(), Some("DivByZero"));
    assert_eq!((record.gas_used, record.trace.clone()), (33, vec![7]));
    let act = record.act.as_ref().unwrap();
    assert_eq!(
        (act.kind, act.ok),
        (ActionKind::Take, true),
        "l'action tentée reste consignée"
    );
}

#[test]
fn la_memoire_persiste_entre_les_tours() {
    let mut g = game(
        DEFAULT_MAP,
        Rules::default(),
        Box::new(Counter),
        Box::new(Idler),
        1,
    );
    for _ in 0..3 {
        g.play_turn();
    }
    assert_eq!(g.world.agents[0].mem[0], 3);
}

#[test]
fn un_capteur_inconnu_rend_bad_sensor() {
    let mut g = game(
        DEFAULT_MAP,
        Rules::default(),
        Box::new(BadSensorProbe),
        Box::new(Idler),
        1,
    );
    g.play_turn();
    assert_eq!(g.log[0].fault.as_deref(), Some("BadSensor"));
}

#[test]
fn la_partie_s_arrete_a_turns_max() {
    let rules = Rules {
        turns_max: 10,
        ..Rules::default()
    };
    let mut g = game(DEFAULT_MAP, rules, Box::new(Idler), Box::new(Idler), 1);
    let outcome = g.play();
    assert_eq!(outcome.turns, 10);
    assert_eq!(outcome.winner, None, "même score, même énergie : match nul");
}

#[test]
fn une_seule_action_par_tour() {
    struct Greedy;
    impl Machine for Greedy {
        fn run_turn(
            &mut self,
            _: &mut [i64; MEM_CELLS],
            _: u16,
            env: &mut dyn Environment,
        ) -> TurnResult {
            env.act(ActionKind::Take, 0);
            // Une machine conforme lèverait AlreadyActed ; l'arène refuse en tout cas la seconde action.
            assert!(!env.act(ActionKind::Take, 0));
            TurnResult::default()
        }
    }
    let mut g = game(
        "9A\n.B",
        Rules::default(),
        Box::new(Greedy),
        Box::new(Idler),
        1,
    );
    g.world.agents[0].x = 0;
    g.play_turn();
    assert_eq!(g.world.agents[0].carried, 5);
}
