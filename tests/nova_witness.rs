// a separate file (process) from nova.rs, which calls set_num_threads
#![cfg(any(feature = "bn254", feature = "bn382"))]

use mzkp::nova::*;
use mzkp::{Error, Fr};

fn cubic_r1cs() -> R1cs {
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
        z_out: vec![4],
    }
}

// a witness generator which fails (false) or panics (true)
struct Bad(bool);
impl StepCircuit for Bad {
    fn arity(&self) -> usize {
        1
    }
    fn r1cs(&self) -> R1cs {
        cubic_r1cs()
    }
    fn witness(&self, _z_in: &[Fr], _w: &mut [Fr]) -> bool {
        if self.0 {
            panic!("the witness generator panics");
        }
        false
    }
}

struct Good;
impl StepCircuit for Good {
    fn arity(&self) -> usize {
        1
    }
    fn r1cs(&self) -> R1cs {
        cubic_r1cs()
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

// a failure or a panic of the witness generator becomes an error (a panic does not cross the boundary of C)
#[test]
fn witness_failure() {
    let good = Circuit::new(Good).unwrap();
    let pp = PublicParams::setup(&good).unwrap();
    let z0 = [Fr::from_int(3)];
    // A panic aborts the program if the panic strategy is abort (the default of wasm32-wasip1), so only the failure is tested there.
    let cases: &[bool] = if cfg!(panic = "unwind") {
        &[false, true]
    } else {
        &[false]
    };
    for &panics in cases {
        let bad = Circuit::new(Bad(panics)).unwrap();
        let r = RecursiveSNARK::new(&pp, &bad, &z0).and_then(|mut rs| {
            rs.prove_step(&pp, &bad)?;
            rs.prove_step(&pp, &bad)
        });
        assert_eq!(r.err(), Some(Error::Prove));
    }
    // the good one still works
    let mut rs = RecursiveSNARK::new(&pp, &good, &z0).unwrap();
    rs.prove_step(&pp, &good).unwrap();
    rs.prove_step(&pp, &good).unwrap();
    assert_eq!(
        rs.verify(&pp, 2, &z0).unwrap(),
        [Fr::from_int(35 * 35 * 35 + 35 + 5)]
    );
}
