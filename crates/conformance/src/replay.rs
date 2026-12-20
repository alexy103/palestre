//! Rejeu d'un cas contre un exécuteur, et comparaison au résultat attendu (`corpus/FORMAT.md`, « Rejouer un cas »).

use std::fmt;

use thiserror::Error;

use crate::MEM_CELLS;
use crate::case::{Act, Answer, Case, Expectation, ExpectedCall, ExpectedExec, SenseAnswer};

/// Un rappel posé par la machine pendant une exécution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Sense { k: i64 },
    Act { kind: String, arg: i64 },
    Rand,
}

/// La réponse rendue à un rappel (`SENSED`, `ACTED`, `DREW` de K.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Sensed(i64),
    /// `SENSED` portant une faute, que la machine doit lever.
    SenseFault(String),
    Acted(bool),
    Drew(i64),
}

/// Ce à quoi la machine pose ses rappels pendant une exécution.
pub trait Environment {
    fn call(&mut self, call: Call) -> Reply;
}

/// Issue du chargement d'un programme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Load {
    Accepted,
    /// Programme refusé. `fault` est la faute de B.5 quand l'exécuteur la connaît ; sous K, un refus
    /// (`ERROR bad_program`, K.8) ne la donne pas, d'où `None`.
    Refused {
        fault: Option<String>,
    },
}

/// Le `RESULT` d'une exécution (K.3), tel que l'exécuteur le rend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub mem: Vec<i64>,
    pub gas_used: u64,
    pub fault: Option<String>,
    pub act: Option<Act>,
    pub trace: Vec<i64>,
}

/// Une machine à éprouver : la VM directement, un serveur `palestre exec` distant, ou un faux pour les tests.
///
/// Les erreurs `Err(String)` signalent une panne de l'exécuteur lui-même (connexion coupée, réponse illisible…),
/// pas une faute du programme : une faute fait partie de l'[`Outcome`].
pub trait Executor {
    fn load(&mut self, program: &[u8]) -> Result<Load, String>;
    fn exec(
        &mut self,
        mem: &[i64; MEM_CELLS],
        budget: u16,
        env: &mut dyn Environment,
    ) -> Result<Outcome, String>;
}

/// La première différence constatée entre ce que la machine a fait et ce que le cas attend.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Divergence {
    #[error("l'exécuteur a échoué : {0}")]
    Executor(String),
    #[error("le programme aurait dû être refusé au chargement ({expected})")]
    NotRefused { expected: String },
    #[error("refus au chargement avec {got} au lieu de {expected}")]
    WrongLoadFault { expected: String, got: String },
    #[error("le programme a été refusé au chargement alors qu'il est valide ({fault:?})")]
    UnexpectedRefusal { fault: Option<String> },
    #[error("exécution {exec}, rappel {index} : attendu {expected}, reçu {got}")]
    CallMismatch {
        exec: usize,
        index: usize,
        expected: Call,
        got: Call,
    },
    #[error("exécution {exec} : rappel en trop n°{index} ({got})")]
    ExtraCall {
        exec: usize,
        index: usize,
        got: Call,
    },
    #[error("exécution {exec} : {got} rappel(s) posé(s) sur {expected} attendu(s)")]
    MissingCalls {
        exec: usize,
        expected: usize,
        got: usize,
    },
    #[error("exécution {exec} : gas_used {got} au lieu de {expected}")]
    GasUsed {
        exec: usize,
        expected: u64,
        got: u64,
    },
    #[error("exécution {exec} : fault {got:?} au lieu de {expected:?}")]
    Fault {
        exec: usize,
        expected: Option<String>,
        got: Option<String>,
    },
    #[error("exécution {exec} : act {got:?} au lieu de {expected:?}")]
    Act {
        exec: usize,
        expected: Option<Act>,
        got: Option<Act>,
    },
    #[error("exécution {exec} : trace {got:?} au lieu de {expected:?}")]
    Trace {
        exec: usize,
        expected: Vec<i64>,
        got: Vec<i64>,
    },
    #[error("exécution {exec} : mem[{cell}] = {got} au lieu de {expected}")]
    Mem {
        exec: usize,
        cell: usize,
        expected: i64,
        got: i64,
    },
    #[error("exécution {exec} : mem a {got} cellules au lieu de {MEM_CELLS}")]
    MemLength { exec: usize, got: usize },
}

/// Affichage d'un rappel dans un rapport : `SENSE 6`, `ACT TAKE 0`, `RAND`.
impl fmt::Display for Call {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Call::Sense { k } => write!(f, "SENSE {k}"),
            Call::Act { kind, arg } => write!(f, "ACT {kind} {arg}"),
            Call::Rand => write!(f, "RAND"),
        }
    }
}

/// Le résultat du rejeu d'un cas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseReport {
    pub name: String,
    pub result: Result<(), Divergence>,
}

impl CaseReport {
    pub fn passed(&self) -> bool {
        self.result.is_ok()
    }
}

/// Rejoue `case` contre `executor` et rend la première divergence, s'il y en a une.
pub fn replay(executor: &mut dyn Executor, case: &Case) -> CaseReport {
    CaseReport {
        name: case.name.clone(),
        result: replay_inner(executor, case),
    }
}

fn replay_inner(executor: &mut dyn Executor, case: &Case) -> Result<(), Divergence> {
    match &case.expectation {
        Expectation::LoadError(expected) => match load_program(executor, case)? {
            Load::Accepted => Err(Divergence::NotRefused {
                expected: expected.clone(),
            }),
            Load::Refused { fault: None } => Ok(()),
            Load::Refused { fault: Some(got) } if got == *expected => Ok(()),
            Load::Refused { fault: Some(got) } => Err(Divergence::WrongLoadFault {
                expected: expected.clone(),
                got,
            }),
        },
        Expectation::Runs(runs) => {
            for (exec, run) in runs.iter().enumerate() {
                // Chaque exécution est indépendante (K.9) : on recharge le programme à chaque fois.
                match load_program(executor, case)? {
                    Load::Accepted => {}
                    Load::Refused { fault } => return Err(Divergence::UnexpectedRefusal { fault }),
                }
                replay_exec(executor, exec, run)?;
            }
            Ok(())
        }
    }
}

/// Demande à l'exécuteur de charger le programme du cas.
fn load_program(executor: &mut dyn Executor, case: &Case) -> Result<Load, Divergence> {
    match executor.load(&case.program) {
        Ok(load) => Ok(load),
        Err(message) => Err(Divergence::Executor(message)),
    }
}

fn replay_exec(
    executor: &mut dyn Executor,
    exec: usize,
    run: &ExpectedExec,
) -> Result<(), Divergence> {
    let mut env = ScriptedEnv::new(exec, run);
    let outcome = match executor.exec(&run.input.mem, run.input.budget, &mut env) {
        Ok(outcome) => outcome,
        Err(message) => return Err(Divergence::Executor(message)),
    };

    // Ordre de FORMAT.md : rappels, gas_used, fault, act, trace, puis mem.
    env.finish()?;
    let expected = &run.result;
    if outcome.gas_used != expected.gas_used {
        return Err(Divergence::GasUsed {
            exec,
            expected: expected.gas_used,
            got: outcome.gas_used,
        });
    }
    if outcome.fault != expected.fault {
        return Err(Divergence::Fault {
            exec,
            expected: expected.fault.clone(),
            got: outcome.fault,
        });
    }
    if outcome.act != expected.act {
        return Err(Divergence::Act {
            exec,
            expected: expected.act.clone(),
            got: outcome.act,
        });
    }
    if outcome.trace != expected.trace {
        return Err(Divergence::Trace {
            exec,
            expected: expected.trace.clone(),
            got: outcome.trace,
        });
    }
    if outcome.mem.len() != MEM_CELLS {
        return Err(Divergence::MemLength {
            exec,
            got: outcome.mem.len(),
        });
    }
    for cell in 0..MEM_CELLS {
        let got = outcome.mem.get(cell).copied().unwrap_or(0);
        let want = expected.mem.get(cell).copied().unwrap_or(0);
        if got != want {
            return Err(Divergence::Mem {
                exec,
                cell,
                expected: want,
                got,
            });
        }
    }
    Ok(())
}

/// Environnement scripté : vérifie chaque rappel contre le transcript attendu et répond ce que `case.toml` prévoit.
struct ScriptedEnv<'a> {
    exec: usize,
    expected: &'a [ExpectedCall],
    answers: &'a [Answer],
    /// Nombre de rappels déjà posés.
    count: usize,
    /// Première divergence de transcript, gardée pour la fin de l'exécution.
    divergence: Option<Divergence>,
}

impl<'a> ScriptedEnv<'a> {
    fn new(exec: usize, run: &'a ExpectedExec) -> Self {
        ScriptedEnv {
            exec,
            expected: &run.calls,
            answers: &run.input.answers,
            count: 0,
            divergence: None,
        }
    }

    fn record(&mut self, divergence: Divergence) {
        if self.divergence.is_none() {
            self.divergence = Some(divergence);
        }
    }

    /// À appeler après l'exécution : tous les rappels attendus doivent avoir été posés, et aucun autre.
    fn finish(self) -> Result<(), Divergence> {
        if let Some(divergence) = self.divergence {
            return Err(divergence);
        }
        if self.count < self.expected.len() {
            return Err(Divergence::MissingCalls {
                exec: self.exec,
                expected: self.expected.len(),
                got: self.count,
            });
        }
        Ok(())
    }
}

impl Environment for ScriptedEnv<'_> {
    fn call(&mut self, call: Call) -> Reply {
        let index = self.count;
        self.count += 1;

        match self.expected.get(index) {
            None => self.record(Divergence::ExtraCall {
                exec: self.exec,
                index,
                got: call.clone(),
            }),
            Some(expected) => {
                let wanted = expected.question();
                if wanted != call {
                    self.record(Divergence::CallMismatch {
                        exec: self.exec,
                        index,
                        expected: wanted,
                        got: call.clone(),
                    });
                }
            }
        }

        // On répond quand même pour laisser l'exécution se terminer (le gaz la borne) ; le rapport ne
        // retiendra que la première divergence.
        match (self.answers.get(index), &call) {
            (Some(Answer::Sense(v)), Call::Sense { .. }) => Reply::Sensed(*v),
            (Some(Answer::SenseFault(f)), Call::Sense { .. }) => Reply::SenseFault(f.clone()),
            (Some(Answer::Act(ok)), Call::Act { .. }) => Reply::Acted(*ok),
            (Some(Answer::Rand(v)), Call::Rand) => Reply::Drew(*v),
            (_, Call::Sense { .. }) => Reply::Sensed(0),
            (_, Call::Act { .. }) => Reply::Acted(false),
            (_, Call::Rand) => Reply::Drew(0),
        }
    }
}

impl ExpectedCall {
    /// La question que pose ce rappel, sans sa réponse.
    pub fn question(&self) -> Call {
        match self {
            ExpectedCall::Sense { k, .. } => Call::Sense { k: *k },
            ExpectedCall::Act(act) => Call::Act {
                kind: act.kind.clone(),
                arg: act.arg,
            },
            ExpectedCall::Rand { .. } => Call::Rand,
        }
    }

    /// La réponse que ce rappel reçoit dans le transcript.
    pub fn reply(&self) -> Reply {
        match self {
            ExpectedCall::Sense {
                answer: SenseAnswer::Value(v),
                ..
            } => Reply::Sensed(*v),
            ExpectedCall::Sense {
                answer: SenseAnswer::Fault(f),
                ..
            } => Reply::SenseFault(f.clone()),
            ExpectedCall::Act(act) => Reply::Acted(act.ok),
            ExpectedCall::Rand { value } => Reply::Drew(*value),
        }
    }
}
