//! The IVC of z_{i+1} = z_i^3 + z_i + 5 and its compressed SNARK.
//! cargo run --release --example cubic

#[cfg(any(feature = "bn254", feature = "bn382"))]
mod ivc {
    use mzkp_rust::nova::*;
    use mzkp_rust::{Error, Fr};
    use std::time::Instant;

    // variables: 1 = x (in), 2 = x2, 3 = x3, 4 = y (out)
    // x * x = x2; x2 * x = x3; (x3 + x + 5) * 1 = y
    struct Cubic;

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

    pub fn run() -> Result<(), Error> {
        let num_steps = 10;
        let c = Circuit::new(Cubic)?;
        let t = Instant::now();
        let pp = PublicParams::setup(&c)?;
        println!(
            "setup {:?} (constraints {:?})",
            t.elapsed(),
            pp.num_constraints()
        );
        let z0 = [Fr::from_int(3)];
        let mut rs = RecursiveSNARK::new(&pp, &c, &z0)?;
        let t = Instant::now();
        for _ in 0..num_steps {
            rs.prove_step(&pp, &c)?;
        }
        println!("prove_step x {} {:?}", num_steps, t.elapsed());
        let zn = rs.verify(&pp, num_steps, &z0)?;
        println!("z_{} = {}", num_steps, zn[0]);
        let t = Instant::now();
        let snark = CompressedSNARK::prove(&pp, &rs)?;
        println!(
            "compress {:?} ({} bytes)",
            t.elapsed(),
            snark.serialize()?.len()
        );
        let t = Instant::now();
        assert_eq!(snark.verify(&pp, num_steps, &z0)?, zn);
        println!("verify {:?}", t.elapsed());
        Ok(())
    }
}

fn main() {
    #[cfg(any(feature = "bn254", feature = "bn382"))]
    ivc::run().unwrap();
    #[cfg(not(any(feature = "bn254", feature = "bn382")))]
    println!("the IVC needs the feature bn254 or bn382");
}
