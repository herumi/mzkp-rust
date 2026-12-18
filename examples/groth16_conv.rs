//! Converts the files of Groth16 between snarkjs and arkworks (ark-groth16 0.5), and verifies a proof of either form.
//!
//! cargo run --release --example groth16_conv -- <command> [-u] <files>
//!   vk <in> <out>                    convert a verifying key (<in> may be a .zkey file)
//!   proof <in> <out>                 convert a proof
//!   public <in> <out>                convert the public signals
//!   verify <vk> <public> <proof>     verify a proof (the order of snarkjs groth16 verify)
//!   calldata <public> <proof>        print the arguments of the Solidity verifier of snarkjs (bn254 only)
//!   -u                               the files of arkworks are those of serialize_uncompressed (default: serialize_compressed)
//!
//! The form of a file is decided by its extension: `.json` is that of snarkjs (verification_key.json, proof.json, public.json),
//! `.zkey` is a zkey file (<in> of vk only) and the others are the binary data of arkworks
//! (`ark_groth16::VerifyingKey`, `ark_groth16::Proof`, `Vec<Fr>`).
//!
//! e.g. verify a proof of snarkjs by arkworks:
//!   groth16_conv vk verification_key.json vk.bin
//!   groth16_conv proof proof.json proof.bin
//!   groth16_conv public public.json public.bin

#[cfg(any(feature = "bn254", feature = "bls12-381"))]
mod conv {
    use mzkp_rust::groth16::{self, Proof, VerifyingKey};
    use mzkp_rust::Fr;
    use std::path::Path;

    pub type Result<T> = std::result::Result<T, String>;

    fn has_ext(path: &str, ext: &str) -> bool {
        Path::new(path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    }
    fn read(path: &str) -> Result<Vec<u8>> {
        std::fs::read(path).map_err(|e| format!("{}: {}", path, e))
    }
    fn read_text(path: &str) -> Result<String> {
        String::from_utf8(read(path)?).map_err(|_| format!("{}: not a text", path))
    }
    fn write(path: &str, data: &[u8]) -> Result<()> {
        std::fs::write(path, data).map_err(|e| format!("{}: {}", path, e))
    }
    // the text of the files of snarkjs ends with LF
    fn write_text(path: &str, s: String) -> Result<()> {
        write(path, (s + "\n").as_bytes())
    }
    fn err<T>(path: &str, r: std::result::Result<T, mzkp_rust::Error>) -> Result<T> {
        r.map_err(|e| format!("{}: {}", path, e))
    }

    pub fn load_vk(path: &str, compressed: bool) -> Result<VerifyingKey> {
        let r = if has_ext(path, "json") {
            VerifyingKey::from_json(&read_text(path)?)
        } else if has_ext(path, "zkey") {
            VerifyingKey::from_zkey_file(path)
        } else {
            VerifyingKey::from_ark(&read(path)?, compressed)
        };
        err(path, r)
    }
    pub fn save_vk(path: &str, vk: &VerifyingKey, compressed: bool) -> Result<()> {
        if has_ext(path, "json") {
            write_text(path, vk.to_json())
        } else if has_ext(path, "zkey") {
            Err(format!("{}: a zkey file can't be written", path))
        } else {
            write(path, &err(path, vk.to_ark(compressed))?)
        }
    }
    pub fn load_proof(path: &str, compressed: bool) -> Result<Proof> {
        let r = if has_ext(path, "json") {
            Proof::from_json(&read_text(path)?)
        } else {
            Proof::from_ark(&read(path)?, compressed)
        };
        err(path, r)
    }
    pub fn save_proof(path: &str, proof: &Proof, compressed: bool) -> Result<()> {
        if has_ext(path, "json") {
            write_text(path, proof.to_json())
        } else {
            write(path, &proof.to_ark(compressed))
        }
    }
    pub fn load_public(path: &str) -> Result<Vec<Fr>> {
        let r = if has_ext(path, "json") {
            // an array of strings: ["35", "5"]
            let s = read_text(path)?;
            let n = s.matches('"').count() / 2;
            groth16::public_from_json(&s, n)
        } else {
            groth16::public_from_ark(&read(path)?)
        };
        err(path, r)
    }
    pub fn save_public(path: &str, x: &[Fr]) -> Result<()> {
        if has_ext(path, "json") {
            write_text(path, groth16::public_to_json(x))
        } else {
            write(path, &groth16::public_to_ark(x))
        }
    }

    pub fn run(cmd: &str, files: &[String], compressed: bool) -> Result<bool> {
        match (cmd, files) {
            ("vk", [src, dst]) => save_vk(dst, &load_vk(src, compressed)?, compressed)?,
            ("proof", [src, dst]) => save_proof(dst, &load_proof(src, compressed)?, compressed)?,
            ("public", [src, dst]) => save_public(dst, &load_public(src)?)?,
            ("verify", [vk, public, proof]) => {
                let vk = load_vk(vk, compressed)?;
                let x = load_public(public)?;
                let proof = load_proof(proof, compressed)?;
                groth16::verify(&vk, &x, &proof).map_err(|e| e.to_string())?;
                println!("OK");
            }
            ("calldata", [public, proof]) => {
                let x = load_public(public)?;
                let proof = load_proof(proof, compressed)?;
                #[cfg(feature = "bn254")]
                println!("{}", proof.to_solidity_calldata(&x));
                #[cfg(not(feature = "bn254"))]
                {
                    let _ = (x, proof);
                    return Err("calldata needs the feature bn254".to_string());
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let n = args.len();
    args.retain(|s| s != "-u");
    let compressed = args.len() == n;
    #[cfg(any(feature = "bn254", feature = "bls12-381"))]
    if !args.is_empty() {
        match conv::run(&args[0], &args[1..], compressed) {
            Ok(true) => return,
            Ok(false) => {}
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
    }
    #[cfg(not(any(feature = "bn254", feature = "bls12-381")))]
    {
        let _ = compressed;
        println!("Groth16 needs the feature bn254 or bls12-381");
    }
    eprintln!("usage: groth16_conv <command> [-u] <files>");
    eprintln!("  vk <in> <out>                convert a verifying key (<in> may be a .zkey file)");
    eprintln!("  proof <in> <out>             convert a proof");
    eprintln!("  public <in> <out>            convert the public signals");
    eprintln!("  verify <vk> <public> <proof> verify a proof");
    eprintln!("  calldata <public> <proof>    print the arguments of the Solidity verifier of snarkjs (bn254)");
    eprintln!("  -u                           serialize_uncompressed of arkworks (default: serialize_compressed)");
    eprintln!(
        "  the form of a file: .json = snarkjs, .zkey = zkey (<in> of vk), the others = arkworks"
    );
    std::process::exit(1);
}
