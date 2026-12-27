//! What a link proves itself with. The workspace is told the hash alone: it can recognize the link and never say it.

use sha2::{Digest, Sha256};

/// 32 random bytes in hexadecimal, and the hash of that text in the same form.
pub fn pair() -> (String, String) {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the system gives random bytes");
    let token = hex(&bytes);
    let hash = hex(&Sha256::digest(token.as_bytes()));
    (token, hash)
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_that_of_the_text() {
        assert_eq!(
            hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let ((one, hash), (two, _)) = (pair(), pair());
        assert!(one.len() == 64 && hash.len() == 64 && one != two && one != hash);
        assert_eq!(hash, hex(&Sha256::digest(one.as_bytes())));
    }
}
