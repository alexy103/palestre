# D-003 — Banc de conformité sur le corpus

- **Date** : 2026-12-13
- **Auteurs** : Alexy (D)
- **Statut** : adoptée
- **Commits** : 0bbba27, 1f3a686 (simplification)

## 1. Contexte

Le sujet fournit un corpus de 65 cas (`corpus/`, format décrit dans `corpus/FORMAT.md`) : un programme `.pbc`, les
entrées de chaque exécution (`case.toml`) et le résultat attendu (`expected.json`, rappels compris). Des cas cachés
s'y ajoutent le jour de la soutenance. Il faut un outil qui rejoue ces cas et dit précisément où une machine diverge.

Deux contraintes :

- `case.toml` est du TOML, et aucune bibliothèque TOML ne figure dans les dépendances autorisées (§3) ;
- la VM (B) et le serveur (C) n'existent pas encore : le banc doit pouvoir avancer sans attendre leur code.

## 2. Options envisagées

**Lecture de `case.toml`**

1. Demander l'autorisation d'utiliser la bibliothèque `toml` : robuste, mais suspendu à une validation et contraire à
   l'esprit « _from scratch_ » du sujet.
2. Écrire un petit lecteur à la main, limité au sous-ensemble utilisé par le corpus : peu de code, aucune dépendance,
   mais à étendre si un cas caché utilise une syntaxe nouvelle.

**Contre quoi rejouer**

1. Directement contre la VM : simple et rapide, mais bloqué tant que la VM n'existe pas.
2. Contre un serveur `palestre exec`, via l'annexe K : éprouve aussi le réseau et permet de tester les serveurs des
   autres groupes (J4), mais bloqué tant que le serveur n'existe pas.
3. Un banc indépendant qui définit sa propre interface d'exécuteur ; la VM et le serveur s'y brancheront chacun par
   un adaptateur, quand ils existeront.

## 3. Ce que l'assistant IA a proposé

L'IA a présenté les options ci-dessus et recommandé de commencer par la lecture et la comparaison, qui ne dépendent
de personne. Une fois les choix faits, elle a écrit :

- un crate séparé `conformance`, sans dépendance vers les autres crates du projet ;
- un lecteur TOML minimal (`toml.rs`) : paires `clé = valeur` sur une ligne, `[[nom]]`, chaînes, entiers, booléens,
  tableaux et tables en ligne ; tout le reste est **refusé** par une erreur avec numéro de ligne, jamais ignoré ;
- la lecture de `expected.json` avec `serde_json` (bibliothèque autorisée) ;
- une interface `Executor` (`load` + `exec`) et un trait `Environment` pour les rappels ; un environnement scripté
  vérifie chaque rappel contre le transcript attendu et répond ce que prévoit `case.toml` ;
- une comparaison dans l'ordre de `FORMAT.md` (rappels, `gas_used`, `fault`, `act`, `trace`, `mem`) qui s'arrête à la
  première divergence et la décrit (`Divergence`) ;
- des tests du banc lui-même avec un faux exécuteur (« oracle ») qui rejoue les réponses attendues : les 65 cas
  passent, et des altérations volontaires (gaz +1, cellule mémoire changée, rappel manquant ou faux, refus de
  chargement absent) sont toutes détectées.

L'IA a aussi signalé que, sous l'annexe K, un refus de chargement (`ERROR bad_program`) ne donne pas le nom de la
faute : l'interface accepte donc un refus sans faute connue.

## 4. Ce que nous avons décidé, et pourquoi

- **Lecteur TOML écrit à la main** : le corpus n'utilise qu'un tout petit sous-ensemble de TOML, et un lecteur maison
  évite une dépendance hors liste. Le fait qu'il refuse explicitement toute syntaxe inconnue garantit qu'un cas caché
  différent fera échouer le chargement de façon visible, au lieu d'être mal lu en silence.
- **Banc indépendant (option 3)** : le reste de l'équipe n'a pas encore commencé ses crates ; un banc qui ne dépend
  de personne permet d'avancer à mon rythme. Quand la VM et le serveur existeront, il suffira d'écrire un adaptateur
  pour chacun, sans toucher au banc.
- **Fautes et actions en chaînes de caractères** dans le banc : ce sont les chaînes normatives de B.5 et E.4 ; le banc
  ne dépend ainsi pas des types de la VM.
- Vérifié avant d'adopter : les 65 cas se chargent, l'oracle les passe tous, et chaque altération testée produit la
  divergence attendue.

**Révision du 2026-12-19.** Le code du banc a été réécrit dans un style plus simple adopté entre-temps
(`AGENTS.md`) : boucles `for` et `match` explicites au lieu de chaînes d'itérateurs et de `map_err`, lecture de
`expected.json` par une structure simple aux champs facultatifs au lieu d'une énumération étiquetée de `serde`. Le comportement est inchangé : les mêmes tests passent.

## 5. Ce qui nous ferait changer d'avis

- Si les cas cachés utilisent une syntaxe TOML que le lecteur refuse et que l'étendre devient coûteux : on
  demanderait l'autorisation d'utiliser la bibliothèque `toml`.
- Si l'adaptateur de la VM ou du serveur se révèle difficile à écrire avec cette interface (par exemple si la VM
  rend la main à chaque rappel au lieu d'appeler l'environnement) : on réviserait l'interface `Executor`.
- Si la comparaison champ par champ masque des erreurs utiles : on afficherait toutes les divergences d'une
  exécution au lieu de la première seulement.
