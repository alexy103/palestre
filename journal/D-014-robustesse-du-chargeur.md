# D-014 — Éprouver la robustesse du chargeur et du décodeur

- **Date** : 2026-12-24
- **Auteurs** : Florian (A)
- **Statut** : proposée
- **Commits** : —

## 1. Contexte

L'invariant 5 du sujet exige qu'aucune suite d'octets, même aléatoire, tronquée ou construite pour nuire, ne fasse
paniquer la machine. A.2 ajoute : ni allocation non bornée, ni lecture hors limites au chargement. Le sujet précise
que cet invariant « se teste par *fuzzing*, pas par relecture », et le barème cite la robustesse « démontrée par
fuzzing » pour le palier 16–20.

Les tests unitaires de `pbc` (D-010) couvrent chaque règle de A.1 une par une, chaque préfixe d'un fichier valide et
les 256 opcodes. Ils ne couvrent que les entrées auxquelles on a pensé. Il faut une démarche qui en essaie beaucoup
d'autres, que personne n'a écrites.

Les deux fonctions exposées à des octets hostiles sont `pbc::load` (octets d'un `SUBMIT`, d'un fichier) et
`pbc::decode` (n'importe quel `pc`, y compris au milieu d'un opérande, A.3).

## 2. Options envisagées

1. **`proptest`** (tests de propriétés) : on décrit une propriété (« `load` ne panique jamais et, s'il accepte, le
   programme est cohérent ») et la bibliothèque l'essaie sur des centaines d'entrées générées au hasard ; si l'une
   échoue, elle la réduit au plus petit contre-exemple. Tourne dans `cargo test`, en Rust stable, donc dans la CI sur
   Linux, Windows et macOS.
2. **`cargo-fuzz`** (libFuzzer) : un fuzzer guidé par la couverture, qui fait muter les entrées pour atteindre de
   nouvelles branches du code. Plus efficace pour trouver un cas que personne n'imagine, mais demande Rust *nightly*,
   tourne mal sous Windows (il faut WSL ici), et ne fait pas partie de `cargo test` : il se lance à la main, pendant
   un temps choisi.
3. **Les deux** : `proptest` en continu dans la CI, `cargo-fuzz` en complément lancé à la main.

Les deux bibliothèques sont dans la liste autorisée du §3.

## 3. Ce que l'assistant IA a proposé

L'IA a vérifié l'environnement de Florian : Rust stable seul, pas de *nightly*, pas de `cargo-fuzz`, une WSL Debian
disponible. Elle a recommandé de commencer par `proptest`, parce qu'il tourne dans `cargo test` et dans la CI sur les
trois systèmes sans rien installer, et de garder `cargo-fuzz` pour plus tard, sous WSL.

Elle a proposé cinq propriétés :

- `load` ne panique sur aucune suite d'octets, et quand il accepte, `code_len()` vaut la taille réelle du code et
  reste dans `1..=65535` ;
- tout fichier valide **construit** à partir de constantes et d'un code quelconques se recharge à l'identique
  (mêmes constantes, même code) ;
- un fichier valide auquel on retire ou ajoute des octets est toujours refusé (A.1 : taille exacte) ;
- un en-tête qui annonce n'importe quels `const_count` et `code_len`, suivi de peu d'octets, est refusé sans
  panique — ce qui éprouve la vérification de taille faite avant toute réservation (A.2) ;
- `decode` ne panique pour aucun code et aucun `pc` ; il rend `PcOutOfRange` exactement quand `pc >= code_len`, et
  une instruction décodée ne dépasse jamais la fin du code.

Elle a signalé une limite : `proptest` génère des entrées au hasard, sans regarder quelles branches du code elles
atteignent. Une entrée purement aléatoire commence rarement par `PBC1`, c'est pourquoi trois des cinq propriétés
partent d'un en-tête valide ou d'un fichier valide plutôt que d'octets bruts.

## 4. Ce que nous avons décidé, et pourquoi

_Proposition, à valider par l'équipe._ Option 1 maintenant : `proptest`, en dépendance de test de `pbc` seulement.

- Il prouve l'invariant 5 à chaque `cargo test` et à chaque passage de la CI, sur les trois systèmes : une
  régression est vue tout de suite, pas le jour où quelqu'un pense à lancer le fuzzer.
- Rien à installer pour les autres membres de l'équipe, ni *nightly*, ni WSL.
- Les propriétés se lisent comme la spécification (« taille exacte », « aucune panique »), ce qui les rend faciles à
  expliquer en soutenance.

`cargo-fuzz` reste l'étape suivante possible (option 3), lancé sous WSL, sur les mêmes deux fonctions.

## 5. Ce qui nous ferait changer d'avis

- Si un bug de robustesse est trouvé ailleurs que par ces tests (à J4, par un autre groupe, par un cas caché) : c'est
  le signe que le hasard non guidé ne suffit pas, et on ajoute `cargo-fuzz` (option 3).
- Si les tests de propriétés ralentissent trop `cargo test` : on réduit le nombre de cas par défaut et on garde un
  nombre élevé pour un lancement manuel (`PROPTEST_CASES`).
- Si `proptest` trouve un contre-exemple : il est gardé comme test unitaire ordinaire dans `load.rs` ou `decode.rs`,
  pour qu'il ne puisse plus revenir.
