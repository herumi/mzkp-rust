// the same flow as test/groth16_c_test.cpp of mzkp
#![cfg(any(feature = "bn254", feature = "bls12-381"))]

use mzkp_rust::groth16::{self, Proof, ProvingKey, VerifyingKey};
use mzkp_rust::{Error, Fr};

// the cubic circuit: y = x^3 + x + c, the public signals are (y, c) = (35, 5)
#[cfg(feature = "bn254")]
macro_rules! data {
    ($name:literal) => {
        concat!("data/bn254/", $name)
    };
}
#[cfg(feature = "bls12-381")]
macro_rules! data {
    ($name:literal) => {
        concat!("data/bls12-381/", $name)
    };
}
const R1CS: &[u8] = include_bytes!(data!("cubic.r1cs"));
const WTNS: &[u8] = include_bytes!(data!("cubic.wtns"));
const ZKEY: &[u8] = include_bytes!(data!("cubic.zkey"));
const PROOF_JSON: &str = include_str!(data!("proof.json"));
const PUBLIC_JSON: &str = include_str!(data!("public.json"));
const VK_JSON: &str = include_str!(data!("verification_key.json"));
const NUM_WIRES: usize = 6;
const NUM_PUBLIC: usize = 2;

#[test]
fn keys() {
    let pk = ProvingKey::from_zkey(ZKEY).unwrap();
    assert_eq!(pk.num_wires(), NUM_WIRES);
    assert_eq!(pk.num_public_signals(), NUM_PUBLIC);
    assert!(pk.domain_size() >= 4);
    let vk = VerifyingKey::from_zkey(ZKEY).unwrap();
    assert_eq!(vk.num_public_signals(), NUM_PUBLIC);
    // the text is the same as that of snarkjs except the last LF of the file
    assert_eq!(vk.to_json(), VK_JSON.trim_end());
    let vk2 = VerifyingKey::from_json(VK_JSON).unwrap();
    assert_eq!(vk2.to_json(), VK_JSON.trim_end());
    let buf = vk.serialize().unwrap();
    let vk3 = VerifyingKey::deserialize(&buf).unwrap();
    assert_eq!(vk3.to_json(), VK_JSON.trim_end());
    assert!(VerifyingKey::deserialize(&buf[..buf.len() - 1]).is_err());
    assert!(VerifyingKey::deserialize(&[&buf[..], &[0]].concat()).is_err()); // an extra byte

    assert!(ProvingKey::from_zkey_file("no-such-file.zkey").is_err());
    assert!(VerifyingKey::from_zkey_file("no-such-file.zkey").is_err());
    // a .wtns file is not a .zkey file
    assert!(ProvingKey::from_zkey(WTNS).is_err());
    assert!(VerifyingKey::from_zkey(WTNS).is_err());
    assert!(VerifyingKey::from_json(PROOF_JSON).is_err());
}

#[test]
fn wtns() {
    let z = groth16::load_wtns(WTNS).unwrap();
    assert_eq!(z.len(), NUM_WIRES);
    assert!(z[0].is_one());
    assert_eq!(z[1], Fr::from_int(35));
    assert_eq!(z[2], Fr::from_int(5));
    assert!(groth16::load_wtns(ZKEY).is_err());
    assert!(groth16::load_wtns_file("no-such-file.wtns").is_err());
}

#[test]
fn snarkjs() {
    let vk = VerifyingKey::from_zkey(ZKEY).unwrap();
    let proof = Proof::from_json(PROOF_JSON).unwrap();
    let x = groth16::public_from_json(PUBLIC_JSON, NUM_PUBLIC).unwrap();
    assert_eq!(x, [Fr::from_int(35), Fr::from_int(5)]);
    groth16::verify(&vk, &x, &proof).unwrap();
    // the texts are the same as those of snarkjs except the last LF of the files
    assert_eq!(proof.to_json(), PROOF_JSON.trim_end());
    assert_eq!(groth16::public_to_json(&x), PUBLIC_JSON.trim_end());
    // wrong public signals, a wrong number of them
    let bad = [Fr::from_int(36), Fr::from_int(5)];
    assert_eq!(groth16::verify(&vk, &bad, &proof), Err(Error::Verify));
    assert_eq!(groth16::verify(&vk, &x[..1], &proof), Err(Error::Verify));
    assert!(groth16::public_from_json(PUBLIC_JSON, NUM_PUBLIC + 1).is_err());
    assert!(Proof::from_json(PUBLIC_JSON).is_err());
    // the binary format
    let buf = proof.serialize();
    let proof2 = Proof::deserialize(&buf).unwrap();
    assert_eq!(proof, proof2);
    assert!(Proof::deserialize(&buf[..buf.len() - 1]).is_err());
    assert!(Proof::deserialize(&[&buf[..], &[0]].concat()).is_err()); // an extra byte
}

#[test]
fn prove() {
    let pk = ProvingKey::from_zkey(ZKEY).unwrap();
    let vk = VerifyingKey::from_zkey(ZKEY).unwrap();
    let z = groth16::load_wtns(WTNS).unwrap();
    let public = &z[1..=NUM_PUBLIC];
    let proof = groth16::prove(&pk, &z).unwrap();
    groth16::verify(&vk, public, &proof).unwrap();
    assert!(proof.a.is_valid() && proof.b.is_valid() && proof.c.is_valid());
    // the proof is randomized
    let proof2 = groth16::prove(&pk, &z).unwrap();
    assert_ne!(proof.a, proof2.a);
    groth16::verify(&vk, public, &proof2).unwrap();
    // the JSON of the proof of mzkp
    let p = Proof::from_json(&proof.to_json()).unwrap();
    assert_eq!(p, proof);
    // a wrong number of the wires, z[0] != 1
    assert_eq!(
        groth16::prove(&pk, &z[..NUM_WIRES - 1]).err(),
        Some(Error::Prove)
    );
    assert_eq!(groth16::prove(&pk, &[]).err(), Some(Error::Prove));
    let mut w = z.clone();
    w[0] = Fr::from_int(2);
    assert_eq!(groth16::prove(&pk, &w).err(), Some(Error::Prove));
    // wires which do not satisfy the R1CS: prove succeeds but the proof is not valid
    let mut w = z.clone();
    w[NUM_WIRES - 1] += Fr::one();
    let p = groth16::prove(&pk, &w).unwrap();
    assert_eq!(
        groth16::verify(&vk, &w[1..=NUM_PUBLIC], &p),
        Err(Error::Verify)
    );
}

#[test]
fn setup() {
    let (pk, vk) = groth16::setup_from_r1cs(R1CS).unwrap();
    assert_eq!(pk.num_wires(), NUM_WIRES);
    assert_eq!(vk.num_public_signals(), NUM_PUBLIC);
    let z = groth16::load_wtns(WTNS).unwrap();
    let public = &z[1..=NUM_PUBLIC];
    let proof = groth16::prove(&pk, &z).unwrap();
    groth16::verify(&vk, public, &proof).unwrap();
    // the keys are new: the key of the zkey of snarkjs rejects the proof
    let vk_snarkjs = VerifyingKey::from_zkey(ZKEY).unwrap();
    assert_eq!(
        groth16::verify(&vk_snarkjs, public, &proof),
        Err(Error::Verify)
    );
    // save the keys and load them
    let dir = std::env::temp_dir();
    let zkey_path = dir.join(format!("mzkp_rust_test_{}.zkey", std::process::id()));
    groth16::save_zkey(&zkey_path, &pk, &vk).unwrap();
    let pk2 = ProvingKey::from_zkey_file(&zkey_path).unwrap();
    let vk2 = VerifyingKey::from_zkey_file(&zkey_path).unwrap();
    assert_eq!(vk2.to_json(), vk.to_json());
    let proof2 = groth16::prove(&pk2, &z).unwrap();
    groth16::verify(&vk, public, &proof2).unwrap();
    std::fs::remove_file(&zkey_path).unwrap();
    // the files
    let r1cs_path = dir.join(format!("mzkp_rust_test_{}.r1cs", std::process::id()));
    let wtns_path = dir.join(format!("mzkp_rust_test_{}.wtns", std::process::id()));
    std::fs::write(&r1cs_path, R1CS).unwrap();
    std::fs::write(&wtns_path, WTNS).unwrap();
    let (pk3, vk3) = groth16::setup_from_r1cs_file(&r1cs_path).unwrap();
    let z3 = groth16::load_wtns_file(&wtns_path).unwrap();
    assert_eq!(z3, z);
    let proof3 = groth16::prove(&pk3, &z3).unwrap();
    groth16::verify(&vk3, public, &proof3).unwrap();
    std::fs::remove_file(&r1cs_path).unwrap();
    std::fs::remove_file(&wtns_path).unwrap();

    assert!(groth16::save_zkey("/no-such-dir/a.zkey", &pk, &vk).is_err());
    assert_eq!(
        groth16::setup_from_r1cs_file("no-such-file.r1cs").err(),
        Some(Error::Setup)
    );
    // a .wtns file is not a .r1cs file
    assert_eq!(groth16::setup_from_r1cs(WTNS).err(), Some(Error::Setup));
}

// the data of arkworks (ark-groth16 0.5) made by misc/ark_groth16 of mzkp for the same circuit
#[test]
fn ark() {
    let public_data: &[u8] = include_bytes!(data!("ark_public.bin"));
    let x = groth16::public_from_ark(public_data).unwrap();
    assert_eq!(x, [Fr::from_int(35), Fr::from_int(5)]);
    assert_eq!(groth16::public_to_ark(&x), public_data);
    assert!(groth16::public_from_ark(&public_data[..public_data.len() - 1]).is_err());
    assert!(groth16::public_from_ark(&public_data[..7]).is_err());
    assert!(groth16::public_from_ark(&[public_data, &[0u8; 32]].concat()).is_err());
    assert_eq!(groth16::public_to_ark(&[]), [0u8; 8]);
    assert!(groth16::public_from_ark(&[0u8; 8]).unwrap().is_empty());

    let tbl: [(bool, &[u8], &[u8]); 2] = [
        (
            true,
            include_bytes!(data!("ark_vk.bin")),
            include_bytes!(data!("ark_proof.bin")),
        ),
        (
            false,
            include_bytes!(data!("ark_vk_u.bin")),
            include_bytes!(data!("ark_proof_u.bin")),
        ),
    ];
    for (compressed, vk_data, proof_data) in tbl {
        // the proof of arkworks is valid
        let vk = VerifyingKey::from_ark(vk_data, compressed).unwrap();
        assert_eq!(vk.num_public_signals(), NUM_PUBLIC);
        let proof = Proof::from_ark(proof_data, compressed).unwrap();
        groth16::verify(&vk, &x, &proof).unwrap();
        assert_eq!(
            groth16::verify(&vk, &[x[0], Fr::from_int(6)], &proof),
            Err(Error::Verify)
        );
        // the same bytes as arkworks
        assert_eq!(vk.to_ark(compressed).unwrap(), vk_data);
        assert_eq!(proof.to_ark(compressed), proof_data);
        // errors
        assert!(VerifyingKey::from_ark(vk_data, !compressed).is_err());
        assert!(VerifyingKey::from_ark(&vk_data[..vk_data.len() - 1], compressed).is_err());
        assert!(VerifyingKey::from_ark(&[vk_data, &[0]].concat(), compressed).is_err());
        assert!(Proof::from_ark(proof_data, !compressed).is_err());
        assert!(Proof::from_ark(&proof_data[..proof_data.len() - 1], compressed).is_err());
        assert!(Proof::from_ark(&[proof_data, &[0]].concat(), compressed).is_err());
        assert!(Proof::from_ark(&vec![0u8; proof_data.len()], compressed).is_err());
    }
    // the key of snarkjs and a proof of mzkp
    let pk = ProvingKey::from_zkey(ZKEY).unwrap();
    let vk = VerifyingKey::from_zkey(ZKEY).unwrap();
    let z = groth16::load_wtns(WTNS).unwrap();
    let proof = groth16::prove(&pk, &z).unwrap();
    for compressed in [true, false] {
        let vk2 = VerifyingKey::from_ark(&vk.to_ark(compressed).unwrap(), compressed).unwrap();
        assert_eq!(vk2.to_json(), vk.to_json());
        let proof2 = Proof::from_ark(&proof.to_ark(compressed), compressed).unwrap();
        assert_eq!(proof2, proof);
        groth16::verify(&vk2, &z[1..=NUM_PUBLIC], &proof2).unwrap();
    }
}

// the same text as snarkjs zkey export soliditycalldata
#[cfg(feature = "bn254")]
#[test]
fn solidity_calldata() {
    let expected = include_str!("data/bn254/calldata.txt").trim_end();
    let proof = Proof::from_json(PROOF_JSON).unwrap();
    let x = groth16::public_from_json(PUBLIC_JSON, NUM_PUBLIC).unwrap();
    assert_eq!(proof.to_solidity_calldata(&x), expected);
    let s = proof.to_solidity_calldata(&[]);
    assert!(s.ends_with(",[]"));
    assert!(expected.starts_with(&s[..s.len() - 1]));
}
