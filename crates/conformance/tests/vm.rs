//! La VM du projet face aux 65 cas du corpus (D-018). C'est le test qui dit si la VM respecte la spécification.

// Fichier de tests : panic y est toléré (sujet §3).
#![allow(clippy::panic)]

use std::path::PathBuf;

use conformance::{
    Act, Call, Environment, Executor, Load, MEM_CELLS, Outcome, Reply, load_corpus, replay,
};

/// La VM, vue par le banc. `program` est vide tant que rien n'est chargé.
struct VmExecutor {
    program: Option<vm::Program>,
}

impl Executor for VmExecutor {
    fn load(&mut self, bytes: &[u8]) -> Result<Load, String> {
        match vm::load(bytes) {
            Ok(program) => {
                self.program = Some(program);
                Ok(Load::Accepted)
            }
            Err(error) => Ok(Load::Refused {
                fault: Some(error.fault().name().to_string()),
            }),
        }
    }

    fn exec(
        &mut self,
        mem: &[i64; MEM_CELLS],
        budget: u16,
        env: &mut dyn Environment,
    ) -> Result<Outcome, String> {
        let program = match &self.program {
            Some(program) => program,
            None => return Err("aucun programme chargé".to_string()),
        };

        let mut mem = *mem; // une copie, que la VM modifie
        let mut vm_env = VmEnvironment {
            bench: env,
            act: None,
        };
        let result = vm::run_turn(program, &mut mem, budget, &mut vm_env);

        let fault = result.fault.map(|fault| fault.name().to_string());
        Ok(Outcome {
            mem: mem.to_vec(),
            gas_used: result.gas_used,
            fault,
            act: vm_env.act,
            trace: result.trace,
        })
    }
}

/// Reçoit les questions de la VM et les pose au banc. Retient l'action tentée, que le banc compare aussi.
struct VmEnvironment<'a> {
    bench: &'a mut dyn Environment,
    act: Option<Act>,
}

impl vm::Environment for VmEnvironment<'_> {
    fn sense(&mut self, k: u8) -> Result<i64, vm::BadSensor> {
        match self.bench.call(Call::Sense { k: i64::from(k) }) {
            Reply::Sensed(value) => Ok(value),
            Reply::SenseFault(_) => Err(vm::BadSensor),
            other => panic!("réponse inattendue à SENSE : {other:?}"),
        }
    }

    fn act(&mut self, kind: vm::ActionKind, arg: i64) -> bool {
        let kind = kind.name().to_string();
        let question = Call::Act {
            kind: kind.clone(),
            arg,
        };
        match self.bench.call(question) {
            Reply::Acted(ok) => {
                self.act = Some(Act { kind, arg, ok });
                ok
            }
            other => panic!("réponse inattendue à ACT : {other:?}"),
        }
    }

    fn rand(&mut self) -> i64 {
        match self.bench.call(Call::Rand) {
            Reply::Drew(value) => value,
            other => panic!("réponse inattendue à RAND : {other:?}"),
        }
    }
}

#[test]
fn la_vm_passe_les_65_cas_du_corpus() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let cases = match load_corpus(&corpus) {
        Ok(cases) => cases,
        Err(error) => panic!("corpus illisible : {error}"),
    };

    let mut passed = 0;
    for case in &cases {
        let mut executor = VmExecutor { program: None };
        let report = replay(&mut executor, case);
        match report.result {
            Ok(()) => passed += 1,
            Err(divergence) => println!("ÉCHEC {} : {divergence}", report.name),
        }
    }
    println!("{passed}/{} cas passent", cases.len());
    assert_eq!(passed, 65);
}
