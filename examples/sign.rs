#[cfg(windows)]
#[allow(dead_code)]
#[path = "../src/native.rs"]
mod native;
#[cfg(windows)]
#[path = "../src/signature.rs"]
mod signature;

#[cfg(not(windows))]
fn main() {
    eprintln!("The signing key uses Windows DPAPI.");
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    use std::{
        fs::{self, File},
        io::Write,
        path::PathBuf,
    };
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    match args.as_slice() {
        [secret, public] => {
            let der = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("OS randomness");
            let key = Ed25519KeyPair::from_pkcs8(der.as_ref()).unwrap();
            let protected = native::protect(der.as_ref(), true)?;
            File::create_new(secret)?.write_all(&protected)?;
            File::create_new(public)?.write_all(key.public_key().as_ref())
        }
        [secret, public, exe, out] => {
            let der = native::protect(&fs::read(secret)?, false)?;
            let key = Ed25519KeyPair::from_pkcs8(&der).expect("invalid key");
            let bytes = fs::read(exe)?;
            let version = env!("CARGO_PKG_VERSION");
            let sig = key.sign(&signature::payload(version, &bytes));
            assert!(signature::valid(
                &fs::read(public)?,
                version,
                &bytes,
                sig.as_ref()
            ));
            File::create_new(out)?.write_all(sig.as_ref())
        }
        _ => Err(std::io::Error::other(
            "sign <secret.dpapi> <public.key> [Nuvra.exe Nuvra.exe.sig]",
        )),
    }
}
