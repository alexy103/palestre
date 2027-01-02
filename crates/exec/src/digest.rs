//! L'empreinte SHA-256 d'un programme, telle que `SESSION` la rend (K.3, K.4).

use sha2::{Digest, Sha256};

/// L'empreinte SHA-256 de `bytes`, en hexadécimal **minuscule** sur 64 caractères (§0).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    let mut text = String::with_capacity(64);
    for byte in hash {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empreinte_de_la_chaine_vide() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn empreinte_de_abc() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn l_empreinte_fait_64_caracteres_minuscules() {
        let text = sha256_hex(&[0xFF; 1000]);
        assert_eq!(text.len(), 64);
        assert!(
            text.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
    }

    #[test]
    fn un_octet_de_plus_change_l_empreinte() {
        assert_ne!(sha256_hex(&[1, 2, 3]), sha256_hex(&[1, 2, 3, 0]));
    }
}
