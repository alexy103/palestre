# D-005 — Architecture de l'arène et frontière avec la machine

- **Date** : 2026-12-13
- **Auteurs** : Alexy (D)
- **Statut** : adoptée
- **Commits** : e516217

## 1. Contexte

L'arène doit faire jouer des agents `.pbc` tour par tour (E.2) : exécuter le programme de chaque agent, répondre à
ses `SENSE`, `ACT` et `RAND`, annuler le tour en cas de faute, puis appliquer l'énergie et la mort. L'exécution du
bytecode relève de la VM (rôle B), qui n'existe pas encore. Il faut pouvoir écrire et tester l'arène sans elle, et
l'y brancher ensuite sans tout réécrire.

L'annexe K répartit déjà les responsabilités : la machine lève `BadAction` (genre d'action hors de `0..=3`) et
`AlreadyActed` (second `ACT`), le monde répond `BadSensor` pour un capteur qu'il ne connaît pas (K.3, `SENSED`).

## 2. Options envisagées

1. **Attendre la VM** et écrire l'arène directement contre ses types : aucun code d'adaptation, mais aucun progrès ni
   aucun test possible d'ici là.
2. **Définir dans l'arène deux traits** : `Machine` (exécute un tour) et `Environment` (répond aux rappels), sur le
   modèle de l'annexe K. Les tests utilisent des agents écrits en Rust ; la VM s'y branchera par un adaptateur.
   Coût : un adaptateur à écrire, et des types proches de ceux du banc de conformité (D-003).

**Annulation d'un tour fautif (E.2, étape 4)**

1. Journaliser chaque modification pour la défaire : économe, mais facile à rater (un oubli = une restauration fausse).
2. Copier le monde entier avant le tour et le remettre en cas de faute : quelques kilo-octets par tour sur une grille
   10 × 10, en dehors de la boucle d'exécution de la VM, et impossible à rater.

## 3. Ce que l'assistant IA a proposé

L'IA a proposé l'option 2 pour les deux questions :

- un trait `Machine` avec `run_turn(mem, gas_budget, env) -> TurnResult` (gaz, faute, trace) et un trait
  `Environment` avec `sense`, `act` et `rand` ; `sense` rend `Err(BadSensor)` pour un capteur inconnu ;
- la faute portée comme une chaîne exacte de B.5, pour ne dépendre d'aucun type de la VM ;
- un instantané (`clone`) du monde avant chaque tour, remis en place si le tour faute ; l'action tentée, le gaz et
  la trace sont gardés dans un journal des tours (`TurnRecord`) qui n'est jamais restauré ;
- la mémoire de l'agent copiée hors du monde pendant l'exécution, puis réécrite seulement si le tour n'a pas fauté :
  la machine écrit la mémoire pendant que l'environnement modifie le monde, et le vérificateur d'emprunts refuse deux
  emprunts mutables du même objet ;
- l'arène refuse en plus une seconde action dans le même tour, même si une machine non conforme la demandait ;
- des agents de test en Rust (`idler`, récolteur, agent qui faute, compteur) et un exemple
  `cargo run -p arena --example demo`.

La première version écrite par l'IA utilisait beaucoup de chaînes d'itérateurs, de `let … else` et de closures,
difficiles à lire pour l'équipe. À notre demande, elle a été réécrite dans un style plus simple (boucles `for`,
`match`, une petite fonction par capteur et par action), sans changer le comportement : les mêmes tests passent.
La règle « niveau rustlings » a été ajoutée à `AGENTS.md`.

## 4. Ce que nous avons décidé, et pourquoi

Adopté tel que proposé, après relecture du code de `world.rs` et `game.rs`.

- **Traits `Machine` / `Environment`** : l'arène avance sans attendre la VM, et se teste dès maintenant. Le modèle
  suit l'annexe K, donc la VM, qui doit de toute façon servir le serveur réseau, aura une forme compatible.
- **Instantané complet** : la règle d'atomicité est la plus piégeuse de l'annexe E ; une copie intégrale la rend
  évidente à lire et à vérifier. Le test `une_faute_annule_le_tour_sauf_gaz_trace_et_action` la vérifie point par
  point.
- **Fautes en texte** (nom exact de B.5) : l'arène ne dépend pas de la VM ; on passera au type de faute de la VM
  quand il existera.
- **Mémoire hors du monde pendant le tour** : c'est la réponse directe à l'erreur du vérificateur d'emprunts, sans
  `clone` superflu ni `RefCell`.
- Vérifié avant d'adopter : les capteurs reproduisent les exemples de la spécification (coin nord-ouest ⇒ `9`),
  un match se rejoue à l'identique avec la même graine, deux `idler` meurent ensemble au tour 100 et font match nul,
  et le récolteur bat l'`idler`.

## 5. Ce qui nous ferait changer d'avis

- Si l'adaptateur de la VM est difficile à écrire, par exemple parce que la VM rend la main à chaque rappel au lieu
  d'appeler l'environnement : on adapterait le trait `Machine` à la forme de la VM.
- Si `vm`, `arena` et `conformance` finissent par définir chacun leurs propres types de faute et d'action : on les
  regrouperait dans un seul crate (signal déjà prévu par D-001).
- Si la copie du monde devient coûteuse (grandes cartes, tournois de milliers de parties) : on passerait à un
  journal des modifications.
