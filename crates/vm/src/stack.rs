//! La pile de données : 64 emplacements `i64` (B.1).

use pbc::Fault;

/// Nombre d'emplacements de la pile de données (B.1).
pub const STACK_SIZE: usize = 64;

/// Un tableau de taille fixe et le nombre de valeurs qu'il contient : aucune allocation (sujet §3).
/// Les valeurs utiles sont `values[0..len]`, et le sommet est en `len - 1`.
pub struct Stack {
    values: [i64; STACK_SIZE],
    len: usize,
}

impl Stack {
    /// Une pile vide, comme au début de chaque tour (B.1).
    pub fn new() -> Stack {
        Stack {
            values: [0; STACK_SIZE],
            len: 0,
        }
    }

    /// Empile `value`, ou rend `StackOverflow` si les 64 emplacements sont pris.
    pub fn push(&mut self, value: i64) -> Result<(), Fault> {
        // `get_mut` rend `None` quand `len` vaut 64 : c'est exactement la pile pleine.
        match self.values.get_mut(self.len) {
            Some(slot) => {
                *slot = value;
                self.len += 1;
                Ok(())
            }
            None => Err(Fault::StackOverflow),
        }
    }

    /// `true` si les 64 emplacements sont pris.
    pub fn is_full(&self) -> bool {
        self.len == STACK_SIZE
    }

    /// Dépile le sommet, ou rend `StackUnderflow` si la pile est vide.
    pub fn pop(&mut self) -> Result<i64, Fault> {
        if self.len == 0 {
            return Err(Fault::StackUnderflow);
        }
        self.len -= 1;
        match self.values.get(self.len) {
            Some(value) => Ok(*value),
            // Ne peut pas arriver : `len` ne dépasse jamais 64. On rend une faute plutôt que de paniquer.
            None => Err(Fault::StackUnderflow),
        }
    }

    /// Dépile les deux opérandes d'une instruction `a b -- …` et les rend dans l'ordre d'écriture `(a, b)`.
    /// `b` est au sommet (B.3) : c'est donc lui qui sort en premier.
    pub fn pop_two(&mut self) -> Result<(i64, i64), Fault> {
        let b = self.pop()?;
        let a = self.pop()?;
        Ok((a, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_derniere_valeur_empilee_sort_en_premier() {
        let mut stack = Stack::new();
        assert_eq!(stack.push(1), Ok(()));
        assert_eq!(stack.push(2), Ok(()));
        assert_eq!(stack.pop(), Ok(2));
        assert_eq!(stack.pop(), Ok(1));
    }

    #[test]
    fn depiler_une_pile_vide_est_un_underflow() {
        let mut stack = Stack::new();
        assert_eq!(stack.pop(), Err(Fault::StackUnderflow));
    }

    #[test]
    fn pop_two_rend_le_sommet_en_second() {
        let mut stack = Stack::new();
        assert_eq!(stack.push(1), Ok(()));
        assert_eq!(stack.push(2), Ok(()));
        assert_eq!(stack.pop_two(), Ok((1, 2)));
    }

    #[test]
    fn la_pile_accepte_64_valeurs_et_refuse_la_65e() {
        let mut stack = Stack::new();
        for value in 0..64 {
            assert!(!stack.is_full());
            assert_eq!(stack.push(value), Ok(()));
        }
        assert!(stack.is_full());
        assert_eq!(stack.push(64), Err(Fault::StackOverflow));
        // Le refus n'a rien changé : le sommet est toujours la 64e valeur.
        assert_eq!(stack.pop(), Ok(63));
    }
}
