// the same flow as test/mzkp_c_test.cpp of mzkp
#![cfg(any(feature = "bn254", feature = "bn382"))]

use mzkp_rust::nova::*;
use mzkp_rust::{Error, Fr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/*
    z_{i+1} = z_i^3 + z_i + 5
    variables: 1 = x (in), 2 = x2, 3 = x3, 4 = y (out)
    x * x = x2; x2 * x = x3; (x3 + x + 5) * 1 = y
*/
struct Cubic {
    count: Arc<AtomicUsize>,
    bad_z_out: bool,
}

impl StepCircuit for Cubic {
    fn arity(&self) -> usize {
        1
    }
    fn r1cs(&self) -> R1cs {
        let one = Fr::one();
        R1cs {
            num_cons: 3,
            num_vars: 4,
            a: vec![
                (0, 1, one),
                (1, 2, one),
                (2, 3, one),
                (2, 1, one),
                (2, 0, Fr::from_int(5)),
            ],
            b: vec![(0, 1, one), (1, 1, one), (2, 0, one)],
            c: vec![(0, 2, one), (1, 3, one), (2, 4, one)],
            z_in: vec![1],
            z_out: vec![if self.bad_z_out { 5 } else { 4 }],
        }
    }
    fn witness(&self, z_in: &[Fr], w: &mut [Fr]) -> bool {
        self.count.fetch_add(1, Ordering::SeqCst);
        let x = z_in[0];
        let x2 = x * x;
        let x3 = x2 * x;
        w[0] = x;
        w[1] = x2;
        w[2] = x3;
        w[3] = x3 + x + Fr::from_int(5);
        true
    }
}

fn cubic(x: Fr) -> Fr {
    x * x * x + x + Fr::from_int(5)
}

// one test function: set_num_threads and free_buffers must not run with the other functions
#[test]
fn ivc() {
    let count = Arc::new(AtomicUsize::new(0));
    let c = Circuit::new(Cubic {
        count: count.clone(),
        bad_z_out: false,
    })
    .unwrap();
    assert_eq!(c.arity(), 1);
    // an invalid index
    assert!(Circuit::new(Cubic {
        count: count.clone(),
        bad_z_out: true,
    })
    .is_err());

    let pp = PublicParams::setup(&c).unwrap();
    assert_eq!(pp.arity(), 1);
    let (n1, n2) = pp.num_constraints();
    println!("num_constraints primary={} secondary={}", n1, n2);
    assert!(n1 > 10000 && n2 > 0);
    let (v1, v2) = pp.num_variables();
    assert!(v1 > 0 && v2 > 0);
    assert!(!pp.is_kzg() && !pp.is_preprocessing());
    assert_eq!(pp.kzg_opening(), 0);
    let digest = pp.digest();
    assert!(!digest.is_zero());

    let z0 = [Fr::from_int(3)];
    let bad_z0 = [Fr::from_int(4)];
    let mut rs = RecursiveSNARK::new(&pp, &c, &z0).unwrap();
    assert_eq!(rs.num_steps(), 0);
    assert_eq!(rs.arity(), 1);
    assert!(RecursiveSNARK::new(&pp, &c, &[]).is_err());
    let num_steps = 3;
    let mut expect = z0[0];
    for i in 0..num_steps {
        rs.prove_step(&pp, &c).unwrap();
        expect = cubic(expect);
        assert_eq!(rs.num_steps(), i + 1);
        assert_eq!(rs.outputs(), [expect]);
    }
    assert!(count.load(Ordering::SeqCst) >= num_steps);
    let zn = rs.verify(&pp, num_steps, &z0).unwrap();
    assert_eq!(zn, [expect]);
    // the result does not depend on the number of threads (0: back to the default)
    for n in [1, 3, 0] {
        unsafe { mzkp_rust::set_num_threads(n) };
        assert_eq!(rs.verify(&pp, num_steps, &z0).unwrap(), zn);
    }
    // the kept buffers may be freed at any time between the calls
    unsafe { mzkp_rust::free_buffers() };
    assert_eq!(rs.verify(&pp, num_steps, &z0).unwrap(), zn);
    assert_eq!(
        rs.verify(&pp, num_steps + 1, &z0).err(),
        Some(Error::Verify)
    );
    assert_eq!(
        rs.verify(&pp, num_steps, &bad_z0).err(),
        Some(Error::Verify)
    );
    assert!(matches!(
        rs.verify(&pp, num_steps, &[]),
        Err(Error::InvalidArgument(_))
    ));

    // serialize / deserialize
    {
        let buf = pp.serialize().unwrap();
        let pp2 = PublicParams::deserialize(&buf).unwrap();
        assert_eq!(pp2.digest(), digest);
        assert!(PublicParams::deserialize(&buf[..buf.len() - 1]).is_err());
        // an extra byte
        assert!(PublicParams::deserialize(&[&buf[..], &[0]].concat()).is_err());
        let sbuf = rs.serialize().unwrap();
        let mut rs2 = RecursiveSNARK::deserialize(&sbuf).unwrap();
        assert_eq!(rs2.arity(), 1);
        assert_eq!(rs2.num_steps(), num_steps);
        assert_eq!(rs2.verify(&pp2, num_steps, &z0).unwrap(), zn);
        // continue
        rs2.prove_step(&pp2, &c).unwrap();
        assert_eq!(
            rs2.verify(&pp, num_steps + 1, &z0).unwrap(),
            [cubic(expect)]
        );
        assert!(RecursiveSNARK::deserialize(&sbuf[..sbuf.len() - 1]).is_err());
        // an extra byte
        assert!(RecursiveSNARK::deserialize(&[&sbuf[..], &[0]].concat()).is_err());
    }
    // compressed SNARK
    {
        let snark = CompressedSNARK::prove(&pp, &rs).unwrap();
        assert_eq!(snark.verify(&pp, num_steps, &z0).unwrap(), zn);
        assert_eq!(
            snark.verify(&pp, num_steps + 1, &z0).err(),
            Some(Error::Verify)
        );
        assert_eq!(
            snark.verify(&pp, num_steps, &bad_z0).err(),
            Some(Error::Verify)
        );
        let buf = snark.serialize().unwrap();
        println!("compressed SNARK {} bytes", buf.len());
        assert!(buf.len() < 20000);
        let snark2 = CompressedSNARK::deserialize(&buf).unwrap();
        assert_eq!(snark2.verify(&pp, num_steps, &z0).unwrap(), zn);
        assert!(CompressedSNARK::deserialize(&buf[..buf.len() - 1]).is_err());
        // an extra byte
        assert!(CompressedSNARK::deserialize(&[&buf[..], &[0]].concat()).is_err());
        // an IVC proof without a step
        let rs0 = RecursiveSNARK::new(&pp, &c, &z0).unwrap();
        assert!(CompressedSNARK::prove(&pp, &rs0).is_err());

        // KZG public parameters (insecure SRS) and the HyperKZG compressed SNARK
        let mut ppk = PublicParams::setup_kzg(&c, None).unwrap();
        assert!(ppk.is_kzg() && !ppk.is_preprocessing());
        assert_eq!(ppk.kzg_opening(), 1);
        let mut rsk = RecursiveSNARK::new(&ppk, &c, &z0).unwrap();
        for _ in 0..num_steps {
            rsk.prove_step(&ppk, &c).unwrap();
        }
        assert_eq!(rsk.verify(&ppk, num_steps, &z0).unwrap(), zn);
        let snark_k = CompressedSNARK::prove(&ppk, &rsk).unwrap();
        assert_eq!(snark_k.verify(&ppk, num_steps, &z0).unwrap(), zn);
        // a proof of another kind is rejected
        assert_eq!(
            snark.verify(&ppk, num_steps, &z0).err(),
            Some(Error::Verify)
        );
        assert_eq!(
            snark_k.verify(&pp, num_steps, &z0).err(),
            Some(Error::Verify)
        );
        // the opening with two commitments
        ppk.set_kzg_opening(2).unwrap();
        assert_eq!(ppk.kzg_opening(), 2);
        assert_eq!(
            snark_k.verify(&ppk, num_steps, &z0).err(),
            Some(Error::Verify)
        );
        let snark_k2 = CompressedSNARK::prove(&ppk, &rsk).unwrap();
        assert_eq!(snark_k2.verify(&ppk, num_steps, &z0).unwrap(), zn);
        assert!(ppk.set_kzg_opening(3).is_err());
    }
    // the opening can't be set to the parameters of IPA
    let mut pp = pp;
    assert!(pp.set_kzg_opening(1).is_err());
}
