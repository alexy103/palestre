# D-013 — Les rappels au client (`remote_env`)

- **Date** : 2026-12-20
- **Auteurs** : Gobigan (C)
- **Statut** : adoptée
- **Commits** : 0c8cada

## 1. Contexte

Le serveur n'a pas de monde (K.1) : quand la VM exécute `SENSE`, `ACT` ou `RAND`, il pose la question au client par un
aller-retour (`SENSE` → `SENSED`, `ACT` → `ACTED`, `RAND` → `DREW`) et attend sa réponse avant de continuer (K.6).
Pendant ce temps, la connexion est dans l'état `Executing` : seule la réplique exacte du rappel en cours est admise,
toute autre trame est un `unexpected_message` suivi de la fermeture (K.4).

L'interface de la VM est celle de D-010 (proposée par Alexy, non complétée par Riad et Florian) : un trait
`Environment` que la VM appelle pendant l'exécution. Ce trait ne permet pas de signaler une erreur : `sense` ne
peut échouer que par `BadSensor`, `act` et `rand` ne peuvent pas échouer. Il est de plus défini dans `arena`, dont
`exec` ne doit pas dépendre (D-001).

K.6 dit qu'un `RESULT` n'est émis que si tous les rappels ont abouti : sinon la connexion est fermée.

## 2. Options envisagées

**Échec d'un rappel (client muet, trame invalide, mauvaise réplique)**

1. **État d'échec** : l'objet note la cause, répond des valeurs neutres sans toucher au réseau jusqu'à la fin du tour
   (borné par le gaz, invariant 2), puis le serveur jette le résultat et ferme. Le code des autres crates ne change pas ;
   la VM finit son tour pour rien.
2. **Changer le trait** pour que chaque rappel rende une erreur et que la VM s'arrête aussitôt : plus propre, mais
   Alexy et Riad doivent modifier leur code, alors que D-010 n'est pas tranché.

**Lien avec la VM**

1. Implémenter tout de suite le trait `Environment` : impossible, il est dans `arena`.
2. Un objet `RemoteEnv` avec ses propres méthodes (`ask_sense`, `ask_act`, `ask_rand`) qui porte tout le protocole ;
   un adaptateur de quelques lignes fera le lien quand le trait sera dans `vm`.

**Réaction selon la cause** : voir le tableau en section 4 (la spécification donne K.4 et K.8 mais pas le détail de
chaque cas).

## 3. Ce que l'assistant IA a proposé

L'IA a recommandé la première option pour l'échec et la deuxième pour le lien avec la VM, avec :

- `RemoteEnv<S: Read + Write>`, générique sur le flux : les tests se font en mémoire, sans réseau ;
- une fonction commune `ask` (écrire la question, lire une trame, vérifier son genre, lire son JSON) utilisée par les
  trois rappels ;
- un type `Failure` : `Lost` (coupure ou panne réseau), `Protocol(ProtocolError)` (refus à signaler au client),
  `Internal(String)` (ne peut pas arriver : message impossible à écrire) ;
- après le premier échec, les réponses neutres sont `0` pour `SENSE` et `RAND`, `false` pour `ACT`, et plus aucune
  trame n'est écrite ni lue ; la première cause est conservée ;
- l'action tentée est notée par l'objet lui-même, avec son issue, une fois la réponse reçue (D-010 : « l'environnement
  l'a vue passer ») ;
- `finish` rend soit l'action tentée, soit la cause de l'échec.

## 4. Ce que nous avons décidé, et pourquoi

Les recommandations de l'IA sont adoptées.

| Cause | Réaction | Clause |
|---|---|---|
| connexion coupée, trame tronquée, erreur réseau | fermer **sans** `ERROR` | K.8 |
| trame d'un autre genre que la réplique attendue | `ERROR unexpected_message`, puis fermer | K.4 |
| type inconnu, `len` trop grand | `ERROR bad_frame`, puis fermer | K.2, K.8 |
| JSON invalide, champ manquant, `SENSED` incohérent | `ERROR bad_frame`, puis fermer | K.3, K.8 |

Dans tous les cas, aucun `RESULT`.

- **État d'échec** : aucune modification du code des autres crates ; le coût est que la VM termine son tour (au plus
  65535 unités de gaz) avant que le serveur ne ferme. Si Riad préfère le changement de trait, `RemoteEnv` s'adapte sans
  toucher au protocole.
- **Genre vérifié avant le JSON** : K.3 dit qu'une réplique de mauvais genre « se détecte à l'octet de type, avant
  même d'inspecter son JSON ». Ce choix fixe aussi que la trame d'un mauvais genre donne `unexpected_message` même si
  son JSON est invalide.
- **`RemoteEnv` sépare le protocole du lien avec la VM** : `exec` n'a pas le droit de dépendre d'`arena`, et la VM
  n'existe pas encore. Les réponses sont exprimées avec `SenseAnswer` (D-011).
- **Valeurs neutres** (`0`, `false`) : sans importance pour le résultat, qui est jeté. Seule compte leur absence
  d'effet sur le réseau.

Vérifié avant d'adopter : la spécification ne prévoit aucun code d'erreur pour un client qui se tait (K.8) ; la
fermeture silencieuse est donc la seule réaction conforme.

## 5. Ce qui nous ferait changer d'avis

- Si Riad préfère que les rappels puissent échouer (option 2) : la VM s'arrêterait aussitôt, et l'état d'échec
  disparaîtrait d'`RemoteEnv`.
- Si un client lent ou muet bloquait trop longtemps un serveur séquentiel : on ajouterait un délai de lecture, ce qui
  est une décision propre (le serveur concurrent du sujet §6 le résoudrait aussi).
- Si, à J4, un client d'un autre groupe attend un `ERROR` là où on ferme sans rien dire : on réexaminerait le tableau
  de la section 4.
