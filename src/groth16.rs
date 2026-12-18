//! Groth16 for the files of Circom / snarkjs / rapidsnark.
//!
//! ```no_run
//! use mzkp_rust::groth16::{self, ProvingKey, VerifyingKey};
//! # fn main() -> Result<(), mzkp_rust::Error> {
//! let pk = ProvingKey::from_zkey_file("circuit.zkey")?;
//! let vk = VerifyingKey::from_zkey_file("circuit.zkey")?;
//! let z = groth16::load_wtns_file("witness.wtns")?;
//! let proof = groth16::prove(&pk, &z)?;
//! // the public signals are the wires 1 .. num_public_signals
//! let public = &z[1..=vk.num_public_signals()];
//! groth16::verify(&vk, public, &proof)?;
//! println!("{}", proof.to_json());
//! # Ok(())
//! # }
//! ```
//!
//! The proofs and the verifying keys are also exchanged with arkworks (ark-groth16) by `to_ark` / `from_ark`
//! and [`public_to_ark`] / [`public_from_ark`], and `Proof::to_solidity_calldata` (bn254) is for the Solidity verifier of snarkjs.
//!
//! The names follow those of ark-groth16 (`ProvingKey`, `VerifyingKey`, `Proof { a, b, c }`, `verify(vk, public_inputs, proof)`),
//! but the circuit is given by the files of Circom, not by a Rust code.

use crate::{ffi, get_bytes_exact, get_bytes_grow, init_lib, path_to_cstring, Error, Fr, G1, G2};
use std::os::raw::{c_char, c_int, c_void};
use std::path::Path;
use std::ptr::{self, NonNull};

/// The proving key (the part of a `.zkey` file which the prover uses).
pub struct ProvingKey {
    h: NonNull<ffi::mzkpGroth16Pk>,
}
unsafe impl Send for ProvingKey {}

impl Drop for ProvingKey {
    fn drop(&mut self) {
        unsafe { ffi::mzkpGroth16DestroyPk(self.h.as_ptr()) }
    }
}

impl ProvingKey {
    /// Reads a `.zkey` file of snarkjs.
    pub fn from_zkey_file<P: AsRef<Path>>(path: P) -> Result<ProvingKey, Error> {
        init_lib()?;
        let path = path_to_cstring(path.as_ref())?;
        let h = unsafe { ffi::mzkpGroth16LoadPkFromZkey(path.as_ptr()) };
        NonNull::new(h)
            .map(|h| ProvingKey { h })
            .ok_or(Error::Load("the zkey file"))
    }
    /// Reads the data of a `.zkey` file.
    pub fn from_zkey(buf: &[u8]) -> Result<ProvingKey, Error> {
        init_lib()?;
        let h =
            unsafe { ffi::mzkpGroth16LoadPkFromZkeyBuf(buf.as_ptr() as *const c_void, buf.len()) };
        NonNull::new(h)
            .map(|h| ProvingKey { h })
            .ok_or(Error::Load("the zkey data"))
    }
    /// The number of the wires (the length of the argument of [`prove`]).
    pub fn num_wires(&self) -> usize {
        unsafe { ffi::mzkpGroth16GetPkNumWires(self.h.as_ptr()) as usize }
    }
    /// The number of the public signals (the outputs and the public inputs of Circom).
    pub fn num_public_signals(&self) -> usize {
        unsafe { ffi::mzkpGroth16GetPkNumPublicSignals(self.h.as_ptr()) as usize }
    }
    /// The size of the domain of the FFT.
    pub fn domain_size(&self) -> usize {
        unsafe { ffi::mzkpGroth16GetPkDomainSize(self.h.as_ptr()) as usize }
    }
}

/// The verifying key (`verification_key.json` of snarkjs).
pub struct VerifyingKey {
    h: NonNull<ffi::mzkpGroth16Vk>,
}
unsafe impl Send for VerifyingKey {}

impl Drop for VerifyingKey {
    fn drop(&mut self) {
        unsafe { ffi::mzkpGroth16DestroyVk(self.h.as_ptr()) }
    }
}

impl VerifyingKey {
    /// Reads the verifying key of a `.zkey` file of snarkjs.
    pub fn from_zkey_file<P: AsRef<Path>>(path: P) -> Result<VerifyingKey, Error> {
        init_lib()?;
        let path = path_to_cstring(path.as_ref())?;
        let h = unsafe { ffi::mzkpGroth16LoadVkFromZkey(path.as_ptr()) };
        NonNull::new(h)
            .map(|h| VerifyingKey { h })
            .ok_or(Error::Load("the zkey file"))
    }
    /// Reads the verifying key of the data of a `.zkey` file.
    pub fn from_zkey(buf: &[u8]) -> Result<VerifyingKey, Error> {
        init_lib()?;
        let h =
            unsafe { ffi::mzkpGroth16LoadVkFromZkeyBuf(buf.as_ptr() as *const c_void, buf.len()) };
        NonNull::new(h)
            .map(|h| VerifyingKey { h })
            .ok_or(Error::Load("the zkey data"))
    }
    /// Reads `verification_key.json` of snarkjs.
    pub fn from_json(s: &str) -> Result<VerifyingKey, Error> {
        init_lib()?;
        let h = unsafe { ffi::mzkpGroth16CreateVkFromJson(s.as_ptr() as *const c_char, s.len()) };
        NonNull::new(h)
            .map(|h| VerifyingKey { h })
            .ok_or(Error::Load("the JSON of the verifying key"))
    }
    /// Returns the text of `verification_key.json` of snarkjs.
    pub fn to_json(&self) -> String {
        let h = self.h.as_ptr();
        let buf = get_bytes_grow(|buf, max| unsafe {
            ffi::mzkpGroth16GetVkJson(buf as *mut c_char, max, h)
        })
        .expect("mzkpGroth16GetVkJson");
        String::from_utf8(buf).expect("the JSON is not UTF-8")
    }
    /// The number of the public signals (the length of the public inputs of [`verify`]).
    pub fn num_public_signals(&self) -> usize {
        unsafe { ffi::mzkpGroth16GetVkNumPublicSignals(self.h.as_ptr()) as usize }
    }
    /// Returns the binary data of the key (the format of mzkp).
    pub fn serialize(&self) -> Result<Vec<u8>, Error> {
        let h = self.h.as_ptr();
        let n = unsafe { ffi::mzkpGroth16GetVkSerializedByteSize(h) };
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mzkpGroth16SerializeVk(buf, max, h)
        })
    }
    /// Reads the data of [`serialize`](Self::serialize).
    pub fn deserialize(buf: &[u8]) -> Result<VerifyingKey, Error> {
        init_lib()?;
        let h = unsafe { ffi::mzkpGroth16DeserializeVk(buf.as_ptr() as *const c_void, buf.len()) };
        NonNull::new(h)
            .map(|h| VerifyingKey { h })
            .ok_or(Error::Load("the verifying key"))
    }
    /// Returns the data of `ark_groth16::VerifyingKey` of arkworks (ark-serialize 0.5):
    /// `serialize_compressed` if `compressed` else `serialize_uncompressed`.
    pub fn to_ark(&self, compressed: bool) -> Result<Vec<u8>, Error> {
        let h = self.h.as_ptr();
        let c = compressed as c_int;
        let n = unsafe { ffi::mzkpGroth16SerializeVkArk(ptr::null_mut(), 0, h, c) };
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mzkpGroth16SerializeVkArk(buf, max, h, c)
        })
    }
    /// Reads the data of `ark_groth16::VerifyingKey` of arkworks. See [`to_ark`](Self::to_ark).
    pub fn from_ark(buf: &[u8], compressed: bool) -> Result<VerifyingKey, Error> {
        init_lib()?;
        let h = unsafe {
            ffi::mzkpGroth16DeserializeVkArk(
                buf.as_ptr() as *const c_void,
                buf.len(),
                compressed as c_int,
            )
        };
        NonNull::new(h)
            .map(|h| VerifyingKey { h })
            .ok_or(Error::Load("the verifying key of arkworks"))
    }
}

fn keys_from_raw(
    pk: *mut ffi::mzkpGroth16Pk,
    vk: *mut ffi::mzkpGroth16Vk,
) -> Result<(ProvingKey, VerifyingKey), Error> {
    match (NonNull::new(pk), NonNull::new(vk)) {
        (Some(pk), Some(vk)) => Ok((ProvingKey { h: pk }, VerifyingKey { h: vk })),
        (pk, vk) => {
            // drop what was made
            drop(pk.map(|h| ProvingKey { h }));
            drop(vk.map(|h| VerifyingKey { h }));
            Err(Error::Setup)
        }
    }
}

/// Makes the keys from a `.r1cs` file of Circom with a random trapdoor, which is thrown away (no MPC ceremony).
pub fn setup_from_r1cs_file<P: AsRef<Path>>(path: P) -> Result<(ProvingKey, VerifyingKey), Error> {
    init_lib()?;
    let path = path_to_cstring(path.as_ref())?;
    let mut pk = ptr::null_mut();
    let mut vk = ptr::null_mut();
    if unsafe { ffi::mzkpGroth16SetupFromR1cs(&mut pk, &mut vk, path.as_ptr()) } != 1 {
        return Err(Error::Setup);
    }
    keys_from_raw(pk, vk)
}

/// Makes the keys from the data of a `.r1cs` file. See [`setup_from_r1cs_file`].
pub fn setup_from_r1cs(buf: &[u8]) -> Result<(ProvingKey, VerifyingKey), Error> {
    init_lib()?;
    let mut pk = ptr::null_mut();
    let mut vk = ptr::null_mut();
    if unsafe {
        ffi::mzkpGroth16SetupFromR1csBuf(&mut pk, &mut vk, buf.as_ptr() as *const c_void, buf.len())
    } != 1
    {
        return Err(Error::Setup);
    }
    keys_from_raw(pk, vk)
}

/// Writes the keys to a `.zkey` file which snarkjs and rapidsnark read.
pub fn save_zkey<P: AsRef<Path>>(path: P, pk: &ProvingKey, vk: &VerifyingKey) -> Result<(), Error> {
    let path = path_to_cstring(path.as_ref())?;
    if unsafe { ffi::mzkpGroth16SaveZkey(path.as_ptr(), pk.h.as_ptr(), vk.h.as_ptr()) } == 1 {
        Ok(())
    } else {
        Err(Error::Serialize)
    }
}

/// Reads the wires of the data of a `.wtns` file (`z[0]` = 1, then the public signals, ...).
pub fn load_wtns(buf: &[u8]) -> Result<Vec<Fr>, Error> {
    init_lib()?;
    // an element of a .wtns file has at least 8 bytes
    let max_n = buf.len() / 8 + 1;
    let mut z = vec![Fr::zero(); max_n];
    let n = unsafe {
        ffi::mzkpGroth16LoadWtnsBuf(
            z.as_mut_ptr(),
            max_n,
            buf.as_ptr() as *const c_void,
            buf.len(),
        )
    };
    if n == 0 || n > max_n {
        return Err(Error::Load("the wtns data"));
    }
    z.truncate(n);
    Ok(z)
}

/// Reads the wires of a `.wtns` file. See [`load_wtns`].
pub fn load_wtns_file<P: AsRef<Path>>(path: P) -> Result<Vec<Fr>, Error> {
    let buf = std::fs::read(path).map_err(|_| Error::Load("the wtns file"))?;
    load_wtns(&buf)
}

/// A proof (`pi_a`, `pi_b`, `pi_c` of snarkjs).
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Proof {
    pub a: G1,
    pub b: G2,
    pub c: G1,
}

impl Proof {
    /// Returns the binary data of the proof (the compressed points of mcl).
    pub fn serialize(&self) -> Vec<u8> {
        crate::init_or_panic();
        let n = unsafe { ffi::mzkpGroth16GetProofSerializedByteSize() };
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mzkpGroth16SerializeProof(buf, max, self)
        })
        .expect("mzkpGroth16SerializeProof")
    }
    /// Reads the data of [`serialize`](Self::serialize).
    pub fn deserialize(buf: &[u8]) -> Result<Proof, Error> {
        init_lib()?;
        let mut proof = Proof::default();
        let ret = unsafe {
            ffi::mzkpGroth16DeserializeProof(&mut proof, buf.as_ptr() as *const c_void, buf.len())
        };
        if ret == 1 {
            Ok(proof)
        } else {
            Err(Error::Load("the proof"))
        }
    }
    /// Returns the text of `proof.json` of snarkjs.
    pub fn to_json(&self) -> String {
        crate::init_or_panic();
        let buf = get_bytes_grow(|buf, max| unsafe {
            ffi::mzkpGroth16GetProofJson(buf as *mut c_char, max, self)
        })
        .expect("mzkpGroth16GetProofJson");
        String::from_utf8(buf).expect("the JSON is not UTF-8")
    }
    /// Reads `proof.json` of snarkjs.
    pub fn from_json(s: &str) -> Result<Proof, Error> {
        init_lib()?;
        let mut proof = Proof::default();
        if unsafe { ffi::mzkpGroth16SetProofJson(&mut proof, s.as_ptr() as *const c_char, s.len()) }
            == 1
        {
            Ok(proof)
        } else {
            Err(Error::Load("the JSON of the proof"))
        }
    }
    /// Returns the data of `ark_groth16::Proof` of arkworks (ark-serialize 0.5):
    /// `serialize_compressed` if `compressed` else `serialize_uncompressed`.
    pub fn to_ark(&self, compressed: bool) -> Vec<u8> {
        crate::init_or_panic();
        let c = compressed as c_int;
        let n = unsafe { ffi::mzkpGroth16SerializeProofArk(ptr::null_mut(), 0, self, c) };
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mzkpGroth16SerializeProofArk(buf, max, self, c)
        })
        .expect("mzkpGroth16SerializeProofArk")
    }
    /// Reads the data of `ark_groth16::Proof` of arkworks. See [`to_ark`](Self::to_ark).
    pub fn from_ark(buf: &[u8], compressed: bool) -> Result<Proof, Error> {
        init_lib()?;
        let mut proof = Proof::default();
        let ret = unsafe {
            ffi::mzkpGroth16DeserializeProofArk(
                &mut proof,
                buf.as_ptr() as *const c_void,
                buf.len(),
                compressed as c_int,
            )
        };
        if ret == 1 {
            Ok(proof)
        } else {
            Err(Error::Load("the proof of arkworks"))
        }
    }
    /// Returns the arguments of `verifyProof` of the Solidity verifier of snarkjs for the public signals `x`:
    /// the same text as `snarkjs zkey export soliditycalldata`. The proof must be valid.
    #[cfg(feature = "bn254")]
    pub fn to_solidity_calldata(&self, x: &[Fr]) -> String {
        crate::init_or_panic();
        let buf = get_bytes_grow(|buf, max| unsafe {
            ffi::mzkpGroth16GetSolidityCalldata(buf as *mut c_char, max, self, x.as_ptr(), x.len())
        })
        .expect("mzkpGroth16GetSolidityCalldata");
        String::from_utf8(buf).expect("the calldata is not UTF-8")
    }
}

/// Returns the text of `public.json` of snarkjs for the public signals `x`.
pub fn public_to_json(x: &[Fr]) -> String {
    crate::init_or_panic();
    let buf = get_bytes_grow(|buf, max| unsafe {
        ffi::mzkpGroth16GetPublicJson(buf as *mut c_char, max, x.as_ptr(), x.len())
    })
    .expect("mzkpGroth16GetPublicJson");
    String::from_utf8(buf).expect("the JSON is not UTF-8")
}

/// Reads `public.json` of snarkjs which has `n` values (`n` = [`VerifyingKey::num_public_signals`]).
pub fn public_from_json(s: &str, n: usize) -> Result<Vec<Fr>, Error> {
    init_lib()?;
    let mut x = vec![Fr::zero(); n];
    if unsafe {
        ffi::mzkpGroth16SetPublicJson(x.as_mut_ptr(), n, s.as_ptr() as *const c_char, s.len())
    } == 1
    {
        Ok(x)
    } else {
        Err(Error::Load("the JSON of the public signals"))
    }
}

/// Returns the data of `Vec<Fr>` of arkworks (ark-serialize 0.5) for the public signals `x`.
/// The data is the same for `serialize_compressed` and `serialize_uncompressed`.
pub fn public_to_ark(x: &[Fr]) -> Vec<u8> {
    crate::init_or_panic();
    let n = unsafe { ffi::mzkpGroth16SerializePublicArk(ptr::null_mut(), 0, x.as_ptr(), x.len()) };
    get_bytes_exact(n, |buf, max| unsafe {
        ffi::mzkpGroth16SerializePublicArk(buf, max, x.as_ptr(), x.len())
    })
    .expect("mzkpGroth16SerializePublicArk")
}

/// Reads the data of `Vec<Fr>` of arkworks. See [`public_to_ark`].
pub fn public_from_ark(buf: &[u8]) -> Result<Vec<Fr>, Error> {
    init_lib()?;
    const ERR: Error = Error::Load("the public signals of arkworks");
    // the number of 8 bytes and the values of 32 bytes
    if buf.len() < 8 || (buf.len() - 8) % 32 != 0 {
        return Err(ERR);
    }
    let n = (buf.len() - 8) / 32;
    let mut x = vec![Fr::zero(); n];
    if unsafe {
        ffi::mzkpGroth16DeserializePublicArk(
            x.as_mut_ptr(),
            n,
            buf.as_ptr() as *const c_void,
            buf.len(),
        )
    } == 1
    {
        Ok(x)
    } else {
        Err(ERR)
    }
}

/// Makes a proof of the wires `z` (`z.len()` = [`ProvingKey::num_wires`], `z[0]` = 1, the order of a `.wtns` file).
/// The proof is randomized. If `z` does not satisfy the circuit, a proof is made but it is not valid.
pub fn prove(pk: &ProvingKey, z: &[Fr]) -> Result<Proof, Error> {
    let mut proof = Proof::default();
    if unsafe { ffi::mzkpGroth16Prove(&mut proof, pk.h.as_ptr(), z.as_ptr(), z.len()) } == 1 {
        Ok(proof)
    } else {
        Err(Error::Prove)
    }
}

/// Verifies `proof` for the public signals `public_inputs` (`public_inputs.len()` = [`VerifyingKey::num_public_signals`]).
/// Returns `Err(Error::Verify)` if the proof is not valid.
pub fn verify(vk: &VerifyingKey, public_inputs: &[Fr], proof: &Proof) -> Result<(), Error> {
    if unsafe {
        ffi::mzkpGroth16Verify(
            vk.h.as_ptr(),
            proof,
            public_inputs.as_ptr(),
            public_inputs.len(),
        )
    } == 1
    {
        Ok(())
    } else {
        Err(Error::Verify)
    }
}
