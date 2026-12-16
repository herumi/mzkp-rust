use mzkp_rust::Fr;

#[test]
fn fr() {
    let a = Fr::from_int(3);
    let b = Fr::from_int(5);
    assert_eq!(a + b, Fr::from_int(8));
    assert_eq!(a - b, Fr::from_int(-2));
    assert_eq!(a * b, Fr::from_int(15));
    // the operators of the references
    #[allow(clippy::op_ref)]
    {
        assert_eq!(&a * &b, Fr::from_int(15));
    }
    assert_eq!(-a, Fr::from_int(-3));
    let mut s = Fr::zero();
    Fr::sqr(&mut s, &a);
    assert_eq!(s, Fr::from_int(9));
    let mut inv = Fr::zero();
    Fr::inv(&mut inv, &a);
    assert_eq!(a * inv, Fr::one());
    assert!(Fr::zero().is_zero() && Fr::one().is_one() && !a.is_zero());
    let mut c = a;
    c += b;
    c *= b;
    c -= a;
    assert_eq!(c, Fr::from_int(37));
    assert_eq!(c.to_string(), "37");
    assert_eq!(c.get_str(16), "25");
    assert_eq!(Fr::from_str("37", 10), Some(c));
    assert_eq!(Fr::from_str("xyz", 10), None);
    assert_eq!(Fr::from(37), c);
    let buf = c.serialize();
    // big endian for BLS12-381 (the standard format), little endian for the others
    if cfg!(feature = "bls12-381") {
        assert_eq!(buf[buf.len() - 1], 37);
    } else {
        assert_eq!(buf[0], 37);
    }
    let mut d = Fr::zero();
    assert!(d.deserialize(&buf));
    assert_eq!(d, c);
    assert!(!d.deserialize(&buf[..buf.len() - 1]));
    assert!(d.set_little_endian_mod(&[37]));
    assert_eq!(d, c);
    let mut r1 = Fr::zero();
    let mut r2 = Fr::zero();
    r1.set_by_csprng();
    r2.set_by_csprng();
    assert_ne!(r1, r2);
}
