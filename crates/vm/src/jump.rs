//! Où un saut a le droit d'atterrir (B.4), et la pile des adresses de retour (B.1).

use pbc::Fault;

/// Nombre d'adresses de retour que peut contenir la pile d'appels (B.1).
pub const CALL_STACK_SIZE: usize = 16;

/// L'octet que doit porter toute cible de saut (B.4).
const JUMPDEST: u8 = 0x43;

/// Vérifie une cible **absolue** et la rend, ou rend `BadJump` (B.4). On regarde seulement l'octet visé : il peut se
/// trouver au milieu d'un opérande (A.3).
pub fn absolute_target(code: &[u8], target: i64) -> Result<usize, Fault> {
    let index = match usize::try_from(target) {
        Ok(index) => index,
        Err(_) => return Err(Fault::BadJump), // cible négative
    };
    // `get` rend `None` si la cible est hors du code : les deux conditions de B.4 tiennent dans ce test.
    if code.get(index) == Some(&JUMPDEST) {
        Ok(index)
    } else {
        Err(Fault::BadJump)
    }
}

/// Calcule puis vérifie la cible d'un saut **relatif**. Le déplacement `d` part de l'instruction **suivante**, à
/// l'adresse `next_pc`, et non de l'instruction de saut (B.4).
pub fn relative_target(code: &[u8], next_pc: usize, d: i16) -> Result<usize, Fault> {
    // `next_pc` vaut au plus 65535 + 3 : la conversion et l'addition ne peuvent pas déborder.
    absolute_target(code, next_pc as i64 + i64::from(d))
}

/// La pile d'appels : même construction que la pile de données, avec ses propres fautes.
pub struct CallStack {
    addresses: [usize; CALL_STACK_SIZE],
    len: usize,
}

impl CallStack {
    pub fn new() -> CallStack {
        CallStack {
            addresses: [0; CALL_STACK_SIZE],
            len: 0,
        }
    }

    /// Empile une adresse de retour, ou rend `CallStackOverflow` au 17e appel imbriqué.
    pub fn push(&mut self, address: usize) -> Result<(), Fault> {
        match self.addresses.get_mut(self.len) {
            Some(slot) => {
                *slot = address;
                self.len += 1;
                Ok(())
            }
            None => Err(Fault::CallStackOverflow),
        }
    }

    /// Dépile la dernière adresse de retour, ou rend `CallStackUnderflow` s'il n'y en a pas.
    pub fn pop(&mut self) -> Result<usize, Fault> {
        if self.len == 0 {
            return Err(Fault::CallStackUnderflow);
        }
        self.len -= 1;
        match self.addresses.get(self.len) {
            Some(address) => Ok(*address),
            None => Err(Fault::CallStackUnderflow), // ne peut pas arriver, comme dans `Stack::pop`
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_cible_doit_porter_jumpdest() {
        let code = [0x00, 0x43, 0x03];
        assert_eq!(absolute_target(&code, 1), Ok(1));
        assert_eq!(absolute_target(&code, 0), Err(Fault::BadJump));
        assert_eq!(absolute_target(&code, 2), Err(Fault::BadJump));
    }

    #[test]
    fn une_cible_hors_du_code_est_un_badjump() {
        let code = [0x43];
        for target in [-1, 1, i64::MIN, i64::MAX] {
            assert_eq!(absolute_target(&code, target), Err(Fault::BadJump));
        }
    }

    #[test]
    fn un_saut_relatif_part_de_l_instruction_suivante() {
        // JMP en 0 (3 octets) : l'instruction suivante est en 3. Deux JUMPDEST, en 3 et en 4.
        let code = [0x40, 0, 0, 0x43, 0x43];
        assert_eq!(relative_target(&code, 3, 0), Ok(3));
        assert_eq!(relative_target(&code, 3, 1), Ok(4));
        assert_eq!(relative_target(&code, 3, 2), Err(Fault::BadJump));
        assert_eq!(relative_target(&code, 3, -4), Err(Fault::BadJump));
    }

    #[test]
    fn la_pile_d_appels_accepte_16_adresses() {
        let mut calls = CallStack::new();
        assert_eq!(calls.pop(), Err(Fault::CallStackUnderflow));
        for address in 0..16 {
            assert_eq!(calls.push(address), Ok(()));
        }
        assert_eq!(calls.push(16), Err(Fault::CallStackOverflow));
        assert_eq!(calls.pop(), Ok(15));
    }
}
