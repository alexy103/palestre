# D-001 — Structure du workspace et CI

- **Date** : 2026-12-02
- **Auteurs** : Alexy (D), Florian (A), Riad (B), Gobigan (C)
- **Statut** : adoptée
- **Commits** : fca66ea

## 1. Contexte

Le sujet impose une séparation nette entre le format (`pbc`), le moteur d'exécution et la couche réseau (`exec`),
un binaire unique exposant `palestre exec --listen <adresse>`, et des règles vérifiables : pas d'`unsafe`, pas
d'`async`, pas d'`unwrap`/`expect`/`panic!` hors tests, `clippy -D warnings` et `fmt` propres. À quatre, il faut
aussi pouvoir travailler en parallèle sans se marcher dessus.

## 2. Options envisagées

1. **Un seul crate** avec des modules `pbc`, `vm`, `exec`, `arena`.
   Simple à démarrer ; mais rien n'empêche `pbc` d'importer le réseau, et les frontières ne sont qu'une convention.
2. **Workspace multi-crates** : `pbc` → `vm` → `exec` / `arena`, plus un crate binaire `palestre`.
   Les dépendances entre crates rendent l'architecture vérifiable par le compilateur (le format ne peut pas dépendre
   de la VM) ; chaque membre a « son » crate ; un peu plus de fichiers `Cargo.toml` à maintenir.

## 3. Ce que l'assistant IA a proposé

L'agent IA a proposé l'option 2, avec :

- cinq crates : `pbc` (annexe A), `vm` (annexes B et D), `exec` (annexe K), `arena` (annexe E), `palestre` (CLI `clap`) ;
- les règles du §3 portées par `[workspace.lints]` : `unsafe_code = "forbid"`, `clippy::unwrap_used`,
  `expect_used`, `panic` en `deny`, levés dans les tests seulement via `clippy.toml` ;
- une CI GitHub Actions : `fmt --check`, `clippy -D warnings`, `cargo test` sur Linux, Windows et macOS (le
  déterminisme doit tenir d'un système à l'autre), et un job qui refuse `async`/`.await` et les dépendances interdites.

À vérifier par l'équipe : que `allow-panic-in-tests` est bien reconnu par la version de clippy de chacun, et que la
matrice à trois OS ne ralentit pas trop les PR.

## 4. Ce que nous avons décidé, et pourquoi

Adopté : un crate par rôle de l'équipe, plus le binaire commun.

| Rôle                   | Crate            | Responsable |
| ---------------------- | ---------------- | ----------- |
| A — lecteur de fichier | `pbc`            | Florian     |
| B — la machine         | `vm`             | Riad        |
| C — serveur réseau     | `exec`           | Gobigan     |
| D — jeu et tests       | `arena` + tests  | Alexy       |
| —                      | `palestre` (CLI) | commun      |

La répartition des rôles a été décidée en équipe ; la structure en crates en découle directement.
Raisons :

- chacun travaille dans son propre crate, ce qui limite les conflits Git à quatre ;
- les dépendances entre crates (`pbc` → `vm` → `exec` / `arena`) sont vérifiées par le compilateur : le format ne
  peut pas dépendre de la VM ni du réseau, ce qui répond à l'exigence de séparation du §5 ;
- les interdits du §3 (`unsafe`, `unwrap`, `expect`, `panic!` hors tests) sont posés une seule fois dans
  `[workspace.lints]` et s'appliquent à tous les crates ;
- la CI tourne sur Linux, Windows et macOS pour détecter tôt une différence de comportement entre systèmes
  (invariant 1, déterminisme).

## 5. Ce qui nous ferait changer d'avis

- Si `vm` et `arena` doivent dupliquer des types (actions, capteurs) faute d'endroit commun : on envisagerait un petit
  crate partagé ou la fusion de crates.
- Si les frontières entre crates nous font perdre plus de temps (changements d'API en cascade) qu'elles n'en font gagner.
- Si la CI sur trois systèmes dépasse une dizaine de minutes et ralentit les revues : on garderait Linux sur chaque PR
  et Windows/macOS sur `main` seulement.
