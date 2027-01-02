# Palestre

Machine à agents déterministe `PBC v1` — projet Rust ESGI M2.

## Organisation

| Crate | Rôle | Spécification |
|---|---|---|
| `crates/pbc` | chargeur, validation et décodage du `.pbc` | annexe A |
| `crates/vm` | moteur d'exécution : pile, mémoire, gaz, fautes | annexes B, D |
| `crates/exec` | serveur du protocole d'exécution distante | annexe K |
| `crates/arena` | arène locale : monde, tours, matches | annexe E |
| `crates/conformance` | banc de tests : rejoue les cas de `corpus/` | `corpus/FORMAT.md` |
| `crates/palestre` | binaire CLI | — |

Les décisions d'architecture sont dans [`journal/`](journal/README.md).

La spécification normative est dans [`docs/SPEC-PBC-v1.md`](docs/SPEC-PBC-v1.md) et l'énoncé dans
[`docs/SUJET.md`](docs/SUJET.md). Les consignes pour les agents IA sont dans [`AGENTS.md`](AGENTS.md).

Le dossier [`corpus/`](corpus/FORMAT.md) contient les cas de test publics du sujet (programmes `.pbc` et résultats attendus).

## Démonstration

Lance la suite de tests, le corpus sur la VM, puis un match entre deux agents `.pbc` :

```bash
bash demo.sh                                       # Linux, macOS, Git Bash
powershell -ExecutionPolicy Bypass -File demo.ps1  # Windows
```

Le match seul : `cargo run -p palestre -- match agents/harvester.pbc agents/idler.pbc`.

## Commandes

```bash
cargo build --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo run -p arena --example demo   # match de démonstration (agents de test en Rust)

palestre exec --listen 127.0.0.1:9000
palestre run agent.pbc
palestre asm agent.asm -o agent.pbc
palestre disasm agent.pbc
palestre match a.pbc b.pbc
```
