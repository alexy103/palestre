//! Les calculs qui ont une règle particulière : division, reste et décalages (§0, B.6).
//!
//! Ce sont des fonctions pures : elles ne connaissent ni la pile ni le gaz. Les autres opérations (addition, et bit à
//! bit…) tiennent en une ligne et sont directement dans `turn.rs`.

use pbc::Fault;

/// `a / b`, tronqué vers zéro. `i64::MIN / -1` vaut `i64::MIN` (§0) : `wrapping_div` évite le dépassement.
pub fn div(a: i64, b: i64) -> Result<i64, Fault> {
    if b == 0 {
        return Err(Fault::DivByZero);
    }
    Ok(a.wrapping_div(b))
}

/// `a % b`, du signe de `a`. `i64::MIN % -1` vaut `0` (§0).
pub fn modulo(a: i64, b: i64) -> Result<i64, Fault> {
    if b == 0 {
        return Err(Fault::DivByZero);
    }
    Ok(a.wrapping_rem(b))
}

/// Un compte de décalage utilisable : de 0 à 63 bits (B.6).
fn is_valid_shift(n: i64) -> bool {
    (0..=63).contains(&n)
}

/// Décalage logique à gauche. Un compte hors de `0..=63` rend `0`, jamais une faute (B.6).
pub fn shl(a: i64, n: i64) -> i64 {
    if !is_valid_shift(n) {
        return 0;
    }
    ((a as u64) << n) as i64
}

/// Décalage logique à droite : on passe par `u64` pour que des zéros entrent à gauche, et non le signe (B.6).
pub fn shr(a: i64, n: i64) -> i64 {
    if !is_valid_shift(n) {
        return 0;
    }
    ((a as u64) >> n) as i64
}

/// Décalage arithmétique à droite : sur un `i64`, `>>` propage le signe. Hors de `0..=63`, il ne reste que le signe :
/// `0` ou `-1` (B.6).
pub fn sar(a: i64, n: i64) -> i64 {
    if !is_valid_shift(n) {
        if a < 0 {
            return -1;
        }
        return 0;
    }
    a >> n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_division_tronque_vers_zero() {
        assert_eq!(div(7, 2), Ok(3));
        assert_eq!(div(-7, 2), Ok(-3));
        assert_eq!(div(7, -2), Ok(-3));
    }

    #[test]
    fn le_reste_porte_le_signe_du_dividende() {
        assert_eq!(modulo(7, 3), Ok(1));
        assert_eq!(modulo(-7, 3), Ok(-1));
        assert_eq!(modulo(7, -3), Ok(1));
    }

    #[test]
    fn diviser_par_zero_est_une_faute() {
        assert_eq!(div(1, 0), Err(Fault::DivByZero));
        assert_eq!(modulo(1, 0), Err(Fault::DivByZero));
    }

    #[test]
    fn le_plus_petit_entier_divise_par_moins_un_ne_panique_pas() {
        assert_eq!(div(i64::MIN, -1), Ok(i64::MIN));
        assert_eq!(modulo(i64::MIN, -1), Ok(0));
    }

    #[test]
    fn shl_et_shr_sont_logiques() {
        assert_eq!(shl(1, 4), 16);
        assert_eq!(shl(1, 63), i64::MIN);
        assert_eq!(shr(16, 4), 1);
        assert_eq!(shr(-1, 1), i64::MAX); // exemple de B.6
        assert_eq!(shr(-1, 63), 1);
        assert_eq!(shr(-1, 0), -1);
    }

    #[test]
    fn sar_propage_le_signe() {
        // Exemples de B.6.
        assert_eq!(sar(-1, 1), -1);
        assert_eq!(sar(-7, 1), -4);
        assert_eq!(sar(-1, 63), -1);
        assert_eq!(sar(7, 1), 3);
    }

    #[test]
    fn un_compte_hors_de_0_a_63_ne_faute_pas() {
        for n in [-1, 64, i64::MIN, i64::MAX] {
            assert_eq!(shl(-5, n), 0);
            assert_eq!(shr(-5, n), 0);
            assert_eq!(sar(-5, n), -1);
            assert_eq!(sar(5, n), 0);
        }
    }
}
