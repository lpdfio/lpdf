//! Build script — injects the trusted Ed25519 public key(s) and the release date (`build_release_date.rs`) at compile
//! time, and writes the table of the elements of a Cross Industry Invoice from FeRD's schema (`build_cii_schema.rs`).
//!
//! Reads the `LPDF_PUBLIC_KEY` environment variable, which must contain one or
//! more comma-separated 64-character lowercase hex strings (one per Ed25519
//! public key), and writes `$OUT_DIR/trusted_keys.rs`:
//!
//! ```rust
//! pub const TRUSTED_KEYS_WITH_KID: &[([u8; 8], [u8; 32])] = &[
//!     ([0x..], [0xab, 0xcd, ...]),
//! ];
//! ```
//!
//! Each entry is a `(fingerprint, key_bytes)` tuple.  The fingerprint is the
//! first 8 bytes of SHA-256(public_key_bytes), hex-encoded in tokens as `kid`.
//! Tokens must include a `kid` claim to resolve to the matching key; tokens
//! without `kid` are rejected as malformed.
//!
//! This file is `include!`d by `src/license.rs`. A release build takes the
//! key from the `LPDF_PUBLIC_KEY` secret, so no source file holds it.
//!
//! # Multiple keys / rotation
//!
//! Separate keys with commas: `LPDF_PUBLIC_KEY=<key1>,<key2>`.
//! During rotation: prepend the new key, redeploy, reissue tokens, then
//! remove the old key after the grace period and redeploy again.
//!
//! # Local development
//!
//! The Makefile sets `LPDF_PUBLIC_KEY` to the dev pair's public key
//! (`LPDF_DEV_PUBLIC_KEY`) when it is unset, so `make build-*` needs nothing
//! more. The local portal signs license keys with the dev pair's seed, so a
//! local engine accepts them. A `cargo` command run outside the Makefile
//! takes the key from the shell.
//!
//! # CI / GitHub Actions
//!
//! Store the production public key as a repository secret named
//! `LPDF_PUBLIC_KEY` and add the following to every `cargo` step:
//!
//!   env:
//!     LPDF_PUBLIC_KEY: ${{ secrets.LPDF_PUBLIC_KEY }}

use sha2::{Digest, Sha256};

#[path = "build_cii_schema.rs"]
mod cii_schema;
#[path = "build_release_date.rs"]
mod release_date;
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-env-changed=LPDF_PUBLIC_KEY");

    // If LPDF_PUBLIC_KEY is not set, emit an empty key slice.  License
    // verification will fail at runtime when a token is supplied, but binaries
    // that never call render (e.g. codegen) can be built without the key.
    let raw = env::var("LPDF_PUBLIC_KEY").unwrap_or_default();
    let raw = raw.trim();

    // Parse comma-separated hex keys (skip if empty).
    let keys: Vec<([u8; 8], [u8; 32])> = if raw.is_empty() {
        vec![]
    } else {
        raw.split(',')
            .enumerate()
            .map(|(i, s)| {
                let s = s.trim();
                assert!(
                    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()),
                    "LPDF_PUBLIC_KEY entry {} must be a 64-character lowercase hex string (got {:?})",
                    i + 1,
                    s
                );
                let mut key = [0u8; 32];
                for (j, byte) in key.iter_mut().enumerate() {
                    *byte = u8::from_str_radix(&s[j * 2..j * 2 + 2], 16)
                        .expect("invalid hex digit");
                }
                let hash = Sha256::digest(key);
                let mut fingerprint = [0u8; 8];
                fingerprint.copy_from_slice(&hash[..8]);
                (fingerprint, key)
            })
            .collect()
    };

    // Emit the Rust source file.
    let mut src = String::from("pub const TRUSTED_KEYS_WITH_KID: &[([u8; 8], [u8; 32])] = &[\n");
    for (fingerprint, key) in &keys {
        src.push_str("    ([");
        for (i, b) in fingerprint.iter().enumerate() {
            if i > 0 {
                src.push_str(", ");
            }
            src.push_str(&format!("0x{b:02x}"));
        }
        src.push_str("], [");
        for (i, b) in key.iter().enumerate() {
            if i > 0 {
                src.push_str(", ");
            }
            src.push_str(&format!("0x{b:02x}"));
        }
        src.push_str("]),\n");
    }
    src.push_str("];\n");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set by cargo");
    fs::write(Path::new(&out_dir).join("trusted_keys.rs"), src)
        .expect("failed to write trusted_keys.rs");

    // The day this build is released, which a paid license key is compared with (`build_release_date.rs`).
    release_date::generate(Path::new(&out_dir));

    // Which element of a Cross Industry Invoice may sit inside which, from FeRD's schema, for the paths of an
    // invoice map (`cross_industry_invoice/schema.rs`).
    let vendor = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set by cargo")).join("vendor/factur-x-zugferd");
    println!("cargo:rerun-if-changed={}", vendor.display());
    cii_schema::generate(&vendor, &Path::new(&out_dir).join("cii_schema.rs"));
}
