//! L'état du monde : la grille, ses murs et ses ressources, et les agents.
//! On y trouve les capteurs (`SENSE`, E.3) et les actions (`ACT`, E.4).

use std::fmt;

use crate::MEM_CELLS;
use crate::machine::{ActionKind, BadSensor};
use crate::map::Map;
use crate::rules::Rules;

// Les directions, dans l'ordre de la spécification (E.3, E.4).
const NORTH: i64 = 0;
const EAST: i64 = 1;
const SOUTH: i64 = 2;
const WEST: i64 = 3;

/// L'état d'un agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub id: usize,
    pub x: usize,
    pub y: usize,
    pub energy: i64,
    /// Ressources transportées : c'est le score (E.5).
    pub carried: i64,
    pub alive: bool,
    /// Mémoire du programme, conservée d'un tour à l'autre (B.1).
    pub mem: [i64; MEM_CELLS],
}

/// Le monde complet. On le copie (`clone`) au début de chaque tour pour pouvoir l'annuler (E.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    pub rules: Rules,
    pub width: usize,
    pub height: usize,
    /// `walls[y * width + x]` vaut `true` si la case est un mur.
    walls: Vec<bool>,
    /// `resources[y * width + x]` : quantité de ressource sur la case.
    resources: Vec<i64>,
    pub agents: Vec<Agent>,
}

impl World {
    /// Crée le monde de début de partie à partir d'une carte.
    pub fn new(map: &Map, rules: Rules) -> World {
        let mut agents = Vec::new();
        for (id, &(x, y)) in map.starts.iter().enumerate() {
            agents.push(Agent {
                id,
                x,
                y,
                energy: rules.initial_energy,
                carried: 0,
                alive: true,
                mem: [0; MEM_CELLS],
            });
        }
        World {
            rules,
            width: map.width,
            height: map.height,
            walls: map.walls.clone(),
            resources: map.resources.clone(),
            agents,
        }
    }

    // ------------------------------------------------------------------
    // Lecture de la grille
    // ------------------------------------------------------------------

    /// La case voisine de `(x, y)` dans la direction `dir`, ou `None` si elle sort de la grille
    /// (ou si `dir` n'est pas une direction).
    fn neighbor(&self, x: usize, y: usize, dir: i64) -> Option<(usize, usize)> {
        let x = x as i64;
        let y = y as i64;
        let (nx, ny) = match dir {
            NORTH => (x, y - 1),
            EAST => (x + 1, y),
            SOUTH => (x, y + 1),
            WEST => (x - 1, y),
            _ => return None,
        };
        if nx < 0 || ny < 0 || nx >= self.width as i64 || ny >= self.height as i64 {
            return None;
        }
        Some((nx as usize, ny as usize))
    }

    /// Position de la case `(x, y)` dans les tableaux `walls` et `resources`.
    fn cell(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    pub fn is_wall(&self, x: usize, y: usize) -> bool {
        match self.walls.get(self.cell(x, y)) {
            Some(wall) => *wall,
            None => false,
        }
    }

    pub fn resource(&self, x: usize, y: usize) -> i64 {
        match self.resources.get(self.cell(x, y)) {
            Some(amount) => *amount,
            None => 0,
        }
    }

    /// Ajoute `amount` (positif ou négatif) à la ressource de la case `(x, y)`.
    fn add_resource(&mut self, x: usize, y: usize, amount: i64) {
        let cell = self.cell(x, y);
        if let Some(r) = self.resources.get_mut(cell) {
            *r += amount;
        }
    }

    /// Total des ressources restées sur le plateau.
    pub fn resources_left(&self) -> i64 {
        let mut total = 0;
        for r in &self.resources {
            total += r;
        }
        total
    }

    /// Un agent vivant, autre que `me`, est-il sur la case `(x, y)` ?
    fn other_agent_at(&self, me: usize, x: usize, y: usize) -> bool {
        for agent in &self.agents {
            if agent.id != me && agent.alive && agent.x == x && agent.y == y {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------------
    // Capteurs (E.3)
    // ------------------------------------------------------------------

    /// `SENSE k` pour l'agent `me`, pendant le tour numéro `turn`.
    pub fn sense(&self, me: usize, turn: u32, k: u8) -> Result<i64, BadSensor> {
        let agent = match self.agents.get(me) {
            Some(agent) => agent,
            None => return Err(BadSensor),
        };
        let value = match k {
            0 => agent.x as i64,
            1 => agent.y as i64,
            2 => agent.energy,
            3 => agent.carried,
            4 => self.resource(agent.x, agent.y),
            5 => turn as i64,
            6 => agent.id as i64,
            7 => self.distance_to_other(agent),
            8 => self.blocked_mask(agent),
            9 => self.resource_mask(agent),
            10 => self.width as i64 - 1,
            11 => self.height as i64 - 1,
            12 => self.rules.turns_max as i64,
            13 => self.agent_mask(agent),
            _ => return Err(BadSensor),
        };
        Ok(value)
    }

    /// `SENSE 7` : distance de Manhattan jusqu'à l'autre agent, ou `-1` s'il est mort.
    fn distance_to_other(&self, me: &Agent) -> i64 {
        for other in &self.agents {
            if other.id != me.id {
                if !other.alive {
                    return -1;
                }
                let dx = other.x.abs_diff(me.x);
                let dy = other.y.abs_diff(me.y);
                return (dx + dy) as i64;
            }
        }
        -1
    }

    // Les trois masques (`SENSE 8`, `9`, `13`) ont la même forme : un bit par direction,
    // bit 0 = nord (valeur 1), bit 1 = est (2), bit 2 = sud (4), bit 3 = ouest (8).

    /// `SENSE 8` : directions bloquées par le bord de la grille ou par un mur.
    fn blocked_mask(&self, me: &Agent) -> i64 {
        let mut mask = 0;
        for dir in NORTH..=WEST {
            let blocked = match self.neighbor(me.x, me.y, dir) {
                None => true, // hors de la grille
                Some((x, y)) => self.is_wall(x, y),
            };
            if blocked {
                mask += 1 << dir;
            }
        }
        mask
    }

    /// `SENSE 9` : directions où la case voisine porte une ressource.
    fn resource_mask(&self, me: &Agent) -> i64 {
        let mut mask = 0;
        for dir in NORTH..=WEST {
            if let Some((x, y)) = self.neighbor(me.x, me.y, dir) {
                if self.resource(x, y) > 0 {
                    mask += 1 << dir;
                }
            }
        }
        mask
    }

    /// `SENSE 13` : directions où la case voisine est occupée par un agent vivant.
    fn agent_mask(&self, me: &Agent) -> i64 {
        let mut mask = 0;
        for dir in NORTH..=WEST {
            if let Some((x, y)) = self.neighbor(me.x, me.y, dir) {
                if self.other_agent_at(me.id, x, y) {
                    mask += 1 << dir;
                }
            }
        }
        mask
    }

    // ------------------------------------------------------------------
    // Actions (E.4) : chacune rend `true` si elle réussit, `false` si elle échoue.
    // Un échec n'est pas une faute : le tour continue normalement.
    // ------------------------------------------------------------------

    /// `ACT` pour l'agent `me`.
    pub fn act(&mut self, me: usize, kind: ActionKind, arg: i64) -> bool {
        match kind {
            ActionKind::Move => self.move_agent(me, arg),
            ActionKind::Take => self.take(me),
            ActionKind::Drop => self.drop_resources(me, arg),
            ActionKind::Eat => self.eat(me, arg),
        }
    }

    /// `MOVE` : une case dans la direction `dir`. Échoue sur le bord, un mur ou un agent vivant.
    fn move_agent(&mut self, me: usize, dir: i64) -> bool {
        let (x, y) = match self.agents.get(me) {
            Some(agent) => (agent.x, agent.y),
            None => return false,
        };
        let (nx, ny) = match self.neighbor(x, y, dir) {
            Some(target) => target,
            None => return false, // bord de la grille, ou direction invalide
        };
        if self.is_wall(nx, ny) || self.other_agent_at(me, nx, ny) {
            return false;
        }
        if let Some(agent) = self.agents.get_mut(me) {
            agent.x = nx;
            agent.y = ny;
            agent.energy -= 1; // un déplacement réussi coûte 1 d'énergie
        }
        true
    }

    /// `TAKE` : ramasse au plus `take_max` (5) ressources sur la case.
    fn take(&mut self, me: usize) -> bool {
        let (x, y) = match self.agents.get(me) {
            Some(agent) => (agent.x, agent.y),
            None => return false,
        };
        let taken = self.resource(x, y).min(self.rules.take_max);
        self.add_resource(x, y, -taken);
        if let Some(agent) = self.agents.get_mut(me) {
            agent.carried += taken;
        }
        true
    }

    /// `DROP` : dépose `amount` ressources (au plus ce qui est porté). Échoue si `amount < 0`.
    fn drop_resources(&mut self, me: usize, amount: i64) -> bool {
        if amount < 0 {
            return false;
        }
        let (x, y, dropped) = match self.agents.get_mut(me) {
            Some(agent) => {
                let dropped = amount.min(agent.carried);
                agent.carried -= dropped;
                (agent.x, agent.y, dropped)
            }
            None => return false,
        };
        self.add_resource(x, y, dropped);
        true
    }

    /// `EAT` : convertit `amount` ressources portées en énergie. Échoue si `amount < 0`.
    fn eat(&mut self, me: usize, amount: i64) -> bool {
        if amount < 0 {
            return false;
        }
        let eat_rate = self.rules.eat_rate;
        if let Some(agent) = self.agents.get_mut(me) {
            let eaten = amount.min(agent.carried);
            agent.carried -= eaten;
            agent.energy += eat_rate * eaten;
        }
        true
    }

    // ------------------------------------------------------------------
    // Fin du tour d'un agent (E.2, étapes 5 et 6)
    // ------------------------------------------------------------------

    /// Retire 1 d'énergie. Si l'énergie tombe à 0 ou moins, l'agent meurt et dépose ce qu'il porte sur sa case.
    pub fn end_agent_turn(&mut self, me: usize) {
        let agent = match self.agents.get_mut(me) {
            Some(agent) => agent,
            None => return,
        };
        agent.energy -= 1;
        if agent.energy > 0 {
            return; // encore en vie
        }
        agent.alive = false;
        let (x, y, carried) = (agent.x, agent.y, agent.carried);
        agent.carried = 0;
        self.add_resource(x, y, carried);
    }
}

/// Affichage de la grille dans le format des cartes. Agents vivants : `A`, `B` ; morts : `a`, `b`.
impl fmt::Display for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for y in 0..self.height {
            for x in 0..self.width {
                write!(f, "{}", self.cell_char(x, y))?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

impl World {
    /// Le caractère qui représente la case `(x, y)`.
    fn cell_char(&self, x: usize, y: usize) -> char {
        for agent in &self.agents {
            if agent.x == x && agent.y == y {
                return match (agent.id, agent.alive) {
                    (0, true) => 'A',
                    (0, false) => 'a',
                    (_, true) => 'B',
                    (_, false) => 'b',
                };
            }
        }
        if self.is_wall(x, y) {
            return '#';
        }
        match self.resource(x, y) {
            0 => '.',
            1 => '1',
            2 => '2',
            3 => '3',
            4 => '4',
            5 => '5',
            6 => '6',
            7 => '7',
            8 => '8',
            9 => '9',
            _ => '+', // plus de 9
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(map: &str) -> World {
        World::new(&Map::parse(map).unwrap(), Rules::default())
    }

    #[test]
    fn capteurs_de_position_et_de_constantes() {
        let w = world("A..\n...\n..B");
        assert_eq!(w.sense(0, 7, 0), Ok(0));
        assert_eq!(w.sense(1, 7, 1), Ok(2));
        assert_eq!(w.sense(0, 7, 2), Ok(100));
        assert_eq!(w.sense(0, 7, 5), Ok(7));
        assert_eq!(w.sense(1, 7, 6), Ok(1));
        assert_eq!(w.sense(0, 7, 7), Ok(4));
        assert_eq!(w.sense(0, 7, 10), Ok(2));
        assert_eq!(w.sense(0, 7, 11), Ok(2));
        assert_eq!(w.sense(0, 7, 12), Ok(500));
        assert_eq!(w.sense(0, 7, 14), Err(BadSensor));
        assert_eq!(w.sense(0, 7, 255), Err(BadSensor));
    }

    #[test]
    fn masque_de_voisinage_du_coin_nord_ouest() {
        // Exemple de la spécification (E.3) : coin nord-ouest d'un plateau sans mur ⇒ 9.
        let w = world("A..\n...\n..B");
        assert_eq!(w.sense(0, 1, 8), Ok(9));
    }

    #[test]
    fn masques_de_murs_ressources_et_agents() {
        let w = world(".#.\n3AB\n...");
        assert_eq!(w.sense(0, 1, 8), Ok(1)); // mur au nord
        assert_eq!(w.sense(0, 1, 9), Ok(8)); // ressource à l'ouest
        assert_eq!(w.sense(0, 1, 13), Ok(2)); // agent à l'est
    }

    #[test]
    fn distance_a_un_agent_mort() {
        let mut w = world("A.B");
        w.agents[1].alive = false;
        assert_eq!(w.sense(0, 1, 7), Ok(-1));
        assert_eq!(w.sense(0, 1, 13), Ok(0));
    }

    #[test]
    fn deplacements() {
        let mut w = world("A#\n.B");
        assert!(!w.act(0, ActionKind::Move, 0)); // hors grille
        assert!(!w.act(0, ActionKind::Move, 1)); // mur
        assert!(!w.act(0, ActionKind::Move, 7)); // direction invalide
        assert_eq!(w.agents[0].energy, 100);
        assert!(w.act(0, ActionKind::Move, 2)); // sud
        assert_eq!(
            (w.agents[0].x, w.agents[0].y, w.agents[0].energy),
            (0, 1, 99)
        );
        assert!(!w.act(0, ActionKind::Move, 1)); // agent vivant à l'est
        w.agents[1].alive = false;
        assert!(w.act(0, ActionKind::Move, 1)); // un agent mort ne bloque pas
    }

    #[test]
    fn ramasser_deposer_manger() {
        let mut w = world("7B\nA.");
        w.agents[0].y = 0;
        w.agents[0].x = 0;
        assert!(w.act(0, ActionKind::Take, 0));
        assert_eq!((w.agents[0].carried, w.resource(0, 0)), (5, 2));
        assert!(!w.act(0, ActionKind::Drop, -1));
        assert!(w.act(0, ActionKind::Drop, 10)); // plafonné à ce qui est porté
        assert_eq!((w.agents[0].carried, w.resource(0, 0)), (0, 7));
        assert!(w.act(0, ActionKind::Take, 0));
        assert!(!w.act(0, ActionKind::Eat, -1));
        assert!(w.act(0, ActionKind::Eat, 2));
        assert_eq!((w.agents[0].carried, w.agents[0].energy), (3, 120));
    }

    #[test]
    fn mort_par_epuisement() {
        let mut w = world("3A.B");
        w.agents[0].x = 0;
        w.agents[0].carried = 4;
        w.agents[0].energy = 1;
        w.end_agent_turn(0);
        assert!(!w.agents[0].alive);
        assert_eq!((w.agents[0].carried, w.resource(0, 0)), (0, 7));
    }

    #[test]
    fn affichage() {
        let w = world("A#\n3B");
        assert_eq!(w.to_string(), "A#\n3B\n");
    }
}
