//! Le chargeur face aux 65 programmes du corpus public : refusés exactement quand `case.toml` annonce un
//! `load_error`, acceptés sinon (A.2, `corpus/FORMAT.md`).

// Fichier de tests : unwrap/panic tolérés (sujet §3).
#![allow(clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

/// Vérifie un cas : `program.pbc` est refusé si et seulement si `case.toml` contient `load_error`. Rend `true` pour
/// un cas de refus.
fn check_case(case: &Path) -> bool {
    let program = fs::read(case.join("program.pbc")).unwrap();
    let description = fs::read_to_string(case.join("case.toml")).unwrap();
    let doit_refuser = description.contains("load_error");

    match pbc::load(&program) {
        Ok(_) if doit_refuser => panic!("{} : aurait dû être refusé", case.display()),
        Err(erreur) if !doit_refuser => panic!("{} : refusé à tort ({erreur})", case.display()),
        Err(erreur) => assert_eq!(erreur.fault().name(), "BadHeader"),
        Ok(_) => {}
    }
    doit_refuser
}

#[test]
fn le_chargeur_tranche_comme_le_corpus() {
    let mut cases = 0;
    let mut refusals = 0;
    for family in ["edge", "nominal"] {
        for entry in fs::read_dir(corpus_dir().join(family)).unwrap() {
            let case = entry.unwrap().path();
            cases += 1;
            if check_case(&case) {
                refusals += 1;
            }
        }
    }
    assert_eq!(cases, 65);
    assert_eq!(refusals, 3); // 001, 002 et 003 : magic, flags, octet en trop
}
