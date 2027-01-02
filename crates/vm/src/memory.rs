//! La mémoire d'un agent : 256 cellules `i64` (B.1). Elle appartient à l'appelant, la VM la lit et l'écrit (D-010).

use pbc::Fault;

use crate::MEM_CELLS;

/// Transforme une adresse dépilée en indice, ou rend `OutOfBounds` si elle est négative. La borne haute est vérifiée
/// par `get` et `get_mut`, qui rendent `None` à partir de 256.
fn cell_index(addr: i64) -> Result<usize, Fault> {
    match usize::try_from(addr) {
        Ok(index) => Ok(index),
        Err(_) => Err(Fault::OutOfBounds),
    }
}

/// Lit `mem[addr]`.
pub fn read_cell(mem: &[i64; MEM_CELLS], addr: i64) -> Result<i64, Fault> {
    match mem.get(cell_index(addr)?) {
        Some(value) => Ok(*value),
        None => Err(Fault::OutOfBounds),
    }
}

/// Écrit `value` dans `mem[addr]`.
pub fn write_cell(mem: &mut [i64; MEM_CELLS], addr: i64, value: i64) -> Result<(), Fault> {
    match mem.get_mut(cell_index(addr)?) {
        Some(cell) => {
            *cell = value;
            Ok(())
        }
        None => Err(Fault::OutOfBounds),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_relit_ce_qu_on_a_ecrit_aux_deux_bouts() {
        let mut mem = [0; MEM_CELLS];
        assert_eq!(write_cell(&mut mem, 0, 7), Ok(()));
        assert_eq!(write_cell(&mut mem, 255, -8), Ok(()));
        assert_eq!(read_cell(&mem, 0), Ok(7));
        assert_eq!(read_cell(&mem, 255), Ok(-8));
    }

    #[test]
    fn une_adresse_hors_de_0_a_255_est_une_faute() {
        let mut mem = [0; MEM_CELLS];
        for addr in [-1, 256, i64::MIN, i64::MAX] {
            assert_eq!(read_cell(&mem, addr), Err(Fault::OutOfBounds));
            assert_eq!(write_cell(&mut mem, addr, 1), Err(Fault::OutOfBounds));
        }
        assert_eq!(mem, [0; MEM_CELLS]);
    }
}
