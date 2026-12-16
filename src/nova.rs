//! The IVC of Nova on the cycle of the curves (BN254 and Grumpkin, or BN382 and Grumpkin382).
//!
//! The types and the methods follow those of [nova-snark](https://github.com/microsoft/Nova)
//! (`PublicParams::setup`, `RecursiveSNARK::new` / `prove_step` / `verify`, `CompressedSNARK::prove` / `verify`), with these differences:
//! - The curves are fixed, so there is no type parameter.
//! - A step circuit is given by the R1CS matrices and a witness generator ([`StepCircuit`]), and it is wrapped by [`Circuit`].
//! - The kind of the compressed SNARK is decided by how the public parameters are made
//!   ([`PublicParams::setup`]: IPA, [`PublicParams::setup_kzg`]: HyperKZG, [`PublicParams::setup_kzg_preprocessing`]),
//!   and its keys are in the public parameters, so the verifier of the compressed SNARK also takes them.
//! - The data are not compatible with those of nova-snark.
//!
//! ```no_run
//! use mzkp_rust::nova::*;
//! use mzkp_rust::Fr;
//! # struct Cubic;
//! # impl StepCircuit for Cubic {
//! #     fn arity(&self) -> usize { 1 }
//! #     fn r1cs(&self) -> R1cs { R1cs::default() }
//! #     fn witness(&self, _z_in: &[Fr], _w: &mut [Fr]) -> bool { true }
//! # }
//! # fn main() -> Result<(), mzkp_rust::Error> {
//! let c = Circuit::new(Cubic)?;
//! let pp = PublicParams::setup(&c)?;
//! let z0 = [Fr::from_int(3)];
//! let mut rs = RecursiveSNARK::new(&pp, &c, &z0)?;
//! for _ in 0..3 {
//!     rs.prove_step(&pp, &c)?;
//! }
//! let zn = rs.verify(&pp, 3, &z0)?;
//! let snark = CompressedSNARK::prove(&pp, &rs)?;
//! assert_eq!(snark.verify(&pp, 3, &z0)?, zn);
//! # Ok(())
//! # }
//! ```

use crate::{ffi, get_bytes_exact, init_lib, path_to_cstring, Error, Fr};
use std::os::raw::{c_int, c_void};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::ptr::{self, NonNull};

/// The R1CS of a step circuit: `(A z) o (B z) = C z` for `z = (1, var_1, ..., var_num_vars)`.
/// The column 0 is the constant 1 and the columns `1 ..= num_vars` are the variables.
#[derive(Default, Clone, Debug)]
pub struct R1cs {
    /// the number of the constraints (the rows)
    pub num_cons: u32,
    /// the number of the variables (without the constant 1)
    pub num_vars: u32,
    /// the entries `(row, col, val)` of A
    pub a: Vec<(u32, u32, Fr)>,
    /// the entries `(row, col, val)` of B
    pub b: Vec<(u32, u32, Fr)>,
    /// the entries `(row, col, val)` of C
    pub c: Vec<(u32, u32, Fr)>,
    /// the variables (in `1 ..= num_vars`) of the input `z_i`
    pub z_in: Vec<u32>,
    /// the variables (in `1 ..= num_vars`) of the output `z_{i+1}`
    pub z_out: Vec<u32>,
}

/// A step circuit `z_{i+1} = F(z_i)`.
pub trait StepCircuit: Send + Sync {
    /// The number of the elements of `z_i`.
    fn arity(&self) -> usize;
    /// The R1CS of the step. It is called once by [`Circuit::new`].
    fn r1cs(&self) -> R1cs;
    /// Fills `w[v - 1]` for the variables `v = 1 ..= num_vars` from `z_in` (`arity` elements).
    /// `w[z_in[k] - 1]` is set to `z_in[k]` before the call. Returns `false` if it fails.
    /// It is called at each step of the prover.
    fn witness(&self, z_in: &[Fr], w: &mut [Fr]) -> bool;
}

struct Inner {
    c: Box<dyn StepCircuit>,
    num_vars: usize,
    arity: usize,
}

unsafe extern "C" fn witness_trampoline(
    w: *mut Fr,
    z_in: *const Fr,
    user_data: *mut c_void,
) -> c_int {
    let inner = &*(user_data as *const Inner);
    let z_in = std::slice::from_raw_parts(z_in, inner.arity);
    let w = std::slice::from_raw_parts_mut(w, inner.num_vars);
    // a panic must not cross the boundary of C
    match catch_unwind(AssertUnwindSafe(|| inner.c.witness(z_in, w))) {
        Ok(true) => 1,
        _ => 0,
    }
}

/// A step circuit registered to the library. Make it once and pass it to [`PublicParams::setup`], [`RecursiveSNARK::new`] and [`RecursiveSNARK::prove_step`].
pub struct Circuit {
    h: NonNull<ffi::mzkpStepCircuit>,
    // the witness generator of h refers to it
    _inner: Box<Inner>,
}
unsafe impl Send for Circuit {}

impl Drop for Circuit {
    fn drop(&mut self) {
        unsafe { ffi::mzkpStepCircuitDestroy(self.h.as_ptr()) }
    }
}

// the rows, the columns, the values and the number of the entries of a matrix
type Coo = (Vec<u32>, Vec<u32>, Vec<Fr>, u32);

fn split(m: &[(u32, u32, Fr)]) -> Result<Coo, Error> {
    let nnz = u32::try_from(m.len())
        .map_err(|_| Error::InvalidArgument("too many entries of a matrix"))?;
    Ok((
        m.iter().map(|e| e.0).collect(),
        m.iter().map(|e| e.1).collect(),
        m.iter().map(|e| e.2).collect(),
        nnz,
    ))
}

impl Circuit {
    /// Registers the step circuit `c`. Returns an error if the R1CS is invalid (an index out of range, a wrong length of `z_in` / `z_out`).
    pub fn new<C: StepCircuit + 'static>(c: C) -> Result<Circuit, Error> {
        init_lib()?;
        let arity = c.arity();
        let r1cs = c.r1cs();
        if r1cs.z_in.len() != arity || r1cs.z_out.len() != arity {
            return Err(Error::InvalidArgument(
                "the length of z_in or z_out is not arity",
            ));
        }
        let arity32 =
            u32::try_from(arity).map_err(|_| Error::InvalidArgument("arity is too large"))?;
        let (a_row, a_col, a_val, a_nnz) = split(&r1cs.a)?;
        let (b_row, b_col, b_val, b_nnz) = split(&r1cs.b)?;
        let (c_row, c_col, c_val, c_nnz) = split(&r1cs.c)?;
        let inner = Box::new(Inner {
            c: Box::new(c),
            num_vars: r1cs.num_vars as usize,
            arity,
        });
        let desc = ffi::mzkpStepCircuitR1CS {
            Arow: a_row.as_ptr(),
            Acol: a_col.as_ptr(),
            Aval: a_val.as_ptr(),
            Brow: b_row.as_ptr(),
            Bcol: b_col.as_ptr(),
            Bval: b_val.as_ptr(),
            Crow: c_row.as_ptr(),
            Ccol: c_col.as_ptr(),
            Cval: c_val.as_ptr(),
            zInIdx: r1cs.z_in.as_ptr(),
            zOutIdx: r1cs.z_out.as_ptr(),
            witness: Some(witness_trampoline),
            userData: &*inner as *const Inner as *mut c_void,
            numCons: r1cs.num_cons,
            numVars: r1cs.num_vars,
            arity: arity32,
            Annz: a_nnz,
            Bnnz: b_nnz,
            Cnnz: c_nnz,
        };
        // the arrays are copied
        let h = unsafe { ffi::mzkpStepCircuitCreate(&desc) };
        NonNull::new(h)
            .map(|h| Circuit { h, _inner: inner })
            .ok_or(Error::InvalidArgument(
                "the R1CS of the step circuit is invalid",
            ))
    }
    /// The number of the elements of `z_i`.
    pub fn arity(&self) -> usize {
        unsafe { ffi::mzkpStepCircuitGetArity(self.h.as_ptr()) as usize }
    }
}

/// The public parameters: the shapes of the augmented circuits, the commitment keys and the digest.
pub struct PublicParams {
    h: NonNull<ffi::mzkpPublicParams>,
}
unsafe impl Send for PublicParams {}

impl Drop for PublicParams {
    fn drop(&mut self) {
        unsafe { ffi::mzkpPublicParamsDestroy(self.h.as_ptr()) }
    }
}

impl PublicParams {
    fn from_raw(h: *mut ffi::mzkpPublicParams, e: Error) -> Result<PublicParams, Error> {
        NonNull::new(h).map(|h| PublicParams { h }).ok_or(e)
    }
    /// Makes the public parameters of the step circuit `c`. The compressed SNARK uses IPA on both curves (no trusted setup).
    pub fn setup(c: &Circuit) -> Result<PublicParams, Error> {
        Self::from_raw(
            unsafe { ffi::mzkpPublicParamsCreate(c.h.as_ptr()) },
            Error::Setup,
        )
    }
    fn setup_kzg_impl(
        c: &Circuit,
        ptau_file: Option<&Path>,
        preprocessing: bool,
    ) -> Result<PublicParams, Error> {
        let path = match ptau_file {
            Some(p) => Some(path_to_cstring(p)?),
            None => None,
        };
        let p = path.as_ref().map_or(ptr::null(), |p| p.as_ptr());
        Self::from_raw(
            unsafe { ffi::mzkpPublicParamsCreateKZGEx(c.h.as_ptr(), p, preprocessing as c_int) },
            Error::Setup,
        )
    }
    /// Makes the public parameters whose key of the pairing curve is the KZG SRS, so that the compressed SNARK uses HyperKZG.
    /// `ptau_file` is a `.ptau` file of snarkjs. `None` makes an INSECURE random SRS (for tests only: the prover knows tau).
    pub fn setup_kzg(c: &Circuit, ptau_file: Option<&Path>) -> Result<PublicParams, Error> {
        Self::setup_kzg_impl(c, ptau_file, false)
    }
    /// The same as [`setup_kzg`](Self::setup_kzg) for the preprocessing SNARK (the verifier does not touch the R1CS matrices).
    pub fn setup_kzg_preprocessing(
        c: &Circuit,
        ptau_file: Option<&Path>,
    ) -> Result<PublicParams, Error> {
        Self::setup_kzg_impl(c, ptau_file, true)
    }
    /// Chooses the opening of HyperKZG: `num_commitments` = 1 (default) or 2. The prover and the verifier must choose the same one.
    pub fn set_kzg_opening(&mut self, num_commitments: u32) -> Result<(), Error> {
        if unsafe { ffi::mzkpPublicParamsSetKZGOpening(self.h.as_ptr(), num_commitments as c_int) }
            == 1
        {
            Ok(())
        } else {
            Err(Error::InvalidArgument(
                "the parameters do not support the opening",
            ))
        }
    }
    /// 1 or 2 (0 if the parameters are not KZG ones).
    pub fn kzg_opening(&self) -> u32 {
        unsafe { ffi::mzkpPublicParamsGetKZGOpening(self.h.as_ptr()) as u32 }
    }
    /// `true` if the compressed SNARK uses HyperKZG.
    pub fn is_kzg(&self) -> bool {
        unsafe { ffi::mzkpPublicParamsIsKZG(self.h.as_ptr()) == 1 }
    }
    /// `true` if the compressed SNARK is the preprocessing one.
    pub fn is_preprocessing(&self) -> bool {
        unsafe { ffi::mzkpPublicParamsIsPreprocessing(self.h.as_ptr()) == 1 }
    }
    /// The number of the elements of `z_i`.
    pub fn arity(&self) -> usize {
        unsafe { ffi::mzkpPublicParamsGetArity(self.h.as_ptr()) as usize }
    }
    /// The numbers of the constraints of the primary and the secondary circuits.
    pub fn num_constraints(&self) -> (usize, usize) {
        let h = self.h.as_ptr();
        unsafe {
            (
                ffi::mzkpPublicParamsGetNumCons(h, 1) as usize,
                ffi::mzkpPublicParamsGetNumCons(h, 0) as usize,
            )
        }
    }
    /// The numbers of the variables of the primary and the secondary circuits.
    pub fn num_variables(&self) -> (usize, usize) {
        let h = self.h.as_ptr();
        unsafe {
            (
                ffi::mzkpPublicParamsGetNumVars(h, 1) as usize,
                ffi::mzkpPublicParamsGetNumVars(h, 0) as usize,
            )
        }
    }
    /// The digest of the parameters.
    pub fn digest(&self) -> Fr {
        let mut d = Fr::zero();
        unsafe { ffi::mzkpPublicParamsGetDigest(&mut d, self.h.as_ptr()) };
        d
    }
    pub fn serialize(&self) -> Result<Vec<u8>, Error> {
        let h = self.h.as_ptr();
        let n = unsafe { ffi::mzkpPublicParamsGetSerializedByteSize(h) };
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mzkpPublicParamsSerialize(buf, max, h)
        })
    }
    /// Reads the data of [`serialize`](Self::serialize). The digest is computed again and compared.
    pub fn deserialize(buf: &[u8]) -> Result<PublicParams, Error> {
        init_lib()?;
        Self::from_raw(
            unsafe { ffi::mzkpPublicParamsDeserialize(buf.as_ptr() as *const c_void, buf.len()) },
            Error::Load("the public parameters"),
        )
    }
}

/// The IVC proof (not succinct, not zero-knowledge). It can be continued by [`prove_step`](Self::prove_step).
pub struct RecursiveSNARK {
    h: NonNull<ffi::mzkpRecursiveSNARK>,
}
unsafe impl Send for RecursiveSNARK {}

impl Drop for RecursiveSNARK {
    fn drop(&mut self) {
        unsafe { ffi::mzkpRecursiveSNARKDestroy(self.h.as_ptr()) }
    }
}

impl RecursiveSNARK {
    /// Makes the IVC proof of the base step from `z0`. `c` must be the circuit of `pp`.
    pub fn new(pp: &PublicParams, c: &Circuit, z0: &[Fr]) -> Result<RecursiveSNARK, Error> {
        if z0.len() != pp.arity() || c.arity() != pp.arity() {
            return Err(Error::InvalidArgument("the length of z0 is not arity"));
        }
        let h = unsafe { ffi::mzkpRecursiveSNARKCreate(pp.h.as_ptr(), c.h.as_ptr(), z0.as_ptr()) };
        NonNull::new(h)
            .map(|h| RecursiveSNARK { h })
            .ok_or(Error::Prove)
    }
    /// Proves one more step (the first call only sets the number of the steps to 1 as nova-snark).
    pub fn prove_step(&mut self, pp: &PublicParams, c: &Circuit) -> Result<(), Error> {
        if c.arity() != pp.arity() || self.arity() != pp.arity() {
            return Err(Error::InvalidArgument(
                "the circuit is not that of the parameters",
            ));
        }
        if unsafe { ffi::mzkpProveStep(self.h.as_ptr(), pp.h.as_ptr(), c.h.as_ptr()) } == 1 {
            Ok(())
        } else {
            Err(Error::Prove)
        }
    }
    /// Verifies the proof of `num_steps` steps from `z0` and returns `z_{num_steps}`.
    pub fn verify(&self, pp: &PublicParams, num_steps: usize, z0: &[Fr]) -> Result<Vec<Fr>, Error> {
        let arity = pp.arity();
        if z0.len() != arity {
            return Err(Error::InvalidArgument("the length of z0 is not arity"));
        }
        if self.arity() != arity {
            return Err(Error::Verify);
        }
        let mut z = vec![Fr::zero(); arity];
        let r = unsafe {
            ffi::mzkpVerify(
                z.as_mut_ptr(),
                self.h.as_ptr(),
                pp.h.as_ptr(),
                num_steps as u64,
                z0.as_ptr(),
            )
        };
        if r == 1 {
            Ok(z)
        } else {
            Err(Error::Verify)
        }
    }
    /// The number of the steps proved so far.
    pub fn num_steps(&self) -> usize {
        unsafe { ffi::mzkpGetNumSteps(self.h.as_ptr()) as usize }
    }
    /// The number of the elements of `z_i`.
    pub fn arity(&self) -> usize {
        unsafe { ffi::mzkpRecursiveSNARKGetArity(self.h.as_ptr()) as usize }
    }
    /// The current `z_i` (not verified).
    pub fn outputs(&self) -> Vec<Fr> {
        let mut z = vec![Fr::zero(); self.arity()];
        unsafe { ffi::mzkpGetOutputs(z.as_mut_ptr(), self.h.as_ptr()) };
        z
    }
    /// Returns the whole state of the proof.
    pub fn serialize(&self) -> Result<Vec<u8>, Error> {
        let h = self.h.as_ptr();
        let n = unsafe { ffi::mzkpRecursiveSNARKGetSerializedByteSize(h) };
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mzkpRecursiveSNARKSerialize(buf, max, h)
        })
    }
    /// Reads the data of [`serialize`](Self::serialize). The proof is not verified: call [`verify`](Self::verify).
    pub fn deserialize(buf: &[u8]) -> Result<RecursiveSNARK, Error> {
        init_lib()?;
        let h =
            unsafe { ffi::mzkpRecursiveSNARKDeserialize(buf.as_ptr() as *const c_void, buf.len()) };
        NonNull::new(h)
            .map(|h| RecursiveSNARK { h })
            .ok_or(Error::Load("the IVC proof"))
    }
}

/// A succinct zero-knowledge proof (about 10 KB) made from an IVC proof.
pub struct CompressedSNARK {
    h: NonNull<ffi::mzkpCompressedSNARK>,
}
unsafe impl Send for CompressedSNARK {}

impl Drop for CompressedSNARK {
    fn drop(&mut self) {
        unsafe { ffi::mzkpCompressedSNARKDestroy(self.h.as_ptr()) }
    }
}

impl CompressedSNARK {
    /// Makes the compressed SNARK of the IVC proof `rs`, which must have at least one step.
    pub fn prove(pp: &PublicParams, rs: &RecursiveSNARK) -> Result<CompressedSNARK, Error> {
        if rs.arity() != pp.arity() {
            return Err(Error::InvalidArgument(
                "the proof is not that of the parameters",
            ));
        }
        let h = unsafe { ffi::mzkpCompressedSNARKProve(pp.h.as_ptr(), rs.h.as_ptr()) };
        NonNull::new(h)
            .map(|h| CompressedSNARK { h })
            .ok_or(Error::Prove)
    }
    /// Verifies the proof of `num_steps` steps from `z0` and returns `z_{num_steps}`.
    pub fn verify(&self, pp: &PublicParams, num_steps: usize, z0: &[Fr]) -> Result<Vec<Fr>, Error> {
        let arity = pp.arity();
        if z0.len() != arity {
            return Err(Error::InvalidArgument("the length of z0 is not arity"));
        }
        let mut z = vec![Fr::zero(); arity];
        let r = unsafe {
            ffi::mzkpCompressedSNARKVerify(
                z.as_mut_ptr(),
                self.h.as_ptr(),
                pp.h.as_ptr(),
                num_steps as u64,
                z0.as_ptr(),
            )
        };
        if r == 1 {
            Ok(z)
        } else {
            Err(Error::Verify)
        }
    }
    pub fn serialize(&self) -> Result<Vec<u8>, Error> {
        let h = self.h.as_ptr();
        let n = unsafe { ffi::mzkpCompressedSNARKGetSerializedByteSize(h) };
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mzkpCompressedSNARKSerialize(buf, max, h)
        })
    }
    /// Reads the data of [`serialize`](Self::serialize). The proof is not verified: call [`verify`](Self::verify).
    pub fn deserialize(buf: &[u8]) -> Result<CompressedSNARK, Error> {
        init_lib()?;
        let h = unsafe {
            ffi::mzkpCompressedSNARKDeserialize(buf.as_ptr() as *const c_void, buf.len())
        };
        NonNull::new(h)
            .map(|h| CompressedSNARK { h })
            .ok_or(Error::Load("the compressed SNARK"))
    }
}
