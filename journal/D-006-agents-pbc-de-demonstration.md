# D-006 — Agents `.pbc` de démonstration

- **Date** : 2026-12-13
- **Auteurs** : Alexy (D)
- **Statut** : adoptée
- **Commits** : 1fdf9b4 (première version), version simple : à venir

## 1. Contexte

Le niveau minimal (§2) exige un match entre deux agents **fournis sous forme de bytecode** : l'agent inerte `idler`
et un agent mobile qui se déplace ou récolte. Il n'existe encore ni assembleur ni VM : les fichiers doivent être
écrits octet par octet, et ne peuvent pas être exécutés pour l'instant.

## 2. Options envisagées

**Écriture des fichiers**

1. Écrire un assembleur textuel (`palestre asm`) d'abord : confortable ensuite, mais c'est un bonus à part entière,
   avec son propre journal, et il retarde la démonstration.
2. Écrire les octets à la main d'après la table B.3, avec une fiche (`agents/README.md`) qui donne pour chaque
   instruction son adresse, ses octets et son rôle : aucun outil, mais les décalages de saut se calculent à la main.

**Stratégie du récolteur**

1. Marcher au hasard, ramasser, manger quand l'énergie baisse : le plus court.
2. Ajouter : aller vers une ressource voisine (`SENSE 9`), et cesser de marcher au hasard sous 50 d'énergie.

## 3. Ce que l'assistant IA a proposé

L'IA a proposé l'option 2 pour l'écriture, et a testé les deux stratégies avant de les présenter. Pour cela, elle a
utilisé, hors du dépôt, un petit assembleur jetable (pour calculer les décalages de saut) et une mini-machine jetable
qui n'exécute que les instructions utilisées par ces agents, branchée sur l'arène. Résultats sur 50 parties contre
l'`idler`, carte par défaut :

| Stratégie | Victoires du récolteur | Fautes |
|---|---|---|
| hasard + ramasser + manger | 21 / 50 | 0 |
| + aller vers une ressource voisine | 27 / 50 | 0 |
| + attendre sous 50 d'énergie | 50 / 50 | 0 |

L'analyse : avec 100 d'énergie et un déplacement qui en coûte 1 de plus, un agent qui marche sans cesse meurt avant
l'`idler` et perd ce qu'il porte. Économiser son énergie suffit à gagner.

L'IA a aussi repéré que le test `le_recolteur_bat_l_idler` ne portait que sur une graine favorable (le récolteur Rust
de la démo ne gagnait que 33 fois sur 50). Le test porte désormais sur 20 graines, et le récolteur Rust a été aligné
sur le `.pbc` : sur 50 parties, ils prennent exactement les mêmes décisions.

## 4. Ce que nous avons décidé, et pourquoi

- **Octets écrits à la main**, expliqués ligne par ligne dans `agents/README.md` : pas d'outil à maintenir, et
  l'équipe a choisi de ne viser aucun bonus (comme l'assembleur) tant que le socle n'est pas terminé.
- **Stratégie simple (sans repos)** : le sujet ne demande pas que le récolteur gagne, seulement une démonstration où
  les tours se déroulent, le plateau se met à jour et la partie se termine. Nous avons préféré le code le plus court,
  donc le plus facile à expliquer à l'oral, à une victoire garantie. Le récolteur bat l'`idler` environ une partie sur
  deux (27 sur 50), sans aucune faute.

**Révision du 2026-12-19.** Une première version (commit `1fdf9b4`) ajoutait une règle « rester sur place sous 50
d'énergie », qui faisait gagner le récolteur 50 fois sur 50. Nous l'avons retirée pour la raison ci-dessus. En
conséquence, le test `le_recolteur_bat_l_idler` a été remplacé par
`un_match_recolteur_contre_idler_se_deroule_jusqu_au_bout`, qui vérifie sur 20 graines le déroulement du match
(terminaison, absence de faute, ressources ramassées) et non son vainqueur. Le récolteur Rust de
`crates/arena/src/agents.rs` suit la même stratégie et prend les mêmes décisions que le `.pbc`.

## 5. Ce qui nous ferait changer d'avis

- Si la VM révèle un décalage de saut faux : calculer les octets à la main devient trop risqué, et un assembleur
  (bonus) se justifierait.
- Si le jury attend une démonstration où l'agent mobile gagne de façon reproductible : on remettrait la règle de
  repos (5 instructions, déjà testée).
