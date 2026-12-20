//! Tests du banc de conformité lui-même, sans aucune vraie machine : un faux exécuteur (« oracle ») rejoue
//! exactement ce que chaque cas attend. S'il ne passe pas les 65 cas, c'est le banc qui a un bug.

// Fichier de tests : unwrap/expect/panic/indexation y sont tolérés (sujet §3). `clippy.toml` ne couvre que les
// fonctions `#[test]`, pas les fonctions utilitaires de ce fichier.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::path::PathBuf;

use conformance::{
    Case, Divergence, Environment, Executor, Expectation, Load, MEM_CELLS, Outcome, Reply,
    load_corpus, replay,
};

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

/// Le cas nommé `name` dans le corpus.
fn case_named(cases: &[Case], name: &str) -> Case {
    for case in cases {
        if case.name == name {
            return case.clone();
        }
    }
    panic!("cas {name} introuvable");
}

/// Le premier cas dont une exécution commence par un rappel `SENSE`.
fn first_case_starting_with_sense(cases: &[Case]) -> Case {
    for case in cases {
        if let Expectation::Runs(runs) = &case.expectation {
            for run in runs {
                if let Some(conformance::ExpectedCall::Sense { .. }) = run.calls.first() {
                    return case.clone();
                }
            }
        }
    }
    panic!("aucun cas ne commence par un SENSE");
}

fn corpus() -> Vec<Case> {
    load_corpus(&corpus_dir()).expect("le corpus doit se charger sans erreur")
}

/// Altération à appliquer à l'oracle, pour vérifier que le banc détecte bien chaque type d'erreur.
#[derive(Clone, Copy, PartialEq)]
enum Mutation {
    None,
    GasPlusOne,
    SkipLastCall,
    WrongSensor,
    FlipMemCell,
}

/// Faux exécuteur : pose les rappels attendus, vérifie qu'on lui répond ce que le transcript prévoit, et rend le
/// résultat attendu.
struct Oracle<'a> {
    case: &'a Case,
    next_exec: usize,
    mutation: Mutation,
}

impl Executor for Oracle<'_> {
    fn load(&mut self, _program: &[u8]) -> Result<Load, String> {
        Ok(match &self.case.expectation {
            Expectation::LoadError(fault) => Load::Refused {
                fault: Some(fault.clone()),
            },
            Expectation::Runs(_) => Load::Accepted,
        })
    }

    fn exec(
        &mut self,
        mem: &[i64; MEM_CELLS],
        budget: u16,
        env: &mut dyn Environment,
    ) -> Result<Outcome, String> {
        let Expectation::Runs(runs) = &self.case.expectation else {
            return Err("exécution d'un programme refusé".into());
        };
        let run = runs.get(self.next_exec).ok_or("exécution en trop")?;
        self.next_exec += 1;
        assert_eq!(*mem, run.input.mem, "{} : mémoire initiale", self.case.name);
        assert_eq!(budget, run.input.budget, "{} : budget", self.case.name);

        let mut calls = run.calls.as_slice();
        if self.mutation == Mutation::SkipLastCall {
            // On oublie le dernier rappel.
            if let Some((_last, rest)) = calls.split_last() {
                calls = rest;
            }
        }
        for (i, call) in calls.iter().enumerate() {
            let mut question = call.question();
            if self.mutation == Mutation::WrongSensor && i == 0 {
                if let conformance::Call::Sense { k } = &mut question {
                    *k += 1;
                }
            }
            let reply: Reply = env.call(question);
            if self.mutation == Mutation::None {
                assert_eq!(
                    reply,
                    call.reply(),
                    "{} : les réponses de case.toml et le transcript de expected.json divergent",
                    self.case.name
                );
            }
        }

        let r = &run.result;
        let mut out = Outcome {
            mem: r.mem.clone(),
            gas_used: r.gas_used,
            fault: r.fault.clone(),
            act: r.act.clone(),
            trace: r.trace.clone(),
        };
        match self.mutation {
            Mutation::GasPlusOne => out.gas_used += 1,
            Mutation::FlipMemCell => out.mem[7] ^= 1,
            _ => {}
        }
        Ok(out)
    }
}

fn run_oracle(case: &Case, mutation: Mutation) -> Result<(), Divergence> {
    let mut oracle = Oracle {
        case,
        next_exec: 0,
        mutation,
    };
    replay(&mut oracle, case).result
}

#[test]
fn le_corpus_public_compte_65_cas() {
    let cases = corpus();
    assert_eq!(cases.len(), 65);
    let mut refusals = 0;
    for case in &cases {
        if let Expectation::LoadError(_) = case.expectation {
            refusals += 1;
        }
    }
    assert_eq!(refusals, 3);
}

#[test]
fn l_oracle_passe_tous_les_cas() {
    for case in corpus() {
        assert_eq!(run_oracle(&case, Mutation::None), Ok(()), "{}", case.name);
    }
}

#[test]
fn le_banc_detecte_un_gaz_faux() {
    let cases = corpus();
    let case = &case_named(&cases, "014-arith-div-by-zero");
    assert!(matches!(
        run_oracle(case, Mutation::GasPlusOne),
        Err(Divergence::GasUsed {
            expected: 9,
            got: 10,
            ..
        })
    ));
}

#[test]
fn le_banc_detecte_une_memoire_fausse() {
    let cases = corpus();
    let case = &case_named(&cases, "014-arith-div-by-zero");
    assert!(matches!(
        run_oracle(case, Mutation::FlipMemCell),
        Err(Divergence::Mem { cell: 7, .. })
    ));
}

#[test]
fn le_banc_detecte_un_rappel_manquant_ou_faux() {
    let cases = corpus();
    let with_sense = &first_case_starting_with_sense(&cases);
    assert!(matches!(
        run_oracle(with_sense, Mutation::SkipLastCall),
        Err(Divergence::MissingCalls { .. })
    ));
    assert!(matches!(
        run_oracle(with_sense, Mutation::WrongSensor),
        Err(Divergence::CallMismatch { index: 0, .. })
    ));
}

#[test]
fn le_banc_detecte_un_refus_manquant() {
    struct AcceptsEverything;
    impl Executor for AcceptsEverything {
        fn load(&mut self, _: &[u8]) -> Result<Load, String> {
            Ok(Load::Accepted)
        }
        fn exec(
            &mut self,
            _: &[i64; MEM_CELLS],
            _: u16,
            _: &mut dyn Environment,
        ) -> Result<Outcome, String> {
            Err("non utilisé".into())
        }
    }
    let cases = corpus();
    let case = &case_named(&cases, "001-header-bad-magic");
    assert_eq!(
        replay(&mut AcceptsEverything, case).result,
        Err(Divergence::NotRefused {
            expected: "BadHeader".into()
        })
    );
}
