# AGENTS.md — directives pour les agents IA

Projet Palestre (ESGI M2, Rust) : une machine virtuelle déterministe qui exécute le bytecode `PBC v1`, un serveur
d'exécution distante et une arène locale. Ce fichier s'adresse aux agents IA utilisés par l'équipe ; il renvoie
vers les documents qui font foi plutôt que de les recopier.

## Documents de référence

| Document | Rôle |
|---|---|
| [`docs/SPEC-PBC-v1.md`](docs/SPEC-PBC-v1.md) | **spécification normative — elle fait foi** en cas de doute ou de contradiction |
| [`docs/SUJET.md`](docs/SUJET.md) | énoncé du projet : contraintes (§3), journal (§4), évaluation (§5) |
| [`corpus/FORMAT.md`](corpus/FORMAT.md) | format des cas de test publics |
| [`journal/`](journal/README.md) | décisions d'architecture déjà prises — à lire avant de proposer une structure |

Avant de coder une instruction, une faute ou une trame, cite la clause de la spécification concernée (ex. B.2, B.5, K.3).
Ne devine jamais une règle : si la spécification ne tranche pas, dis-le.

## Organisation

| Crate | Rôle | Spécification | Responsable |
|---|---|---|---|
| `crates/pbc` | chargeur, validation, décodage | annexe A | Florian (A) |
| `crates/vm` | moteur : pile, mémoire, gaz, fautes | annexes B, D | Riad (B) |
| `crates/exec` | serveur du protocole d'exécution distante | annexe K | Gobigan (C) |
| `crates/arena` | arène, tours, matches | annexe E | Alexy (D) |
| `crates/conformance` | banc de tests : rejoue le corpus contre un exécuteur | `corpus/FORMAT.md` | Alexy (D) |
| `crates/palestre` | binaire CLI (`exec`, `run`, `asm`, `disasm`, `match`) | — | commun |

Les règles propres à un crate sont dans le commentaire `//!` en tête de son `lib.rs` (ou `main.rs`) : lis-le avant d'y
travailler. Dépendances autorisées : `pbc` → `vm` → `exec` / `arena`. Ne crée pas de dépendance dans l'autre sens.
`conformance` ne dépend d'aucun crate du projet, sauf de `vm` pour ses tests : les machines s'y branchent par des
adaptateurs (D-018).

## Interdits (sujet §3) — non négociables

- Pas d'`unsafe` (`#![forbid(unsafe_code)]`).
- Pas d'`async` / `.await`, ni `tokio`, ni `futures`. Concurrence éventuelle : `std` uniquement.
- Pas d'`unwrap()`, `expect()`, `panic!()`, `todo!()`, `unimplemented!()` hors des tests. Toute erreur est un type
  (`Result` + `thiserror`).
- Aucune indexation qui peut paniquer (`v[i]`) dans `pbc` et `vm` : utiliser `get()` et rendre une erreur.
- Aucune allocation dans la boucle d'exécution d'un tour : pile, mémoire et pile d'appels de taille fixe.
- Dépendances autorisées uniquement : `sha2`, `thiserror`, `clap`, `serde`, `serde_json`, `rand`, `proptest`,
  `criterion`, `arbitrary`, `cargo-fuzz`. Toute autre bibliothèque doit d'abord être validée par l'équipe.
- Interdits explicites : VM ou interpréteurs tiers, générateurs de parseurs (`pest`, `nom`, `lalrpop`, `chumsky`).

## Manière de travailler

- **Code simple et explicable.** Chaque membre doit pouvoir expliquer et modifier chaque ligne à l'oral, sans réseau.
  Préfère la solution simple à la solution élégante ; pas d'abstraction sans besoin concret.
- **Niveau de Rust visé : celui des rustlings.** Boucles `for`, `match` et `if let` explicites plutôt que des chaînes
  d'itérateurs (`.iter().filter().map()…`), de `let … else` ou de closures passées en paramètre ; une petite fonction
  nommée par idée ; pas de génériques, de durées de vie ou de macros sans nécessité. Un commentaire court explique
  chaque bloc non évident.
- Explique tes choix au membre avec qui tu travailles, étape par étape.
- Chaque comportement de la spécification ajouté vient avec son test (`cargo test`).
- Ne crée jamais de branche Git sans le demander. Ne commite et ne pousse que sur demande.

## Avant de proposer un commit

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Message de commit : **en anglais, une phrase courte de moins de 55 caractères** (ex. `Add PBC header validation`).

## Journal de décisions (sujet §4)

Toute décision d'architecture (structure, type, algorithme, format, dépendance, bonus) a son entrée
`journal/D-NNN-intitule.md`, selon le modèle de [`journal/README.md`](journal/README.md), commitée **avant ou avec**
le code qu'elle motive. Dans la section 3, désigne l'assistant comme « l'IA » ou « l'agent », et retranscris
fidèlement ce qu'il a proposé. Les sections 4 et 5 reflètent la décision de l'équipe : propose une rédaction, mais
signale qu'elle doit être validée. Une décision qui change passe en `révisée` ou `abandonnée`, sans être réécrite.
