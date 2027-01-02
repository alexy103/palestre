//! Un tour d'exécution : la boucle de B.2.

use pbc::{Fault, Instruction, Program, decode};

use crate::MEM_CELLS;
use crate::arith;
use crate::environment::{ActionKind, BadSensor, Environment};
use crate::gas::gas_cost;
use crate::jump::{CallStack, absolute_target, relative_target};
use crate::memory::{read_cell, write_cell};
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

/// L'état de la machine pendant un tour. Il est recréé à chaque tour : piles vides et `pc = 0` (B.1).
struct Turn {
    stack: Stack,
    calls: CallStack,
    pc: usize,
    gas_left: u16,
    /// Un `ACT` a déjà eu lieu dans ce tour, réussi ou non (E.4).
    acted: bool,
    trace: Vec<i64>,
}

impl Turn {
    /// L'état au début d'un tour.
    fn new(gas_budget: u16) -> Turn {
        Turn {
            stack: Stack::new(),
            calls: CallStack::new(),
            pc: 0,
            gas_left: gas_budget,
            acted: false,
            // Seule allocation du tour, faite avant la boucle. TRACE coûte 1 : il y a au plus `gas_budget` valeurs,
            // donc le tampon ne grandit jamais (B.3).
            trace: Vec::with_capacity(usize::from(gas_budget)),
        }
    }
}

/// Ce que devient le tour après une instruction réussie.
enum Next {
    /// Passer à l'instruction suivante.
    Continue,
    /// Saut réussi : reprendre à cette adresse, déjà vérifiée.
    Jump(usize),
    /// `HALT` : le tour est fini.
    Stop,
}

/// Exécute un tour de `program`, jusqu'à `HALT` ou jusqu'à une faute.
///
/// `mem` est modifiée directement. Sur une faute, les écritures déjà faites restent : c'est l'appelant qui restaure
/// s'il le veut (D-010, E.2).
pub fn run_turn(
    program: &Program,
    mem: &mut [i64; MEM_CELLS],
    gas_budget: u16,
    env: &mut dyn Environment,
) -> TurnResult {
    let mut turn = Turn::new(gas_budget);

    // La boucle s'arrête toujours : seul HALT est gratuit, et il termine le tour. Toute autre instruction consomme
    // du gaz, donc on finit au pire par OutOfGas.
    let fault = loop {
        match step(&mut turn, program, mem, env) {
            Ok(true) => {}
            Ok(false) => break None,
            Err(fault) => break Some(fault),
        }
    };

    TurnResult {
        gas_used: u64::from(gas_budget - turn.gas_left),
        fault,
        trace: turn.trace,
    }
}

/// Un pas de la machine, dans l'ordre exact de B.2. Rend `false` quand le tour est fini (`HALT`).
fn step(
    turn: &mut Turn,
    program: &Program,
    mem: &mut [i64; MEM_CELLS],
    env: &mut dyn Environment,
) -> Result<bool, Fault> {
    // Étapes 1 à 3 : PcOutOfRange, BadOpcode, puis Truncated.
    let instruction = decode(program.code(), turn.pc)?;
    // Étape 4 : le gaz est prélevé avant d'exécuter.
    charge(turn, gas_cost(instruction))?;
    // Étape 5 : une faute levée ici a déjà consommé son gaz.
    let next = execute(turn, program, mem, env, instruction)?;
    // Étape 6 : pc avance de la taille de l'instruction, sauf saut réussi.
    match next {
        Next::Continue => turn.pc += instruction.size(),
        Next::Jump(target) => turn.pc = target,
        Next::Stop => return Ok(false),
    }
    Ok(true)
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
fn execute(
    turn: &mut Turn,
    program: &Program,
    mem: &mut [i64; MEM_CELLS],
    env: &mut dyn Environment,
    instruction: Instruction,
) -> Result<Next, Fault> {
    // L'adresse de l'instruction suivante : base des sauts relatifs (B.4) et adresse de retour des appels.
    let next_pc = turn.pc + instruction.size();

    match instruction {
        Instruction::Halt => return Ok(Next::Stop),

        // Pile.
        Instruction::Const(k) => push_constant(turn, program, i64::from(k))?,
        Instruction::PushI16(n) => turn.stack.push(i64::from(n))?,
        Instruction::Drop => {
            turn.stack.pop()?;
        }
        Instruction::Dup => {
            let a = turn.stack.pop()?;
            turn.stack.push(a)?;
            turn.stack.push(a)?;
        }
        Instruction::Swap => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(b)?;
            turn.stack.push(a)?;
        }
        Instruction::Over => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(a)?;
            turn.stack.push(b)?;
            turn.stack.push(a)?;
        }
        Instruction::Rot => {
            // a b c -- b c a
            let (b, c) = turn.stack.pop_two()?;
            let a = turn.stack.pop()?;
            turn.stack.push(b)?;
            turn.stack.push(c)?;
            turn.stack.push(a)?;
        }
        Instruction::ConstX => {
            let k = turn.stack.pop()?;
            push_constant(turn, program, k)?;
        }

        // Arithmétique : enveloppante, un dépassement n'est jamais une faute (§0).
        Instruction::Add => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(a.wrapping_add(b))?;
        }
        Instruction::Sub => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(a.wrapping_sub(b))?;
        }
        Instruction::Mul => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(a.wrapping_mul(b))?;
        }
        Instruction::Div => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(arith::div(a, b)?)?;
        }
        Instruction::Mod => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(arith::modulo(a, b)?)?;
        }
        Instruction::Neg => {
            let a = turn.stack.pop()?;
            turn.stack.push(a.wrapping_neg())?;
        }

        // Comparaisons : `i64::from` transforme `true` en 1 et `false` en 0.
        Instruction::Eq => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(i64::from(a == b))?;
        }
        Instruction::Lt => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(i64::from(a < b))?;
        }
        Instruction::Gt => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(i64::from(a > b))?;
        }
        Instruction::Not => {
            let a = turn.stack.pop()?;
            turn.stack.push(i64::from(a == 0))?;
        }

        // Bit à bit. `BNOT` inverse les 64 bits ; `NOT`, au-dessus, est logique (B.6).
        Instruction::And => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(a & b)?;
        }
        Instruction::Or => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(a | b)?;
        }
        Instruction::Xor => {
            let (a, b) = turn.stack.pop_two()?;
            turn.stack.push(a ^ b)?;
        }
        Instruction::BNot => {
            let a = turn.stack.pop()?;
            turn.stack.push(!a)?;
        }
        Instruction::Shl => {
            let (a, n) = turn.stack.pop_two()?;
            turn.stack.push(arith::shl(a, n))?;
        }
        Instruction::Shr => {
            let (a, n) = turn.stack.pop_two()?;
            turn.stack.push(arith::shr(a, n))?;
        }
        Instruction::Sar => {
            let (a, n) = turn.stack.pop_two()?;
            turn.stack.push(arith::sar(a, n))?;
        }

        // Mémoire. Les adresses `u8` de LOAD et STORE sont toujours valides (B.5).
        Instruction::LoadX => {
            let addr = turn.stack.pop()?;
            turn.stack.push(read_cell(mem, addr)?)?;
        }
        Instruction::StoreX => {
            // v addr --  : l'adresse est au sommet.
            let (value, addr) = turn.stack.pop_two()?;
            write_cell(mem, addr, value)?;
        }
        Instruction::Load(k) => turn.stack.push(read_cell(mem, i64::from(k))?)?,
        Instruction::Store(k) => {
            let value = turn.stack.pop()?;
            write_cell(mem, i64::from(k), value)?;
        }

        // Sauts. La cible n'est vérifiée que si le saut a lieu (B.4).
        Instruction::JumpDest => {}
        Instruction::Jmp(d) => {
            return Ok(Next::Jump(relative_target(program.code(), next_pc, d)?));
        }
        Instruction::Jz(d) => {
            let condition = turn.stack.pop()?;
            if condition == 0 {
                return Ok(Next::Jump(relative_target(program.code(), next_pc, d)?));
            }
        }
        Instruction::Jnz(d) => {
            let condition = turn.stack.pop()?;
            if condition != 0 {
                return Ok(Next::Jump(relative_target(program.code(), next_pc, d)?));
            }
        }
        Instruction::JmpX => {
            let target = turn.stack.pop()?;
            return Ok(Next::Jump(absolute_target(program.code(), target)?));
        }

        // Appels : l'adresse de retour est empilée, puis on saute (B.3). Dans cet ordre, une pile d'appels pleine
        // passe avant une mauvaise cible.
        Instruction::Call(d) => {
            turn.calls.push(next_pc)?;
            return Ok(Next::Jump(relative_target(program.code(), next_pc, d)?));
        }
        Instruction::CallX => {
            let target = turn.stack.pop()?;
            turn.calls.push(next_pc)?;
            return Ok(Next::Jump(absolute_target(program.code(), target)?));
        }
        // Pas de JUMPDEST exigé à l'adresse de retour (B.4).
        Instruction::Return => return Ok(Next::Jump(turn.calls.pop()?)),

        // Rappels : la réponse de l'environnement est utilisée tout de suite (D-010, K.6).
        Instruction::Sense(k) => {
            require_room(turn)?;
            match env.sense(k) {
                Ok(value) => turn.stack.push(value)?,
                Err(BadSensor) => return Err(Fault::BadSensor),
            }
        }
        Instruction::Rand => {
            require_room(turn)?;
            turn.stack.push(env.rand())?;
        }
        Instruction::Act(k) => act(turn, env, k)?,

        // Le coût de GAS est déjà prélevé (étape 4) : on empile ce qui reste après lui (B.7).
        Instruction::Gas => turn.stack.push(i64::from(turn.gas_left))?,
        Instruction::Trace => {
            let value = turn.stack.pop()?;
            // N'alloue pas : la place est réservée dans `Turn::new`.
            turn.trace.push(value);
        }
    }
    Ok(Next::Continue)
}

/// `StackOverflow` si la pile est pleine. Appelée **avant** de poser une question dont la réponse serait empilée : on
/// ne pose pas une question dont la réponse ne peut pas servir (interprétation de D-010).
fn require_room(turn: &Turn) -> Result<(), Fault> {
    if turn.stack.is_full() {
        return Err(Fault::StackOverflow);
    }
    Ok(())
}

/// `ACT k` : `arg -- ok` (E.4). Les vérifications suivent l'ordre de D-010 : l'instruction (`BadAction`), le tour
/// (`AlreadyActed`), puis la pile (`StackUnderflow`). L'environnement n'est appelé que si les trois passent.
fn act(turn: &mut Turn, env: &mut dyn Environment, k: u8) -> Result<(), Fault> {
    let kind = ActionKind::from_k(k)?;
    if turn.acted {
        return Err(Fault::AlreadyActed);
    }
    let arg = turn.stack.pop()?;
    turn.acted = true; // même si l'action échoue : une seule tentative par tour
    let ok = env.act(kind, arg);
    turn.stack.push(i64::from(ok))
}

/// Empile `constants[k]`, ou rend `BadConst` si `k` est hors de la table. Sert à `CONST` et à `CONSTX` (B.3).
fn push_constant(turn: &mut Turn, program: &Program, k: i64) -> Result<(), Fault> {
    match program.constant(k) {
        Some(value) => turn.stack.push(value),
        None => Err(Fault::BadConst),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un environnement qui refuse d'être appelé, pour les programmes qui ne posent aucune question.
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
        let mut turn = Turn::new(0);
        let program = program(constants, &[0x00]);
        assert!(
            execute(
                &mut turn,
                &program,
                &mut [0; MEM_CELLS],
                &mut NoCalls,
                instruction
            )
            .is_ok()
        );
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
        // PUSHI16 1 (1 gaz) puis NEG (2 gaz) avec un budget de 2 : il reste 1, trop peu pour NEG. Ce reliquat n'est
        // pas prélevé, le gaz consommé reste donc strictement inférieur au budget (B.2).
        check(&[], &[0x02, 0, 1, 0x15], 2, 1, Some(Fault::OutOfGas));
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

    /// Exécute une instruction sur une pile qui contient `before` (le sommet est à droite, comme dans B.3) et rend la
    /// pile obtenue, dans le même ordre. La table de constantes vaut `[10, 20]`.
    fn apply(before: &[i64], instruction: Instruction) -> Result<Vec<i64>, Fault> {
        let mut turn = Turn::new(0);
        for value in before {
            turn.stack.push(*value)?;
        }
        let program = program(&[10, 20], &[0x00]);
        execute(
            &mut turn,
            &program,
            &mut [0; MEM_CELLS],
            &mut NoCalls,
            instruction,
        )?;

        let mut after = Vec::new();
        while let Ok(value) = turn.stack.pop() {
            after.push(value);
        }
        after.reverse();
        Ok(after)
    }

    #[test]
    fn les_instructions_de_pile_suivent_la_notation_de_b3() {
        assert_eq!(apply(&[1], Instruction::Dup), Ok(vec![1, 1]));
        assert_eq!(apply(&[1, 2], Instruction::Swap), Ok(vec![2, 1]));
        assert_eq!(apply(&[1, 2], Instruction::Over), Ok(vec![1, 2, 1]));
        assert_eq!(apply(&[1, 2, 3], Instruction::Rot), Ok(vec![2, 3, 1]));
    }

    #[test]
    fn constx_lit_la_table_a_l_index_depile() {
        assert_eq!(apply(&[1], Instruction::ConstX), Ok(vec![20]));
        assert_eq!(apply(&[2], Instruction::ConstX), Err(Fault::BadConst));
        assert_eq!(apply(&[-1], Instruction::ConstX), Err(Fault::BadConst));
        let empty = apply(&[], Instruction::ConstX);
        assert_eq!(empty, Err(Fault::StackUnderflow));
    }

    #[test]
    fn l_operande_du_sommet_est_a_droite() {
        // Avec des opérandes différents, un ordre inversé donnerait un autre résultat.
        assert_eq!(apply(&[7, 2], Instruction::Add), Ok(vec![9]));
        assert_eq!(apply(&[7, 2], Instruction::Sub), Ok(vec![5]));
        assert_eq!(apply(&[7, 2], Instruction::Mul), Ok(vec![14]));
        assert_eq!(apply(&[7, 2], Instruction::Div), Ok(vec![3]));
        assert_eq!(apply(&[7, 2], Instruction::Mod), Ok(vec![1]));
        assert_eq!(apply(&[1, 4], Instruction::Shl), Ok(vec![16]));
        assert_eq!(apply(&[-16, 2], Instruction::Sar), Ok(vec![-4]));
        assert_eq!(apply(&[-1, 1], Instruction::Shr), Ok(vec![i64::MAX]));
    }

    #[test]
    fn l_arithmetique_est_enveloppante() {
        assert_eq!(apply(&[i64::MAX, 1], Instruction::Add), Ok(vec![i64::MIN]));
        assert_eq!(apply(&[i64::MIN, 1], Instruction::Sub), Ok(vec![i64::MAX]));
        assert_eq!(apply(&[i64::MAX, 2], Instruction::Mul), Ok(vec![-2]));
        assert_eq!(apply(&[i64::MIN], Instruction::Neg), Ok(vec![i64::MIN]));
        assert_eq!(apply(&[5], Instruction::Neg), Ok(vec![-5]));
    }

    #[test]
    fn les_comparaisons_sont_signees_et_rendent_0_ou_1() {
        assert_eq!(apply(&[3, 3], Instruction::Eq), Ok(vec![1]));
        assert_eq!(apply(&[3, 4], Instruction::Eq), Ok(vec![0]));
        assert_eq!(apply(&[-1, 1], Instruction::Lt), Ok(vec![1]));
        assert_eq!(apply(&[1, 1], Instruction::Lt), Ok(vec![0]));
        assert_eq!(apply(&[1, -1], Instruction::Gt), Ok(vec![1]));
        assert_eq!(apply(&[1, 1], Instruction::Gt), Ok(vec![0]));
    }

    #[test]
    fn not_est_logique_et_bnot_bit_a_bit() {
        // Exemples de B.6.
        assert_eq!(apply(&[0], Instruction::Not), Ok(vec![1]));
        assert_eq!(apply(&[5], Instruction::Not), Ok(vec![0]));
        assert_eq!(apply(&[0], Instruction::BNot), Ok(vec![-1]));
        assert_eq!(apply(&[5], Instruction::BNot), Ok(vec![-6]));
    }

    #[test]
    fn and_or_xor_operent_bit_a_bit() {
        assert_eq!(apply(&[0b1100, 0b1010], Instruction::And), Ok(vec![0b1000]));
        assert_eq!(apply(&[0b1100, 0b1010], Instruction::Or), Ok(vec![0b1110]));
        assert_eq!(apply(&[0b1100, 0b1010], Instruction::Xor), Ok(vec![0b0110]));
    }

    #[test]
    fn un_operande_manquant_passe_avant_la_division_par_zero() {
        // La pile ne contient que le diviseur 0 : c'est l'opérande manquant qui est signalé.
        let result = apply(&[0], Instruction::Div);
        assert_eq!(result, Err(Fault::StackUnderflow));
        assert_eq!(apply(&[1, 0], Instruction::Div), Err(Fault::DivByZero));
        assert_eq!(apply(&[1, 0], Instruction::Mod), Err(Fault::DivByZero));
    }

    #[test]
    fn dup_et_over_debordent_sur_une_pile_pleine() {
        let full = [1; 64];
        assert_eq!(apply(&full, Instruction::Dup), Err(Fault::StackOverflow));
        assert_eq!(apply(&full, Instruction::Over), Err(Fault::StackOverflow));
        // SWAP et ADD n'agrandissent pas la pile : ils passent.
        assert!(apply(&full, Instruction::Swap).is_ok());
        assert!(apply(&full, Instruction::Add).is_ok());
    }

    /// Exécute `code` avec une mémoire où la cellule 3 vaut 42, et rend la faute et la mémoire finale.
    fn run_with_memory(code: &[u8]) -> (Option<Fault>, [i64; MEM_CELLS]) {
        let mut mem = [0; MEM_CELLS];
        mem[3] = 42;
        let result = run_turn(&program(&[], code), &mut mem, 1000, &mut NoCalls);
        (result.fault, mem)
    }

    #[test]
    fn load_et_store_copient_une_cellule() {
        // LOAD 3, STORE 255, LOAD 255, STORE 0, HALT : l'adresse 255 est lue et écrite, l'opérande n'est pas signé.
        let (fault, mem) = run_with_memory(&[0x32, 3, 0x33, 255, 0x32, 255, 0x33, 0, 0x00]);
        assert_eq!((fault, mem[255], mem[0]), (None, 42, 42));
    }

    #[test]
    fn storex_prend_l_adresse_au_sommet() {
        // PUSHI16 7, PUSHI16 9, STOREX, HALT : mem[9] = 7, et non mem[7] = 9.
        let (fault, mem) = run_with_memory(&[0x02, 0, 7, 0x02, 0, 9, 0x31, 0x00]);
        assert_eq!((fault, mem[9], mem[7]), (None, 7, 0));
    }

    #[test]
    fn loadx_lit_l_adresse_depilee() {
        // PUSHI16 3, LOADX, STORE 0, HALT.
        let (fault, mem) = run_with_memory(&[0x02, 0, 3, 0x30, 0x33, 0, 0x00]);
        assert_eq!((fault, mem[0]), (None, 42));
    }

    #[test]
    fn une_faute_laisse_les_ecritures_deja_faites() {
        // LOAD 3, STORE 0, puis LOADX à l'adresse 256.
        let (fault, mem) = run_with_memory(&[0x32, 3, 0x33, 0, 0x02, 1, 0, 0x30]);
        assert_eq!((fault, mem[0]), (Some(Fault::OutOfBounds), 42));
    }

    #[test]
    fn storex_verifie_ses_operandes_avant_l_adresse() {
        // Une seule valeur, qui serait une mauvaise adresse : c'est l'opérande manquant qui est signalé.
        let (fault, _) = run_with_memory(&[0x02, 0xFF, 0xFF, 0x31]);
        assert_eq!(fault, Some(Fault::StackUnderflow));
        let (fault, _) = run_with_memory(&[0x02, 0, 1, 0x02, 0xFF, 0xFF, 0x31]);
        assert_eq!(fault, Some(Fault::OutOfBounds));
    }

    #[test]
    fn jmp_saute_par_dessus_le_code_et_execute_le_jumpdest() {
        // JMP +1 saute le DROP, qui fauterait. Gaz : JMP 2, JUMPDEST 1.
        check(&[], &[0x40, 0, 1, 0x03, 0x43, 0x00], 1000, 3, None);
    }

    #[test]
    fn un_saut_en_arriere_boucle_jusqu_a_outofgas() {
        // JUMPDEST en 0, JMP -4 en 1 : 3 gaz par tour de boucle.
        let code = [0x43, 0x40, 0xFF, 0xFC];
        check(&[], &code, 1000, 1000, Some(Fault::OutOfGas));
    }

    #[test]
    fn un_mauvais_saut_consomme_son_gaz() {
        // La cible est un HALT, pas un JUMPDEST.
        check(&[], &[0x40, 0, 0, 0x00], 1000, 2, Some(Fault::BadJump));
    }

    #[test]
    fn jz_et_jnz_ne_verifient_la_cible_que_s_ils_sautent() {
        // PUSHI16 c, puis JZ ou JNZ vers une cible invalide (+100), puis HALT.
        let jz = |c: u8| [0x02, 0, c, 0x41, 0, 100, 0x00];
        let jnz = |c: u8| [0x02, 0, c, 0x42, 0, 100, 0x00];
        check(&[], &jz(1), 1000, 3, None);
        check(&[], &jz(0), 1000, 3, Some(Fault::BadJump));
        check(&[], &jnz(0), 1000, 3, None);
        check(&[], &jnz(5), 1000, 3, Some(Fault::BadJump));
    }

    #[test]
    fn jmpx_saute_a_une_adresse_absolue() {
        // PUSHI16 5, JMPX, DROP (sauté), JUMPDEST en 5, HALT. Gaz : 1 + 3 + 1.
        check(&[], &[0x02, 0, 5, 0x44, 0x03, 0x43, 0x00], 1000, 5, None);
    }

    #[test]
    fn on_peut_sauter_au_milieu_d_un_operande() {
        // PUSHI16 67 en 0 : son dernier octet, en 2, vaut 0x43. JMP -4 en 3 y atterrit (A.3).
        // Ensuite JUMPDEST en 2, puis de nouveau JMP : on boucle, preuve que le saut a été accepté.
        let code = [0x02, 0, 0x43, 0x40, 0xFF, 0xFC];
        check(&[], &code, 10, 10, Some(Fault::OutOfGas));
    }

    #[test]
    fn call_puis_return_reprend_apres_l_appel() {
        // 0: CALL +1 (vers 4), 3: HALT, 4: JUMPDEST, 5: RETURN (vers 3). Gaz : 6 + 1 + 4.
        // Le HALT en 3 n'est pas un JUMPDEST : RETURN n'en exige pas.
        check(&[], &[0x50, 0, 1, 0x00, 0x43, 0x51], 1000, 11, None);
    }

    #[test]
    fn callx_revient_aussi_apres_l_appel() {
        // 0: PUSHI16 5, 3: CALLX, 4: HALT, 5: JUMPDEST, 6: RETURN (vers 4). Gaz : 1 + 7 + 1 + 4.
        check(&[], &[0x02, 0, 5, 0x52, 0x00, 0x43, 0x51], 1000, 13, None);
    }

    #[test]
    fn return_sans_appel_est_une_faute() {
        check(&[], &[0x51], 1000, 4, Some(Fault::CallStackUnderflow));
    }

    #[test]
    fn le_17e_appel_imbrique_deborde() {
        // JUMPDEST en 0, CALL -4 en 1 : la fonction s'appelle elle-même. Chaque passage coûte 1 + 6.
        let code = [0x43, 0x50, 0xFF, 0xFC];
        check(&[], &code, 1000, 17 * 7, Some(Fault::CallStackOverflow));
    }

    #[test]
    fn une_pile_d_appels_pleine_passe_avant_une_mauvaise_cible() {
        // L'adresse de retour est empilée avant le saut (B.3).
        let mut turn = Turn::new(0);
        for _ in 0..16 {
            turn.calls.push(0).unwrap();
        }
        let program = program(&[], &[0x00]);
        let mut mem = [0; MEM_CELLS];
        let result = execute(
            &mut turn,
            &program,
            &mut mem,
            &mut NoCalls,
            Instruction::Call(100),
        );
        assert!(matches!(result, Err(Fault::CallStackOverflow)));
    }

    /// Un environnement qui note chaque question. Capteur `k` : `100 + k`, inconnu à partir de 14. `RAND` : -9.
    struct Recorder {
        calls: Vec<String>,
        act_answer: bool,
    }

    impl Environment for Recorder {
        fn sense(&mut self, k: u8) -> Result<i64, BadSensor> {
            self.calls.push(format!("SENSE {k}"));
            if k >= 14 {
                return Err(BadSensor);
            }
            Ok(100 + i64::from(k))
        }
        fn act(&mut self, kind: ActionKind, arg: i64) -> bool {
            self.calls.push(format!("{} {arg}", kind.name()));
            self.act_answer
        }
        fn rand(&mut self) -> i64 {
            self.calls.push("RAND".to_string());
            -9
        }
    }

    /// Exécute `code` avec un budget de 1000, et rend le résultat et les questions posées.
    fn run_recorded(code: &[u8], act_answer: bool) -> (TurnResult, Vec<String>) {
        let mut env = Recorder {
            calls: Vec::new(),
            act_answer,
        };
        let mut mem = [0; MEM_CELLS];
        let result = run_turn(&program(&[], code), &mut mem, 1000, &mut env);
        (result, env.calls)
    }

    #[test]
    fn trace_garde_l_ordre_des_valeurs() {
        // PUSHI16 1, TRACE, PUSHI16 2, TRACE, HALT.
        let (result, _) = run_recorded(&[0x02, 0, 1, 0xF0, 0x02, 0, 2, 0xF0, 0x00], true);
        assert_eq!((result.fault, result.trace), (None, vec![1, 2]));
    }

    #[test]
    fn la_trace_survit_a_une_faute() {
        // Le second TRACE trouve une pile vide.
        let (result, _) = run_recorded(&[0x02, 0, 1, 0xF0, 0xF0], true);
        assert_eq!(result.fault, Some(Fault::StackUnderflow));
        assert_eq!(result.trace, vec![1]);
    }

    #[test]
    fn gas_empile_le_reste_apres_son_propre_cout() {
        // L'exemple de B.7 : GAS en pc = 0 avec un budget de 1000 donne 998.
        let (result, _) = run_recorded(&[0x71, 0xF0, 0x00], true);
        assert_eq!(result.trace, vec![998]);
    }

    #[test]
    fn sense_et_rand_empilent_la_reponse() {
        // SENSE 7, TRACE, RAND, TRACE, HALT.
        let (result, calls) = run_recorded(&[0x60, 7, 0xF0, 0x70, 0xF0, 0x00], true);
        assert_eq!(result.trace, vec![107, -9]);
        assert_eq!(calls, ["SENSE 7", "RAND"]);
    }

    #[test]
    fn un_capteur_inconnu_est_demande_puis_faute() {
        let (result, calls) = run_recorded(&[0x60, 200, 0x00], true);
        assert_eq!(result.fault, Some(Fault::BadSensor));
        assert_eq!(result.gas_used, 8);
        assert_eq!(calls, ["SENSE 200"]);
    }

    #[test]
    fn act_transmet_son_argument_et_empile_son_issue() {
        // PUSHI16 -5, ACT 2 (DROP), TRACE, HALT.
        let code = [0x02, 0xFF, 0xFB, 0x61, 2, 0xF0, 0x00];
        let (success, calls) = run_recorded(&code, true);
        assert_eq!((success.fault, success.trace), (None, vec![1]));
        assert_eq!(calls, ["DROP -5"]);
        let (failure, _) = run_recorded(&code, false);
        assert_eq!((failure.fault, failure.trace), (None, vec![0]));
    }

    #[test]
    fn un_second_act_faute_meme_si_le_premier_a_echoue() {
        // PUSHI16 0, ACT 0, ACT 0 : l'issue du premier sert d'argument au second.
        let (result, calls) = run_recorded(&[0x02, 0, 0, 0x61, 0, 0x61, 0], false);
        assert_eq!(result.fault, Some(Fault::AlreadyActed));
        assert_eq!(calls, ["MOVE 0"]);
    }

    #[test]
    fn les_fautes_de_act_suivent_l_ordre_de_d010() {
        // Pile vide et genre inconnu : BadAction, sans question.
        let (result, calls) = run_recorded(&[0x61, 4], true);
        assert_eq!(result.fault, Some(Fault::BadAction));
        assert!(calls.is_empty());
        // Genre connu, pile vide : StackUnderflow, sans question.
        let (result, calls) = run_recorded(&[0x61, 0], true);
        assert_eq!(result.fault, Some(Fault::StackUnderflow));
        assert!(calls.is_empty());
        // Après un premier ACT dont l'issue est retirée : un genre inconnu passe avant AlreadyActed, qui passe avant
        // la pile vide.
        let (result, _) = run_recorded(&[0x02, 0, 0, 0x61, 0, 0x03, 0x61, 4], true);
        assert_eq!(result.fault, Some(Fault::BadAction));
        let (result, _) = run_recorded(&[0x02, 0, 0, 0x61, 0, 0x03, 0x61, 0], true);
        assert_eq!(result.fault, Some(Fault::AlreadyActed));
    }

    #[test]
    fn sur_une_pile_pleine_sense_et_rand_ne_posent_pas_de_question() {
        // Interprétation de D-010. Le dernier cas vérifie qu'ACT, lui, passe : il dépile avant d'empiler (E.4).
        let full = [0x02, 0, 1].repeat(64);
        let (result, calls) = run_recorded(&[full.as_slice(), &[0x60, 0]].concat(), true);
        assert_eq!(result.fault, Some(Fault::StackOverflow));
        assert!(calls.is_empty());
        let (result, calls) = run_recorded(&[full.as_slice(), &[0x70]].concat(), true);
        assert_eq!(result.fault, Some(Fault::StackOverflow));
        assert!(calls.is_empty());
        let (result, calls) = run_recorded(&[full.as_slice(), &[0x61, 1, 0x00]].concat(), true);
        assert_eq!(result.fault, None);
        assert_eq!(calls, ["TAKE 1"]);
    }

    #[test]
    fn l_action_est_de_nouveau_permise_au_tour_suivant() {
        // PUSHI16 0, ACT 0, HALT, deux fois de suite.
        let program = program(&[], &[0x02, 0, 0, 0x61, 0, 0x00]);
        let mut mem = [0; MEM_CELLS];
        let mut env = Recorder {
            calls: Vec::new(),
            act_answer: true,
        };
        for _ in 0..2 {
            let result = run_turn(&program, &mut mem, 1000, &mut env);
            assert_eq!(result.fault, None);
        }
        assert_eq!(env.calls, ["MOVE 0", "MOVE 0"]);
    }

    #[test]
    fn le_tampon_de_trace_ne_grandit_jamais() {
        // JUMPDEST, GAS, TRACE, JMP -6 : trace en boucle jusqu'à épuisement du gaz.
        let code = [0x43, 0x71, 0xF0, 0x40, 0xFF, 0xFA];
        let mut turn = Turn::new(1000);
        let reserved = turn.trace.capacity();
        let program = program(&[], &code);
        let mut mem = [0; MEM_CELLS];
        while let Ok(true) = step(&mut turn, &program, &mut mem, &mut NoCalls) {}
        assert!(turn.trace.len() > 100);
        assert_eq!(turn.trace.capacity(), reserved);
    }
}
