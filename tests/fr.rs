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
    assert_eq!(a.square(), Fr::from_int(9));
    assert_eq!(a * a.inv(), Fr::one());
    assert!(Fr::zero().is_zero() && Fr::one().is_one() && !a.is_zero());
    let mut c = a;
    c += b;
    c *= b;
    c -= a;
    assert_eq!(c, Fr::from_int(37));
    assert_eq!(c.to_string(), "37");
    assert_eq!(format!("{:?}", c), "Fr(37)");
    assert_eq!(c.get_str(16), "25");
    assert_eq!(Fr::from_str("37", 10), Some(c));
    assert_eq!(Fr::from_str("xyz", 10), None);
    assert_eq!(Fr::from(37), c);
    let buf = c.serialize();
    assert_eq!(buf[0], 37);
    assert_eq!(Fr::deserialize(&buf), Some(c));
    assert_eq!(Fr::deserialize(&buf[..buf.len() - 1]), None);
    assert_eq!(Fr::from_le_bytes_mod(&[37]), Some(c));
    assert_ne!(Fr::random(), Fr::random());
}
