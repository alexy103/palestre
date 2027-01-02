# D-008 — La trame du protocole d'exécution (K.2)

- **Date** : 2026-12-19
- **Auteurs** : Gobigan (C)
- **Statut** : adoptée
- **Commits** : d2870eb

## 1. Contexte

D-007 fait de `frame/` la couche la plus basse du serveur : elle lit et écrit `type (1 octet) + len (4 octets
gros-boutiste) + payload` (K.2). Elle ne connaît ni le JSON ni le TCP. Trois choix restent ouverts : comment
représenter le type, où placer les bornes de taille, comment signaler les erreurs de lecture.

Ce que dit la spécification :

- le `type` doit être dans `0x11..=0x1D` (K.2), sinon `ERROR bad_frame` puis fermeture (K.2, K.8) ;
- `len` est borné selon le sens : `98307` du client vers le serveur, `4194304` du serveur vers le client (K.2) ;
- une trame qui annonce un `len` supérieur à la borne est rejetée **avant toute allocation** (K.2) ;
- une trame tronquée par une coupure n'est pas une erreur applicative : la connexion est close, sans `ERROR` (K.8).

## 2. Options envisagées

**Le type d'une trame**

1. Des constantes `u8` : court, mais une trame de type invalide est représentable et un `match` ne signale pas un
   cas oublié.
2. Un `enum FrameKind` à 13 variants, avec `from_byte` (`None` hors de `0x11..=0x1D`) et `byte`.

**Les bornes de taille**

1. Une constante par sens, et `read_frame` / `write_frame` reçoivent la borne en paramètre.
2. Une borne unique pour les deux sens : fausse, puisque K.2 en donne deux.

**Les erreurs**

1. Rendre directement `std::io::Error` : on ne distingue pas une coupure, une trame invalide et une vraie panne.
2. Un type `FrameError` avec un cas par traitement : `Closed`, `BadType`, `TooLong`, `Io`.

## 3. Ce que l'assistant IA a proposé

L'IA a recommandé, pour chaque choix, la deuxième option :

- `enum FrameKind` : le sujet (§5) évalue « les états invalides sont irreprésentables » et le compilateur vérifie les
  `match` ;
- une constante par sens, `MAX_CLIENT_LEN = 98307` et `MAX_SERVER_LEN = 4194304`, passées en paramètre ;
- `FrameError` à quatre cas, parce que les trois traitements (silence, `bad_frame`, panne d'E/S) correspondent à
  trois cas du type ; une coupure en début ou au milieu d'une trame est le même cas `Closed`.

Pour l'écriture, elle a ajouté :

- l'en-tête de 5 octets est lu en un seul `read_exact`, puis décomposé sans indexation ;
- le type est vérifié, puis `len` contre la borne, **avant** de réserver le tampon du payload ;
- `write_frame` vérifie aussi la borne (une trame trop grande n'est jamais émise) et construit un seul tampon
  (en-tête et payload) pour un seul `write_all`.

Par rapport à D-007, elle a ajouté deux fichiers, `frame/kind.rs` et `frame/error.rs`, et rendu le module `frame`
public : le futur client réseau du banc de conformité parle les mêmes trames et peut réutiliser ce code. C'est pour
cela que la borne est un paramètre : un client lit des trames du serveur (4194304), un serveur lit des trames du
client (98307).

## 4. Ce que nous avons décidé, et pourquoi

Les trois recommandations de l'IA sont adoptées, avec les ajouts ci-dessus.

- **`enum FrameKind`** : une trame de type invalide ne peut pas exister une fois lue ; l'ajout d'un type en v2 se fait
  dans `kind.rs` et le compilateur désigne les `match` à compléter.
- **Bornes par sens, en paramètre** : la règle de K.2 se lit en un endroit, et le même code sert le serveur et un
  client.
- **Quatre cas d'erreur** : plus haut, `Closed` ferme sans rien dire, `BadType` et `TooLong` donnent `ERROR bad_frame`,
  `Io` est une panne.
- **Tampon du payload réservé après la vérification de la borne** : la taille réservée est au plus `98307` octets,
  jamais une valeur arbitraire annoncée par le client.
- **Spécification** : la spécification ne dit pas dans quel ordre vérifier un type invalide et un `len` trop grand ;
  les deux donnent le même `bad_frame`, on n'impose donc aucun ordre dans les tests.
- Vérifié avant d'adopter : `98307 = 8 + 8 × 4095 + 4 + 65535` (K.2) et `4194304 = 4 × 1024 × 1024`.

## 5. Ce qui nous ferait changer d'avis

- Si une version 2 de la spécification change le cadrage (taille de `len`, nouvelle borne) : seul `frame/` bouge.
- Si réserver `vec![0; size]` pour chaque trame pose un problème de performance : on réutiliserait un tampon par
  connexion.
- Si distinguer `Closed` en début et en milieu de trame devient utile (par exemple pour des journaux) : on séparerait
  le cas en deux.
