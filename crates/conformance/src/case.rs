//! Chargement d'un cas du corpus : `case.toml`, `program.pbc` et `expected.json` (voir `corpus/FORMAT.md`).

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

use crate::MEM_CELLS;
use crate::toml::{self, Value};

/// Budget d'une exécution quand `case.toml` ne le précise pas (FORMAT.md).
pub const DEFAULT_BUDGET: u16 = 1000;

/// Un cas du corpus, prêt à être rejoué.
#[derive(Debug, Clone)]
pub struct Case {
    /// Nom du répertoire, par exemple `016-gas-exact-exhaustion`.
    pub name: String,
    pub description: String,
    pub category: String,
    /// Clause de la spécification éprouvée, par exemple `B.2`.
    pub clause: String,
    /// Le programme, octets bruts de `program.pbc`.
    pub program: Vec<u8>,
    pub expectation: Expectation,
}

/// Ce que le cas attend.
#[derive(Debug, Clone)]
pub enum Expectation {
    /// Le chargeur doit refuser le programme avec cette faute (A.2). Aucune exécution.
    LoadError(String),
    /// Le programme se charge ; chaque exécution a son entrée et son résultat attendu.
    Runs(Vec<ExpectedExec>),
}

/// Une exécution : son entrée (`case.toml`) et ce qu'elle doit produire (`expected.json`).
#[derive(Debug, Clone)]
pub struct ExpectedExec {
    pub input: ExecInput,
    /// Le transcript : chaque rappel que la machine doit poser, dans l'ordre.
    pub calls: Vec<ExpectedCall>,
    pub result: ExpectedResult,
}

/// L'entrée d'une exécution : un `[[exec]]` de `case.toml`.
#[derive(Debug, Clone)]
pub struct ExecInput {
    pub budget: u16,
    /// Mémoire initiale, rendue dense sur 256 cellules.
    pub mem: [i64; MEM_CELLS],
    /// Réponses aux rappels, dans l'ordre où la machine les pose.
    pub answers: Vec<Answer>,
}

/// Réponse scriptée à un rappel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Sense(i64),
    SenseFault(String),
    Act(bool),
    Rand(i64),
}

/// Un rappel attendu, avec la réponse qu'il reçoit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpectedCall {
    Sense { k: i64, answer: SenseAnswer },
    Act(Act),
    Rand { value: i64 },
}

/// Réponse à un `SENSE` : une valeur, ou une faute que la machine lève.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SenseAnswer {
    Value(i64),
    Fault(String),
}

/// Une action tentée : son genre (E.4), son argument et son issue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Act {
    pub kind: String,
    pub arg: i64,
    pub ok: bool,
}

/// Le `RESULT` attendu (K.3).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ExpectedResult {
    pub mem: Vec<i64>,
    pub gas_used: u64,
    pub fault: Option<String>,
    pub act: Option<Act>,
    pub trace: Vec<i64>,
}

/// Erreur de chargement d'un cas.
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

// --- expected.json, tel qu'il est écrit ---

#[derive(Deserialize)]
struct ExpectedFile {
    executions: Vec<ExpectedFileExec>,
}

#[derive(Deserialize)]
struct ExpectedFileExec {
    calls: Vec<ExpectedFileCall>,
    result: ExpectedResult,
}

#[derive(Deserialize)]
#[serde(tag = "call")]
enum ExpectedFileCall {
    #[serde(rename = "SENSE")]
    Sense {
        k: i64,
        value: Option<i64>,
        fault: Option<String>,
    },
    #[serde(rename = "ACT")]
    Act { kind: String, arg: i64, ok: bool },
    #[serde(rename = "RAND")]
    Rand { value: i64 },
}

impl Case {
    /// Charge le cas rangé dans le répertoire `dir`.
    pub fn load(dir: &Path) -> Result<Case, CaseError> {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        let toml_path = dir.join("case.toml");
        let text = read_text(&toml_path)?;
        let doc = toml::parse(&text).map_err(|source| CaseError::Toml {
            path: toml_path.clone(),
            source,
        })?;
        let invalid = |message: String| CaseError::Invalid {
            path: toml_path.clone(),
            message,
        };

        let description = string_field(&doc, "description").map_err(invalid)?;
        let category = string_field(&doc, "category").map_err(invalid)?;
        let clause = string_field(&doc, "clause").map_err(invalid)?;

        let program_path = dir.join("program.pbc");
        let program = fs::read(&program_path).map_err(|source| CaseError::Io {
            path: program_path,
            source,
        })?;

        if let Some(value) = field(&doc, "load_error") {
            let Value::Str(fault) = value else {
                return Err(invalid("`load_error` doit être une chaîne".into()));
            };
            return Ok(Case {
                name,
                description,
                category,
                clause,
                program,
                expectation: Expectation::LoadError(fault.clone()),
            });
        }

        let inputs = exec_inputs(&doc).map_err(invalid)?;

        let json_path = dir.join("expected.json");
        let json = read_text(&json_path)?;
        let expected: ExpectedFile =
            serde_json::from_str(&json).map_err(|source| CaseError::Json {
                path: json_path.clone(),
                source,
            })?;
        let invalid_json = |message: String| CaseError::Invalid {
            path: json_path.clone(),
            message,
        };

        if expected.executions.len() != inputs.len() {
            return Err(invalid_json(format!(
                "{} exécution(s) attendue(s) pour {} `[[exec]]`",
                expected.executions.len(),
                inputs.len()
            )));
        }

        let mut runs = Vec::with_capacity(inputs.len());
        for (input, exec) in inputs.into_iter().zip(expected.executions) {
            let calls = exec
                .calls
                .into_iter()
                .map(convert_call)
                .collect::<Result<Vec<_>, _>>()
                .map_err(invalid_json)?;
            if exec.result.mem.len() != MEM_CELLS {
                return Err(invalid_json(format!(
                    "`mem` a {} cellules au lieu de {MEM_CELLS}",
                    exec.result.mem.len()
                )));
            }
            runs.push(ExpectedExec {
                input,
                calls,
                result: exec.result,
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

/// Charge tous les cas sous `corpus_dir` (un répertoire par nature, puis un par cas), triés par nom.
pub fn load_corpus(corpus_dir: &Path) -> Result<Vec<Case>, CaseError> {
    let mut dirs = Vec::new();
    for kind in read_dir_sorted(corpus_dir)? {
        if !kind.is_dir() {
            continue;
        }
        for dir in read_dir_sorted(&kind)? {
            if dir.join("case.toml").is_file() {
                dirs.push(dir);
            }
        }
    }
    let mut cases = dirs
        .iter()
        .map(|d| Case::load(d))
        .collect::<Result<Vec<_>, _>>()?;
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(cases)
}

fn read_dir_sorted(dir: &Path) -> Result<Vec<PathBuf>, CaseError> {
    let io = |source| CaseError::Io {
        path: dir.to_path_buf(),
        source,
    };
    let mut paths = fs::read_dir(dir)
        .map_err(io)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(io)?;
    paths.sort();
    Ok(paths)
}

fn read_text(path: &Path) -> Result<String, CaseError> {
    fs::read_to_string(path).map_err(|source| CaseError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn field<'a>(table: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    table.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn string_field(table: &[(String, Value)], key: &str) -> Result<String, String> {
    match field(table, key) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(_) => Err(format!("`{key}` doit être une chaîne")),
        None => Err(format!("`{key}` manquant")),
    }
}

/// Lit les `[[exec]]` de `case.toml`.
fn exec_inputs(doc: &[(String, Value)]) -> Result<Vec<ExecInput>, String> {
    let execs = match field(doc, "exec") {
        Some(Value::Array(items)) => items.as_slice(),
        Some(_) => return Err("`exec` doit être un tableau de tables `[[exec]]`".into()),
        None => return Err("aucun `[[exec]]` ni `load_error`".into()),
    };
    execs
        .iter()
        .map(|item| match item {
            Value::Table(table) => exec_input(table),
            _ => Err("chaque `[[exec]]` doit être une table".into()),
        })
        .collect()
}

fn exec_input(table: &[(String, Value)]) -> Result<ExecInput, String> {
    let budget = match field(table, "budget") {
        None => DEFAULT_BUDGET,
        Some(Value::Int(n)) => u16::try_from(*n)
            .ok()
            .filter(|b| *b >= 1)
            .ok_or_else(|| format!("`budget` hors de 1..=65535 : {n}"))?,
        Some(_) => return Err("`budget` doit être un entier".into()),
    };

    let mut mem = [0i64; MEM_CELLS];
    match field(table, "mem") {
        None => {}
        Some(Value::Table(cells)) => {
            for (key, value) in cells {
                let index: usize = key
                    .parse()
                    .map_err(|_| format!("cellule `{key}` : indice invalide"))?;
                let Value::Int(v) = value else {
                    return Err(format!("cellule `{key}` : valeur entière attendue"));
                };
                let cell = mem
                    .get_mut(index)
                    .ok_or_else(|| format!("cellule `{key}` hors de 0..=255"))?;
                *cell = *v;
            }
        }
        Some(_) => return Err("`mem` doit être une table `{ cellule = valeur }`".into()),
    }

    let answers = match field(table, "answers") {
        None => Vec::new(),
        Some(Value::Array(items)) => items.iter().map(answer).collect::<Result<_, _>>()?,
        Some(_) => return Err("`answers` doit être un tableau".into()),
    };

    Ok(ExecInput {
        budget,
        mem,
        answers,
    })
}

/// Une réponse porte exactement une clé : `sense`, `sense_fault`, `act` ou `rand`.
fn answer(value: &Value) -> Result<Answer, String> {
    let Value::Table(pairs) = value else {
        return Err("chaque réponse doit être une table".into());
    };
    match pairs.as_slice() {
        [(key, v)] => match (key.as_str(), v) {
            ("sense", Value::Int(n)) => Ok(Answer::Sense(*n)),
            ("sense_fault", Value::Str(f)) => Ok(Answer::SenseFault(f.clone())),
            ("act", Value::Bool(b)) => Ok(Answer::Act(*b)),
            ("rand", Value::Int(n)) => Ok(Answer::Rand(*n)),
            _ => Err(format!("réponse `{key}` invalide")),
        },
        _ => Err("une réponse porte exactement une clé".into()),
    }
}

fn convert_call(call: ExpectedFileCall) -> Result<ExpectedCall, String> {
    match call {
        ExpectedFileCall::Sense {
            k,
            value: Some(v),
            fault: None,
        } => Ok(ExpectedCall::Sense {
            k,
            answer: SenseAnswer::Value(v),
        }),
        ExpectedFileCall::Sense {
            k,
            value: None,
            fault: Some(f),
        } => Ok(ExpectedCall::Sense {
            k,
            answer: SenseAnswer::Fault(f),
        }),
        ExpectedFileCall::Sense { k, .. } => Err(format!(
            "rappel SENSE {k} : il faut exactement un de `value` ou `fault`"
        )),
        ExpectedFileCall::Act { kind, arg, ok } => Ok(ExpectedCall::Act(Act { kind, arg, ok })),
        ExpectedFileCall::Rand { value } => Ok(ExpectedCall::Rand { value }),
    }
}
