//! Déroulement d'une partie : les tours (E.2), les rappels de la machine, et la fin de partie (E.5).

use crate::MEM_CELLS;
use crate::machine::{ActionKind, BadSensor, Environment, Machine};
use crate::rng::Rng;
use crate::world::World;

/// L'action tentée par un agent pendant son tour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub kind: ActionKind,
    pub arg: i64,
    pub ok: bool,
}

/// Ce qui s'est passé pendant le tour d'un agent. Rien de tout cela n'est annulé par une faute (E.2, étape 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnRecord {
    pub turn: u32,
    pub agent: usize,
    pub gas_used: u64,
    pub fault: Option<String>,
    pub act: Option<Attempt>,
    pub trace: Vec<i64>,
}

/// Résultat d'une partie terminée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Nombre de tours joués.
    pub turns: u32,
    /// Identifiant du vainqueur, ou `None` pour un match nul (E.5).
    pub winner: Option<usize>,
}

/// Une partie en cours : le monde, une machine par agent, le générateur de `RAND` et le journal des tours.
pub struct Game {
    pub world: World,
    machines: Vec<Box<dyn Machine>>,
    rng: Rng,
    /// Dernier tour joué ; `0` avant le premier.
    pub turn: u32,
    pub log: Vec<TurnRecord>,
}

impl Game {
    /// Prépare une partie. Il faut une machine par agent du monde, dans l'ordre des identifiants.
    pub fn new(world: World, machines: Vec<Box<dyn Machine>>, seed: u64) -> Result<Game, String> {
        if machines.len() != world.agents.len() {
            return Err(format!(
                "{} machine(s) pour {} agent(s)",
                machines.len(),
                world.agents.len()
            ));
        }
        Ok(Game {
            world,
            machines,
            rng: Rng::new(seed),
            turn: 0,
            log: Vec::new(),
        })
    }

    /// La partie est-elle terminée ? (E.5 : `turns_max` atteint, ou au plus un agent vivant.)
    pub fn is_over(&self) -> bool {
        if self.turn >= self.world.rules.turns_max {
            return true;
        }
        let mut alive = 0;
        for agent in &self.world.agents {
            if agent.alive {
                alive += 1;
            }
        }
        alive <= 1
    }

    /// Joue un tour complet : chaque agent vivant, dans l'ordre croissant d'identifiant (E.2).
    pub fn play_turn(&mut self) {
        self.turn += 1;
        for id in 0..self.world.agents.len() {
            let alive = match self.world.agents.get(id) {
                Some(agent) => agent.alive,
                None => false,
            };
            if alive {
                self.play_agent(id);
            }
        }
    }

    /// Joue jusqu'à la fin de la partie et désigne le vainqueur.
    pub fn play(&mut self) -> Outcome {
        while !self.is_over() {
            self.play_turn();
        }
        Outcome {
            turns: self.turn,
            winner: self.winner(),
        }
    }

    /// Départage (E.5) : le plus grand `carried` gagne ; à égalité, la plus grande `energy` ; à égalité encore,
    /// match nul (`None`). L'identifiant ne départage jamais.
    pub fn winner(&self) -> Option<usize> {
        let mut best_id: Option<usize> = None;
        let mut best_score = (0, 0);
        let mut tie = false;
        for agent in &self.world.agents {
            // Les paires se comparent dans l'ordre : d'abord `carried`, puis `energy` en cas d'égalité.
            let score = (agent.carried, agent.energy);
            if best_id.is_none() || score > best_score {
                best_id = Some(agent.id);
                best_score = score;
                tie = false;
            } else if score == best_score {
                tie = true;
            }
        }
        if tie { None } else { best_id }
    }

    /// Le tour d'un agent (E.2, étapes 1 à 6).
    fn play_agent(&mut self, id: usize) {
        // 1. Instantané du monde (et donc de l'agent).
        let snapshot = self.world.clone();

        // 2-3. Exécution. La mémoire est copiée hors du monde : la machine l'écrit pendant que l'environnement
        // consulte et modifie le monde, et ces deux emprunts ne peuvent pas porter sur le même objet.
        let mut mem: [i64; MEM_CELLS] = match self.world.agents.get(id) {
            Some(agent) => agent.mem,
            None => return,
        };
        let machine = match self.machines.get_mut(id) {
            Some(machine) => machine,
            None => return,
        };
        let gas_budget = self.world.rules.gas_budget;
        let mut env = TurnEnv {
            world: &mut self.world,
            rng: &mut self.rng,
            agent: id,
            turn: self.turn,
            act: None,
        };
        let result = machine.run_turn(&mut mem, gas_budget, &mut env);
        let act = env.act;

        if result.fault.is_some() {
            // 4. Faute : le monde (positions, ressources, énergie, mémoire) revient à l'instantané. Le gaz, la
            // trace et l'action tentée restent consignés dans le journal.
            self.world = snapshot;
        } else if let Some(agent) = self.world.agents.get_mut(id) {
            agent.mem = mem;
        }

        // 5-6. Énergie du tour et mort éventuelle, même après une faute.
        self.world.end_agent_turn(id);

        self.log.push(TurnRecord {
            turn: self.turn,
            agent: id,
            gas_used: result.gas_used,
            fault: result.fault,
            act,
            trace: result.trace,
        });
    }
}

/// L'environnement prêté à la machine pendant le tour d'un agent : il répond aux rappels à partir du monde.
struct TurnEnv<'a> {
    world: &'a mut World,
    rng: &'a mut Rng,
    agent: usize,
    turn: u32,
    /// L'action tentée pendant ce tour, s'il y en a eu une.
    act: Option<Attempt>,
}

impl Environment for TurnEnv<'_> {
    fn sense(&mut self, k: u8) -> Result<i64, BadSensor> {
        self.world.sense(self.agent, self.turn, k)
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> bool {
        // Une seule action par tour : la machine lève `AlreadyActed` avant de rappeler une seconde fois. Si elle
        // le fait quand même, l'arène refuse l'action plutôt que de l'appliquer deux fois.
        if self.act.is_some() {
            return false;
        }
        let ok = self.world.act(self.agent, kind, arg);
        self.act = Some(Attempt { kind, arg, ok });
        ok
    }

    fn rand(&mut self) -> i64 {
        self.rng.next_i64()
    }
}
