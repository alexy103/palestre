//! Le coût en gaz de chaque instruction (D.1, table de B.3).

use pbc::Instruction;

/// Le gaz à prélever avant d'exécuter `instruction` (B.2, étape 4).
///
/// Le `match` cite toutes les instructions, sans cas `_` : si une version 2 en ajoute une (H.2), le compilateur
/// signale le coût manquant (D-010).
pub fn gas_cost(instruction: Instruction) -> u16 {
    match instruction {
        Instruction::Halt => 0,

        Instruction::Const(_)
        | Instruction::PushI16(_)
        | Instruction::Drop
        | Instruction::Dup
        | Instruction::Swap
        | Instruction::Over
        | Instruction::Rot
        | Instruction::JumpDest
        | Instruction::Trace => 1,

        Instruction::ConstX
        | Instruction::Add
        | Instruction::Sub
        | Instruction::Mul
        | Instruction::Neg
        | Instruction::Eq
        | Instruction::Lt
        | Instruction::Gt
        | Instruction::Not
        | Instruction::And
        | Instruction::Or
        | Instruction::BNot
        | Instruction::Jmp(_)
        | Instruction::Jz(_)
        | Instruction::Jnz(_)
        | Instruction::Gas => 2,

        Instruction::Shl | Instruction::Load(_) | Instruction::JmpX => 3,

        Instruction::Xor | Instruction::LoadX | Instruction::Store(_) | Instruction::Return => 4,

        Instruction::StoreX | Instruction::Rand => 5,

        Instruction::Shr | Instruction::Sar | Instruction::Call(_) => 6,

        Instruction::Div | Instruction::Mod | Instruction::CallX => 7,

        Instruction::Sense(_) => 8,

        Instruction::Act(_) => 12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La table de B.3, recopiée ligne à ligne : (opcode, gaz).
    const SPEC_TABLE: [(u8, u16); 43] = [
        (0x00, 0),
        (0x01, 1),
        (0x02, 1),
        (0x03, 1),
        (0x04, 1),
        (0x05, 1),
        (0x06, 1),
        (0x07, 1),
        (0x08, 2),
        (0x10, 2),
        (0x11, 2),
        (0x12, 2),
        (0x13, 7),
        (0x14, 7),
        (0x15, 2),
        (0x20, 2),
        (0x21, 2),
        (0x22, 2),
        (0x23, 2),
        (0x24, 2),
        (0x25, 2),
        (0x26, 4),
        (0x27, 3),
        (0x28, 6),
        (0x29, 2),
        (0x2D, 6),
        (0x30, 4),
        (0x31, 5),
        (0x32, 3),
        (0x33, 4),
        (0x40, 2),
        (0x41, 2),
        (0x42, 2),
        (0x43, 1),
        (0x44, 3),
        (0x50, 6),
        (0x51, 4),
        (0x52, 7),
        (0x60, 8),
        (0x61, 12),
        (0x70, 5),
        (0x71, 2),
        (0xF0, 1),
    ];

    #[test]
    fn chaque_cout_est_celui_de_la_table_b3() {
        for (opcode, expected) in SPEC_TABLE {
            // Deux octets nuls après l'opcode : assez pour n'importe quel opérande.
            let instruction = pbc::decode(&[opcode, 0, 0], 0).unwrap();
            assert_eq!(gas_cost(instruction), expected, "opcode {opcode:#04x}");
        }
    }
}
