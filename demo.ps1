# Demonstration pour le jury (Windows PowerShell) : la suite de tests, puis un match entre deux agents .pbc.
# S'arrete a la premiere erreur.
Set-Location $PSScriptRoot

Write-Host "=== 1. Suite de tests ==="
cargo test --workspace --locked
if ($LASTEXITCODE -ne 0) { exit 1 }

Write-Host "=== 2. Conformite de la VM sur le corpus ==="
cargo test -p conformance --test vm --locked -- --nocapture
if ($LASTEXITCODE -ne 0) { exit 1 }

Write-Host "=== 3. Match : harvester.pbc (A) contre idler.pbc (B) ==="
cargo run --locked -p palestre -- match agents/harvester.pbc agents/idler.pbc
if ($LASTEXITCODE -ne 0) { exit 1 }
