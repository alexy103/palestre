//! Chargement d'un cas du corpus : `case.toml`, `program.pbc` et `expected.json` (voir `corpus/FORMAT.md`).

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

use crate::MEM_CELLS;
use crate::toml::{self, Value};

/// Budget d'une exécution quand `case.toml` ne le donne pas (FORMAT.md).
pub const DEFAULT_BUDGET: u16 = 1000;

/// Un cas du corpus, prêt à être rejoué.
#[derive(Debug, Clone)]
pub struct Case {
    /// Nom du dossier, par exemple `016-gas-exact-exhaustion`.
    pub name: String,
    pub description: String,
    pub category: String,
    /// Clause de la spécification éprouvée, par exemple `B.2`.
    pub clause: String,
    /// Le programme : les octets de `program.pbc`.
    pub program: Vec<u8>,
    pub expectation: Expectation,
}

/// Ce que le cas attend.
#[derive(Debug, Clone)]
pub enum Expectation {
    /// Le programme doit être refusé au chargement, avec cette faute (A.2). Aucune exécution.
    LoadError(String),
    /// Le programme se charge ; puis une ou plusieurs exécutions, chacune avec son résultat attendu.
    Runs(Vec<ExpectedExec>),
}

/// Une exécution : son entrée (`case.toml`) et ce qu'elle doit produire (`expected.json`).
#[derive(Debug, Clone)]
pub struct ExpectedExec {
    pub input: ExecInput,
    /// Les rappels que la machine doit poser, dans l'ordre.
    pub calls: Vec<ExpectedCall>,
    pub result: ExpectedResult,
}

/// L'entrée d'une exécution : un bloc `[[exec]]` de `case.toml`.
#[derive(Debug, Clone)]
pub struct ExecInput {
    pub budget: u16,
    /// Mémoire de départ, complétée par des zéros jusqu'à 256 cellules.
    pub mem: [i64; MEM_CELLS],
    /// Les réponses à donner aux rappels, dans l'ordre.
    pub answers: Vec<Answer>,
}

/// Une réponse prévue par `case.toml` pour un rappel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Sense(i64),
    SenseFault(String),
    Act(bool),
    Rand(i64),
}

/// Un rappel attendu par `expected.json`, avec la réponse qu'il reçoit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpectedCall {
    Sense { k: i64, answer: SenseAnswer },
    Act(Act),
    Rand { value: i64 },
}

/// La réponse à un `SENSE` : une valeur, ou une faute que la machine doit lever.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SenseAnswer {
    Value(i64),
    Fault(String),
}

/// Une action tentée : son genre (`MOVE`, `TAKE`…), son argument et son issue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Act {
    pub kind: String,
    pub arg: i64,
    pub ok: bool,
}

/// Le résultat attendu d'une exécution (le `RESULT` de K.3).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ExpectedResult {
    pub mem: Vec<i64>,
    pub gas_used: u64,
    pub fault: Option<String>,
    pub act: Option<Act>,
    pub trace: Vec<i64>,
}

/// Ce qui peut empêcher de charger un cas.
#[derive(Debug, Error)]
pub enum CaseError {
    #[error("{path} : {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} : {source}")]
    Toml {
        path: PathBuf,
        source: toml::ParseError,
    },
    #[error("{path} : {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{path} : {message}")]
    Invalid { path: PathBuf, message: String },
}

// ----------------------------------------------------------------------
// `expected.json`, tel qu'il est écrit dans le fichier. `serde_json` remplit ces structures toutes seules grâce à
// `#[derive(Deserialize)]` ; on les convertit ensuite dans les types ci-dessus.
// ----------------------------------------------------------------------

#[derive(Deserialize)]
struct JsonFile {
    executions: Vec<JsonExecution>,
}

#[derive(Deserialize)]
struct JsonExecution {
    calls: Vec<JsonCall>,
    result: ExpectedResult,
}

/// Un rappel dans `expected.json`. Selon `call` (`"SENSE"`, `"ACT"` ou `"RAND"`), certains champs sont présents
/// et d'autres non : d'où les `Option`.
#[derive(Deserialize)]
struct JsonCall {
    call: String,
    k: Option<i64>,
    value: Option<i64>,
    fault: Option<String>,
    kind: Option<String>,
    arg: Option<i64>,
    ok: Option<bool>,
}

impl Case {
    /// Charge le cas rangé dans le dossier `dir`.
    pub fn load(dir: &Path) -> Result<Case, CaseError> {
        let name = match dir.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => String::new(),
        };

        // 1. `case.toml`
        let toml_path = dir.join("case.toml");
        let text = read_text(&toml_path)?;
        let doc = match toml::parse(&text) {
            Ok(doc) => doc,
            Err(source) => {
                return Err(CaseError::Toml {
                    path: toml_path,
                    source,
                });
            }
        };
        let description = string_field(&doc, "description", &toml_path)?;
        let category = string_field(&doc, "category", &toml_path)?;
        let clause = string_field(&doc, "clause", &toml_path)?;

        // 2. `program.pbc`
        let program_path = dir.join("program.pbc");
        let program = match fs::read(&program_path) {
            Ok(bytes) => bytes,
            Err(source) => {
                return Err(CaseError::Io {
                    path: program_path,
                    source,
                });
            }
        };

        // 3a. Cas de refus au chargement : `load_error`, et pas d'`expected.json`.
        if let Some(value) = field(&doc, "load_error") {
            let fault = match value {
                Value::Str(fault) => fault.clone(),
                _ => return Err(invalid(&toml_path, "`load_error` doit être un texte")),
            };
            return Ok(Case {
                name,
                description,
                category,
                clause,
                program,
                expectation: Expectation::LoadError(fault),
            });
        }

        // 3b. Sinon : les entrées (`case.toml`) et les résultats attendus (`expected.json`).
        let inputs = read_exec_inputs(&doc, &toml_path)?;
        let json_path = dir.join("expected.json");
        let executions = read_expected_json(&json_path)?;

        if executions.len() != inputs.len() {
            let message = format!(
                "{} exécution(s) attendue(s) pour {} `[[exec]]`",
                executions.len(),
                inputs.len()
            );
            return Err(invalid(&json_path, &message));
        }

        // On associe chaque entrée à son résultat attendu, dans l'ordre.
        let mut runs = Vec::new();
        for (input, execution) in inputs.into_iter().zip(executions) {
            let mut calls = Vec::new();
            for json_call in execution.calls {
                calls.push(convert_call(json_call, &json_path)?);
            }
            if execution.result.mem.len() != MEM_CELLS {
                let message = format!(
                    "`mem` a {} cellules au lieu de {MEM_CELLS}",
                    execution.result.mem.len()
                );
                return Err(invalid(&json_path, &message));
            }
            runs.push(ExpectedExec {
                input,
                calls,
                result: execution.result,
            });
        }

        Ok(Case {
            name,
            description,
            category,
            clause,
            program,
            expectation: Expectation::Runs(runs),
        })
    }
}

/// Charge tous les cas sous `corpus_dir`, triés par nom. Le corpus est rangé en deux niveaux de dossiers :
/// la nature du cas (`edge/`, `nominal/`), puis un dossier par cas.
pub fn load_corpus(corpus_dir: &Path) -> Result<Vec<Case>, CaseError> {
    let mut cases = Vec::new();
    for kind_dir in sorted_entries(corpus_dir)? {
        if !kind_dir.is_dir() {
            continue; // FORMAT.md, INDEX.md…
        }
        for case_dir in sorted_entries(&kind_dir)? {
            if case_dir.join("case.toml").is_file() {
                cases.push(Case::load(&case_dir)?);
            }
        }
    }
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(cases)
}

// ----------------------------------------------------------------------
// Petites fonctions utilitaires
// ----------------------------------------------------------------------

/// Construit une erreur « contenu invalide » pour le fichier `path`.
fn invalid(path: &Path, message: &str) -> CaseError {
    CaseError::Invalid {
        path: path.to_path_buf(),
        message: message.to_string(),
    }
}

/// Le contenu d'un dossier, trié par nom.
fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, CaseError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(source) => {
            return Err(CaseError::Io {
                path: dir.to_path_buf(),
                source,
            });
        }
    };
    let mut paths = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => paths.push(entry.path()),
            Err(source) => {
                return Err(CaseError::Io {
                    path: dir.to_path_buf(),
                    source,
                });
            }
        }
    }
    paths.sort();
    Ok(paths)
}

fn read_text(path: &Path) -> Result<String, CaseError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(source) => Err(CaseError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// La valeur de la clé `key` dans une table, si elle existe.
fn field<'a>(table: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    for (k, v) in table {
        if k == key {
            return Some(v);
        }
    }
    None
}

/// Un champ texte obligatoire.
fn string_field(table: &[(String, Value)], key: &str, path: &Path) -> Result<String, CaseError> {
    match field(table, key) {
        Some(Value::Str(text)) => Ok(text.clone()),
        Some(_) => Err(invalid(path, &format!("`{key}` doit être un texte"))),
        None => Err(invalid(path, &format!("`{key}` manquant"))),
    }
}

// ----------------------------------------------------------------------
// `case.toml` : les blocs `[[exec]]`
// ----------------------------------------------------------------------

fn read_exec_inputs(doc: &[(String, Value)], path: &Path) -> Result<Vec<ExecInput>, CaseError> {
    let items = match field(doc, "exec") {
        Some(Value::Array(items)) => items,
        Some(_) => return Err(invalid(path, "`exec` doit être une liste de `[[exec]]`")),
        None => return Err(invalid(path, "aucun `[[exec]]` ni `load_error`")),
    };
    let mut inputs = Vec::new();
    for item in items {
        match item {
            Value::Table(table) => inputs.push(read_exec_input(table, path)?),
            _ => return Err(invalid(path, "chaque `[[exec]]` doit être une table")),
        }
    }
    Ok(inputs)
}

/// Un bloc `[[exec]]` : `budget`, `mem` et `answers`, tous facultatifs.
fn read_exec_input(table: &[(String, Value)], path: &Path) -> Result<ExecInput, CaseError> {
    // budget : entre 1 et 65535 ; 1000 s'il est absent.
    let budget = match field(table, "budget") {
        None => DEFAULT_BUDGET,
        Some(Value::Int(n)) => {
            if *n < 1 || *n > 65535 {
                return Err(invalid(path, &format!("`budget` hors de 1..=65535 : {n}")));
            }
            *n as u16
        }
        Some(_) => return Err(invalid(path, "`budget` doit être un entier")),
    };

    // mem : `{ cellule = valeur, … }`, les autres cellules valent 0.
    let mut mem = [0i64; MEM_CELLS];
    match field(table, "mem") {
        None => {}
        Some(Value::Table(cells)) => {
            for (key, value) in cells {
                let index: usize = match key.parse() {
                    Ok(index) => index,
                    Err(_) => return Err(invalid(path, &format!("cellule `{key}` invalide"))),
                };
                let v = match value {
                    Value::Int(v) => *v,
                    _ => return Err(invalid(path, &format!("cellule `{key}` : entier attendu"))),
                };
                match mem.get_mut(index) {
                    Some(cell) => *cell = v,
                    None => return Err(invalid(path, &format!("cellule `{key}` hors de 0..=255"))),
                }
            }
        }
        Some(_) => return Err(invalid(path, "`mem` doit être une table")),
    }

    // answers : `[{ sense = 0 }, { act = true }, …]`
    let mut answers = Vec::new();
    match field(table, "answers") {
        None => {}
        Some(Value::Array(items)) => {
            for item in items {
                answers.push(read_answer(item, path)?);
            }
        }
        Some(_) => return Err(invalid(path, "`answers` doit être un tableau")),
    }

    Ok(ExecInput {
        budget,
        mem,
        answers,
    })
}

/// Une réponse porte exactement une clé : `sense`, `sense_fault`, `act` ou `rand`.
fn read_answer(value: &Value, path: &Path) -> Result<Answer, CaseError> {
    let pairs = match value {
        Value::Table(pairs) => pairs,
        _ => return Err(invalid(path, "chaque réponse doit être une table")),
    };
    if pairs.len() != 1 {
        return Err(invalid(path, "une réponse porte exactement une clé"));
    }
    let (key, v) = match pairs.first() {
        Some(pair) => pair,
        None => return Err(invalid(path, "réponse vide")),
    };
    match (key.as_str(), v) {
        ("sense", Value::Int(n)) => Ok(Answer::Sense(*n)),
        ("sense_fault", Value::Str(f)) => Ok(Answer::SenseFault(f.clone())),
        ("act", Value::Bool(b)) => Ok(Answer::Act(*b)),
        ("rand", Value::Int(n)) => Ok(Answer::Rand(*n)),
        _ => Err(invalid(path, &format!("réponse `{key}` invalide"))),
    }
}

// ----------------------------------------------------------------------
// `expected.json`
// ----------------------------------------------------------------------

fn read_expected_json(path: &Path) -> Result<Vec<JsonExecution>, CaseError> {
    let text = read_text(path)?;
    match serde_json::from_str::<JsonFile>(&text) {
        Ok(file) => Ok(file.executions),
        Err(source) => Err(CaseError::Json {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Convertit un rappel de `expected.json` en [`ExpectedCall`], en vérifiant que les bons champs sont là.
fn convert_call(c: JsonCall, path: &Path) -> Result<ExpectedCall, CaseError> {
    match c.call.as_str() {
        "SENSE" => {
            let k = match c.k {
                Some(k) => k,
                None => return Err(invalid(path, "rappel SENSE sans `k`")),
            };
            let answer = match (c.value, c.fault) {
                (Some(v), None) => SenseAnswer::Value(v),
                (None, Some(f)) => SenseAnswer::Fault(f),
                _ => {
                    let message = format!("rappel SENSE {k} : il faut `value` ou `fault`");
                    return Err(invalid(path, &message));
                }
            };
            Ok(ExpectedCall::Sense { k, answer })
        }
        "ACT" => match (c.kind, c.arg, c.ok) {
            (Some(kind), Some(arg), Some(ok)) => Ok(ExpectedCall::Act(Act { kind, arg, ok })),
            _ => Err(invalid(path, "rappel ACT incomplet (`kind`, `arg`, `ok`)")),
        },
        "RAND" => match c.value {
            Some(value) => Ok(ExpectedCall::Rand { value }),
            None => Err(invalid(path, "rappel RAND sans `value`")),
        },
        other => Err(invalid(path, &format!("rappel inconnu `{other}`"))),
    }
}
