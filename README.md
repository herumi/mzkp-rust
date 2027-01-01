[![Build Status](https://github.com/herumi/mzkp-rust/actions/workflows/main.yml/badge.svg)](https://github.com/herumi/mzkp-rust/actions/workflows/main.yml)
[![crates.io](https://img.shields.io/crates/v/mzkp.svg)](https://crates.io/crates/mzkp)
[![docs.rs](https://docs.rs/mzkp/badge.svg)](https://docs.rs/mzkp)

# mzkp-rust

Rust binding of [mzkp](https://github.com/herumi/mzkp), a zero-knowledge proof library on [mcl](https://github.com/herumi/mcl).
The name of the crate is [`mzkp`](https://crates.io/crates/mzkp).

```toml
[dependencies]
mzkp = "0.2"
```

- `groth16`: the prover and the verifier of Groth16 for the files of Circom / snarkjs / rapidsnark (`.zkey`, `.wtns`, `.r1cs`, `proof.json`, `public.json`, `verification_key.json`)
- `nova`: the IVC of Nova (`PublicParams`, `RecursiveSNARK`, `CompressedSNARK`)

# News

- 2027/01/01 v0.3.0: update mzkp to v0.92
- 2026/12/23 v0.2.0: release

## Features

The curve is fixed at compile time. Choose exactly one feature.

| feature | curve | modules |
|---|---|---|
| `bn254` (default) | bn254 and Grumpkin | `groth16`, `nova` |
| `bls12-381` | BLS12-381 | `groth16` |
| `bn382` | bn382 and Grumpkin382 | `nova` |

To choose a curve other than the default, disable the default feature.

```toml
mzkp = { version = "0.2", default-features = false, features = ["bls12-381"] }
```

Two configurations can't be linked into one program. This crate contains mcl, so it can't be used with the crate `mcl_rust` in one program.

## The API of mcl

`Fp`, `Fp2`, `Fr`, `G1`, `G2`, `GT`, `pairing` and the other functions have the same API as [mcl_rust](https://github.com/herumi/mcl-rust), so the code for mcl_rust works by replacing `use mcl_rust::*` with `use mzkp::*`.

```rust
use mzkp::*;

let mut p = G1::zero();
let mut q = G2::zero();
p.set_hash_of(b"abc");
q.set_hash_of(b"abc");
let mut e = GT::zero();
pairing(&mut e, &p, &q);
```

- The library is initialized at the first use, so `init` need not be called. `init(curve)` is kept for the compatibility and returns `true` only for the curve of the feature: `CurveType::SNARK` for `bn254` (bn254 of this crate is `MCL_BN_SNARK1` of mcl, not `MCL_BN254`), `CurveType::BLS12_381` for `bls12-381` and `CurveType::BN382` for `bn382`.
- `bls12-381` uses the Ethereum compatible mode, which is not the default of mcl_rust: `serialize` is the standard format of BLS12-381 (Zcash / Ethereum, `Fr` is big-endian) and `set_hash_of` of `G1` and `G2` is hash-to-curve of RFC 9380. Call `set_eth_mode(true)` of mcl_rust to get the same results. The other curves use the format of mcl, which is not compatible with other libraries.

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

`GG` (the partner curve of the features `bn254` and `bn382`: Grumpkin / Grumpkin382) is available with the same API as mcl_rust.

### WebAssembly (wasm32-wasip1)

The target is `wasm32-wasip1` only (`wasm32-unknown-unknown` is not supported because mzkp needs libc and libc++).
It needs [wasi-sdk](https://github.com/WebAssembly/wasi-sdk) instead of CMake. Set `WASI_SDK_PATH` to its directory. `build.rs` compiles the sources by `clang++` of wasi-sdk and links its libc++.

```
rustup target add wasm32-wasip1
export WASI_SDK_PATH=/path/to/wasi-sdk
cargo run --release --target wasm32-wasip1 --example wasm_groth16_verify
# => ok
cargo test --release --target wasm32-wasip1 --test groth16 -- --skip setup
cargo test --release --target wasm32-wasip1 --test nova --test nova_witness
```

`WASI_SDK_PATH` is needed by every build for wasm (e.g. set it in the profile of the shell).
`.cargo/config.toml` sets the runner of `cargo run` and `cargo test` for wasm to `node tests/run_wasi.mjs`, so run them in the top directory of the repository. The module is `target/wasm32-wasip1/release/examples/wasm_groth16_verify.wasm`.

- It is tested with wasi-sdk 35, Rust 1.87 and Node.js v26: Groth16 of `bn254` and `bls12-381`, and the IVC (`nova`) of `bn254` and `bn382`.
- The native code uses the exception handling of WebAssembly (the new format, `exnref`), so the runtime must support it.
- The module has one thread.
- The random bytes are from `random_get` of WASI. No directory need be shown to the module unless the functions of files (`from_zkey_file`, ...) are used.
- The crate defines the symbol `cryptoGetRandomValues`, which the random generator of mcl calls.
- A panic aborts the program on wasm, so a panic in `StepCircuit::witness` is not converted into an error.

## Groth16

```rust
use mzkp::groth16::{self, ProvingKey, VerifyingKey};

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
- The proofs, the verifying keys and the public signals are exchanged with [arkworks](https://github.com/arkworks-rs/groth16) (ark-groth16 with ark-serialize 0.5) as bytes: `Proof::to_ark` / `from_ark`, `VerifyingKey::to_ark` / `from_ark` and `public_to_ark` / `public_from_ark`. The argument `compressed` is `true` for `serialize_compressed` and `false` for `serialize_uncompressed`. A proof made here is verified by arkworks and a proof of arkworks is verified here.
- `Proof::to_solidity_calldata` (bn254 only) returns the arguments of `verifyProof` of the Solidity verifier of snarkjs, the same text as `snarkjs zkey export soliditycalldata`.
- The names follow ark-groth16 (`ProvingKey`, `VerifyingKey`, `Proof { a, b, c }`, `verify(vk, public_inputs, proof)`), but the circuit is given by the files of Circom, not by a Rust code, and the types are not those of arkworks.

## Nova

```rust
use mzkp::nova::*;
use mzkp::Fr;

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
let snark = CompressedSNARK::prove(&pp, &rs)?;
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

`groth16_conv` converts the files of a verifying key, a proof and the public signals between snarkjs (`.json`) and arkworks (the other extensions), and verifies a proof of either form.

```
cargo run --release --example groth16_conv -- vk verification_key.json vk.bin
cargo run --release --example groth16_conv -- proof proof.json proof.bin
cargo run --release --example groth16_conv -- public public.json public.bin
cargo run --release --example groth16_conv -- verify vk.bin public.bin proof.bin
cargo run --release --example groth16_conv -- calldata public.json proof.json
```

`-u` is for `serialize_uncompressed` of arkworks. `vk` also reads a `.zkey` file. `calldata` prints the arguments of the Solidity verifier of snarkjs (bn254 only).

## License

modified new BSD license
http://opensource.org/licenses/BSD-3-Clause

## Author

MITSUNARI Shigeo(herumi@nifty.com)

## Sponsors welcome
[GitHub Sponsor](https://github.com/sponsors/herumi)

