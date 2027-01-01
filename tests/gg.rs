// GG is available only if the curve has the partner curve.
// The body is a copy of tests/gg.rs of mcl-rust except for the names of the crate and the features.
#![cfg(any(feature = "bn254", feature = "bn382"))]
#![allow(non_snake_case)]

use mzkp::*;
use std::mem;

#[test]
fn gg() {
    let (curve, fr_size) = if cfg!(feature = "bn254") {
        (CurveType::SNARK, 32)
    } else {
        (CurveType::BN382, 48)
    };
    assert_eq!(mem::size_of::<GG>(), fr_size * 3);
    assert!(init(curve));
    assert_eq!(get_gg_serialized_size() as usize, fr_size);

    let P = GG::get_base_point();
    assert!(P.is_valid());
    assert!(!P.is_zero());
    if cfg!(feature = "bn254") {
        // (1, sqrt(-16))
        assert!(P.x.is_one());
        assert_eq!(P.y * P.y, Fr::from_int(-16));
    } else {
        // (-1, 1)
        assert_eq!(P.x, Fr::from_int(-1));
        assert!(P.y.is_one());
    }

    let Z = GG::zero();
    assert!(Z.is_zero());
    assert!(Z.is_valid());
    assert_ne!(Z, P);

    // add, sub, neg, dbl
    let mut P2 = GG::zero();
    GG::dbl(&mut P2, &P);
    assert_eq!(P + P, P2);
    assert_eq!(P2 - P, P);
    let mut N = GG::zero();
    GG::neg(&mut N, &P);
    assert_eq!(N, -P);
    assert!((P + N).is_zero());
    let mut P3 = P2;
    P3 += &P;
    assert_eq!(P3, P2 + P);
    P3 -= P;
    assert_eq!(P3, P2);

    // mul, mul_ct: the scalar is Fp
    let mut Q = GG::zero();
    GG::mul(&mut Q, &P, &Fp::from_int(0));
    assert!(Q.is_zero());
    GG::mul(&mut Q, &P, &Fp::from_int(1));
    assert_eq!(Q, P);
    GG::mul(&mut Q, &P, &Fp::from_int(2));
    assert_eq!(Q, P2);
    // the order of GG is p
    GG::mul(&mut Q, &P, &Fp::from_int(-1));
    assert_eq!(Q, -P);
    let mut a = Fp::zero();
    let mut b = Fp::zero();
    a.set_by_csprng();
    b.set_by_csprng();
    let mut aP = GG::zero();
    let mut bP = GG::zero();
    GG::mul(&mut aP, &P, &a);
    GG::mul(&mut bP, &P, &b);
    GG::mul(&mut Q, &P, &(a + b));
    assert_eq!(Q, aP + bP);
    GG::mul(&mut Q, &aP, &b);
    let mut R = GG::zero();
    GG::mul(&mut R, &bP, &a);
    assert_eq!(Q, R);
    GG::mul_ct(&mut R, &P, &a);
    assert_eq!(R, aP);

    // normalize
    assert!(!aP.z.is_one());
    GG::normalize(&mut R, &aP);
    assert!(R.z.is_one());
    assert_eq!(R, aP);

    // serialize, deserialize
    for x in [aP, Z] {
        let buf = x.serialize();
        assert_eq!(buf.len(), fr_size);
        let mut y = GG::zero();
        assert!(y.deserialize(&buf));
        assert_eq!(x, y);
        let mut long = buf.clone();
        long.push(0);
        assert!(!y.deserialize(&long));
        assert!(!y.deserialize(&buf[..buf.len() - 1]));
        assert!(!y.deserialize(&[]));
    }

    // set_str, get_str
    for base in [10, 16] {
        let s = aP.get_str(base);
        let mut y = GG::zero();
        assert!(y.set_str(&s, base));
        assert_eq!(aP, y);
        assert_eq!(GG::from_str(&s, base), Some(aP));
    }
    // a point which is not on the curve
    assert!(GG::from_str("1 1 1", 10).is_none());

    // mul_vec, mul_vec_mt, mul_each, normalize_vec
    for n in [0, 1, 2, 3, 4, 15, 16, 50, 300] {
        let mut xs = vec![GG::zero(); n];
        let mut ys = vec![Fp::zero(); n];
        let mut sum = Fp::zero();
        for i in 0..n {
            ys[i].set_by_csprng();
            GG::mul(&mut xs[i], &P, &ys[i]);
            sum += ys[i] * ys[i];
        }
        let mut g1 = GG::zero();
        let mut g2 = GG::zero();
        GG::mul_vec(&mut g1, &xs, &ys);
        GG::mul(&mut g2, &P, &sum);
        assert_eq!(g1, g2);
        for cpu_n in [0, 1, 2] {
            let mut g3 = GG::zero();
            GG::mul_vec_mt(&mut g3, &xs, &ys, cpu_n);
            assert_eq!(g1, g3);
        }

        let mut zs = xs.clone();
        GG::mul_each(&mut zs, &ys);
        let mut g4 = GG::zero();
        for i in 0..n {
            let mut t = GG::zero();
            GG::mul(&mut t, &xs[i], &ys[i]);
            assert_eq!(zs[i], t);
            g4 += t;
        }
        assert_eq!(g1, g4);

        let mut ws = vec![GG::zero(); n];
        GG::normalize_vec(&mut ws, &zs);
        for i in 0..n {
            assert_eq!(ws[i], zs[i]);
            assert!(ws[i].is_zero() || ws[i].z.is_one());
        }
        GG::normalize_vec_in_place(&mut zs);
        for i in 0..n {
            assert_eq!(zs[i], ws[i]);
            assert!(zs[i].is_zero() || zs[i].z.is_one());
        }
    }

    // mul_vec_i64_mt, mul_vec_u64_mt
    for n in [0, 1, 2, 3, 4, 15, 16, 50, 300] {
        let edge = [0, 1, -1, i64::MAX, i64::MIN, 0x1234_5678, -0x1234_5678];
        let mut xs = vec![GG::zero(); n];
        let mut ys = vec![0i64; n];
        let mut us = vec![0u64; n];
        let mut ok_i = GG::zero();
        let mut ok_u = GG::zero();
        for i in 0..n {
            let mut r = Fp::zero();
            r.set_by_csprng();
            GG::mul(&mut xs[i], &P, &r);
            let buf = r.serialize();
            let v = u64::from_le_bytes(buf[0..8].try_into().unwrap());
            // small values, full 64-bit values and the edge cases
            ys[i] = match i % 3 {
                0 => edge[(i / 3) % edge.len()],
                1 => (v as i64) >> 48,
                _ => v as i64,
            };
            us[i] = if i % 5 == 0 { u64::MAX } else { v >> (i % 64) };
            let mut t = GG::zero();
            GG::mul(
                &mut t,
                &xs[i],
                &Fp::from_str(&ys[i].to_string(), 10).unwrap(),
            );
            ok_i += t;
            GG::mul(
                &mut t,
                &xs[i],
                &Fp::from_str(&us[i].to_string(), 10).unwrap(),
            );
            ok_u += t;
        }
        for cpu_n in [0, 1, 2] {
            let mut g = GG::zero();
            GG::mul_vec_i64_mt(&mut g, &xs, &ys, cpu_n);
            assert_eq!(g, ok_i);
            GG::mul_vec_u64_mt(&mut g, &xs, &us, cpu_n);
            assert_eq!(g, ok_u);
        }
    }
}
