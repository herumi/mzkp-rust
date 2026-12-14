# mzkp-rust

Rust binding of [mzkp](https://github.com/herumi/mzkp), a zero-knowledge proof library on [mcl](https://github.com/herumi/mcl).

- `groth16`: the prover and the verifier of Groth16 for the files of Circom / snarkjs / rapidsnark (`.zkey`, `.wtns`, `.r1cs`, `proof.json`, `public.json`, `verification_key.json`)
- `nova`: the IVC of Nova (`PublicParams`, `RecursiveSNARK`, `CompressedSNARK`)

## Features

The curve is fixed at compile time. Choose exactly one feature.

| feature | curve | modules |
|---|---|---|
| `bn254` (default) | BN254 and Grumpkin | `groth16`, `nova` |
| `bls12-381` | BLS12-381 | `groth16` |
| `bn382` | BN382 and Grumpkin382 | `nova` |

```toml
mzkp_rust = { version = "0.1", default-features = false, features = ["bls12-381"] }
```

Two configurations can't be linked into one program. This crate has its own `Fr`, `G1` and `G2` and contains mcl, so it can't be used with the crate `mcl_rust` in one program.

## Build

It needs CMake and a C++17 compiler (clang++ on the targets other than x86_64). The native code is always built with the optimization.

```
git clone --recursive https://github.com/herumi/mzkp-rust
cd mzkp-rust
cargo test
cargo test --no-default-features --features bls12-381
cargo test --no-default-features --features bn382
```

The environment variables `MZKP_DIR` and `MCL_DIR` replace the sources of mzkp (default: `mzkp/`) and mcl (default: `src/mcl` of mzkp).

## Groth16

```rust
use mzkp_rust::groth16::{self, ProvingKey, VerifyingKey};

let pk = ProvingKey::from_zkey_file("circuit.zkey")?;
let vk = VerifyingKey::from_zkey_file("circuit.zkey")?; // or VerifyingKey::from_json(verification_key.json)
let z = groth16::load_wtns_file("witness.wtns")?;
let proof = groth16::prove(&pk, &z)?;
// the public signals are the wires 1 .. num_public_signals
let public = &z[1..=vk.num_public_signals()];
groth16::verify(&vk, public, &proof)?;
std::fs::write("proof.json", proof.to_json())?;
std::fs::write("public.json", groth16::public_to_json(public))?;
```

- The files are those of snarkjs: `proof.json` and `public.json` made here are accepted by `snarkjs groth16 verify`, and those of snarkjs are read by `Proof::from_json` and `public_from_json`.
- `setup_from_r1cs_file` makes the keys from a `.r1cs` file with a random trapdoor (no MPC ceremony) and `save_zkey` writes them.
- The names follow ark-groth16 (`ProvingKey`, `VerifyingKey`, `Proof { a, b, c }`, `verify(vk, public_inputs, proof)`), but the circuit is given by the files of Circom, not by a Rust code, and the types are not those of arkworks.

## Nova

```rust
use mzkp_rust::nova::*;
use mzkp_rust::Fr;

// z_{i+1} = z_i^3 + z_i + 5
// variables: 1 = x (in), 2 = x2, 3 = x3, 4 = y (out)
// x * x = x2; x2 * x = x3; (x3 + x + 5) * 1 = y
struct Cubic;

impl StepCircuit for Cubic {
    fn arity(&self) -> usize { 1 }
    fn r1cs(&self) -> R1cs {
        let one = Fr::one();
        R1cs {
            num_cons: 3,
            num_vars: 4,
            a: vec![(0, 1, one), (1, 2, one), (2, 3, one), (2, 1, one), (2, 0, Fr::from_int(5))],
            b: vec![(0, 1, one), (1, 1, one), (2, 0, one)],
            c: vec![(0, 2, one), (1, 3, one), (2, 4, one)],
            z_in: vec![1],
            z_out: vec![4],
        }
    }
    fn witness(&self, z_in: &[Fr], w: &mut [Fr]) -> bool {
        let x = z_in[0];
        w[0] = x;
        w[1] = x * x;
        w[2] = w[1] * x;
        w[3] = w[2] + x + Fr::from_int(5);
        true
    }
}

let c = Circuit::new(Cubic)?;
let pp = PublicParams::setup(&c)?;
let z0 = [Fr::from_int(3)];
let mut rs = RecursiveSNARK::new(&pp, &c, &z0)?;
for _ in 0..10 {
    rs.prove_step(&pp, &c)?;
}
let zn = rs.verify(&pp, 10, &z0)?;
let snark = CompressedSNARK::prove(&pp, &rs)?; // about 10 KB
assert_eq!(snark.verify(&pp, 10, &z0)?, zn);
```

The methods follow [nova-snark](https://github.com/microsoft/Nova) with these differences.

- The curves are fixed, so there is no type parameter.
- A step circuit is the R1CS matrices and a witness generator (`StepCircuit`), not `synthesize` of bellpepper. `Circuit::new` registers it.
- The kind of the compressed SNARK is decided by the public parameters: `PublicParams::setup` (IPA, no trusted setup), `setup_kzg` (HyperKZG with a `.ptau` file) and `setup_kzg_preprocessing`. Its keys are in the public parameters, so `CompressedSNARK::verify` takes `pp` (there is no small verifier key).
- The data (the public parameters, the proofs) are not compatible with those of nova-snark.

`set_num_threads` and `free_buffers` are `unsafe` because they must not be called while another function of this crate is running.

## Examples

```
cargo run --release --example cubic
cargo run --release --example groth16 -- circuit.zkey witness.wtns
```

## License

modified new BSD license
http://opensource.org/licenses/BSD-3-Clause

## Author

MITSUNARI Shigeo(herumi@nifty.com)
