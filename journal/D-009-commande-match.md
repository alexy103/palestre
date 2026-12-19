# D-009 — Commande `palestre match`

- **Date** : 2026-12-19
- **Auteurs** : Alexy (D)
- **Statut** : adoptée
- **Commits** : 88ff50c

## 1. Contexte

Le niveau minimal (§2, point 4) demande une commande claire pour que le jury rejoue le match de démonstration entre
deux agents `.pbc`. L'arène (D-005) et les agents (D-006) existent, mais pas encore la VM qui exécute un `.pbc`.

## 2. Options envisagées

1. **Attendre la VM** pour écrire la commande : rien à reprendre ensuite, mais aucune avancée d'ici là.
2. **Écrire toute la commande maintenant**, sauf la création des machines à partir des `.pbc`, isolée dans une seule
   fonction (`machine_from_pbc`) qui annonce clairement que la VM manque. Le jour où la VM existe, seule cette
   fonction change.
3. **Faire jouer en attendant les agents Rust de l'arène** quand on donne certains noms (`idler`, `harvester`) :
   démontrable tout de suite, mais la commande accepterait alors autre chose que des `.pbc`, ce qui brouille ce
   qu'elle démontre.

## 3. Ce que l'assistant IA a proposé

L'IA a proposé l'option 2, avec :

- la logique dans `crates/palestre/src/play_match.rs`, et dans `main.rs` seulement la lecture des options, pour
  limiter les conflits avec la sous-commande `exec` du serveur ;
- les options `--map` (carte par défaut de l'arène), `--seed` (défaut `7`, la graine de la démonstration de
  l'arène) et `--every` (grille affichée tous les 25 tours par défaut, `0` pour le début et la fin seulement) ;
- des messages d'erreur lisibles pour un fichier absent ou une carte invalide, testés ;
- l'affichage du déroulement testé avec les agents Rust, en attendant la VM.

## 4. Ce que nous avons décidé, et pourquoi

Adopté : l'option 2, telle que proposée.

- La commande sert à prouver que des agents **en bytecode** s'affrontent : jouer avec les agents Rust (option 3)
  ferait croire qu'elle marche alors qu'elle ne démontre pas ce que demande le sujet. Tant que la VM manque, un
  message clair vaut mieux qu'une démonstration trompeuse.
- Tout le reste est prêt et testé ; le branchement de la VM ne touchera qu'à `machine_from_pbc`.
- Valeurs par défaut : graine `7` (celle de la démonstration de l'arène, pour retrouver le même match) et grille
  affichée tous les 25 tours.

## 5. Ce qui nous ferait changer d'avis

- Si la VM ne peut pas exécuter un tour sans rendre la main à chaque rappel, l'adaptateur dans
  `machine_from_pbc` sera plus gros, et méritera son propre module.
