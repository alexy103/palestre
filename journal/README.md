# Journal de décisions (ADR)

Un fichier par décision : `D-NNN-intitule.md`. Commité **avant ou avec** le code qu'il motive (§4).
On ne réécrit pas une décision : on la passe en `révisée` ou `abandonnée` et on dit ce qui l'a fait tomber.

## Modèle

```markdown
# D-NNN — Titre

- **Date** : AAAA-MM-JJ
- **Auteurs** : A, B, C, D
- **Statut** : proposée | adoptée | révisée | abandonnée
- **Commits** : abc1234, …

## 1. Contexte
## 2. Options envisagées
## 3. Ce que l'assistant IA a proposé
## 4. Ce que nous avons décidé, et pourquoi
## 5. Ce qui nous ferait changer d'avis
```

## Index

| ID | Titre | Statut |
|---|---|---|
| [D-001](D-001-structure-workspace.md) | Structure du workspace et CI | adoptée |
| [D-002](D-002-directives-agents-ia.md) | Directives communes pour les agents IA | adoptée |
| [D-003](D-003-banc-de-conformite.md) | Banc de conformité sur le corpus | adoptée |
| [D-004](D-004-mise-en-place-du-monde.md) | Mise en place du monde de l'arène | adoptée |
| [D-005](D-005-architecture-de-l-arene.md) | Architecture de l'arène et frontière avec la machine | adoptée |
| [D-006](D-006-agents-pbc-de-demonstration.md) | Agents `.pbc` de démonstration | adoptée |
| [D-007](D-007-architecture-du-serveur.md) | Architecture du serveur d'exécution (`exec`) | adoptée |
| [D-008](D-008-trame-du-protocole.md) | La trame du protocole d'exécution (K.2) | adoptée |
| [D-009](D-009-commande-match.md) | Commande `palestre match` | adoptée |
| [D-010](D-010-interface-de-la-vm.md) | Interface de la VM pour l'arène, le banc et le serveur | adoptée |
| [D-011](D-011-messages-json.md) | Les messages JSON du protocole (K.3, K.4, K.8) | adoptée |
| [D-012](D-012-sessions.md) | Les sessions d'une connexion (K.4, K.7) | adoptée |
| [D-013](D-013-rappels-au-client.md) | Les rappels au client (`remote_env`) | adoptée |
| [D-014](D-014-robustesse-du-chargeur.md) | Éprouver la robustesse du chargeur et du décodeur | proposée |
| [D-015](D-015-connexion-et-gestionnaires.md) | La connexion et ses gestionnaires (K.4) | adoptée |
| [D-016](D-016-serveur-tcp.md) | Le serveur TCP | adoptée |
| [D-017](D-017-boucle-d-execution.md) | La boucle d'exécution de la VM | proposée |
| [D-018](D-018-branchement-de-la-vm.md) | Branchement de la VM sur l'arène et sur le banc | adoptée |
