use ring::{digest, signature};

pub fn payload(version: &str, bytes: &[u8]) -> Vec<u8> {
    let mut data = format!("Nuvra-Windows-x64/v{version}\n").into_bytes();
    data.extend_from_slice(digest::digest(&digest::SHA256, bytes).as_ref());
    data
}

pub fn valid(key: &[u8], version: &str, bytes: &[u8], sig: &[u8]) -> bool {
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(&payload(version, bytes), sig)
        .is_ok()
}

#[test]
fn binds_bytes_and_version() {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let key = Ed25519KeyPair::from_seed_unchecked(&[3; 32]).unwrap();
    let signed = key.sign(&payload("1.0.1", b"test"));
    let verify =
        |version, bytes: &[u8]| valid(key.public_key().as_ref(), version, bytes, signed.as_ref());
    assert!(verify("1.0.1", b"test"));
    assert!(!verify("1.0.0", b"test"));
    assert!(!verify("1.0.1", b"changed"));
}
