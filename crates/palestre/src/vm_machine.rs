//! Branche la VM du projet sur l'arène (D-018).
//!
//! L'arène (`arena`) et la VM (`vm`) ne se connaissent pas. Ce fichier traduit de l'une à l'autre, dans les deux sens :
//!
//! - [`VmMachine`] : l'arène demande « joue un tour », on appelle `vm::run_turn` ;
//! - [`VmEnvironment`] : la VM pose une question (`SENSE`, `ACT`, `RAND`), on la transmet à l'arène.

use arena::{Environment, Machine, TurnResult};
use vm::{MEM_CELLS, Program};

/// Un agent dont le programme `.pbc` est exécuté par la VM.
pub struct VmMachine {
    program: Program,
}

impl VmMachine {
    /// Charge un programme à partir des octets d'un fichier `.pbc`. Rend un message si le fichier est invalide.
    pub fn from_bytes(bytes: &[u8]) -> Result<VmMachine, String> {
        match vm::load(bytes) {
            Ok(program) => Ok(VmMachine { program }),
            Err(error) => Err(format!("{} : {error}", error.fault().name())),
        }
    }
}

impl Machine for VmMachine {
    fn run_turn(
        &mut self,
        mem: &mut [i64; MEM_CELLS],
        gas_budget: u16,
        env: &mut dyn Environment,
    ) -> TurnResult {
        let mut vm_env = VmEnvironment { arena: env };
        let result = vm::run_turn(&self.program, mem, gas_budget, &mut vm_env);

        // L'arène garde le nom de la faute sous forme de texte (D-005).
        let fault = result.fault.map(|fault| fault.name().to_string());
        TurnResult {
            gas_used: result.gas_used,
            fault,
            trace: result.trace,
        }
    }
}

/// Reçoit les questions de la VM et les pose à l'arène.
struct VmEnvironment<'a> {
    arena: &'a mut dyn Environment,
}

impl vm::Environment for VmEnvironment<'_> {
    fn sense(&mut self, k: u8) -> Result<i64, vm::BadSensor> {
        match self.arena.sense(k) {
            Ok(value) => Ok(value),
            Err(arena::BadSensor) => Err(vm::BadSensor),
        }
    }

    fn act(&mut self, kind: vm::ActionKind, arg: i64) -> bool {
        // Les deux crates ont chacun leur liste des quatre actions : on passe de l'une à l'autre.
        let arena_kind = match kind {
            vm::ActionKind::Move => arena::ActionKind::Move,
            vm::ActionKind::Take => arena::ActionKind::Take,
            vm::ActionKind::Drop => arena::ActionKind::Drop,
            vm::ActionKind::Eat => arena::ActionKind::Eat,
        };
        self.arena.act(arena_kind, arg)
    }

    fn rand(&mut self) -> i64 {
        self.arena.rand()
    }
}
