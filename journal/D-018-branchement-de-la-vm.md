# D-018 — Branchement de la VM sur l'arène et sur le banc

- **Date** : 2027-01-02
- **Auteurs** : Alexy (D)
- **Statut** : adoptée
- **Commits** : c2c7b98

## 1. Contexte

La VM (D-010, D-017) est sur `main`. Il reste à la brancher sur les deux prises préparées sans elle : le trait
`Machine` de l'arène (D-005), pour que `palestre match` joue de vrais `.pbc` (D-009), et le trait `Executor` du banc
(D-003), pour rejouer le corpus. `vm`, `arena` et `conformance` ont chacun leurs propres types d'action et de rappel : il
faut traduire de l'un à l'autre quelque part.

## 2. Options envisagées

**Où mettre l'adaptateur de l'arène**

1. Dans `arena` : l'arène dépendrait de la VM, et ses tests avec des agents Rust aussi.
2. Dans `palestre`, le binaire, qui dépend déjà des deux : `arena` et `vm` continuent de s'ignorer.
3. Supprimer les types de l'arène et utiliser ceux de la VM partout : plus d'adaptateur, mais l'arène est à réécrire
   juste avant le rendu.

**Où mettre l'adaptateur du banc**

1. Dans la bibliothèque `conformance` : elle dépendrait de la VM, alors qu'elle doit pouvoir éprouver n'importe quelle
   machine.
2. Dans un test de `conformance`, avec `vm` en dépendance de test seulement.

**Comment le jury relance la démonstration**

1. Des commandes à recopier depuis le README.
2. Un court script qui enchaîne les tests, le corpus et le match.

## 3. Ce que l'assistant IA a proposé

L'IA a proposé les options 2, 2 et 2, et écrit :

- `crates/palestre/src/vm_machine.rs` : `VmMachine` (l'arène demande un tour, on appelle `vm::run_turn`) et
  `VmEnvironment` (la VM pose une question, on la transmet à l'arène) ;
- `crates/conformance/tests/vm.rs` : la VM face aux 65 cas, à chaque `cargo test`, donc à chaque passage de la CI ;
- le gaz consommé et le nombre de fautes de chaque agent dans le bilan de `palestre match` : le sujet demande que la
  démonstration montre le décompte du gaz ;
- `demo.sh` (Linux, macOS, Git Bash) et `demo.ps1` (Windows) ;
- des tests : les agents `.pbc` prennent les mêmes décisions que les agents Rust sur 20 graines, une faute de la VM
  arrive dans le journal de l'arène, un `.pbc` invalide donne une erreur lisible. Le test « sans VM » de D-009, devenu
  faux, est retiré.

L'IA a aussi relevé que `Cargo.lock` n'avait pas été mis à jour lors de la fusion du serveur, ce qui faisait échouer les
commandes `--locked` de la CI ; il est complété ici. La dépendance `vm` de l'arène, prévue au départ et jamais utilisée,
est retirée.

## 4. Ce que nous avons décidé, et pourquoi

- **L'adaptateur de l'arène est dans `palestre`** : ce binaire utilise déjà l'arène et la VM, c'est donc à lui de les
  relier. Les deux restent indépendantes : une modification de la VM ne peut pas empêcher l'arène de compiler.
- **L'adaptateur du banc est dans un test** : pour la même raison, le banc reste utilisable avec une autre machine.
- **Un script pour le jury** : une seule commande à lancer, donc moins de risque d'erreur pendant la démonstration.
- Vérifié avant d'adopter : `demo.ps1` lancé sous Windows, 65 cas sur 65 passent, et le match donne le même résultat
  que sous Linux (vainqueur au tour 100, 7431 de gaz consommé).

## 5. Ce qui nous ferait changer d'avis

- Si la version 2 (H.2) ajoute une action : il faudra la reporter dans la liste de la VM, dans celle de l'arène et dans
  l'adaptateur. Si cela devient pénible, un type partagé serait préférable (signal déjà prévu par D-001 et D-005).
- Si l'adaptateur se met à contenir des règles du jeu au lieu de seulement traduire : ces règles devraient retourner
  dans l'arène.
