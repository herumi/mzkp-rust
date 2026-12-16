//! Rust binding of [mzkp](https://github.com/herumi/mzkp), a zero-knowledge proof library on [mcl](https://github.com/herumi/mcl).
//!
//! - [`groth16`]: the prover and the verifier of Groth16 for the files of Circom / snarkjs (`.zkey`, `.wtns`, `.r1cs`, `proof.json`, ...)
//! - [`nova`]: the IVC of Nova (`PublicParams`, `RecursiveSNARK`, `CompressedSNARK`)
//!
//! The curve is fixed at compile time by a feature.
//!
//! | feature | curve | modules |
//! |---|---|---|
//! | `bn254` (default) | BN254 and Grumpkin | `groth16`, `nova` |
//! | `bls12-381` | BLS12-381 | `groth16` |
//! | `bn382` | BN382 and Grumpkin382 | `nova` |
//!
//! [`Fp`], [`Fr`], [`G1`], [`G2`], [`GT`] and the pairing have the same API as [mcl_rust](https://github.com/herumi/mcl-rust)
//! (`src/api.rs` is a copy of the file of mcl_rust), with a few additions such as `Copy` and the operators of the values.
//! mzkp_rust links its own mcl, so it can't be used with mcl_rust in the same program.
//!
//! The library is initialized at the first use, so [`init`] need not be called.
//! It is kept for the source compatibility with mcl_rust.

extern crate alloc;
extern crate link_cplusplus;

mod ffi;
#[cfg(any(feature = "bn254", feature = "bls12-381"))]
pub mod groth16;
#[cfg(any(feature = "bn254", feature = "bn382"))]
pub mod nova;

use std::ffi::CString;
use std::fmt;
use std::ops::Neg;
use std::os::raw::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

// the number of the 64-bit limbs of Fp and Fr of the native library
#[cfg(feature = "bn254")]
const MCLBN_FP_UNIT_SIZE: usize = 4;
#[cfg(not(feature = "bn254"))]
const MCLBN_FP_UNIT_SIZE: usize = 6;
#[cfg(feature = "bn382")]
const MCLBN_FR_UNIT_SIZE: usize = 6;
#[cfg(not(feature = "bn382"))]
const MCLBN_FR_UNIT_SIZE: usize = 4;
// MCLBN_COMPILED_TIME_VAR of mcl/bn.h
const COMPILED_TIME_VAR: i32 = (MCLBN_FR_UNIT_SIZE * 10 + MCLBN_FP_UNIT_SIZE) as i32;

// the curve of the feature in the names of mcl/bn.h (BN254 of mzkp is MCL_BN_SNARK1, not MCL_BN254)
#[cfg(feature = "bn254")]
const CURVE_TYPE: CurveType = CurveType::SNARK;
#[cfg(feature = "bls12-381")]
const CURVE_TYPE: CurveType = CurveType::BLS12_381;
#[cfg(feature = "bn382")]
const CURVE_TYPE: CurveType = CurveType::BN382;

/// The error of this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The initialization of the library failed.
    Init,
    /// An argument is invalid (a wrong length, an index out of range, a path with a NUL character, ...).
    InvalidArgument(&'static str),
    /// A file or data could not be read (not found, broken, of another curve, ...).
    Load(&'static str),
    /// The setup failed.
    Setup,
    /// The prover failed.
    Prove,
    /// The proof is not valid.
    Verify,
    /// The serialization failed.
    Serialize,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Init => write!(f, "the initialization of mzkp failed"),
            Error::InvalidArgument(s) => write!(f, "invalid argument: {}", s),
            Error::Load(s) => write!(f, "can't load {}", s),
            Error::Setup => write!(f, "the setup failed"),
            Error::Prove => write!(f, "the prover failed"),
            Error::Verify => write!(f, "the proof is not valid"),
            Error::Serialize => write!(f, "the serialization failed"),
        }
    }
}

impl std::error::Error for Error {}

static INIT: OnceLock<bool> = OnceLock::new();
// true after the initialization succeeded
static READY: AtomicBool = AtomicBool::new(false);

/// Initializes the library once. All the functions of this crate call it first.
pub(crate) fn init_lib() -> Result<(), Error> {
    let ok = *INIT.get_or_init(|| {
        // mzkpGroth16Init calls mzkpInit if the curve has the partner curve
        #[cfg(any(feature = "bn254", feature = "bn382"))]
        let r = unsafe { ffi::mzkpInit(COMPILED_TIME_VAR) };
        #[cfg(not(any(feature = "bn254", feature = "bn382")))]
        let r = unsafe { ffi::mzkpGroth16Init(COMPILED_TIME_VAR) };
        if r == 1 {
            READY.store(true, Ordering::Release);
        }
        r == 1
    });
    if ok {
        Ok(())
    } else {
        Err(Error::Init)
    }
}

#[cold]
#[inline(never)]
fn init_or_panic_cold() {
    if init_lib().is_err() {
        panic!("the initialization of mzkp failed");
    }
}

// one load and one branch after the initialization, so that it can be put before every call of the C API
#[inline(always)]
fn init_or_panic() {
    if !READY.load(Ordering::Acquire) {
        init_or_panic_cold();
    }
}

// api.rs puts it before every call of the C API
macro_rules! ensure_init {
    () => {
        crate::init_or_panic()
    };
}

/// Returns `true` if `curve` is the curve of the feature and the library is initialized.
///
/// The library is initialized at the first use, so this function need not be called.
/// It is for the source compatibility with mcl_rust. The curve is fixed by the feature:
///
/// | feature | `curve` |
/// |---|---|
/// | `bn254` | [`CurveType::SNARK`] (`MCL_BN_SNARK1`, not [`CurveType::BN254`]) |
/// | `bls12-381` | [`CurveType::BLS12_381`] |
/// | `bn382` | [`CurveType::BN382`] |
pub fn init(curve: CurveType) -> bool {
    curve == CURVE_TYPE && init_lib().is_ok()
}

// used by set_by_csprng of api.rs
fn fill_random(buf: &mut [u8]) {
    getrandom::getrandom(buf).expect("getrandom failed");
}

/// Sets the number of the threads used by the provers and the verifiers.
/// `n = 0` is the default (the environment variable `MZKP_NUM_THREADS` if it is set, otherwise the hardware concurrency).
/// The results do not depend on the number of the threads.
///
/// # Safety
/// This function is not thread safe: no other function of this crate may be running.
#[cfg(any(feature = "bn254", feature = "bn382"))]
pub unsafe fn set_num_threads(n: u32) {
    init_or_panic();
    ffi::mzkpSetNumThreads(n)
}

/// Frees the buffers kept for the reuse across the proofs. The next proof allocates them again.
///
/// # Safety
/// This function is not thread safe: no other function of this crate may be running.
#[cfg(any(feature = "bn254", feature = "bn382"))]
pub unsafe fn free_buffers() {
    init_or_panic();
    ffi::mzkpFreeBuffers()
}

pub(crate) fn path_to_cstring(path: &Path) -> Result<CString, Error> {
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let bytes = path
        .to_str()
        .ok_or(Error::InvalidArgument("the path is not UTF-8"))?
        .as_bytes()
        .to_vec();
    CString::new(bytes).map_err(|_| Error::InvalidArgument("the path has a NUL character"))
}

/// Calls `f(buf, maxBufSize)`, which returns the written size or 0, with a buffer which is enlarged while it is too small.
#[cfg(any(feature = "bn254", feature = "bls12-381"))]
pub(crate) fn get_bytes_grow(f: impl Fn(*mut c_void, usize) -> usize) -> Option<Vec<u8>> {
    let mut size = 1usize << 13;
    while size <= 1 << 28 {
        let mut buf = vec![0u8; size];
        let n = f(buf.as_mut_ptr() as *mut c_void, size);
        if n > 0 && n <= size {
            buf.truncate(n);
            return Some(buf);
        }
        size <<= 2;
    }
    None
}

/// Calls `f(buf, n)` with a buffer of `n` bytes, which must return `n`.
pub(crate) fn get_bytes_exact(
    n: usize,
    f: impl Fn(*mut c_void, usize) -> usize,
) -> Result<Vec<u8>, Error> {
    if n == 0 {
        return Err(Error::Serialize);
    }
    let mut buf = vec![0u8; n];
    if f(buf.as_mut_ptr() as *mut c_void, n) != n {
        return Err(Error::Serialize);
    }
    Ok(buf)
}

// the declarations of the C API of mcl, CurveType, Fp, Fp2, Fr, G1, G2, GT and the pairing functions.
// It is a copy of src/api.rs of mcl_rust and must not be modified here.
include!("api.rs");

// The additions to the API of mcl_rust

macro_rules! copy_eq_impl {
    ($($t:ty),*) => {$(
        impl Copy for $t {}
        impl Eq for $t {}
    )*};
}
copy_eq_impl![Fp, Fp2, Fr, G1, G2, GT];

// the operators of the values (api.rs has the operators of the references)
macro_rules! value_op_impl {
    ($t:ty, $trait:ident, $method:ident, $assign_trait:ident, $assign_method:ident) => {
        impl $trait for $t {
            type Output = $t;
            fn $method(self, rhs: $t) -> $t {
                $trait::$method(&self, &rhs)
            }
        }
        impl $assign_trait for $t {
            fn $assign_method(&mut self, rhs: $t) {
                $assign_trait::$assign_method(self, &rhs)
            }
        }
    };
}
macro_rules! value_add_op_impl {
    ($($t:ty),*) => {$(
        value_op_impl![$t, Add, add, AddAssign, add_assign];
        value_op_impl![$t, Sub, sub, SubAssign, sub_assign];
        impl Neg for $t {
            type Output = $t;
            fn neg(self) -> $t {
                let mut v = <$t>::zero();
                <$t>::neg(&mut v, &self);
                v
            }
        }
    )*};
}
macro_rules! value_mul_op_impl {
    ($($t:ty),*) => {$(
        value_op_impl![$t, Mul, mul, MulAssign, mul_assign];
        value_op_impl![$t, Div, div, DivAssign, div_assign];
    )*};
}
value_add_op_impl![Fp, Fp2, Fr, G1, G2, GT];
value_mul_op_impl![Fp, Fp2, Fr, GT];

impl Fr {
    /// Returns 1.
    pub fn one() -> Fr {
        Fr::from_int(1)
    }
}

impl From<i32> for Fr {
    fn from(x: i32) -> Fr {
        Fr::from_int(x)
    }
}

impl fmt::Display for Fr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.get_str(10))
    }
}
