# D-011 — Les messages JSON du protocole (K.3, K.4, K.8)

- **Date** : 2026-12-20
- **Auteurs** : Gobigan (C)
- **Statut** : adoptée
- **Commits** : ecde2d8

## 1. Contexte

Au-dessus de la trame (D-008), `message/` transforme le payload JSON d'une trame en message typé, ou en erreur du
protocole, et fabrique le JSON des réponses. La spécification fixe les champs de chaque message (K.3), le format de
l'identifiant de session (K.4) et les huit codes d'erreur (K.8). Elle laisse des cas ouverts : champ JSON en trop,
`SENSED` portant une faute autre que `BadSensor`, ordre des vérifications d'un `EXEC`.

## 2. Options envisagées

**Lire un message du client**

1. Un `enum` serde qui regroupe tous les messages : il faudrait un champ d'étiquette que la spécification ne prévoit
   pas (le type est dans l'octet de la trame).
2. Une structure par message (`Open`, `Exec`, `Sensed`, `Acted`, `Drew`) et une fonction commune `parse::<T>`.

**Vérifier session, mémoire, budget**

1. Laisser `serde` tout vérifier (budget en `u16`, mémoire en tableau de 256) : un budget de 70000 ou une mémoire de
   255 valeurs donneraient `bad_frame` au lieu de `bad_budget` et `bad_memory` (K.8).
2. Lire les valeurs brutes, puis les convertir dans `validate.rs`, qui rend le bon code d'erreur.

**`SENSED` avec une faute**

1. Accepter toute faute de B.5 sauf `BadHeader` (K.3) et la faire lever par la machine.
2. N'accepter que `BadSensor`, la seule que cite K.3 et la seule que permet le trait `Environment` de l'arène
   (`Result<i64, BadSensor>`, D-005).

**Champ JSON inconnu**

1. L'ignorer : un client d'un autre groupe peut ajouter un champ.
2. Le refuser (`deny_unknown_fields`) : plus strict, mais rien dans K ne le demande.

## 3. Ce que l'assistant IA a proposé

L'IA a recommandé la deuxième option pour les deux premiers choix, l'option 2 pour `SENSED`, l'option 1 pour les
champs inconnus, et ces fichiers :

```text
crates/exec/src/
├── error.rs              ErrorCode (8 codes de K.8, closes_connection) et ProtocolError
└── message/
    ├── mod.rs            parse::<T> et encode : les deux fonctions communes
    ├── version.rs        PROTO, SPEC, SPEC_VERSION : le seul endroit où figure « 1.9.0 » (H.2)
    ├── session_id.rs     SessionId : 1 à 64 octets dans [A-Za-z0-9_-] (K.4)
    ├── request.rs        Open, Exec, Sensed, Acted, Drew (lus tels quels)
    ├── response.rs       Ready, Session, Sense, Act, Rand, ExecResult, ErrorBody
    └── validate.rs       proto, memory, budget, sense_answer
```

- `parse` rend `bad_frame` pour du JSON invalide, un champ manquant ou d'un mauvais type ;
- `proto`, `memory`, `budget` sont des fonctions séparées, que le gestionnaire d'`EXEC` appellera dans l'ordre choisi
  (session inconnue, puis mémoire, puis budget) : K.8 ne fixe aucun ordre ;
- `sessions_max` est un paramètre de `Ready::new`, pas une constante du module : la table des sessions le possède ;
- `ExecResult` déclare ses champs dans l'ordre de K.3 (`mem`, `gas_used`, `fault`, `act`, `trace`), et le JSON est
  compact : l'ordre des champs suit celui de la déclaration, ce qui garde le `RESULT` identique octet pour octet ;
- `mem` de `ExecResult` est un `Vec<i64>`, car `serde` n'écrit pas les tableaux de plus de 32 éléments ;
- les modules `error` et `message` sont publics pour l'instant : tant que la couche de connexion ne les utilise pas,
  le compilateur signalerait du code mort (et la CI refuse les avertissements). On les restreindra ensuite.

## 4. Ce que nous avons décidé, et pourquoi

Recommandations de l'IA adoptées, avec les interprétations suivantes de la spécification (elle ne les tranche pas) :

- **Champ inconnu ignoré** ; les contraintes documentées restent strictes : `value` et `fault` ensemble, ou aucun
  des deux, donnent `bad_frame` (K.3).
- **`SENSED` : seule `BadSensor` est acceptée.** Toute autre faute, `BadHeader` comprise, donne `bad_frame`.
- **Ordre des vérifications d'un `EXEC`** : format de la session (`bad_frame`), session inconnue
  (`no_such_session`), mémoire (`bad_memory`), budget (`bad_budget`).

Raisons : le type du message est déjà dans la trame, donc une structure par message est la seule lecture qui colle à
la spécification ; la conversion après lecture donne à chaque cas le code de K.8 ; `SessionId` rend une session mal
formée impossible à représenter après sa construction ; chaque règle est dans une petite fonction testée seule.

Vérifié avant d'adopter : les huit codes et les champs de K.3 recopiés de la spécification ; `serde` n'écrit pas les
tableaux de plus de 32 éléments, d'où `Vec<i64>` pour la mémoire du résultat.

## 5. Ce qui nous ferait changer d'avis

- Si l'enseignant ou un client tiers envoie dans `SENSED` une faute autre que `BadSensor` : on l'accepterait, ce qui
  demande d'étendre le trait `Environment` pour porter une faute.
- Si un client refusé pour un champ inconnu devenait un cas de test caché : on passerait à `deny_unknown_fields`.
- Si l'ordre des vérifications de l'`EXEC` diffère de celui des autres groupes à J4 : on le réaligne dans le seul
  gestionnaire qui l'applique.
- Quand `pbc` existera : `SPEC_VERSION` y sera déplacée, et `version.rs` la lira.
