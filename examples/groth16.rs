//! Groth16 with the files of Circom / snarkjs.
//! cargo run --release --example groth16 -- circuit.zkey witness.wtns
//! It writes proof.json and public.json, which `snarkjs groth16 verify verification_key.json public.json proof.json` accepts.

#[cfg(any(feature = "bn254", feature = "bls12-381"))]
fn run(zkey: &str, wtns: &str) -> Result<(), mzkp_rust::Error> {
    use mzkp_rust::groth16::{self, ProvingKey, VerifyingKey};
    use std::time::Instant;

    let pk = ProvingKey::from_zkey_file(zkey)?;
    let vk = VerifyingKey::from_zkey_file(zkey)?;
    let z = groth16::load_wtns_file(wtns)?;
    println!(
        "wires {} public signals {}",
        pk.num_wires(),
        vk.num_public_signals()
    );
    let t = Instant::now();
    let proof = groth16::prove(&pk, &z)?;
    println!("prove {:?}", t.elapsed());
    let public = &z[1..=vk.num_public_signals()];
    let t = Instant::now();
    groth16::verify(&vk, public, &proof)?;
    println!("verify {:?}", t.elapsed());
    std::fs::write("proof.json", proof.to_json()).expect("proof.json");
    std::fs::write("public.json", groth16::public_to_json(public)).expect("public.json");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: groth16 <circuit.zkey> <witness.wtns>");
        std::process::exit(1);
    }
    #[cfg(any(feature = "bn254", feature = "bls12-381"))]
    run(&args[1], &args[2]).unwrap();
    #[cfg(not(any(feature = "bn254", feature = "bls12-381")))]
    println!("Groth16 needs the feature bn254 or bls12-381");
}
