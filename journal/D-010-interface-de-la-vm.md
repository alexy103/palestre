# D-010 — Interface de la VM pour l'arène, le banc de tests et le serveur

- **Date** : 2026-12-19
- **Auteurs** : Alexy (D) ; à compléter par Riad (B) et Florian (A)
- **Statut** : proposée
- **Commits** : —

## 1. Contexte

Plusieurs parties du projet devront faire exécuter des programmes `.pbc` par la VM (`vm`, rôle B) :

| Utilisateur | Où | Ce qu'il fait de la VM |
|---|---|---|
| l'arène (D-005) | `crates/arena/src/machine.rs`, trait `Machine` | un tour d'agent ; c'est l'arène qui répond aux rappels, avec la grille |
| la commande `palestre match` (D-009) | `crates/palestre/src/play_match.rs`, fonction `machine_from_pbc` | charge deux `.pbc` et les fait jouer dans l'arène |
| le banc de tests (D-003) | `crates/conformance/src/replay.rs`, trait `Executor` | charge un programme, l'exécute, compare au résultat attendu des 65 cas |
| le serveur (D-007) | `crates/exec`, futur `remote_env.rs` | `SUBMIT` puis `EXEC` ; les rappels partent au client par le réseau |

Ces trois parties sont écrites **sans** la VM, chacune derrière sa propre « prise ». Il faut que la VM, quand elle
arrivera, s'y branche par un adaptateur court. D-007 relève aussi un point ouvert : comment transformer les octets
d'un `SUBMIT` en programme prêt, ou le refuser.

Ce document dit **ce dont les utilisateurs ont besoin**. Comment la VM est construite à l'intérieur reste la décision
de B (et de A pour le chargement).

### Ce dont les utilisateurs ont besoin

#### Charger un programme (A.1, A.2)

Une fonction qui prend les octets d'un fichier `.pbc` et rend :

- soit un **programme chargé**, réutilisable pour plusieurs exécutions (le banc et le serveur exécutent le même
  programme plusieurs fois) ;
- soit un **refus**, avec la faute de B.5 (`BadHeader`…). Le banc vérifie le nom exact de la faute ; le serveur
  répond `bad_program` (K.8).

#### Exécuter un tour (B.1, B.2, E.2)

On donne à la VM :

- le programme chargé ;
- la **mémoire** de l'agent : 256 cellules `i64`, que la VM **modifie directement**. Sur une faute, elle laisse les
  écritures faites (FORMAT.md) : c'est l'arène qui restaure, pas la VM (E.2) ;
- le **budget** de gaz (`u16`) ;
- un **environnement** qui répond aux rappels.

**Le point le plus important : pendant l'exécution, la VM appelle l'environnement** et utilise sa réponse
immédiatement, puis continue :

| Instruction | La VM appelle | L'environnement rend |
|---|---|---|
| `SENSE k` | `sense(k)` | une valeur `i64`, ou « capteur inconnu » → la VM lève `BadSensor` |
| `ACT k` (k de 0 à 3) | `act(genre, argument)` | `true` (réussite) ou `false` (échec) |
| `RAND` | `rand()` | une valeur `i64` |

La VM lève elle-même, **sans** appeler l'environnement : `BadAction` (`k` hors de 0..=3) et `AlreadyActed`
(second `ACT` dans le tour), comme le dit K.6.

À la fin, la VM rend : le **gaz consommé**, la **faute** éventuelle, et la **trace** (valeurs de `TRACE`). L'action
tentée n'a pas besoin d'être rendue : l'environnement l'a vue passer.

#### Nommer les fautes

Les 16 fautes de B.5 en `enum`, avec une façon d'obtenir leur **nom exact** (`"DivByZero"`, `"OutOfGas"`…) : le banc
les compare à `expected.json`, le serveur les écrit dans `RESULT`, l'arène les met dans son journal.

## 2. Options envisagées

1. **La VM appelle l'environnement** (rappels) : un trait passé à l'exécution, dont la VM appelle les méthodes.
   L'arène, le banc et le serveur (séquentiel, sans `async`) savent tous répondre tout de suite. Adaptateurs très
   courts.
2. **La VM rend la main à chaque rappel** : l'exécution s'arrête sur `SENSE`, l'appelant fournit la réponse, puis
   relance la VM. Utile surtout pour de l'asynchrone, interdit ici (§3) ; il faut alors sauvegarder l'état de la VM
   (pile, `pc`, gaz) entre deux reprises, et chaque utilisateur doit écrire une boucle de reprise.

## 3. Ce que l'assistant IA a proposé

L'IA a recensé les besoins des trois utilisateurs à partir du code existant (arène, banc, `palestre match`) et de
D-007, et recommandé l'option 1 : c'est la forme que les trois prises attendent déjà, et elle évite de sauvegarder
l'état de la VM entre deux rappels. Elle suggère que la VM définisse son propre trait d'environnement, et que chaque
utilisateur écrive son adaptateur de son côté (Alexy pour l'arène, `match` et le banc, Gobigan pour le serveur).

## 4. Ce que nous avons décidé, et pourquoi

_À compléter par Riad (exécution) et Florian (chargement)._

## 5. Ce qui nous ferait changer d'avis

_À compléter._
