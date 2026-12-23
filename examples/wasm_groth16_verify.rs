//! Verify a Groth16 proof of snarkjs (for the test on wasm32-wasip1).
//! WASI_SDK_PATH=... cargo build --release --example wasm_groth16_verify --target wasm32-wasip1

#[cfg(feature = "bn254")]
macro_rules! data {
    ($name:literal) => {
        concat!("../tests/data/bn254/", $name)
    };
}
#[cfg(feature = "bls12-381")]
macro_rules! data {
    ($name:literal) => {
        concat!("../tests/data/bls12-381/", $name)
    };
}

#[cfg(any(feature = "bn254", feature = "bls12-381"))]
fn run() -> Result<(), mzkp::Error> {
    use mzkp::groth16::{self, Proof, VerifyingKey};
    use mzkp::Fr;
    use std::time::Instant;

    let vk = VerifyingKey::from_json(include_str!(data!("verification_key.json")))?;
    let proof = Proof::from_json(include_str!(data!("proof.json")))?;
    let n = vk.num_public_signals();
    let mut public = groth16::public_from_json(include_str!(data!("public.json")), n)?;
    let t = Instant::now();
    groth16::verify(&vk, &public, &proof)?;
    println!("verify {:?}", t.elapsed());
    // a wrong public signal is rejected
    public[0] += Fr::one();
    assert!(groth16::verify(&vk, &public, &proof).is_err());
    // an error of the C++ side (it is thrown and caught in the native code)
    assert!(VerifyingKey::from_json("{").is_err());
    assert!(Proof::from_json("").is_err());
    Ok(())
}

fn main() {
    #[cfg(any(feature = "bn254", feature = "bls12-381"))]
    run().unwrap();
    println!("ok");
}
