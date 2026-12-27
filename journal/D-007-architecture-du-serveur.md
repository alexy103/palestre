# D-007 — Architecture du serveur d'exécution (`exec`)

- **Date** : 2026-12-17
- **Auteurs** : Gobigan (C)
- **Statut** : adoptée
- **Commits** : 4459ad9

## 1. Contexte

Le crate `exec` doit servir l'annexe K : lire des trames TCP (K.2), décoder des messages JSON (K.3), suivre l'état de
chaque connexion (K.4), exécuter des programmes dont les rappels `SENSE` / `ACT` / `RAND` partent au client (K.6), et
répondre par les codes d'erreur de K.8. Le crate est vide, et ni le chargeur (`pbc`) ni la VM (`vm`) n'existent encore.

Il faut un découpage qui permette d'avancer et de tester sans la VM, et dont chaque partie s'explique à l'oral.

## 2. Options envisagées

1. **Tout dans `lib.rs`** : un seul fichier à parcourir au début ; mais les octets, le JSON, les états et le TCP se
   mélangent, et on ne peut pas tester une partie sans les autres.
2. **Quatre fichiers** (`frame`, `message`, `session`, `server`) : les couches sont séparées ; mais `message` et
   `session` regrouperaient plusieurs responsabilités et deviendraient gros.
3. **Des modules en couches, un fichier par responsabilité** : chaque couche se teste seule et les fichiers restent
   courts ; en échange, il y a plus de fichiers et de déclarations `mod`.

## 3. Ce que l'assistant IA a proposé

L'IA a d'abord proposé l'option 2. À la demande de Gobigan d'une architecture propre (petits fichiers, petites
fonctions, code réutilisable), elle a proposé l'option 3 :

```text
crates/exec/src/
├── lib.rs              déclare les modules, expose uniquement serve()
├── server.rs           écoute TCP, une connexion après l'autre
├── connection/
│   ├── mod.rs          boucle d'une connexion et états (Greeting, Idle)
│   ├── handlers.rs     une fonction par requête : OPEN, SUBMIT, EXEC
│   └── sessions.rs     table des programmes chargés (16 maximum)
├── remote_env.rs       SENSE / ACT / RAND envoyés au client
├── message/
│   ├── mod.rs          lire et écrire du JSON (deux fonctions communes)
│   ├── request.rs      messages du client
│   ├── response.rs     messages du serveur
│   └── validate.rs     session, mémoire, budget, SENSED
├── frame/
│   ├── mod.rs          Frame, FrameKind, bornes de taille
│   ├── read.rs         lire une trame
│   └── write.rs        écrire une trame
└── error.rs            codes K.8 et « ferme la connexion ? »
```

Avec les couches `server` → `connection` → `message` → `frame`, et ces règles de code : une responsabilité par fichier
(environ 200 lignes hors tests), des fonctions d'environ 30 lignes, une fonction commune pour ce qui sert deux fois,
pas d'abstraction sans besoin concret, privé par défaut, des `match` exhaustifs sur des `enum`. Ces tailles sont des
repères et non des limites strictes.

## 4. Ce que nous avons décidé, et pourquoi

Option 3 retenue, avec les règles de code proposées.

- Une couche n'appelle que celles d'en dessous : `frame` ne connaît pas le JSON, `message` ne connaît pas le TCP.
- `frame` lit depuis `Read` et écrit dans `Write` : on le teste avec des octets en mémoire, sans réseau.
- La VM n'est vue qu'à travers un trait : on peut tester le serveur avec une fausse machine avant qu'elle existe.
- En soutenance, chaque question (« où rejette-t-on une trame trop grande ? ») renvoie à un seul fichier.

**Point ouvert** : les traits `Machine` / `Environment` de l'arène (D-005, branche `feature/arena`) couvrent
l'exécution, pas le chargement. Il faudra convenir avec `pbc` et `vm` d'une fonction qui transforme les octets d'un
`SUBMIT` en machine prête (avec `code_len`), ou qui refuse le programme (`bad_program`).

## 5. Ce qui nous ferait changer d'avis

- Si deux fichiers changent toujours ensemble (par exemple `connection/handlers.rs` et `connection/mod.rs`) : on les
  fusionne.
- Si des fichiers restent minuscules une fois le code écrit (`frame/`, `message/`) : on les regroupe en un seul module.
- Si la VM rend la main à chaque rappel au lieu d'appeler l'environnement : `remote_env.rs` et la boucle de connexion
  seraient à revoir.
