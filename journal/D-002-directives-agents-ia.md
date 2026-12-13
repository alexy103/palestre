# D-002 — Directives communes pour les agents IA

- **Date** : 2026-12-13
- **Auteurs** : Alexy (D)
- **Statut** : adoptée
- **Commits** : fca66ea

## 1. Contexte

Les quatre membres de l'équipe travaillent avec un assistant IA, chacun de son côté. Le sujet autorise l'IA mais
impose des règles strictes (§3 : pas d'`unsafe`, pas d'`async`, pas de `panic` ni d'`unwrap`, aucune allocation dans
la boucle de la VM, dépendances limitées) et exige que chacun puisse expliquer chaque ligne en soutenance. Sans
consignes communes, chaque assistant produit du code dans un style différent, et risque d'enfreindre ces règles ou
d'ignorer la spécification. Par ailleurs, la spécification n'était pas versionnée dans notre dépôt.

## 2. Options envisagées

1. **Aucun fichier de consignes** : chacun redonne les règles à son assistant à chaque conversation.
   Rien à maintenir, mais les règles sont répétées, oubliées ou formulées différemment par chacun.
2. **Un `AGENTS.md` à la racine et un `AGENTS.md` par crate.**
   Consignes au plus près du code ; mais les crates sont encore vides, les fichiers seraient écrits pour du code qui
   n'existe pas et deviendraient vite obsolètes, et tous les outils ne lisent pas les fichiers imbriqués.
3. **Un `AGENTS.md` court à la racine**, qui renvoie vers les documents qui font foi (spécification, sujet, corpus,
   journal), et **les règles propres à chaque crate dans le commentaire `//!` de son `lib.rs`**.
   Un seul fichier commun à maintenir ; les règles d'un crate sont lues par l'assistant dès qu'il ouvre le crate, et
   servent aussi aux humains (`cargo doc`).

## 3. Ce que l'assistant IA a proposé

L'idée de départ (option 2) venait de l'équipe. L'IA l'a critiquée et a proposé l'option 3, avec :

- un `AGENTS.md` d'une soixantaine de lignes : documents de référence, organisation des crates, interdits du §3,
  commandes à lancer avant un commit, format des messages de commit, règles du journal ;
- la consigne explicite de privilégier un code simple et explicable plutôt qu'élégant, à cause de la soutenance sans
  réseau ;
- la copie de `SPEC-PBC-v1.md` et de l'énoncé dans `docs/`, pour que les consignes puissent y renvoyer ;
- un `AGENTS.md` par crate seulement le jour où un crate devient assez complexe pour le justifier.

## 4. Ce que nous avons décidé, et pourquoi

Adopté : l'option 3, telle que proposée par l'IA.

- Un seul `AGENTS.md` à la racine, court, qui **renvoie** vers les documents qui font foi au lieu de les recopier :
  une seule source de vérité, pas de versions qui divergent.
- Les règles propres à un crate vivent dans le commentaire `//!` de son `lib.rs` : elles sont au plus près du code,
  l'assistant les lit forcément en travaillant dans le crate, et elles restent utiles sans IA (`cargo doc`).
- Pas d'`AGENTS.md` par crate pour l'instant : les crates sont vides, ces fichiers seraient écrits pour du code qui
  n'existe pas encore.
- La spécification et l'énoncé sont copiés dans `docs/`, pour que tout le monde (humains et assistants) travaille sur
  la même version, versionnée avec le code.
- La consigne « code simple et explicable » est gardée en priorité : la soutenance se fait sans réseau, et chacun doit
  pouvoir défendre chaque ligne.

Vérifié avant d'adopter : chaque interdit listé dans `AGENTS.md` correspond bien au §3 du sujet, et les règles des
crates ne font que reprendre des clauses de la spécification, sans imposer de choix de conception aux responsables.

## 5. Ce qui nous ferait changer d'avis

- Si un assistant ignore régulièrement les consignes : le fichier ne suffit pas, et il faut plutôt renforcer la CI
  (lints, tests) pour bloquer automatiquement ce qui enfreint les règles.
- Si les règles d'un crate dépassent ce qu'un commentaire `//!` peut raisonnablement porter (la VM, probablement) :
  on lui donnera son propre `AGENTS.md`.
- Si `docs/SPEC-PBC-v1.md` prend du retard sur une nouvelle version du sujet : il faudra la resynchroniser et
  noter la version suivie.
