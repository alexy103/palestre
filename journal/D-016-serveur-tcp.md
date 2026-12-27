# D-016 — Le serveur TCP

- **Date** : 2026-12-27
- **Auteurs** : Gobigan (C)
- **Statut** : adoptée
- **Commits** : d60e9e9

## 1. Contexte

La connexion (D-015) sait converser sur un flux `Read + Write`. Il reste à l'alimenter par TCP :
`palestre exec --listen <adresse>` (sujet §2, K.0). Le sujet accepte un serveur **séquentiel** : une connexion après
l'autre sur un seul thread, un second client attend (§2) ; servir plusieurs connexions est un bonus (§6).

La VM (`vm::run_turn`, D-010) n'est toujours pas écrite : le serveur n'a aucune vraie machine à exécuter.

## 2. Options envisagées

**La boucle d'accueil**

1. La boucle appelle elle-même `TcpListener::accept` : elle ne finit jamais, un test ne peut pas l'arrêter.
2. La boucle reçoit un itérateur de connexions : `listener.incoming()` en vrai, `incoming().take(n)` dans un test.

**Délai de lecture**

1. Aucun délai : un client muet bloque le serveur.
2. Un délai : le serveur se libère, mais un client lent et légitime peut être coupé.

**La commande `palestre exec`, sans VM**

1. La brancher avec une fausse machine : elle démarre, mais renvoie de faux `RESULT` à de vrais clients.
2. Ne la brancher qu'avec la vraie VM ; d'ici là, tester la fonction du serveur sur un vrai port TCP avec la fausse
   machine.

## 3. Ce que l'assistant IA a proposé

L'IA a recommandé les options 2, 1 et 2, avec :

- `server.rs` : `bind(adresse)`, qui rend une `ServerError` typée (adresse invalide, port pris), et
  `serve_connections(connexions, runner)`, qui sert chaque connexion jusqu'à sa fermeture avant la suivante ;
- une erreur d'`accept` est écrite sur la sortie d'erreur et n'arrête pas le serveur ;
- `TCP_NODELAY` sur chaque connexion : les rappels sont des allers-retours de petits messages (jusqu'à 200 `RAND` par
  exécution, K.7), que l'algorithme de Nagle retarderait ;
- aucun état partagé entre connexions : chaque `Connection` a ses sessions ;
- des tests sur un vrai port TCP (`127.0.0.1:0`) : conversation complète, client coupé en plein `EXEC`, octets
  absurdes, deux clients l'un après l'autre.

## 4. Ce que nous avons décidé, et pourquoi

Les recommandations de l'IA sont adoptées.

- **Itérateur de connexions** : la même boucle sert en vrai et en test, sans code réservé aux tests.
- **Aucun délai de lecture** : le sujet accepte qu'un second client attende (§2), et la spécification ne nomme aucune
  erreur pour un client muet (K.8). Un délai couperait un client lent et légitime.
- **La commande attend la vraie VM** : un serveur qui répond des résultats inventés tromperait un client et les autres
  groupes. `palestre exec` continue d'annoncer qu'elle n'est pas implémentée.
- **Séquentiel** : conforme (§2) et sans aucune question de synchronisation. La concurrence reste un bonus possible,
  sans changer `Connection`.

## 5. Ce qui nous ferait changer d'avis

- Quand `vm::run_turn` existera : on écrit l'adaptateur de `Runner` et on branche `palestre exec`.
- Si un client muet bloque le serveur pendant J4 : délai de lecture, ou serveur concurrent (un thread par connexion,
  §6), qui réclamera son propre ADR.
- Fermeture avec des octets non lus (seulement après un type inconnu ou un `len` trop grand, où le payload n'est pas
  lu). Mesuré sur Linux : le client reçoit bien l'`ERROR`, puis la connexion est **réinitialisée** au lieu d'être
  fermée proprement. Non vérifié sur Windows ni macOS, où l'`ERROR` pourrait être perdu. Si un client ne le reçoit
  pas : fermer d'abord le sens d'écriture, puis lire et jeter ce qui reste, avec une borne en taille et en temps.
