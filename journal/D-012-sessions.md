# D-012 — Les sessions d'une connexion (K.4, K.7)

- **Date** : 2026-12-20
- **Auteurs** : Gobigan (C)
- **Statut** : adoptée
- **Commits** : 334c5ee

## 1. Contexte

Un `SUBMIT` charge un programme et rend un `SESSION` ; les `EXEC` suivants désignent ce programme par son
identifiant (K.3, K.4). Chaque connexion a donc une table de programmes chargés, bornée par `sessions_max`, annoncé
dans `READY` (K.7). La spécification fixe peu de choses : l'identifiant est une chaîne opaque que le serveur choisit
(K.4), une session vit au moins jusqu'à la fermeture de la connexion, il n'y a pas de libération explicite (K.9), et
`too_many_sessions` / `no_such_session` ne ferment pas la connexion (K.8).

Le chargeur des `.pbc` n'existe pas encore : D-010 (Alexy) décrit ce que la VM doit fournir, et Riad et Florian ne
l'ont pas encore complété. La table des sessions ne doit pas attendre ce chargeur.

## 2. Options envisagées

**Identifiant**

1. Un compteur décimal propre à la connexion (`"1"`, `"2"`…).
2. L'empreinte SHA-256 du programme : conforme (K.4), mais deux `SUBMIT` identiques donnent le même identifiant, ce
   qui complique la limite de sessions.
3. Un jeton aléatoire : demande un générateur de hasard, alors que K.5 interdit tout aléa côté serveur.

**Structure de la table**

1. Un `Vec` parcouru en ordre, au plus 16 entrées.
2. Un `HashMap` : sans intérêt pour 16 éléments, et un thème de plus à expliquer.

**Type du programme chargé**

1. La table dépend du type de la VM : impossible à écrire avant la VM.
2. La table est générique, `Sessions<P>`, et ne regarde jamais l'intérieur de `P`.

**Même programme envoyé deux fois**

1. Deux sessions distinctes, sans déduplication.
2. Une seule session par empreinte.

**Table pleine et programme invalide dans le même `SUBMIT`**

1. Vérifier la limite avant de charger les octets.
2. Charger d'abord, vérifier la limite ensuite.

## 3. Ce que l'assistant IA a proposé

L'IA a recommandé la première option de chaque question, sauf pour la structure du programme où elle a recommandé la
table générique :

- un compteur par connexion, chaque connexion repartant de `"1"` : rien n'est partagé entre connexions ;
- un `Vec` de 16 entrées maximum (`SESSIONS_MAX`), parcouru en ordre ;
- `Sessions<P>` avec trois opérations : `check_room`, `add` (qui vérifie aussi la place et rend l'identifiant) et
  `get` (qui rend `no_such_session` si l'identifiant est inconnu) ;
- une construction `SessionId::from_counter`, qui ne peut pas échouer puisqu'un nombre en décimal respecte toujours
  K.4 ;
- l'empreinte rendue dans `SESSION` calculée avec la bibliothèque `sha2` (autorisée par le sujet) et écrite en
  hexadécimal minuscule sur 64 caractères (§0) ; la conversion en hexadécimal est écrite à la main, sans dépendance
  de plus ;
- le gestionnaire de `SUBMIT` appellera `check_room` avant de charger les octets, puis `add` une fois le programme
  chargé.

## 4. Ce que nous avons décidé, et pourquoi

Les recommandations de l'IA sont adoptées.

- **Compteur** : il suit K.4 (une chaîne opaque que le client renvoie telle quelle), ne demande aucun hasard (K.5), et
  l'identifiant d'un programme ne dépend que de l'ordre des `SUBMIT` de la connexion.
- **`Vec`** : avec 16 entrées, le parcours en ordre est le plus simple à lire et à expliquer.
- **`Sessions<P>` générique** : la table se teste avec n'importe quel type ; elle recevra le programme chargé de la VM
  quand D-010 sera complété, sans changer.
- **Pas de déduplication** : chaque `SUBMIT` consomme une place, la limite de K.7 reste donc exactement « 16
  `SUBMIT` acceptés ». Les deux comportements sont conformes à K.4.
- **Limite avant chargement** (interprétation) : K.8 ne dit pas laquelle de `too_many_sessions` et `bad_program` gagne
  quand les deux s'appliquent. On refuse avant de charger, pour ne pas travailler sur des octets qu'on refusera de
  toute façon.
- **Empreinte** : `sha2` figure dans la liste du sujet (§3). Vérifié avant d'adopter : les empreintes de la chaîne vide
  et de `"abc"` correspondent aux valeurs connues de SHA-256.

## 5. Ce qui nous ferait changer d'avis

- Si un client ou un serveur d'un autre groupe suppose un identifiant d'une autre forme (par exemple l'empreinte) :
  K.4 l'interdit, mais on le verrait à J4 et on adapterait `SessionId::from_counter`.
- Si une version 2 de la spécification ajoute une libération de session : la table devrait supprimer des entrées, et le
  compteur resterait nécessaire pour ne pas réutiliser un identifiant.
- Si l'ordre « limite puis chargement » diffère de celui des autres groupes à J4 : on l'inverse dans le seul
  gestionnaire de `SUBMIT`.
- Si la table dépasse quelques dizaines d'entrées (`sessions_max` relevé) : on passerait à un `HashMap`.
