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

**Complément sur l'exécution (2026-12-22, avec Riad).** L'IA a relu les trois prises et la branche du serveur (D-013),
puis proposé la signature de la section 4. Elle a compilé hors du dépôt un adaptateur pour l'arène et un pour le banc :
les deux tiennent en quelques lignes. Elle a aussi relevé :

- une référence inexacte en section 1 : ce n'est pas K.6 qui dit que la VM lève `BadAction` et `AlreadyActed`, mais
  B.3 et E.4 ;
- la question laissée ouverte par D-013 (un rappel peut-il échouer ?), pour laquelle elle recommande de garder des
  rappels qui n'échouent pas ;
- deux cas que ni la spécification ni le corpus public ne tranchent : un `SENSE` ou un `RAND` sur une pile pleine, et
  un `ACT` qui mérite plusieurs fautes à la fois.

## 4. Ce que nous avons décidé, et pourquoi

### Exécution (Riad)

**Option 1 : la VM appelle l'environnement.** Voici ce que `vm` expose :

```rust
pub enum ActionKind { Move, Take, Drop, Eat }   // name() rend "MOVE", "TAKE", "DROP", "EAT"

pub struct BadSensor;                           // réponse « capteur inconnu »

pub trait Environment {
    fn sense(&mut self, k: u8) -> Result<i64, BadSensor>;
    fn act(&mut self, kind: ActionKind, arg: i64) -> bool;
    fn rand(&mut self) -> i64;
}

pub struct TurnResult {
    pub gas_used: u64,
    pub fault: Option<Fault>,                   // None : le tour s'est fini par HALT
    pub trace: Vec<i64>,
}

pub fn run_turn(
    program: &Program,
    mem: &mut [i64; MEM_CELLS],
    gas_budget: u16,
    env: &mut dyn Environment,
) -> TurnResult
```

- **Une fonction, pas un objet à garder** : la pile, la pile d'appels et `pc` repartent de zéro à chaque tour (B.1).
  Seule la mémoire persiste, et c'est l'appelant qui la possède. Le programme est emprunté, donc réutilisable.
- **Mémoire modifiée en place** : sur une faute, les écritures déjà faites restent (FORMAT.md). La VM ne restaure rien.
- **Les rappels n'échouent pas**, sauf `BadSensor`. C'est la réponse à la question de D-013 : une coupure réseau
  regarde le serveur, pas la VM. `RemoteEnv` répond des valeurs neutres, le gaz borne la fin du tour (65535 au plus),
  puis le serveur jette le résultat. L'arène et le banc n'ont ainsi pas à gérer une erreur qui n'existe pas chez eux.
- **Trace** : le tampon est réservé avant la boucle, avec `gas_budget` places. `TRACE` coûte 1, il ne peut donc pas
  déborder (B.3), et la boucle n'alloue jamais.
- **Action tentée** : non rendue, l'environnement l'a vue passer. `BadAction` et `AlreadyActed` sont levées par la VM
  sans appeler l'environnement (B.3, E.4).

**Les fautes.** Un seul `enum Fault` à 16 variants, avec `name()` qui rend la chaîne exacte de B.5. Tout le monde
l'utilise sous le nom `vm::Fault`. `run_turn` ne rend jamais `BadHeader`, qui est une erreur de chargement (B.5).
_À confirmer avec Florian_ : le déclarer dans `pbc`, et `vm` le réexporte. `pbc` ne peut pas dépendre de `vm` (D-001),
et il a besoin de `BadHeader`, puis de `BadOpcode` et `Truncated` s'il décode les instructions.

**Interprétations** (la spécification ne tranche pas, aucun cas public ne les teste) :

- `SENSE` ou `RAND` sur une pile pleine : `StackOverflow` **sans** poser la question. La réponse ne servirait à rien,
  et la suite des rappels fait partie du résultat (K.5).
- `ACT` : `BadAction`, puis `AlreadyActed`, puis `StackUnderflow`. On regarde d'abord l'instruction, puis l'état du
  tour, puis la pile.

### Chargement (Florian)

_À compléter par Florian._ L'exécution a besoin d'un type `Program` qui donne accès au code et aux constantes ; le
serveur a besoin de `code_len` pour `SESSION` (K.3).

## 5. Ce qui nous ferait changer d'avis

Pour l'exécution (Riad) :

- Si un cas caché, l'enseignant ou un autre groupe à J4 contredit une des deux interprétations de la section 4 : on
  change l'ordre des vérifications dans la VM, sans toucher à l'interface.
- Si finir le tour après une coupure réseau devient gênant, ou si la version 2 ajoute un rappel qui peut échouer : les
  rappels rendraient une erreur et la VM s'arrêterait aussitôt.
- Si réserver la trace à chaque tour pèse dans les mesures (`criterion`) : l'appelant fournirait un tampon réutilisé
  d'un tour à l'autre.
- Si convertir les `ActionKind` de `vm` et d'`arena` devient pénible : `arena` reprendrait ceux de `vm`, dont elle a
  déjà le droit de dépendre.

_À compléter par Florian pour le chargement._
