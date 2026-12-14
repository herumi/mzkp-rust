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
//! The library is initialized at the first use, so there is no `init` function.

extern crate link_cplusplus;

mod ffi;
#[cfg(any(feature = "bn254", feature = "bls12-381"))]
pub mod groth16;
#[cfg(any(feature = "bn254", feature = "bn382"))]
pub mod nova;

use std::ffi::CString;
use std::fmt;
use std::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};
use std::os::raw::{c_char, c_void};
use std::path::Path;
use std::sync::OnceLock;

#[cfg(feature = "bn254")]
const FP_UNIT_SIZE: usize = 4;
#[cfg(not(feature = "bn254"))]
const FP_UNIT_SIZE: usize = 6;
#[cfg(feature = "bn382")]
const FR_UNIT_SIZE: usize = 6;
#[cfg(not(feature = "bn382"))]
const FR_UNIT_SIZE: usize = 4;
// MCLBN_COMPILED_TIME_VAR of mcl/bn.h
const COMPILED_TIME_VAR: i32 = (FR_UNIT_SIZE * 10 + FP_UNIT_SIZE) as i32;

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

/// Initializes the library once. All the functions of this crate call it first.
pub(crate) fn init() -> Result<(), Error> {
    static INIT: OnceLock<bool> = OnceLock::new();
    let ok = *INIT.get_or_init(|| {
        // mzkpGroth16Init calls mzkpInit if the curve has the partner curve
        #[cfg(any(feature = "bn254", feature = "bn382"))]
        let r = unsafe { ffi::mzkpInit(COMPILED_TIME_VAR) };
        #[cfg(not(any(feature = "bn254", feature = "bn382")))]
        let r = unsafe { ffi::mzkpGroth16Init(COMPILED_TIME_VAR) };
        r == 1
    });
    if ok {
        Ok(())
    } else {
        Err(Error::Init)
    }
}

fn init_or_panic() {
    if init().is_err() {
        panic!("the initialization of mzkp failed");
    }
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

fn get_str_impl(max: usize, f: impl Fn(*mut c_char, usize) -> usize) -> String {
    let mut buf = vec![0u8; max];
    let n = f(buf.as_mut_ptr() as *mut c_char, max);
    if n == 0 || n > max {
        panic!("getStr");
    }
    buf.truncate(n);
    String::from_utf8(buf).expect("getStr returned invalid UTF-8")
}

#[derive(Default, Clone, Copy)]
#[repr(C)]
struct Fp {
    d: [u64; FP_UNIT_SIZE],
}

#[derive(Default, Clone, Copy)]
#[repr(C)]
struct Fp2 {
    d: [Fp; 2],
}

/// An element of the scalar field `Fr` (the field of the circuits), in the Montgomery representation.
#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct Fr {
    d: [u64; FR_UNIT_SIZE],
}

impl Fr {
    /// Returns 0.
    pub fn zero() -> Fr {
        Fr::default()
    }
    /// Returns 1.
    pub fn one() -> Fr {
        Fr::from_int(1)
    }
    /// Returns the value of the integer `x`.
    pub fn from_int(x: i64) -> Fr {
        init_or_panic();
        let mut v = Fr::default();
        unsafe { ffi::mclBnFr_setInt(&mut v, x) };
        v
    }
    /// Returns the value of `s` in the base 2, 10 or 16, or `None` if `s` is invalid or not less than the order.
    pub fn from_str(s: &str, base: i32) -> Option<Fr> {
        init_or_panic();
        let mut v = Fr::default();
        let r = unsafe { ffi::mclBnFr_setStr(&mut v, s.as_ptr() as *const c_char, s.len(), base) };
        if r == 0 {
            Some(v)
        } else {
            None
        }
    }
    /// Returns the string of `self` in the base 2, 10 or 16.
    pub fn get_str(&self, base: i32) -> String {
        init_or_panic();
        get_str_impl(1024, |buf, max| unsafe {
            ffi::mclBnFr_getStr(buf, max, self, base)
        })
    }
    /// Returns the value of the little endian integer `buf` modulo the order, or `None` if `buf` is too long (more than twice the size of `Fr`).
    pub fn from_le_bytes_mod(buf: &[u8]) -> Option<Fr> {
        init_or_panic();
        let mut v = Fr::default();
        let r = unsafe {
            ffi::mclBnFr_setLittleEndianMod(&mut v, buf.as_ptr() as *const c_void, buf.len())
        };
        if r == 0 {
            Some(v)
        } else {
            None
        }
    }
    /// Returns a random value made by the cryptographically secure random number generator of the OS.
    pub fn random() -> Fr {
        init_or_panic();
        let mut v = Fr::default();
        if unsafe { ffi::mclBnFr_setByCSPRNG(&mut v) } != 0 {
            panic!("mclBnFr_setByCSPRNG");
        }
        v
    }
    /// Returns the serialized bytes (the little endian integer of the fixed size).
    pub fn serialize(&self) -> Vec<u8> {
        init_or_panic();
        let n = unsafe { ffi::mclBn_getFrByteSize() } as usize;
        get_bytes_exact(n, |buf, max| unsafe {
            ffi::mclBnFr_serialize(buf, max, self)
        })
        .expect("mclBnFr_serialize")
    }
    /// Returns the value of the serialized bytes, or `None` if `buf` is invalid.
    pub fn deserialize(buf: &[u8]) -> Option<Fr> {
        init_or_panic();
        let mut v = Fr::default();
        let n =
            unsafe { ffi::mclBnFr_deserialize(&mut v, buf.as_ptr() as *const c_void, buf.len()) };
        if n > 0 && n == buf.len() {
            Some(v)
        } else {
            None
        }
    }
    pub fn is_zero(&self) -> bool {
        init_or_panic();
        unsafe { ffi::mclBnFr_isZero(self) == 1 }
    }
    pub fn is_one(&self) -> bool {
        init_or_panic();
        unsafe { ffi::mclBnFr_isOne(self) == 1 }
    }
    /// Returns `self * self`.
    pub fn square(&self) -> Fr {
        init_or_panic();
        let mut v = Fr::default();
        unsafe { ffi::mclBnFr_sqr(&mut v, self) };
        v
    }
    /// Returns `1 / self` (0 if `self` is 0).
    pub fn inv(&self) -> Fr {
        init_or_panic();
        let mut v = Fr::default();
        unsafe { ffi::mclBnFr_inv(&mut v, self) };
        v
    }
}

impl PartialEq for Fr {
    fn eq(&self, rhs: &Fr) -> bool {
        init_or_panic();
        unsafe { ffi::mclBnFr_isEqual(self, rhs) == 1 }
    }
}
impl Eq for Fr {}

impl From<i64> for Fr {
    fn from(x: i64) -> Fr {
        Fr::from_int(x)
    }
}

impl fmt::Display for Fr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.get_str(10))
    }
}
impl fmt::Debug for Fr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fr({})", self.get_str(10))
    }
}

macro_rules! fr_op_impl {
    ($trait:ident, $method:ident, $assign_trait:ident, $assign_method:ident, $f:ident) => {
        impl $trait for Fr {
            type Output = Fr;
            fn $method(self, rhs: Fr) -> Fr {
                init_or_panic();
                let mut v = Fr::default();
                unsafe { ffi::$f(&mut v, &self, &rhs) };
                v
            }
        }
        impl<'a> $trait<&'a Fr> for &'a Fr {
            type Output = Fr;
            fn $method(self, rhs: &Fr) -> Fr {
                init_or_panic();
                let mut v = Fr::default();
                unsafe { ffi::$f(&mut v, self, rhs) };
                v
            }
        }
        impl $assign_trait for Fr {
            fn $assign_method(&mut self, rhs: Fr) {
                init_or_panic();
                let x = *self;
                unsafe { ffi::$f(self, &x, &rhs) };
            }
        }
    };
}
fr_op_impl![Add, add, AddAssign, add_assign, mclBnFr_add];
fr_op_impl![Sub, sub, SubAssign, sub_assign, mclBnFr_sub];
fr_op_impl![Mul, mul, MulAssign, mul_assign, mclBnFr_mul];

impl Neg for Fr {
    type Output = Fr;
    fn neg(self) -> Fr {
        init_or_panic();
        let mut v = Fr::default();
        unsafe { ffi::mclBnFr_neg(&mut v, &self) };
        v
    }
}

macro_rules! ec_impl {
    ($t:ident, $size_mul:expr, $str_max:expr, $is_equal:ident, $is_zero:ident, $is_valid:ident, $get_str:ident, $serialize:ident, $deserialize:ident) => {
        impl $t {
            /// Returns the point at infinity.
            pub fn zero() -> $t {
                <$t>::default()
            }
            pub fn is_zero(&self) -> bool {
                init_or_panic();
                unsafe { ffi::$is_zero(self) == 1 }
            }
            /// Returns `true` if `self` is on the curve (and in the subgroup of the order r for BLS12-381).
            pub fn is_valid(&self) -> bool {
                init_or_panic();
                unsafe { ffi::$is_valid(self) == 1 }
            }
            /// Returns the string of mcl: `0` (the point at infinity) or `1 <x> <y>` in the base 10 or 16.
            pub fn get_str(&self, base: i32) -> String {
                init_or_panic();
                get_str_impl($str_max, |buf, max| unsafe {
                    ffi::$get_str(buf, max, self, base)
                })
            }
            /// Returns the serialized bytes of mcl (the compressed point).
            pub fn serialize(&self) -> Vec<u8> {
                init_or_panic();
                let n = unsafe { ffi::mclBn_getFpByteSize() } as usize * $size_mul;
                get_bytes_exact(n, |buf, max| unsafe { ffi::$serialize(buf, max, self) })
                    .expect("serialize")
            }
            /// Returns the point of the serialized bytes, or `None` if `buf` is not a valid point.
            pub fn deserialize(buf: &[u8]) -> Option<$t> {
                init_or_panic();
                let mut v = <$t>::default();
                let n =
                    unsafe { ffi::$deserialize(&mut v, buf.as_ptr() as *const c_void, buf.len()) };
                if n > 0 && n == buf.len() {
                    Some(v)
                } else {
                    None
                }
            }
        }
        impl PartialEq for $t {
            fn eq(&self, rhs: &$t) -> bool {
                init_or_panic();
                unsafe { ffi::$is_equal(self, rhs) == 1 }
            }
        }
        impl Eq for $t {}
        impl fmt::Debug for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($t), self.get_str(16))
            }
        }
    };
}

/// A point of the group `G1` of the pairing curve, in the Jacobian coordinates.
#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct G1 {
    x: Fp,
    y: Fp,
    z: Fp,
}
ec_impl![
    G1,
    1,
    1024,
    mclBnG1_isEqual,
    mclBnG1_isZero,
    mclBnG1_isValid,
    mclBnG1_getStr,
    mclBnG1_serialize,
    mclBnG1_deserialize
];

/// A point of the group `G2` of the pairing curve, in the Jacobian coordinates.
#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct G2 {
    x: Fp2,
    y: Fp2,
    z: Fp2,
}
ec_impl![
    G2,
    2,
    2048,
    mclBnG2_isEqual,
    mclBnG2_isZero,
    mclBnG2_isValid,
    mclBnG2_getStr,
    mclBnG2_serialize,
    mclBnG2_deserialize
];
