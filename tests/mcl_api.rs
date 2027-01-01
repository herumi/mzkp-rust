// The test of the API shared with mcl_rust (src/api.rs).
// The macros are copied from tests/test.rs of mcl_rust without modification.
#![allow(
    non_snake_case,
    clippy::clone_on_copy,
    clippy::needless_range_loop,
    clippy::op_ref
)]

use mzkp::*;
use std::mem;

macro_rules! field_test {
    ($t:ty) => {{
        let mut x = <$t>::zero();
        assert!(x.is_valid());
        assert!(x.is_zero());
        assert!(!x.is_one());
        x.set_int(1);
        assert!(!x.is_zero());
        assert!(x.is_one());
        let mut y = <$t>::from_int(1);
        assert!(y.is_valid());
        assert_eq!(x, y);
        y.set_int(2);
        assert!(x != y);
        x.set_str("65535", 10);
        y.set_str("ffff", 16);
        assert!(x.is_valid());
        assert_eq!(x, y);
        x.set_int(123);
        assert!(x.is_odd());
        x.set_int(124);
        assert!(!x.is_odd());
        assert!(!x.is_negative());
        x.set_int(-124);
        assert!(x.is_negative());
        x.set_int(5);
        y.set_int(2);
        assert_eq!(x.cmp(&y), 1);
        assert_eq!(x.cmp(&x), 0);
        assert_eq!(y.cmp(&x), -1);
        y.set_int(-2); // unsigned large number
        assert_eq!(x.cmp(&y), -1);
        assert_eq!(y.cmp(&x), 1);

        let mut z = <$t>::zero();
        let mut w = <$t>::zero();

        let a = 256;
        let b = 8;
        x.set_int(a);
        y.set_int(b);
        <$t>::add(&mut z, &x, &y);
        w.set_int(a + b);
        assert_eq!(z, w);
        assert_eq!(w, (&x + &y));
        z = x.clone();
        z += &y;
        assert_eq!(z, w);

        <$t>::sub(&mut z, &x, &y);
        w.set_int(a - b);
        assert_eq!(z, w);
        assert_eq!(w, (&x - &y));
        z = x.clone();
        z -= &y;
        assert_eq!(z, w);

        <$t>::mul(&mut z, &x, &y);
        w.set_int(a * b);
        assert_eq!(z, w);
        assert_eq!(w, (&x * &y));
        z = x.clone();
        z *= &y;
        assert_eq!(z, w);

        <$t>::div(&mut z, &x, &y);
        w.set_int(a / b);
        assert_eq!(z, w);
        assert_eq!(z, (&x / &y));
        z = x.clone();
        z /= &y;
        assert_eq!(z, w);

        assert!(x.set_little_endian_mod(&[1, 2, 3, 4, 5]));
        assert_eq!(x.get_str(16), "504030201");
        <$t>::sqr(&mut y, &x);
        <$t>::mul(&mut z, &x, &x);
        assert_eq!(y, z);

        assert!(<$t>::square_root(&mut w, &y));
        if w != x {
            <$t>::neg(&mut z, &w);
            assert_eq!(x, z);
        }

        // inner_product
        let max_n = 300;
        let mut xs = vec![<$t>::zero(); max_n];
        let mut ys = vec![<$t>::zero(); max_n];
        for i in 0..max_n {
            xs[i].set_by_csprng();
            ys[i].set_by_csprng();
        }
        let mut sum = <$t>::zero();
        for n in 0..=max_n {
            let mut ip = <$t>::from_int(1);
            <$t>::inner_product(&mut ip, &xs[..n], &ys[..n]);
            assert_eq!(ip, sum);
            if n < max_n {
                <$t>::mul(&mut z, &xs[n], &ys[n]);
                sum += &z;
            }
        }

        // inv_vec
        xs[3].clear();
        xs[7].set_int(1);
        xs[10].clear();
        for n in [0, 1, 2, 3, 4, 8, 16, max_n] {
            let mut inv = vec![<$t>::from_int(5); n];
            let done = <$t>::inv_vec(&mut inv, &xs[..n]);
            let mut c = 0;
            for i in 0..n {
                if xs[i].is_zero() {
                    assert!(inv[i].is_zero());
                } else if xs[i].is_one() {
                    assert!(inv[i].is_one());
                } else {
                    <$t>::mul(&mut z, &xs[i], &inv[i]);
                    assert!(z.is_one());
                    c += 1;
                }
            }
            assert_eq!(done, c);
            let mut inv2 = xs[..n].to_vec();
            assert_eq!(<$t>::inv_vec_in_place(&mut inv2), c);
            assert!(inv2 == inv);
        }

        // mul_add_vec
        for n in [0, 1, 2, 7, 8, 9, max_n] {
            let mut zs = ys[..n].to_vec();
            <$t>::mul_add_vec(&mut zs, &xs[..n], &x);
            for i in 0..n {
                <$t>::mul(&mut z, &xs[i], &x);
                z += &ys[i];
                assert_eq!(zs[i], z);
            }
        }

        // lerp_vec
        for n in [0, 1, 2, 7, 8, 9, max_n] {
            let mut zs = ys[..n].to_vec();
            <$t>::lerp_vec(&mut zs, &xs[..n], &x);
            for i in 0..n {
                <$t>::sub(&mut z, &xs[i], &ys[i]);
                z *= &x;
                z += &ys[i];
                assert_eq!(zs[i], z);
            }
        }
    }};
}

macro_rules! ec_test {
    ($t:ty, $f:ty, $P:expr) => {
        assert!($P.is_valid());
        assert!(!$P.is_zero());
        let mut P1 = <$t>::zero();
        assert!(P1.is_zero());
        assert_ne!(P1, $P);
        <$t>::neg(&mut P1, &$P);
        let mut x: $f = <$f>::zero();
        <$f>::neg(&mut x, &P1.y);
        assert_eq!(&x, &$P.y);

        <$t>::dbl(&mut P1, &$P);
        let mut P2: $t = <$t>::zero();
        let mut P3: $t = <$t>::zero();
        <$t>::add(&mut P2, &$P, &$P);
        assert_eq!(P2, P1);
        <$t>::add(&mut P3, &P2, &$P);
        assert_eq!(P3, (&P2 + &$P));
        assert_eq!(P2, (&P3 - &$P));
        let mut y: Fr = Fr::from_int(1);
        <$t>::mul(&mut P2, &$P, &y);
        assert_eq!(P2, $P);
        y.set_int(2);
        <$t>::mul(&mut P2, &$P, &y);
        assert_eq!(P2, P1);
        y.set_int(3);
        <$t>::mul(&mut P2, &$P, &y);
        assert_eq!(P2, P3);
        P2 = P1.clone();
        P2 += &$P;
        assert_eq!(P2, P3);

        P2 -= &$P;
        assert_eq!(P2, P1);
        P1.set_hash_of(b"abcd");
        assert!(P1.is_valid());

        // mul_vec test
        let tbl = [0, 1, 2, 3, 4, 15, 16, 50, 300];
        for n in tbl {
            let mut xs: Vec<$t> = Vec::new();
            let mut ys: Vec<Fr> = Vec::new();
            xs.resize_with(n, Default::default);
            ys.resize_with(n, Default::default);
            let mut y = <Fr>::zero();
            for i in 0..n {
                ys[i].set_by_csprng();
                <$t>::mul(&mut xs[i], &$P, &ys[i]);
                let mut yy = Fr::zero();
                <Fr>::sqr(&mut yy, &ys[i]);
                y += &yy;
            }
            let mut g1 = <$t>::zero();
            let mut g2 = <$t>::zero();
            <$t>::mul_vec(&mut g1, &xs, &ys);
            <$t>::mul(&mut g2, &$P, &y);
            assert_eq!(g1.get_str(16), g2.get_str(16));
            for cpu_n in [0, 1, 2] {
                let mut g3 = <$t>::zero();
                <$t>::mul_vec_mt(&mut g3, &xs, &ys, cpu_n);
                assert_eq!(g1, g3);
            }

            // normalize_vec
            let mut zs = xs.clone();
            for i in 0..n {
                <$t>::mul(&mut zs[i], &xs[i], &ys[i]);
            }
            // the input has a zero point and points with z != 1
            if n > 2 {
                zs[2].clear();
            }
            let mut ws = vec![<$t>::zero(); n];
            <$t>::normalize_vec(&mut ws, &zs);
            let mut not_normalized = 0;
            for i in 0..n {
                assert_eq!(ws[i], zs[i]);
                if zs[i].is_zero() {
                    assert!(ws[i].is_zero());
                    continue;
                }
                assert!(ws[i].z.is_one());
                if zs[i].z != ws[i].z {
                    not_normalized += 1;
                }
            }
            // make sure that the test is not trivial
            if n >= 15 {
                assert!(not_normalized > 0);
            }
            <$t>::normalize_vec_in_place(&mut zs);
            for i in 0..n {
                assert_eq!(zs[i], ws[i]);
                assert!(zs[i].is_zero() || zs[i].z.is_one());
            }
        }

        // mul_vec_i64_mt, mul_vec_u64_mt
        for n in [0, 1, 2, 3, 4, 15, 16, 50, 300] {
            let edge = [0, 1, -1, i64::MAX, i64::MIN, 0x1234_5678, -0x1234_5678];
            let mut xs = vec![<$t>::zero(); n];
            let mut ys = vec![0i64; n];
            let mut us = vec![0u64; n];
            let mut ok_i = <$t>::zero();
            let mut ok_u = <$t>::zero();
            for i in 0..n {
                let mut r = Fr::zero();
                r.set_by_csprng();
                <$t>::mul(&mut xs[i], &$P, &r);
                let buf = r.serialize();
                let v = u64::from_le_bytes(buf[0..8].try_into().unwrap());
                // small values, full 64-bit values and the edge cases
                ys[i] = match i % 3 {
                    0 => edge[(i / 3) % edge.len()],
                    1 => (v as i64) >> 48,
                    _ => v as i64,
                };
                us[i] = if i % 5 == 0 { u64::MAX } else { v >> (i % 64) };
                let mut t = <$t>::zero();
                <$t>::mul(
                    &mut t,
                    &xs[i],
                    &Fr::from_str(&ys[i].to_string(), 10).unwrap(),
                );
                ok_i += &t;
                <$t>::mul(
                    &mut t,
                    &xs[i],
                    &Fr::from_str(&us[i].to_string(), 10).unwrap(),
                );
                ok_u += &t;
            }
            for cpu_n in [0, 1, 2] {
                let mut g = <$t>::zero();
                <$t>::mul_vec_i64_mt(&mut g, &xs, &ys, cpu_n);
                assert_eq!(g, ok_i);
                <$t>::mul_vec_u64_mt(&mut g, &xs, &us, cpu_n);
                assert_eq!(g, ok_u);
            }
        }
    };
}

macro_rules! serialize_test {
    ($t:ty, $x:expr) => {
        let buf = $x.serialize();
        let mut y: $t = <$t>::zero();
        assert!(y.deserialize(&buf));
        assert_eq!($x, y);
        // the length of the buffer must be exactly the serialized size
        let mut long = buf.clone();
        long.push(0);
        assert!(!y.deserialize(&long));
        assert!(!y.deserialize(&buf[..buf.len() - 1]));
        assert!(!y.deserialize(&[]));
    };
}

macro_rules! str_test {
    ($t:ty, $x:expr) => {
        for base in [10, 16] {
            let s = $x.get_str(base);
            let mut y: $t = <$t>::zero();
            assert!(y.set_str(&s, base));
            assert_eq!($x, y);
        }
    };
}

#[cfg(feature = "bn254")]
const CURVE: CurveType = CurveType::SNARK;
#[cfg(feature = "bls12-381")]
const CURVE: CurveType = CurveType::BLS12_381;
#[cfg(feature = "bn382")]
const CURVE: CurveType = CurveType::BN382;

// (the byte size of Fp, the byte size of Fr)
#[cfg(feature = "bn254")]
const SIZE: (usize, usize) = (32, 32);
#[cfg(feature = "bls12-381")]
const SIZE: (usize, usize) = (48, 32);
#[cfg(feature = "bn382")]
const SIZE: (usize, usize) = (48, 48);

#[test]
fn test_api() {
    let (fp, fr) = SIZE;
    assert_eq!(mem::size_of::<Fr>(), fr);
    assert_eq!(mem::size_of::<Fp>(), fp);
    assert_eq!(mem::size_of::<Fp2>(), fp * 2);
    assert_eq!(mem::size_of::<G1>(), fp * 3);
    assert_eq!(mem::size_of::<G2>(), fp * 2 * 3);
    assert_eq!(mem::size_of::<GT>(), fp * 12);

    // nothing is called before the functions of the C API: the library is initialized at the first use
    let mut x = Fr::zero();
    x.set_int(3);
    assert_eq!(&x + &x, Fr::from_int(6));

    // init is only for the compatibility with mcl_rust
    assert!(init(CURVE));
    if CURVE != CurveType::BN254 {
        assert!(!init(CurveType::BN254));
    }
    assert!(init(CURVE));

    let b = fp as u32;
    assert_eq!(get_fp_serialized_size(), b);
    assert_eq!(get_g1_serialized_size(), b);
    assert_eq!(get_g2_serialized_size(), b * 2);
    assert_eq!(get_gt_serialized_size(), b * 12);
    assert_eq!(get_fr_serialized_size(), fr as u32);
    assert_eq!(Fp::get_order(), get_field_order());
    assert_eq!(Fr::get_order(), get_curve_order());

    #[cfg(feature = "bn254")]
    {
        assert_eq!(
            get_field_order(),
            "21888242871839275222246405745257275088696311157297823662689037894645226208583"
        );
        assert_eq!(
            get_curve_order(),
            "21888242871839275222246405745257275088548364400416034343698204186575808495617"
        );
    }
    #[cfg(feature = "bls12-381")]
    {
        assert_eq!(get_field_order(), "4002409555221667393417789825735904156556882819939007885332058136124031650490837864442687629129015664037894272559787");
        assert_eq!(
            get_curve_order(),
            "52435875175126190479447740508185965837690552500527637822603658699938581184513"
        );
    }

    field_test! {Fr};
    field_test! {Fp};

    let mut P = G1::zero();
    let mut Q = G2::zero();
    P.set_hash_of(b"abc");
    Q.set_hash_of(b"abc");

    ec_test! {G1, Fp, P};
    ec_test! {G2, Fp2, Q};

    // G1::mul_each (G2 does not have it)
    for n in [0, 1, 2, 15, 16, 17, 50] {
        let mut xs = vec![G1::zero(); n];
        let mut ys = vec![Fr::zero(); n];
        for i in 0..n {
            ys[i].set_by_csprng();
            G1::mul(&mut xs[i], &P, &ys[i]);
            ys[i].set_by_csprng();
        }
        let mut zs = xs.clone();
        G1::mul_each(&mut zs, &ys);
        for i in 0..n {
            let mut t = G1::zero();
            G1::mul(&mut t, &xs[i], &ys[i]);
            assert_eq!(zs[i], t);
        }
    }

    // Fp2::is_one
    let mut one = Fp2::zero();
    assert!(!one.is_one());
    one.d[0].set_int(1);
    assert!(one.is_one());
    one.d[1].set_int(1);
    assert!(!one.is_one());

    let x = Fr::from_int(3);
    let y = Fp::from_int(-1);
    let mut e = GT::zero();
    pairing(&mut e, &P, &Q);
    assert!(!e.is_zero() && !e.is_one());
    serialize_test! {Fr, x};
    serialize_test! {Fp, y};
    serialize_test! {G1, P};
    serialize_test! {G2, Q};
    serialize_test! {GT, e};
    serialize_test! {Fp2, Q.x};

    str_test! {Fr,x};
    str_test! {Fp, y};
    str_test! {G1, P};
    str_test! {G2, Q};
    str_test! {GT, e};

    // e(aP, bQ) = e(P, Q)^(ab)
    let mut a = Fr::zero();
    let mut b = Fr::zero();
    a.set_by_csprng();
    b.set_by_csprng();
    let mut aP = G1::zero();
    let mut bQ = G2::zero();
    G1::mul(&mut aP, &P, &a);
    G2::mul(&mut bQ, &Q, &b);
    let mut e1 = GT::zero();
    pairing(&mut e1, &aP, &bQ);
    let mut e2 = GT::zero();
    GT::pow(&mut e2, &e, &(&a * &b));
    assert_eq!(e1, e2);

    // pairing = final_exp of miller_loop
    let mut m = GT::zero();
    miller_loop(&mut m, &P, &Q);
    let mut e3 = GT::zero();
    final_exp(&mut e3, &m);
    assert_eq!(e, e3);
}

// Copy, Eq, the operators of the values, Neg and the traits of Fr
fn value_op_test() {
    macro_rules! field_value_test {
        ($t:ty) => {{
            let a = <$t>::from_int(12);
            let b = <$t>::from_int(4);
            assert_eq!(a + b, <$t>::from_int(16));
            assert_eq!(a - b, <$t>::from_int(8));
            assert_eq!(a * b, <$t>::from_int(48));
            assert_eq!(a / b, <$t>::from_int(3));
            assert_eq!(-a, <$t>::from_int(-12));
            let mut c = a;
            c += b;
            c -= a;
            c *= a;
            c /= b;
            assert_eq!(c, a);
        }};
    }
    field_value_test! {Fr};
    field_value_test! {Fp};

    macro_rules! ec_value_test {
        ($t:ty) => {{
            let mut P = <$t>::zero();
            P.set_hash_of(b"abc");
            let mut P2 = <$t>::zero();
            <$t>::dbl(&mut P2, &P);
            assert_eq!(P + P, P2);
            assert_eq!(P2 - P, P);
            assert!((P + -P).is_zero());
            let mut R = P;
            R += P;
            assert_eq!(R, P2);
            R -= P;
            assert_eq!(R, P);
        }};
    }
    ec_value_test! {G1};
    ec_value_test! {G2};

    let mut P = G1::zero();
    let mut Q = G2::zero();
    P.set_hash_of(b"abc");
    Q.set_hash_of(b"abc");
    let mut e = GT::zero();
    pairing(&mut e, &P, &Q);
    let mut e2 = GT::zero();
    GT::sqr(&mut e2, &e);
    assert_eq!(e * e, e2);
    assert_eq!(e2 / e, e);

    assert!(Fr::one().is_one());
    assert_eq!(Fr::from(37), Fr::from_int(37));
    assert_eq!(Fr::from_int(37).to_string(), "37");
}

#[test]
fn test_value_op() {
    value_op_test();
}

// the serialization and the hash-to-curve of Ethereum (the same as set_eth_mode(true) of mcl_rust)
#[cfg(feature = "bls12-381")]
#[test]
fn test_eth_mode() {
    let x = "17f1d3a73197d7942695638c4fa9ac0fc3688c4f9774b905a14e3a3f171bac586c55e83ff97a1aeffb3af00adb22c6bb";
    let y = "08b3f481e3aaa0f1a09e30ed741d8ae4fcf5e095d5d00af600db18cb2c04b3edd03cc744a2888ae40caa232946c5e7e1";
    let g = G1::from_str(&format!("1 {} {}", x, y), 16).unwrap();
    let hex: String = g.serialize().iter().map(|b| format!("{:02x}", b)).collect();
    // the first byte has the flag 0x80 (compressed)
    assert_eq!(hex, format!("9{}", &x[1..]));

    let x = "a72df17570d0eb81260042edbea415ad49bdb94a1bc1ce9d1bf147d0d48268170764bb513a3b994d662e1faba137106";
    let y = "122b77eca1ed58795b7cd456576362f4f7bd7a572a29334b4817898a42414d31e9c0267f2dc481a4daf8bcf4a460322";
    let mut h = G1::zero();
    assert!(h.set_hash_of(b"asdf"));
    assert_eq!(h, G1::from_str(&format!("1 {} {}", x, y), 16).unwrap());
}
