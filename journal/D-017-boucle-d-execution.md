# D-017 — La boucle d'exécution de la VM

- **Date** : 2026-12-30
- **Auteurs** : Riad (B)
- **Statut** : proposée
- **Commits** : —

## 1. Contexte

D-010 fixe ce que `vm` expose (`run_turn`, `Environment`, `TurnResult`). Il reste à décider comment la VM est
construite à l'intérieur. Contraintes :

- l'ordre des étapes de B.2 est observable : décoder, prélever le gaz, exécuter, avancer `pc` ;
- aucune allocation dans la boucle, aucune indexation qui peut paniquer (sujet §3) ;
- la pile, la pile d'appels et `pc` repartent de zéro à chaque tour (B.1) ;
- chaque ligne doit pouvoir être expliquée et modifiée à l'oral.

## 2. Options envisagées

**Exécuter une instruction**

1. Un `match` sur l'`enum Instruction` rendu par `pbc::decode` : une instruction par cas, et le compilateur signale un
   cas oublié. On décode à chaque pas.
2. Une table de 256 fonctions indexée par l'opcode : peut-être plus rapide, mais plus difficile à suivre, et un oubli
   n'est pas signalé par le compilateur.

**La pile**

1. Un tableau `[i64; 64]` et une longueur : taille fixe, visible dans le type.
2. Un `Vec` réservé à 64 places : plus court à écrire, mais il pourrait grandir, et c'est à nous de vérifier la borne.

**L'ordre d'écriture**

1. Toutes les instructions d'un coup.
2. Par étapes : la boucle, la pile et le gaz d'abord, puis les familles d'instructions, chacune avec ses tests.

## 3. Ce que l'assistant IA a proposé

L'IA a recommandé un `match`, un tableau de taille fixe et une écriture par étapes, avec quatre fichiers :
`environment.rs`, `stack.rs`, `gas.rs` et `turn.rs`. Elle a proposé que chaque étape de B.2 corresponde à une ligne de
la fonction `step`, et écrit cette première étape : la boucle, la pile, la table de gaz complète, et `HALT`, `CONST`,
`PUSHI16` et `DROP`.

Elle a signalé un point provisoire : tant que toutes les instructions ne sont pas écrites, les autres rendent
`BadOpcode`. C'est faux au sens de la spécification, et ce cas doit disparaître à la dernière étape.

## 4. Ce que nous avons décidé, et pourquoi

_Rédaction proposée par l'IA, à valider par Riad avant de passer en « adoptée »._

- **`match` sur `Instruction`** : on lit la table de B.3 presque ligne à ligne, et une instruction ajoutée par la
  version 2 (H.2) fait échouer la compilation tant qu'elle n'est pas traitée.
- **Tableau de taille fixe** : aucune allocation possible, et `get` / `get_mut` rendent `None` au lieu de paniquer. Une
  pile pleine est exactement le cas où `get_mut(len)` rend `None`.
- **`step` suit B.2 ligne par ligne** : l'ordre « gaz, puis exécution » se vérifie en lisant quatre lignes. Le test des
  65 `PUSHI16` reprend l'exemple de la spécification (`OutOfGas` et non `StackOverflow`).
- **L'état est recréé à chaque tour** : on ne peut pas oublier de vider la pile.
- **Par étapes** : chaque famille se relit et se teste avant de passer à la suivante.

## 5. Ce qui nous ferait changer d'avis

- Si les mesures (`criterion`) montrent que le décodage à chaque pas domine le temps d'un tour : on décoderait une fois
  à chaque octet du code (piste déjà notée dans D-010).
- Si `execute` devient trop long pour se lire d'un coup : on sortirait une fonction par famille (arithmétique, sauts,
  rappels).
- Si le banc de tests montre une divergence de gaz ou de faute : on reprendrait d'abord l'ordre des étapes de `step`.
