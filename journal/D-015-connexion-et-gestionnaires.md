# D-015 — La connexion et ses gestionnaires (K.4)

- **Date** : 2026-12-27
- **Auteurs** : Gobigan (C)
- **Statut** : adoptée
- **Commits** : 4ba7fa4

## 1. Contexte

Il reste à assembler ce qui existe : trames (D-008), messages (D-011), sessions (D-012), rappels (D-013). Une connexion
lit une trame, regarde son état (K.4 : `Greeting`, `Idle`, `Executing`), exécute la requête (`OPEN`, `SUBMIT`, `EXEC`)
et répond, ou refuse avec un code de K.8, en fermant ou non la connexion.

D-010 est maintenant complété par Riad (exécution) et Florian (chargement) :

- `pbc::load(&[u8]) -> Result<Program, LoadError>` existe : un `Program` valide et réutilisable, avec `code_len()` ;
- `vm::run_turn(&Program, &mut [i64; 256], u16, &mut dyn Environment) -> TurnResult` est décidé (gaz, `Option<Fault>`,
  trace) mais **pas encore écrit** : le crate `vm` est vide ;
- les rappels n'échouent pas, sauf `BadSensor` : c'est la réponse de Riad à la question de D-013, qui confirme l'état
  d'échec de `RemoteEnv`.

## 2. Options envisagées

**Prise vers la VM**

1. Attendre que `vm::run_turn` existe : le serveur ne peut ni être écrit ni testé d'ici là.
2. Un trait `Runner` défini dans `exec`, avec une seule méthode `run`, calquée sur `run_turn` ; le chargement se fait
   directement avec `pbc::load`. Une fausse machine sert aux tests ; un adaptateur de quelques lignes rendra
   `run_turn` quand elle existera.
3. Un trait avec `load` et `run`, comme prévu avant que `pbc::load` n'existe : `load` ferait double emploi.

**États de la connexion**

1. Un `enum` à trois états, `Executing` compris.
2. Un `enum` à deux états (`Greeting`, `Idle`) : `Executing` est le fait d'être dans la fonction d'`EXEC`, qui bloque
   pendant que `RemoteEnv` attend les réponses.

**Erreurs**

1. Chaque gestionnaire envoie son `ERROR` et décide s'il ferme.
2. Les gestionnaires rendent `Result<(), Failure>` (type déjà utilisé par `RemoteEnv`) ; la boucle seule envoie l'`ERROR`
   et ferme ou non, selon K.8.

**Trame hors état** (par exemple un `OPEN` en `Idle`, un `SUBMIT` en `Greeting`)

1. `ERROR unexpected_message`, puis fermeture.
2. Ignorer la trame.

## 3. Ce que l'assistant IA a proposé

L'IA a d'abord proposé un trait `Machine` avec `load` et `run`. Quand Florian a poussé `pbc::load`, elle a réduit la
prise à `run` (option 2) et retenu, pour les autres questions, les options 2, 2 et 1. Plan :

```text
crates/exec/src/
├── failure.rs            Failure, déplacé depuis remote_env : partagé par la connexion et les rappels
├── wire.rs               send et receive : écrire un message JSON dans une trame, lire une trame du client
├── machine.rs            trait Runner (la prise vers la VM) et TurnOutcome
├── remote_env/           (inchangé, sauf qu'il réutilise wire)
└── connection/
    ├── mod.rs            Connection : état, boucle serve, dispatch par (état, genre de trame)
    └── handlers.rs       on_open, on_submit, on_exec
```

- `serve` : lire une trame, la traiter, et sur `Failure::Protocol` envoyer l'`ERROR` puis fermer sauf si le code ne
  ferme pas la connexion (`too_many_sessions`, `no_such_session`) ; sur `Lost` ou `Internal`, fermer sans rien dire ;
- `OPEN` : lire le JSON, vérifier `proto`, répondre `READY`, passer en `Idle` ;
- `SUBMIT` : vérifier la place, charger avec `pbc::load` (`bad_program` en cas de refus), calculer l'empreinte,
  enregistrer, répondre `SESSION` avec `code_len` ;
- `EXEC` : session, session inconnue, mémoire, budget (D-011), puis `run` avec un `RemoteEnv` ; si le tour s'est bien
  passé, `RESULT` avec la mémoire que la machine a laissée, le gaz, le nom de la faute, l'action tentée et la trace ;
- une mémoire repart toujours de celle de l'`EXEC` : rien n'est conservé entre deux exécutions (K.9) ;
- des tests de conversation complète avec une fausse machine et un client en mémoire.

## 4. Ce que nous avons décidé, et pourquoi

Les recommandations de l'IA sont adoptées.

- **`Runner` d'une seule méthode** : on avance sans attendre la VM ; `pbc::load` est la vraie fonction, pas une copie.
  Le jour où `vm::run_turn` existe, on écrit un adaptateur de quelques lignes (convertir `RemoteEnv` en
  `vm::Environment`).
- **Deux états** : il n'y a rien à stocker ni à remettre à jour pour `Executing`, le comportement est celui de K.4.
- **Une seule boucle décide des erreurs** : les règles de fermeture de K.8 sont écrites à un seul endroit, et chaque
  gestionnaire s'écrit avec des `?`.
- **Trame hors état → `unexpected_message` et fermeture** (interprétation) : K.4 le dit pour `Executing`, et K.8 définit
  ce code comme « trame valide, mais interdite dans l'état courant ». On l'applique à `Greeting` et `Idle`.
- **`bad_program` ferme la connexion** : K.8 ne laisse ouvertes que `too_many_sessions` et `no_such_session`. Un client
  qui veut essayer un autre programme se reconnecte.
- Vérifié avant d'adopter : K.4 pour les trois états et les trames admises, K.8 pour les huit codes et ceux qui ferment.

## 5. Ce qui nous ferait changer d'avis

- Si l'enseignant ou un autre groupe à J4 attend qu'une trame hors état soit ignorée, ou qu'un `bad_program` laisse la
  connexion ouverte : on changerait le seul `match` de `dispatch`, ou la table de `ErrorCode::closes_connection`.
- Si `vm::run_turn` prend une forme différente de D-010 : seul l'adaptateur de `Runner` est à réécrire.
- Si un client lent bloque trop longtemps le serveur séquentiel : le délai de lecture sera une décision propre, avec
  la question du serveur concurrent (§6 du sujet).
