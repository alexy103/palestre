//! Décodage d'une instruction à un `pc` donné (B.2, étapes 1 à 3 ; table de B.3).
//!
//! Le code n'est pas découpé en liste d'instructions au chargement : un saut peut atterrir au milieu d'un opérande,
//! pourvu que l'octet visé vaille `0x43` (A.3). On décode donc à la demande, à partir de n'importe quel octet.

use crate::bytes::{read_i16, read_u8, read_u16};
use crate::fault::Fault;

/// Une instruction de B.3, avec son opérande éventuel. Les noms suivent les mnémoniques de B.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    Halt,
    Const(u16),
    PushI16(i16),
    Drop,
    Dup,
    Swap,
    Over,
    Rot,
    ConstX,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,
    Eq,
    Lt,
    Gt,
    Not,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    BNot,
    Sar,
    LoadX,
    StoreX,
    Load(u8),
    Store(u8),
    Jmp(i16),
    Jz(i16),
    Jnz(i16),
    JumpDest,
    JmpX,
    Call(i16),
    Return,
    CallX,
    Sense(u8),
    Act(u8),
    Rand,
    Gas,
    Trace,
}

impl Instruction {
    /// Taille en octets : l'opcode plus son opérande. C'est de combien `pc` avance (B.2, étape 6), et la base du
    /// calcul des sauts relatifs (B.4).
    pub fn size(&self) -> usize {
        match self {
            // opérande u16 ou i16
            Instruction::Const(_)
            | Instruction::PushI16(_)
            | Instruction::Jmp(_)
            | Instruction::Jz(_)
            | Instruction::Jnz(_)
            | Instruction::Call(_) => 3,
            // opérande u8
            Instruction::Load(_)
            | Instruction::Store(_)
            | Instruction::Sense(_)
            | Instruction::Act(_) => 2,
            // sans opérande
            _ => 1,
        }
    }
}

/// Décode l'instruction qui commence à `pc`. Les fautes suivent l'ordre de B.2 :
/// 1. `pc >= code_len` ⇒ `PcOutOfRange` ;
/// 2. opcode inconnu ⇒ `BadOpcode` ;
/// 3. opérande qui dépasse la fin du code ⇒ `Truncated`.
pub fn decode(code: &[u8], pc: usize) -> Result<Instruction, Fault> {
    // Étape 1.
    let opcode = match read_u8(code, pc) {
        Some(opcode) => opcode,
        None => return Err(Fault::PcOutOfRange),
    };

    // Étape 2, puis étape 3 : l'opérande n'est lu que pour un opcode connu, donc `BadOpcode` passe avant
    // `Truncated`.
    let operand_at = pc + 1;
    let instruction = match opcode {
        0x00 => Instruction::Halt,
        0x01 => Instruction::Const(operand_u16(code, operand_at)?),
        0x02 => Instruction::PushI16(operand_i16(code, operand_at)?),
        0x03 => Instruction::Drop,
        0x04 => Instruction::Dup,
        0x05 => Instruction::Swap,
        0x06 => Instruction::Over,
        0x07 => Instruction::Rot,
        0x08 => Instruction::ConstX,
        0x10 => Instruction::Add,
        0x11 => Instruction::Sub,
        0x12 => Instruction::Mul,
        0x13 => Instruction::Div,
        0x14 => Instruction::Mod,
        0x15 => Instruction::Neg,
        0x20 => Instruction::Eq,
        0x21 => Instruction::Lt,
        0x22 => Instruction::Gt,
        0x23 => Instruction::Not,
        0x24 => Instruction::And,
        0x25 => Instruction::Or,
        0x26 => Instruction::Xor,
        0x27 => Instruction::Shl,
        0x28 => Instruction::Shr,
        0x29 => Instruction::BNot,
        0x2D => Instruction::Sar,
        0x30 => Instruction::LoadX,
        0x31 => Instruction::StoreX,
        0x32 => Instruction::Load(operand_u8(code, operand_at)?),
        0x33 => Instruction::Store(operand_u8(code, operand_at)?),
        0x40 => Instruction::Jmp(operand_i16(code, operand_at)?),
        0x41 => Instruction::Jz(operand_i16(code, operand_at)?),
        0x42 => Instruction::Jnz(operand_i16(code, operand_at)?),
        0x43 => Instruction::JumpDest,
        0x44 => Instruction::JmpX,
        0x50 => Instruction::Call(operand_i16(code, operand_at)?),
        0x51 => Instruction::Return,
        0x52 => Instruction::CallX,
        0x60 => Instruction::Sense(operand_u8(code, operand_at)?),
        0x61 => Instruction::Act(operand_u8(code, operand_at)?),
        0x70 => Instruction::Rand,
        0x71 => Instruction::Gas,
        0xF0 => Instruction::Trace,
        _ => return Err(Fault::BadOpcode),
    };
    Ok(instruction)
}

/// Opérande `u8` à `at`, ou `Truncated` s'il dépasse la fin du code.
fn operand_u8(code: &[u8], at: usize) -> Result<u8, Fault> {
    match read_u8(code, at) {
        Some(value) => Ok(value),
        None => Err(Fault::Truncated),
    }
}

/// Opérande `u16` gros-boutiste à `at`, ou `Truncated`.
fn operand_u16(code: &[u8], at: usize) -> Result<u16, Fault> {
    match read_u16(code, at) {
        Some(value) => Ok(value),
        None => Err(Fault::Truncated),
    }
}

/// Opérande `i16` gros-boutiste à `at`, ou `Truncated`.
fn operand_i16(code: &[u8], at: usize) -> Result<i16, Fault> {
    match read_i16(code, at) {
        Some(value) => Ok(value),
        None => Err(Fault::Truncated),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_chaque_opcode_de_b3() {
        // (octets, instruction attendue) pour les 43 opcodes de B.3 ; les opérandes valent 0x0102 ou 0x01.
        let table: [(&[u8], Instruction); 43] = [
            (&[0x00], Instruction::Halt),
            (&[0x01, 0x01, 0x02], Instruction::Const(0x0102)),
            (&[0x02, 0x01, 0x02], Instruction::PushI16(0x0102)),
            (&[0x03], Instruction::Drop),
            (&[0x04], Instruction::Dup),
            (&[0x05], Instruction::Swap),
            (&[0x06], Instruction::Over),
            (&[0x07], Instruction::Rot),
            (&[0x08], Instruction::ConstX),
            (&[0x10], Instruction::Add),
            (&[0x11], Instruction::Sub),
            (&[0x12], Instruction::Mul),
            (&[0x13], Instruction::Div),
            (&[0x14], Instruction::Mod),
            (&[0x15], Instruction::Neg),
            (&[0x20], Instruction::Eq),
            (&[0x21], Instruction::Lt),
            (&[0x22], Instruction::Gt),
            (&[0x23], Instruction::Not),
            (&[0x24], Instruction::And),
            (&[0x25], Instruction::Or),
            (&[0x26], Instruction::Xor),
            (&[0x27], Instruction::Shl),
            (&[0x28], Instruction::Shr),
            (&[0x29], Instruction::BNot),
            (&[0x2D], Instruction::Sar),
            (&[0x30], Instruction::LoadX),
            (&[0x31], Instruction::StoreX),
            (&[0x32, 0x01], Instruction::Load(1)),
            (&[0x33, 0x01], Instruction::Store(1)),
            (&[0x40, 0x01, 0x02], Instruction::Jmp(0x0102)),
            (&[0x41, 0x01, 0x02], Instruction::Jz(0x0102)),
            (&[0x42, 0x01, 0x02], Instruction::Jnz(0x0102)),
            (&[0x43], Instruction::JumpDest),
            (&[0x44], Instruction::JmpX),
            (&[0x50, 0x01, 0x02], Instruction::Call(0x0102)),
            (&[0x51], Instruction::Return),
            (&[0x52], Instruction::CallX),
            (&[0x60, 0x01], Instruction::Sense(1)),
            (&[0x61, 0x01], Instruction::Act(1)),
            (&[0x70], Instruction::Rand),
            (&[0x71], Instruction::Gas),
            (&[0xF0], Instruction::Trace),
        ];
        for (code, attendue) in table {
            assert_eq!(decode(code, 0), Ok(attendue), "octets {code:02x?}");
            assert_eq!(attendue.size(), code.len(), "taille de {attendue:?}");
        }
    }

    #[test]
    fn exactement_43_opcodes_sont_connus() {
        // Tout autre octet est BadOpcode (B.3). On donne deux octets d'opérande pour ne jamais tomber sur Truncated.
        let mut connus = 0;
        for opcode in 0..=255u8 {
            match decode(&[opcode, 0, 0], 0) {
                Ok(_) => connus += 1,
                Err(fault) => assert_eq!(fault, Fault::BadOpcode, "opcode {opcode:#04x}"),
            }
        }
        assert_eq!(connus, 43);
    }

    #[test]
    fn les_operandes_signes_sont_etendus() {
        assert_eq!(decode(&[0x02, 0xFF, 0xFE], 0), Ok(Instruction::PushI16(-2)));
        assert_eq!(
            decode(&[0x40, 0x80, 0x00], 0),
            Ok(Instruction::Jmp(i16::MIN))
        );
        // CONST porte un u16 : le même motif n'est pas négatif.
        assert_eq!(
            decode(&[0x01, 0xFF, 0xFE], 0),
            Ok(Instruction::Const(0xFFFE))
        );
    }

    #[test]
    fn pc_a_la_fin_du_code_est_pc_out_of_range() {
        assert_eq!(decode(&[0x00], 1), Err(Fault::PcOutOfRange));
        assert_eq!(decode(&[0x00], usize::MAX), Err(Fault::PcOutOfRange));
        assert_eq!(decode(&[], 0), Err(Fault::PcOutOfRange));
    }

    #[test]
    fn un_operande_coupe_est_truncated() {
        assert_eq!(decode(&[0x02, 0x00], 0), Err(Fault::Truncated));
        assert_eq!(decode(&[0x02], 0), Err(Fault::Truncated));
        assert_eq!(decode(&[0x32], 0), Err(Fault::Truncated));
        assert_eq!(decode(&[0x00, 0x40, 0x00], 1), Err(Fault::Truncated));
    }

    #[test]
    fn bad_opcode_passe_avant_truncated() {
        // B.2 : l'étape 2 (opcode) précède l'étape 3 (opérande).
        assert_eq!(decode(&[0x09], 0), Err(Fault::BadOpcode));
        assert_eq!(decode(&[0x00, 0xFF], 1), Err(Fault::BadOpcode));
    }

    #[test]
    fn decode_au_milieu_d_un_operande() {
        // PUSHI16 67 : son octet de poids faible vaut 0x43. Décodé à partir de là, c'est un JUMPDEST (A.3).
        let code = [0x02, 0x00, 0x43, 0x00];
        assert_eq!(decode(&code, 0), Ok(Instruction::PushI16(67)));
        assert_eq!(decode(&code, 2), Ok(Instruction::JumpDest));
    }

    #[test]
    fn aucun_octet_a_aucune_position_ne_panique() {
        // Invariant 5 : pour chaque octet, en dernière position ou suivi d'un octet, decode rend une valeur.
        for opcode in 0..=255u8 {
            let _ = decode(&[opcode], 0);
            let _ = decode(&[opcode, 0xFF], 0);
            let _ = decode(&[0xFF, opcode], 1);
        }
    }
}
