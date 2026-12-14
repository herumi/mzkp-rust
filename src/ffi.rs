//! The declarations of the C API of mzkp (mzkp/mzkp.h, mzkp/groth16.h) and of the part of mcl (mcl/bn.h) which this crate uses.
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use crate::{Fr, G1, G2};
use std::os::raw::{c_char, c_int, c_void};

extern "C" {
    pub fn mclBn_getFrByteSize() -> c_int;
    pub fn mclBn_getFpByteSize() -> c_int;

    pub fn mclBnFr_setInt(y: *mut Fr, x: i64);
    pub fn mclBnFr_setStr(x: *mut Fr, buf: *const c_char, bufSize: usize, ioMode: c_int) -> c_int;
    pub fn mclBnFr_getStr(
        buf: *mut c_char,
        maxBufSize: usize,
        x: *const Fr,
        ioMode: c_int,
    ) -> usize;
    pub fn mclBnFr_setLittleEndianMod(x: *mut Fr, buf: *const c_void, bufSize: usize) -> c_int;
    pub fn mclBnFr_setByCSPRNG(x: *mut Fr) -> c_int;
    pub fn mclBnFr_serialize(buf: *mut c_void, maxBufSize: usize, x: *const Fr) -> usize;
    pub fn mclBnFr_deserialize(x: *mut Fr, buf: *const c_void, bufSize: usize) -> usize;
    pub fn mclBnFr_isEqual(x: *const Fr, y: *const Fr) -> c_int;
    pub fn mclBnFr_isZero(x: *const Fr) -> c_int;
    pub fn mclBnFr_isOne(x: *const Fr) -> c_int;
    pub fn mclBnFr_neg(y: *mut Fr, x: *const Fr);
    pub fn mclBnFr_inv(y: *mut Fr, x: *const Fr);
    pub fn mclBnFr_sqr(y: *mut Fr, x: *const Fr);
    pub fn mclBnFr_add(z: *mut Fr, x: *const Fr, y: *const Fr);
    pub fn mclBnFr_sub(z: *mut Fr, x: *const Fr, y: *const Fr);
    pub fn mclBnFr_mul(z: *mut Fr, x: *const Fr, y: *const Fr);
    pub fn mclBnFr_div(z: *mut Fr, x: *const Fr, y: *const Fr);

    pub fn mclBnG1_isEqual(x: *const G1, y: *const G1) -> c_int;
    pub fn mclBnG1_isZero(x: *const G1) -> c_int;
    pub fn mclBnG1_isValid(x: *const G1) -> c_int;
    pub fn mclBnG1_getStr(
        buf: *mut c_char,
        maxBufSize: usize,
        x: *const G1,
        ioMode: c_int,
    ) -> usize;
    pub fn mclBnG1_serialize(buf: *mut c_void, maxBufSize: usize, x: *const G1) -> usize;
    pub fn mclBnG1_deserialize(x: *mut G1, buf: *const c_void, bufSize: usize) -> usize;

    pub fn mclBnG2_isEqual(x: *const G2, y: *const G2) -> c_int;
    pub fn mclBnG2_isZero(x: *const G2) -> c_int;
    pub fn mclBnG2_isValid(x: *const G2) -> c_int;
    pub fn mclBnG2_getStr(
        buf: *mut c_char,
        maxBufSize: usize,
        x: *const G2,
        ioMode: c_int,
    ) -> usize;
    pub fn mclBnG2_serialize(buf: *mut c_void, maxBufSize: usize, x: *const G2) -> usize;
    pub fn mclBnG2_deserialize(x: *mut G2, buf: *const c_void, bufSize: usize) -> usize;
}

// mzkp/mzkp.h
#[cfg(any(feature = "bn254", feature = "bn382"))]
pub use ivc::*;
#[cfg(any(feature = "bn254", feature = "bn382"))]
mod ivc {
    use super::*;

    #[repr(C)]
    pub struct mzkpStepCircuit {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct mzkpPublicParams {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct mzkpRecursiveSNARK {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct mzkpCompressedSNARK {
        _private: [u8; 0],
    }
    pub type WitnessFn =
        unsafe extern "C" fn(W: *mut Fr, zIn: *const Fr, userData: *mut c_void) -> c_int;

    #[repr(C)]
    pub struct mzkpStepCircuitR1CS {
        pub Arow: *const u32,
        pub Acol: *const u32,
        pub Aval: *const Fr,
        pub Brow: *const u32,
        pub Bcol: *const u32,
        pub Bval: *const Fr,
        pub Crow: *const u32,
        pub Ccol: *const u32,
        pub Cval: *const Fr,
        pub zInIdx: *const u32,
        pub zOutIdx: *const u32,
        pub witness: Option<WitnessFn>,
        pub userData: *mut c_void,
        pub numCons: u32,
        pub numVars: u32,
        pub arity: u32,
        pub Annz: u32,
        pub Bnnz: u32,
        pub Cnnz: u32,
    }

    extern "C" {
        pub fn mzkpInit(compiledTimeVar: c_int) -> c_int;
        pub fn mzkpSetNumThreads(n: u32);
        pub fn mzkpFreeBuffers();

        pub fn mzkpStepCircuitCreate(c: *const mzkpStepCircuitR1CS) -> *mut mzkpStepCircuit;
        pub fn mzkpStepCircuitDestroy(c: *mut mzkpStepCircuit);
        pub fn mzkpStepCircuitGetArity(c: *const mzkpStepCircuit) -> u32;

        pub fn mzkpPublicParamsCreate(c: *const mzkpStepCircuit) -> *mut mzkpPublicParams;
        pub fn mzkpPublicParamsCreateKZGEx(
            c: *const mzkpStepCircuit,
            ptauFile: *const c_char,
            preprocessing: c_int,
        ) -> *mut mzkpPublicParams;
        pub fn mzkpPublicParamsSetKZGOpening(
            pp: *mut mzkpPublicParams,
            numCommitments: c_int,
        ) -> c_int;
        pub fn mzkpPublicParamsGetKZGOpening(pp: *const mzkpPublicParams) -> c_int;
        pub fn mzkpPublicParamsIsKZG(pp: *const mzkpPublicParams) -> c_int;
        pub fn mzkpPublicParamsIsPreprocessing(pp: *const mzkpPublicParams) -> c_int;
        pub fn mzkpPublicParamsDestroy(pp: *mut mzkpPublicParams);
        pub fn mzkpPublicParamsGetArity(pp: *const mzkpPublicParams) -> u32;
        pub fn mzkpPublicParamsGetNumCons(pp: *const mzkpPublicParams, primary: c_int) -> u32;
        pub fn mzkpPublicParamsGetNumVars(pp: *const mzkpPublicParams, primary: c_int) -> u32;
        pub fn mzkpPublicParamsGetDigest(digest: *mut Fr, pp: *const mzkpPublicParams);
        pub fn mzkpPublicParamsGetSerializedByteSize(pp: *const mzkpPublicParams) -> usize;
        pub fn mzkpPublicParamsSerialize(
            buf: *mut c_void,
            maxBufSize: usize,
            pp: *const mzkpPublicParams,
        ) -> usize;
        pub fn mzkpPublicParamsDeserialize(
            buf: *const c_void,
            bufSize: usize,
        ) -> *mut mzkpPublicParams;

        pub fn mzkpRecursiveSNARKCreate(
            pp: *const mzkpPublicParams,
            c: *const mzkpStepCircuit,
            z0: *const Fr,
        ) -> *mut mzkpRecursiveSNARK;
        pub fn mzkpRecursiveSNARKDestroy(s: *mut mzkpRecursiveSNARK);
        pub fn mzkpProveStep(
            s: *mut mzkpRecursiveSNARK,
            pp: *const mzkpPublicParams,
            c: *const mzkpStepCircuit,
        ) -> c_int;
        pub fn mzkpVerify(
            zOut: *mut Fr,
            s: *const mzkpRecursiveSNARK,
            pp: *const mzkpPublicParams,
            numSteps: u64,
            z0: *const Fr,
        ) -> c_int;
        pub fn mzkpGetNumSteps(s: *const mzkpRecursiveSNARK) -> u64;
        pub fn mzkpRecursiveSNARKGetArity(s: *const mzkpRecursiveSNARK) -> u32;
        pub fn mzkpGetOutputs(zi: *mut Fr, s: *const mzkpRecursiveSNARK);
        pub fn mzkpRecursiveSNARKGetSerializedByteSize(s: *const mzkpRecursiveSNARK) -> usize;
        pub fn mzkpRecursiveSNARKSerialize(
            buf: *mut c_void,
            maxBufSize: usize,
            s: *const mzkpRecursiveSNARK,
        ) -> usize;
        pub fn mzkpRecursiveSNARKDeserialize(
            buf: *const c_void,
            bufSize: usize,
        ) -> *mut mzkpRecursiveSNARK;

        pub fn mzkpCompressedSNARKProve(
            pp: *const mzkpPublicParams,
            s: *const mzkpRecursiveSNARK,
        ) -> *mut mzkpCompressedSNARK;
        pub fn mzkpCompressedSNARKDestroy(c: *mut mzkpCompressedSNARK);
        pub fn mzkpCompressedSNARKVerify(
            zOut: *mut Fr,
            c: *const mzkpCompressedSNARK,
            pp: *const mzkpPublicParams,
            numSteps: u64,
            z0: *const Fr,
        ) -> c_int;
        pub fn mzkpCompressedSNARKGetSerializedByteSize(c: *const mzkpCompressedSNARK) -> usize;
        pub fn mzkpCompressedSNARKSerialize(
            buf: *mut c_void,
            maxBufSize: usize,
            c: *const mzkpCompressedSNARK,
        ) -> usize;
        pub fn mzkpCompressedSNARKDeserialize(
            buf: *const c_void,
            bufSize: usize,
        ) -> *mut mzkpCompressedSNARK;
    }
}

// mzkp/groth16.h
#[cfg(any(feature = "bn254", feature = "bls12-381"))]
pub use g16::*;
#[cfg(any(feature = "bn254", feature = "bls12-381"))]
mod g16 {
    use super::*;
    use crate::groth16::Proof;

    #[repr(C)]
    pub struct mzkpGroth16Pk {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct mzkpGroth16Vk {
        _private: [u8; 0],
    }

    extern "C" {
        pub fn mzkpGroth16Init(compiledTimeVar: c_int) -> c_int;

        pub fn mzkpGroth16LoadPkFromZkey(path: *const c_char) -> *mut mzkpGroth16Pk;
        pub fn mzkpGroth16LoadPkFromZkeyBuf(
            buf: *const c_void,
            bufSize: usize,
        ) -> *mut mzkpGroth16Pk;
        pub fn mzkpGroth16DestroyPk(pk: *mut mzkpGroth16Pk);
        pub fn mzkpGroth16GetPkNumWires(pk: *const mzkpGroth16Pk) -> u32;
        pub fn mzkpGroth16GetPkNumPublicSignals(pk: *const mzkpGroth16Pk) -> u32;
        pub fn mzkpGroth16GetPkDomainSize(pk: *const mzkpGroth16Pk) -> u32;

        pub fn mzkpGroth16LoadVkFromZkey(path: *const c_char) -> *mut mzkpGroth16Vk;
        pub fn mzkpGroth16LoadVkFromZkeyBuf(
            buf: *const c_void,
            bufSize: usize,
        ) -> *mut mzkpGroth16Vk;
        pub fn mzkpGroth16CreateVkFromJson(str: *const c_char, size: usize) -> *mut mzkpGroth16Vk;
        pub fn mzkpGroth16GetVkJson(
            buf: *mut c_char,
            maxBufSize: usize,
            vk: *const mzkpGroth16Vk,
        ) -> usize;
        pub fn mzkpGroth16DestroyVk(vk: *mut mzkpGroth16Vk);
        pub fn mzkpGroth16GetVkNumPublicSignals(vk: *const mzkpGroth16Vk) -> u32;
        pub fn mzkpGroth16GetVkSerializedByteSize(vk: *const mzkpGroth16Vk) -> usize;
        pub fn mzkpGroth16SerializeVk(
            buf: *mut c_void,
            maxBufSize: usize,
            vk: *const mzkpGroth16Vk,
        ) -> usize;
        pub fn mzkpGroth16DeserializeVk(buf: *const c_void, bufSize: usize) -> *mut mzkpGroth16Vk;

        pub fn mzkpGroth16SetupFromR1cs(
            pk: *mut *mut mzkpGroth16Pk,
            vk: *mut *mut mzkpGroth16Vk,
            path: *const c_char,
        ) -> c_int;
        pub fn mzkpGroth16SetupFromR1csBuf(
            pk: *mut *mut mzkpGroth16Pk,
            vk: *mut *mut mzkpGroth16Vk,
            buf: *const c_void,
            bufSize: usize,
        ) -> c_int;
        pub fn mzkpGroth16SaveZkey(
            path: *const c_char,
            pk: *const mzkpGroth16Pk,
            vk: *const mzkpGroth16Vk,
        ) -> c_int;

        pub fn mzkpGroth16LoadWtnsBuf(
            z: *mut Fr,
            maxN: usize,
            buf: *const c_void,
            bufSize: usize,
        ) -> usize;

        pub fn mzkpGroth16Prove(
            proof: *mut Proof,
            pk: *const mzkpGroth16Pk,
            z: *const Fr,
            n: usize,
        ) -> c_int;
        pub fn mzkpGroth16Verify(
            vk: *const mzkpGroth16Vk,
            proof: *const Proof,
            X: *const Fr,
            n: usize,
        ) -> c_int;

        pub fn mzkpGroth16GetProofSerializedByteSize() -> usize;
        pub fn mzkpGroth16SerializeProof(
            buf: *mut c_void,
            maxBufSize: usize,
            proof: *const Proof,
        ) -> usize;
        pub fn mzkpGroth16DeserializeProof(
            proof: *mut Proof,
            buf: *const c_void,
            bufSize: usize,
        ) -> usize;

        pub fn mzkpGroth16GetProofJson(
            buf: *mut c_char,
            maxBufSize: usize,
            proof: *const Proof,
        ) -> usize;
        pub fn mzkpGroth16SetProofJson(proof: *mut Proof, str: *const c_char, size: usize)
            -> c_int;
        pub fn mzkpGroth16GetPublicJson(
            buf: *mut c_char,
            maxBufSize: usize,
            X: *const Fr,
            n: usize,
        ) -> usize;
        pub fn mzkpGroth16SetPublicJson(
            X: *mut Fr,
            n: usize,
            str: *const c_char,
            size: usize,
        ) -> c_int;
    }
}
