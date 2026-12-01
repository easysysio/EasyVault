// =============================================================================
// crypto/ecdh.rs — X25519 keypair generation and shared-secret derivation
//
// Vault keys are distributed per-user by encrypting them under an X25519 ECDH
// shared secret. A user encrypts to themselves (self-ECDH) when they own a
// vault, or to another user's public key when granting access.
// =============================================================================

use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use super::KEY_LEN;

/// Length of an X25519 public or private key in bytes.
pub const X25519_LEN: usize = 32;

/// A freshly generated X25519 keypair (raw bytes, ready to store/seal).
pub struct Keypair {
    pub public: [u8; X25519_LEN],
    pub private: Zeroizing<[u8; X25519_LEN]>,
}

// ─────────────────────────────────────────────────────────────────────────────
// generate_keypair
// Create a new X25519 keypair using the OS CSPRNG.
// ─────────────────────────────────────────────────────────────────────────────
pub fn generate_keypair() -> Keypair {
    let private = Zeroizing::new(super::random_key());
    let public = PublicKey::from(&StaticSecret::from(*private));
    Keypair {
        public: public.to_bytes(),
        private,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// shared_secret
// Derive the 32-byte ECDH shared secret between `private` and `public`.
// Self-ECDH (own private + own public) is the owner's vault-key wrapping path.
// ─────────────────────────────────────────────────────────────────────────────
pub fn shared_secret(
    private: &[u8; X25519_LEN],
    public: &[u8; X25519_LEN],
) -> Zeroizing<[u8; KEY_LEN]> {
    let secret = StaticSecret::from(*private);
    let public = PublicKey::from(*public);
    let shared = secret.diffie_hellman(&public);
    Zeroizing::new(shared.to_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecdh_is_symmetric() {
        let a = generate_keypair();
        let b = generate_keypair();
        let ab = shared_secret(&a.private, &b.public);
        let ba = shared_secret(&b.private, &a.public);
        assert_eq!(ab.as_ref(), ba.as_ref());
    }

    #[test]
    fn self_ecdh_is_stable() {
        let a = generate_keypair();
        let s1 = shared_secret(&a.private, &a.public);
        let s2 = shared_secret(&a.private, &a.public);
        assert_eq!(s1.as_ref(), s2.as_ref());
    }

    /// RFC 7748 vectors (sections 5.2 and 6.1). Stored vault keys are sealed
    /// under these shared secrets, so an upgrade must never change the output.
    #[test]
    fn matches_rfc7748_vectors() {
        let decode = |h: &str| -> [u8; X25519_LEN] {
            std::array::from_fn(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
        };
        // (private key, peer public key, shared secret)
        let vectors = [
            (
                "a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4",
                "e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c",
                "c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552",
            ),
            (
                "4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d",
                "e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493",
                "95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957",
            ),
            (
                "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb",
                "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a",
                "4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742",
            ),
        ];
        for (private, public, shared) in vectors {
            assert_eq!(*shared_secret(&decode(private), &decode(public)), decode(shared), "{private}");
        }

        // Public key derivation.
        let private = StaticSecret::from(decode(vectors[2].0));
        let public = decode("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
        assert_eq!(PublicKey::from(&private).to_bytes(), public);
    }

    #[test]
    fn different_pairs_differ() {
        let a = generate_keypair();
        let b = generate_keypair();
        let c = generate_keypair();
        let ab = shared_secret(&a.private, &b.public);
        let ac = shared_secret(&a.private, &c.public);
        assert_ne!(ab.as_ref(), ac.as_ref());
    }
}
