//! Un tour d'exécution : la boucle de B.2.

use pbc::{Fault, Instruction, Program, decode};

use crate::MEM_CELLS;
use crate::environment::Environment;
use crate::gas::gas_cost;
use crate::stack::Stack;

/// Ce que la VM rend à la fin d'un tour (D-010).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnResult {
    /// Gaz consommé (B.2).
    pub gas_used: u64,
    /// La faute qui a arrêté le tour, ou `None` s'il s'est fini par `HALT`.
    pub fault: Option<Fault>,
    /// Les valeurs passées à `TRACE`, dans l'ordre.
    pub trace: Vec<i64>,
}

/// L'état de la machine pendant un tour. Il est recréé à chaque tour : pile vide et `pc = 0` (B.1).
struct Turn {
    stack: Stack,
    pc: usize,
    gas_left: u16,
}

/// Ce que devient le tour après une instruction réussie.
enum Next {
    /// Passer à l'instruction suivante.
    Continue,
    /// `HALT` : le tour est fini.
    Stop,
}

/// Exécute un tour de `program`, jusqu'à `HALT` ou jusqu'à une faute.
///
/// `mem` est modifiée directement. Sur une faute, les écritures déjà faites restent : c'est l'appelant qui restaure
/// s'il le veut (D-010, E.2).
pub fn run_turn(
    program: &Program,
    _mem: &mut [i64; MEM_CELLS],
    gas_budget: u16,
    _env: &mut dyn Environment,
) -> TurnResult {
    let mut turn = Turn {
        stack: Stack::new(),
        pc: 0,
        gas_left: gas_budget,
    };

    // La boucle s'arrête toujours : seul HALT est gratuit, et il termine le tour. Toute autre instruction consomme
    // du gaz, donc on finit au pire par OutOfGas.
    let fault = loop {
        match step(&mut turn, program) {
            Ok(Next::Continue) => {}
            Ok(Next::Stop) => break None,
            Err(fault) => break Some(fault),
        }
    };

    TurnResult {
        gas_used: u64::from(gas_budget - turn.gas_left),
        fault,
        trace: Vec::new(), // TRACE arrive à une étape suivante (D-017)
    }
}

/// Un pas de la machine, dans l'ordre exact de B.2.
fn step(turn: &mut Turn, program: &Program) -> Result<Next, Fault> {
    // Étapes 1 à 3 : PcOutOfRange, BadOpcode, puis Truncated.
    let instruction = decode(program.code(), turn.pc)?;
    // Étape 4 : le gaz est prélevé avant d'exécuter.
    charge(turn, gas_cost(instruction))?;
    // Étape 5 : une faute levée ici a déjà consommé son gaz.
    let next = execute(turn, program, instruction)?;
    // Étape 6 : pc avance de la taille de l'instruction.
    turn.pc += instruction.size();
    Ok(next)
}

/// Prélève `cost`. S'il ne reste pas assez de gaz, rend `OutOfGas` sans rien prélever (B.2, « Gaz consommé »).
fn charge(turn: &mut Turn, cost: u16) -> Result<(), Fault> {
    if cost > turn.gas_left {
        return Err(Fault::OutOfGas);
    }
    turn.gas_left -= cost;
    Ok(())
}

/// Exécute une instruction déjà payée (B.3).
fn execute(turn: &mut Turn, program: &Program, instruction: Instruction) -> Result<Next, Fault> {
    match instruction {
        Instruction::Halt => return Ok(Next::Stop),
        Instruction::Const(k) => match program.constant(i64::from(k)) {
            Some(value) => turn.stack.push(value)?,
            None => return Err(Fault::BadConst),
        },
        Instruction::PushI16(n) => turn.stack.push(i64::from(n))?,
        Instruction::Drop => {
            turn.stack.pop()?;
        }
        // PROVISOIRE (D-017) : les autres instructions arrivent aux étapes suivantes. Ce cas disparaîtra à la
        // dernière, pour que le compilateur signale toute instruction oubliée.
        _ => return Err(Fault::BadOpcode),
    }
    Ok(Next::Continue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::{ActionKind, BadSensor};

    /// Un environnement qui refuse d'être appelé : aucune instruction de cette étape ne pose de question.
    struct NoCalls;

    impl Environment for NoCalls {
        fn sense(&mut self, _k: u8) -> Result<i64, BadSensor> {
            panic!("SENSE inattendu")
        }
        fn act(&mut self, _kind: ActionKind, _arg: i64) -> bool {
            panic!("ACT inattendu")
        }
        fn rand(&mut self) -> i64 {
            panic!("RAND inattendu")
        }
    }

    /// Fabrique un programme valide (A.1) à partir de ses constantes et de son code.
    fn program(constants: &[i64], code: &[u8]) -> Program {
        let mut bytes = b"PBC1\x01\x00".to_vec();
        bytes.extend((constants.len() as u16).to_be_bytes());
        for constant in constants {
            bytes.extend(constant.to_be_bytes());
        }
        bytes.extend((code.len() as u32).to_be_bytes());
        bytes.extend(code);
        pbc::load(&bytes).unwrap()
    }

    /// Exécute `code` et vérifie le gaz consommé et la faute.
    fn check(constants: &[i64], code: &[u8], budget: u16, gas_used: u64, fault: Option<Fault>) {
        let mut mem = [0; MEM_CELLS];
        let result = run_turn(&program(constants, code), &mut mem, budget, &mut NoCalls);
        assert_eq!((result.gas_used, result.fault), (gas_used, fault));
    }

    /// Exécute une seule instruction sur une machine neuve et rend la valeur empilée.
    fn pushed(constants: &[i64], instruction: Instruction) -> i64 {
        let mut turn = Turn {
            stack: Stack::new(),
            pc: 0,
            gas_left: 0,
        };
        let program = program(constants, &[0x00]);
        assert!(execute(&mut turn, &program, instruction).is_ok());
        turn.stack.pop().unwrap()
    }

    #[test]
    fn halt_finit_le_tour_sans_faute_et_sans_gaz() {
        check(&[], &[0x00], 1000, 0, None);
    }

    #[test]
    fn halt_s_execute_meme_sans_gaz_restant() {
        // PUSHI16 1 (1 gaz), HALT (0 gaz), avec un budget de 1.
        check(&[], &[0x02, 0, 1, 0x00], 1, 1, None);
    }

    #[test]
    fn pushi16_etend_le_signe() {
        assert_eq!(pushed(&[], Instruction::PushI16(300)), 300);
        assert_eq!(pushed(&[], Instruction::PushI16(-2)), -2);
    }

    #[test]
    fn const_empile_la_constante_demandee() {
        assert_eq!(pushed(&[7, i64::MIN], Instruction::Const(1)), i64::MIN);
    }

    #[test]
    fn const_hors_de_la_table_est_un_badconst_qui_consomme_son_gaz() {
        // Une seule constante : l'index 1 est le premier invalide.
        check(&[7], &[0x01, 0, 1, 0x00], 1000, 1, Some(Fault::BadConst));
    }

    #[test]
    fn drop_retire_une_valeur() {
        // PUSHI16 1, DROP, DROP : le second DROP trouve une pile vide.
        let code = [0x02, 0, 1, 0x03, 0x03];
        check(&[], &code, 1000, 3, Some(Fault::StackUnderflow));
    }

    #[test]
    fn une_instruction_refusee_faute_de_gaz_n_est_pas_comptee() {
        // Trois PUSHI16 avec un budget de 2 : le troisième est refusé, le gaz consommé reste à 2.
        let code = [0x02, 0, 1, 0x02, 0, 1, 0x02, 0, 1, 0x00];
        check(&[], &code, 2, 2, Some(Fault::OutOfGas));
    }

    #[test]
    fn le_reliquat_insuffisant_n_est_pas_consomme() {
        // PUSHI16 1 (1 gaz) puis ADD (2 gaz) avec un budget de 2 : il reste 1, trop peu pour ADD. Ce reliquat n'est
        // pas prélevé, le gaz consommé reste donc strictement inférieur au budget (B.2).
        check(&[], &[0x02, 0, 1, 0x10], 2, 1, Some(Fault::OutOfGas));
    }

    #[test]
    fn sans_gaz_une_pile_pleine_donne_outofgas_et_non_stackoverflow() {
        // L'exemple de B.2 : 65 PUSHI16. Le 65e déborde s'il est payé, sinon c'est OutOfGas.
        let code = [0x02, 0, 1].repeat(65);
        check(&[], &code, 65, 65, Some(Fault::StackOverflow));
        check(&[], &code, 64, 64, Some(Fault::OutOfGas));
    }

    #[test]
    fn les_fautes_de_decodage_ne_consomment_pas_de_gaz() {
        // Après un PUSHI16 (1 gaz) : fin du code, octet inconnu, opérande coupé.
        check(&[], &[0x02, 0, 1], 1000, 1, Some(Fault::PcOutOfRange));
        check(&[], &[0x02, 0, 1, 0xFF], 1000, 1, Some(Fault::BadOpcode));
        check(&[], &[0x02, 0, 1, 0x02, 0], 1000, 1, Some(Fault::Truncated));
    }

    #[test]
    fn chaque_tour_repart_d_une_pile_vide_et_de_pc_zero() {
        // 40 valeurs par tour : deux tours débordent si la pile n'est pas vidée.
        let mut code = [0x02, 0, 1].repeat(40);
        code.push(0x00);
        let program = program(&[], &code);
        let mut mem = [0; MEM_CELLS];
        let first = run_turn(&program, &mut mem, 1000, &mut NoCalls);
        let second = run_turn(&program, &mut mem, 1000, &mut NoCalls);
        assert_eq!(first.fault, None);
        assert_eq!(first, second);
    }
}
