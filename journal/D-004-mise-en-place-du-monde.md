# D-004 — Mise en place du monde de l'arène

- **Date** : 2026-12-13
- **Auteurs** : Alexy (D)
- **Statut** : adoptée
- **Commits** : e516217

## 1. Contexte

L'annexe E décrit le déroulement d'un tour (E.2), les capteurs (E.3), les actions (E.4) et la fin de partie (E.5),
mais **pas la mise en place du monde** : il n'y a pas de section E.1. La spécification ne fixe ni la taille de la
grille, ni les murs, ni les ressources, ni la position de départ des agents, ni leur **énergie initiale**, ni la
façon dont l'arène répond à `RAND`. Elle fixe en revanche `turns_max = 500`, `eat_rate = 10`, un budget usuel de
`1000` et un `TAKE` plafonné à `5`. Ces choix sont libres, mais un match doit rester déterministe (invariant 1).

## 2. Options envisagées

**Description du monde**

1. Monde généré aléatoirement à partir d'une graine : variété des parties, mais carte difficile à relire et à
   discuter, et équité entre agents non garantie.
2. Carte texte écrite à la main (`.` vide, `#` mur, `1`–`9` ressource, `A`/`B` départs) : lisible, rejouable,
   modifiable sans recompiler ; il faut en écrire une.

**Hasard de `RAND`**

1. Bibliothèque `rand` (autorisée) : rien à écrire, mais l'algorithme exact dépend de la version de la bibliothèque,
   ce qui fragilise le rejeu d'un match à l'identique dans le temps.
2. Générateur écrit à la main (SplitMix64), à graine explicite : une dizaine de lignes, suite fixée une fois pour
   toutes et vérifiable par une valeur de référence.

## 3. Ce que l'assistant IA a proposé

L'IA a relevé les manques de la spécification et proposé les valeurs suivantes, présentées en tableau avec une
justification chacune :

- grille de 10 × 10 décrite par une carte texte ; carte par défaut symétrique par rotation d'un demi-tour, départs
  en coins opposés, pour qu'aucun agent ne soit avantagé ;
- énergie initiale de `100` : sans manger, un agent survit une centaine de tours, et doit donc utiliser `EAT` pour
  tenir les 500 tours d'une partie ;
- identifiants d'agents `0` et `1` (`A` et `B` sur la carte) ;
- réponses à `RAND` tirées d'un SplitMix64 à graine explicite ;
- toutes les constantes de partie regroupées dans une seule structure `Rules`, pour que la version 2 de la
  spécification (H.2) ne demande qu'une modification localisée ;
- côté de grille borné à 64 cases, pour qu'une carte ne puisse pas demander une allocation démesurée.

## 4. Ce que nous avons décidé, et pourquoi

Adopté tel que proposé.

- **Carte texte** : on peut la lire, la dessiner et la discuter ; une partie se rejoue à l'identique avec la même
  carte. Un test vérifie que la carte par défaut est bien symétrique.
- **Énergie initiale de 100** : elle rend `EAT` nécessaire sur une partie complète, ce qui donne du sens à
  l'arbitrage « score contre survie » décrit en E.4.
- **SplitMix64 écrit à la main** plutôt que `rand` : la suite tirée ne dépend d'aucune version de bibliothèque ;
  un test fige la première valeur publiée pour la graine `0`.
- **`Rules`** concentre `turns_max`, `eat_rate`, `gas_budget`, `take_max` et `initial_energy`.

## 5. Ce qui nous ferait changer d'avis

- Si la soutenance ou la séance d'interopérabilité impose une carte ou une énergie initiale communes : on les
  adopterait, `Rules` et le format de carte le permettent sans toucher au reste.
- Si les parties se terminent presque toujours par la mort des agents avant `turns_max`, ou ne les menacent
  jamais : on ajusterait l'énergie initiale.
- Si l'on veut des tournois sur de nombreuses cartes : on ajouterait une génération de carte à partir d'une graine,
  à côté des cartes écrites à la main.
