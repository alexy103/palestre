//! Lecture d'une carte texte (D-004).
//!
//! Une ligne de texte par rangée de la grille, du nord (`y = 0`) au sud ; un caractère par case, de l'ouest
//! (`x = 0`) à l'est :
//!
//! | Caractère | Case |
//! |---|---|
//! | `.` | vide |
//! | `#` | mur |
//! | `1` à `9` | ressource, en quantité |
//! | `A` | départ de l'agent `0` |
//! | `B` | départ de l'agent `1` |
//!
//! Les lignes vides sont ignorées. Toutes les rangées ont la même longueur.

use thiserror::Error;

/// Côté maximal d'une grille, pour borner ce qu'une carte peut demander.
pub const MAX_SIDE: usize = 64;

/// Carte par défaut : 10 × 10, symétrique par rotation d'un demi-tour, pour qu'aucun agent ne soit avantagé.
pub const DEFAULT_MAP: &str = "\
A.........
..3.#..5..
....#.....
.2..#.4...
..##.9....
....9.##..
...4.#..2.
.....#....
..5..#.3..
.........B
";

/// Une carte lue : dimensions, murs, ressources et départs des agents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub width: usize,
    pub height: usize,
    /// `walls[y * width + x]`.
    pub walls: Vec<bool>,
    /// `resources[y * width + x]`.
    pub resources: Vec<i64>,
    /// Position de départ de chaque agent, dans l'ordre des identifiants.
    pub starts: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MapError {
    #[error("la carte est vide")]
    Empty,
    #[error("la carte dépasse {MAX_SIDE} cases de côté")]
    TooLarge,
    #[error("rangée {row} : {got} cases au lieu de {expected}")]
    RaggedRow {
        row: usize,
        expected: usize,
        got: usize,
    },
    #[error("caractère inconnu `{c}` en ({x}, {y})")]
    UnknownChar { c: char, x: usize, y: usize },
    #[error("le départ de l'agent `{0}` apparaît plusieurs fois")]
    DuplicateStart(char),
    #[error("le départ de l'agent `{0}` manque")]
    MissingStart(char),
}

impl Map {
    /// Lit une carte texte. Rend une erreur précise si la carte est mal formée.
    pub fn parse(text: &str) -> Result<Map, MapError> {
        // Les rangées non vides de la carte.
        let mut rows: Vec<&str> = Vec::new();
        for line in text.lines() {
            let line = line.trim_end();
            if !line.is_empty() {
                rows.push(line);
            }
        }

        let height = rows.len();
        let width = match rows.first() {
            Some(first_row) => first_row.chars().count(),
            None => return Err(MapError::Empty),
        };
        if width > MAX_SIDE || height > MAX_SIDE {
            return Err(MapError::TooLarge);
        }

        let mut walls = Vec::new();
        let mut resources = Vec::new();
        let mut start_a: Option<(usize, usize)> = None;
        let mut start_b: Option<(usize, usize)> = None;

        for (y, row) in rows.iter().enumerate() {
            let got = row.chars().count();
            if got != width {
                return Err(MapError::RaggedRow {
                    row: y,
                    expected: width,
                    got,
                });
            }
            for (x, c) in row.chars().enumerate() {
                let mut wall = false;
                let mut amount = 0;
                match c {
                    '.' => {}
                    '#' => wall = true,
                    '1'..='9' => amount = c as i64 - '0' as i64,
                    'A' => {
                        if start_a.is_some() {
                            return Err(MapError::DuplicateStart('A'));
                        }
                        start_a = Some((x, y));
                    }
                    'B' => {
                        if start_b.is_some() {
                            return Err(MapError::DuplicateStart('B'));
                        }
                        start_b = Some((x, y));
                    }
                    _ => return Err(MapError::UnknownChar { c, x, y }),
                }
                walls.push(wall);
                resources.push(amount);
            }
        }

        let start_a = match start_a {
            Some(start) => start,
            None => return Err(MapError::MissingStart('A')),
        };
        let start_b = match start_b {
            Some(start) => start,
            None => return Err(MapError::MissingStart('B')),
        };

        Ok(Map {
            width,
            height,
            walls,
            resources,
            starts: vec![start_a, start_b],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_la_carte_par_defaut() {
        let map = Map::parse(DEFAULT_MAP).unwrap();
        assert_eq!((map.width, map.height), (10, 10));
        assert_eq!(map.starts, vec![(0, 0), (9, 9)]);
        let at = |x: usize, y: usize| y * map.width + x;
        assert!(map.walls[at(4, 1)]);
        assert_eq!(map.resources[at(2, 1)], 3);
    }

    #[test]
    fn la_carte_par_defaut_est_symetrique() {
        let map = Map::parse(DEFAULT_MAP).unwrap();
        let n = map.width * map.height;
        for i in 0..n {
            assert_eq!(map.walls[i], map.walls[n - 1 - i]);
            assert_eq!(map.resources[i], map.resources[n - 1 - i]);
        }
    }

    #[test]
    fn refuse_les_cartes_invalides() {
        assert_eq!(Map::parse(""), Err(MapError::Empty));
        assert_eq!(
            Map::parse("A.\nB"),
            Err(MapError::RaggedRow {
                row: 1,
                expected: 2,
                got: 1
            })
        );
        assert_eq!(
            Map::parse("A?B"),
            Err(MapError::UnknownChar { c: '?', x: 1, y: 0 })
        );
        assert_eq!(Map::parse("AAB"), Err(MapError::DuplicateStart('A')));
        assert_eq!(Map::parse("A.."), Err(MapError::MissingStart('B')));
        assert_eq!(Map::parse(&"A".repeat(65)), Err(MapError::TooLarge));
    }
}
