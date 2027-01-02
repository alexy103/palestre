# D-010 — Interface de la VM pour l'arène, le banc de tests et le serveur

- **Date** : 2026-12-19
- **Auteurs** : Alexy (D), Riad (B), Florian (A)
- **Statut** : adoptée
- **Commits** : 83559fa, 9162f70, 5b5e1da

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

**Complément sur le chargement (2026-12-24, avec Florian).** L'IA a relu A.1 à A.3, B.2, B.5, la proposition de Riad
ci-dessous et la table de sessions du serveur (D-012). Elle a proposé :

- d'accepter que `Fault` soit déclaré dans `pbc` : c'est le seul crate que `vm`, `exec` et `arena` voient tous
  (D-001), et `pbc` lève lui-même quatre de ses chaînes (`BadHeader` au chargement ; `PcOutOfRange`, `BadOpcode`,
  `Truncated` au décodage) ;
- un chargeur `load(&[u8]) -> Result<Program, LoadError>`, où `LoadError` dit *quelle* règle de A.1 est violée, mais
  ne se convertit qu'en `Fault::BadHeader` ;
- de **ne pas** découper le code en liste d'instructions au chargement, mais de décoder à la demande, à un `pc` donné :
  A.3 autorise un saut au milieu d'un opérande, une liste faite d'avance ne contiendrait pas cette instruction-là ;
- de vérifier la taille totale du fichier **avant** de réserver la table des constantes et le code : chaque `Vec` est
  alors borné par la taille de l'entrée elle-même, jamais par un champ lu dans le fichier (A.2).

Elle a relevé que l'ordre des vérifications de l'en-tête n'est pas observable : toutes donnent `BadHeader`, une seule
chaîne. En revanche l'ordre des fautes du décodage l'est (B.2, étapes 1 à 3) et doit être respecté.

**Complément sur le gaz (2026-12-30, avec Riad).** Florian demandait si le coût des instructions devait vivre dans `vm`
ou dans `pbc`. L'IA a recommandé `vm`, dans une seule fonction : le gaz relève de l'annexe D, donc du rôle B, et la
version 2 ne toucherait qu'un endroit. Riad a suivi cette recommandation.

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

**Les fautes sont déclarées dans `pbc`** : réponse au point laissé à confirmer ci-dessus. `pbc` déclare
`enum Fault` (16 variants, `name()` rend la chaîne exacte de B.5) et `vm` le réexporte : tout le monde continue
d'écrire `vm::Fault`. Le placer dans `vm` obligerait `pbc` à dépendre de `vm`, ce que D-001 interdit.

**Charger un programme (A.1, A.2).** Voici ce que `pbc` expose :

```rust
pub struct Program { /* champs privés : constantes et code */ }

impl Program {
    pub fn code(&self) -> &[u8];                 // les octets d'instructions, code_len de long
    pub fn code_len(&self) -> usize;             // 1..=65535 ; le serveur le rend dans SESSION (K.3)
    pub fn constant(&self, k: i64) -> Option<i64>; // None si k < 0 ou k >= const_count : la VM lève BadConst
}

pub enum LoadError { /* la règle de A.1 violée : magic, version, flags, const_count, code_len, taille */ }

impl LoadError {
    pub fn fault(&self) -> Fault;                // toujours Fault::BadHeader (A.2)
}

pub fn load(bytes: &[u8]) -> Result<Program, LoadError>
```

- **Un `Program` est toujours valide** : ses champs sont privés et `load` est le seul moyen d'en obtenir un. La VM
  n'a donc jamais à revérifier l'en-tête, et `run_turn(&Program, …)` ne peut pas recevoir un programme cassé.
- **Réutilisable** : `run_turn` l'emprunte, le banc et le serveur l'exécutent autant de fois qu'ils veulent ; le
  serveur le range tel quel dans sa table de sessions (D-012), qui ne regarde jamais dedans.
- **`constant` prend un `i64`** : `CONST k` y passe son `u16`, `CONSTX` la valeur dépilée, qui peut être négative
  (B.3). Une seule fonction couvre les deux cas, et rend `None` au lieu de paniquer.
- **`LoadError` détaille, `Fault` tranche** : pour la spécification, il n'y a qu'une chaîne (`BadHeader`) ; pour nous,
  savoir que c'est le `code_len` qui est faux fait gagner du temps en débogage et rend les tests lisibles. Le banc
  compare `fault().name()` à `load_error` ; le serveur répond `bad_program` sans regarder le détail (K.8).
- **Pas d'allocation non bornée (A.2)** : `load` lit `const_count` et `code_len`, calcule la taille exacte que le
  fichier devrait avoir et la compare à `bytes.len()` **avant** de réserver quoi que ce soit. Un fichier qui annonce
  65535 octets de code mais n'en contient que 3 est refusé sans rien réserver.
- **L'empreinte `pbc_sha256`** de `SESSION` se calcule sur les octets reçus, côté serveur : elle ne regarde pas le
  contenu du programme, `pbc` n'a pas à la fournir.

**Décoder une instruction (B.2, étapes 1 à 3).** Le code n'est **pas** découpé en liste au chargement (A.3 : un saut
peut atterrir au milieu d'un opérande). La VM décode à chaque pas, au `pc` courant :

```rust
pub enum Instruction { Halt, Const(u16), PushI16(i16), Drop, /* … */ Jmp(i16), /* … */ Trace }

impl Instruction {
    pub fn size(&self) -> usize;                 // 1, 2 ou 3 octets : de quoi avancer pc (étape 6)
}

pub fn decode(code: &[u8], pc: usize) -> Result<Instruction, Fault>
```

- `decode` rend les trois fautes des étapes 1 à 3, **dans cet ordre** : `PcOutOfRange` si `pc >= code_len`, puis
  `BadOpcode`, puis `Truncated` si l'opérande dépasse la fin du code. Un octet inconnu en dernière position donne donc
  `BadOpcode`, pas `Truncated`.
- Les opérandes sont lus en gros-boutiste (§0), `i16` et `u16` selon la table de B.3.
- Le même `decode` servira au désassembleur (`palestre disasm`).
- Le **gaz** de chaque instruction (annexe D) reste dans `vm`, dans une seule fonction `gas_cost(instruction)` : `pbc`
  dit ce qu'est une instruction, `vm` dit ce qu'elle coûte. Son `match` cite chaque instruction, sans cas `_` : si la
  version 2 (H.2) en ajoute une, le compilateur signale le coût manquant. L'autre place envisagée était une méthode
  `Instruction::gas()` dans `pbc`.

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

Pour le chargement (Florian) :

- Si la version 2 change l'en-tête (nouveau champ, `flags` non nul autorisé, autre borne) : seul `load` change, et
  `LoadError` gagne un variant ; ni la VM ni le serveur ne bougent, ils ne voient que `Program` et `BadHeader`.
- Si décoder à chaque pas pèse dans les mesures (`criterion`) : on décoderait une fois au chargement, mais **à chaque
  octet** du code et non à chaque frontière d'instruction, pour rester juste quand un saut tombe dans un opérande
  (A.3). L'interface de `Program` ne changerait pas.
- Si le détail de `LoadError` ne sert à personne en pratique : on le réduirait à `Fault::BadHeader` seul.
- Si avoir dans `pbc` des fautes qu'il ne lève jamais (`DivByZero`, `OutOfGas`…) gêne la lecture : `pbc` garderait ses
  quatre fautes dans son propre type, et `vm` ferait la conversion.
