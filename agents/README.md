# Agents `.pbc`

Deux agents écrits octet par octet d'après la spécification (annexe A pour le format du fichier, table B.3 pour les
instructions). Ils seront exécutés par la VM ; en attendant, `crates/arena/src/agents.rs` contient les mêmes
agents écrits en Rust, qui prennent exactement les mêmes décisions.

## Rappel : le format d'un fichier `.pbc` (A.1)

| Champ | Taille | Valeur ici |
|---|---|---|
| `magic` | 4 octets | `50 42 43 31` (`PBC1`) |
| `version` | 1 octet | `01` |
| `flags` | 1 octet | `00` |
| `const_count` | 2 octets | `00 00` (aucune constante) |
| `code_len` | 4 octets | taille du code, en octets |
| `code` | `code_len` octets | les instructions |

## `idler.pbc` — l'agent inerte (13 octets)

```
50 42 43 31  01  00  00 00  00 00 00 01  00
└─ PBC1 ──┘  v1  flags  0 const  code_len=1  HALT
```

À chaque tour : `HALT`, c'est-à-dire « fin du tour ». Il ne fait rien.

## `harvester.pbc` — le récolteur (127 octets, dont 115 de code)

### Sa stratégie, à chaque tour

1. Énergie sous 30 et des ressources sur lui → il en **mange** 2.
2. Sinon, une ressource sous lui → il la **ramasse**.
3. Sinon, une ressource sur une case voisine → il **y va**.
4. Sinon → il part dans une **direction au hasard**.

Cette stratégie ne cherche pas à gagner à coup sûr (D-006) : un déplacement coûte de l'énergie, et selon les tirages
de `RAND` le récolteur s'épuise parfois avant l'`idler`.

### Comment lire le code

La machine est une **machine à pile** : les instructions posent des valeurs sur une pile et les reprennent.
`SENSE 2` pose l'énergie sur la pile ; `PUSHI16 30` pose 30 ; `LT` reprend les deux et pose `1` si
énergie < 30, `0` sinon ; `JZ` reprend ce résultat et saute s'il vaut `0`.

Un saut atterrit toujours sur un `JUMPDEST` (B.4). Son décalage se compte depuis l'instruction **suivante** :
`JZ` en 6 fait 3 octets, l'instruction suivante est en 9, et `9 + 12 = 21`, l'adresse de `normal`.

| Adresse | Octets | Instruction | Rôle |
|---:|---|---|---|
| | | **Règle 1 : manger** | |
| 0 | `60 02` | `SENSE 2` | mon énergie |
| 2 | `02 00 1E` | `PUSHI16 30` | |
| 5 | `21` | `LT` | énergie < 30 ? |
| 6 | `41 00 0C` | `JZ normal` | non → règle 2 (9 + 12 = 21) |
| 9 | `60 03` | `SENSE 3` | ressources portées |
| 11 | `41 00 07` | `JZ normal` | aucune → règle 2 (14 + 7 = 21) |
| 14 | `02 00 02` | `PUSHI16 2` | quantité à manger |
| 17 | `61 03` | `ACT 3` | `EAT` |
| 19 | `03` | `DROP` | on jette l'issue de l'action |
| 20 | `00` | `HALT` | fin du tour |
| | | **Règle 2 : ramasser** | |
| 21 | `43` | `normal: JUMPDEST` | |
| 22 | `60 04` | `SENSE 4` | ressource sur ma case |
| 24 | `41 00 07` | `JZ look` | aucune → règle 3 (27 + 7 = 34) |
| 27 | `02 00 00` | `PUSHI16 0` | argument (ignoré par `TAKE`) |
| 30 | `61 01` | `ACT 1` | `TAKE` |
| 32 | `03` | `DROP` | |
| 33 | `00` | `HALT` | |
| | | **Règle 3 : aller vers une ressource voisine** | |
| 34 | `43` | `look: JUMPDEST` | |
| 35 | `60 09` | `SENSE 9` | masque des ressources voisines (bit 1 nord, 2 est, 4 sud, 8 ouest) |
| 37 | `04` | `DUP` | copie du masque |
| 38 | `02 00 01` | `PUSHI16 1` | |
| 41 | `24` | `AND` | ressource au nord ? |
| 42 | `42 00 22` | `JNZ north` | oui → 45 + 34 = 79 |
| 45 | `04` | `DUP` | |
| 46 | `02 00 02` | `PUSHI16 2` | |
| 49 | `24` | `AND` | à l'est ? |
| 50 | `42 00 23` | `JNZ east` | 53 + 35 = 88 |
| 53 | `04` | `DUP` | |
| 54 | `02 00 04` | `PUSHI16 4` | |
| 57 | `24` | `AND` | au sud ? |
| 58 | `42 00 24` | `JNZ south` | 61 + 36 = 97 |
| 61 | `04` | `DUP` | |
| 62 | `02 00 08` | `PUSHI16 8` | |
| 65 | `24` | `AND` | à l'ouest ? |
| 66 | `42 00 25` | `JNZ west` | 69 + 37 = 106 |
| | | **Règle 4 : au hasard** | |
| 69 | `03` | `DROP` | on jette le masque |
| 70 | `70` | `RAND` | un nombre au hasard |
| 71 | `02 00 03` | `PUSHI16 3` | |
| 74 | `24` | `AND` | garde un nombre de 0 à 3 : la direction |
| 75 | `61 00` | `ACT 0` | `MOVE` |
| 77 | `03` | `DROP` | |
| 78 | `00` | `HALT` | |
| | | **Les quatre déplacements** | |
| 79 | `43` | `north: JUMPDEST` | |
| 80 | `03` | `DROP` | on jette le masque |
| 81 | `02 00 00` | `PUSHI16 0` | direction nord |
| 84 | `61 00` | `ACT 0` | `MOVE` |
| 86 | `03` | `DROP` | |
| 87 | `00` | `HALT` | |
| 88–96 | | `east:` | même bloc, direction `1` |
| 97–105 | | `south:` | même bloc, direction `2` |
| 106–114 | | `west:` | même bloc, direction `3` |
