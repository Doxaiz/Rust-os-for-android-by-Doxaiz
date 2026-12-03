//! AVB SHA256_RSA2048 authentication, NOT publisher/device trust.
//! RSA arithmetic is delegated to host OpenSSL, not implemented here.
use sha2::{Digest, Sha256};
use std::{fs::{self, OpenOptions}, io::Write, process::Command, sync::atomic::{AtomicU64, Ordering}};
fn be32(b: &[u8], p: usize) -> u32 { u32::from_be_bytes(b[p..p+4].try_into().unwrap()) }
fn be64(b: &[u8], p: usize) -> u64 { u64::from_be_bytes(b[p..p+8].try_into().unwrap()) }
fn slice(b: &[u8], start: u64, size: u64) -> Result<&[u8],String> {
    let end=start.checked_add(size).filter(|end|*end<=b.len() as u64).ok_or("authentication region out of bounds")?;
    Ok(&b[start as usize..end as usize])
}
fn tlv(tag:u8, value:&[u8]) -> Vec<u8> {
    let mut out=vec![tag];
    if value.len()<128 {out.push(value.len() as u8);} else {
        let bytes=value.len().to_be_bytes();let start=bytes.iter().position(|b|*b!=0).unwrap();
        out.push(0x80|(bytes.len()-start) as u8);out.extend_from_slice(&bytes[start..]);
    }
    out.extend_from_slice(value);out
}
fn public_der(key:&[u8]) -> Result<Vec<u8>,String> {
    if key.len()!=520 || be32(key,0)!=2048 || key[8]&0x80==0 || key[263]&1==0 {
        return Err("only AVB RSA2048 public key encoding supported".into());
    }
    // AVB has fixed exponent 65537; n0inv/RR are Montgomery acceleration
    // fields, not part of the mathematical RSA public key used by OpenSSL.
    let mut modulus=vec![0];modulus.extend_from_slice(&key[8..264]);
    let mut integers=tlv(2,&modulus);integers.extend_from_slice(&tlv(2,&[1,0,1]));
    let rsa=tlv(0x30,&integers);
    let mut bitstring=vec![0];bitstring.extend_from_slice(&rsa);
    let mut spki=vec![0x30,0x0d,0x06,0x09,0x2a,0x86,0x48,0x86,0xf7,0x0d,0x01,0x01,0x01,0x05,0x00];
    spki.extend_from_slice(&tlv(3,&bitstring));Ok(tlv(0x30,&spki))
}
fn hex(b:&[u8])->String {b.iter().map(|v|format!("{v:02x}")).collect()}
pub(crate) fn verify(vbmeta:&[u8]) -> Result<String,String> {
    if vbmeta.len()<256 || &vbmeta[..4]!=b"AVB0" || be32(vbmeta,28)!=1 {
        return Err("authentication requires bounded AVB SHA256_RSA2048 header".into());
    }
    let auth_size=be64(vbmeta,12);let aux_size=be64(vbmeta,20);
    let auth=slice(vbmeta,256,auth_size)?;
    let aux_offset=256u64.checked_add(auth_size).ok_or("aux offset overflow")?;
    let aux=slice(vbmeta,aux_offset,aux_size)?;
    let digest=slice(auth,be64(vbmeta,32),be64(vbmeta,40))?;
    let signature=slice(auth,be64(vbmeta,48),be64(vbmeta,56))?;
    let key=slice(aux,be64(vbmeta,64),be64(vbmeta,72))?;
    if digest.len()!=32 || signature.len()!=256 {return Err("unsupported AVB hash/signature sizes".into());}
    let der=public_der(key)?;
    let mut message=vbmeta[..256].to_vec();message.extend_from_slice(aux);
    if Sha256::digest(&message).as_slice()!=digest {return Err("vbmeta stored authentication digest mismatch".into());}
    static NEXT:AtomicU64=AtomicU64::new(0);
    let scratch=std::env::temp_dir().join(format!("doxaiz-avb-auth-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
    fs::create_dir(&scratch).map_err(|e|e.to_string())?;
    let result=(|| {
        for (name,bytes) in [("public.der",der.as_slice()),("message.bin",message.as_slice()),("signature.bin",signature)] {
            let mut file=OpenOptions::new().create_new(true).write(true).open(scratch.join(name)).map_err(|e|e.to_string())?;
            file.write_all(bytes).map_err(|e|e.to_string())?;
        }
        let output=Command::new("timeout").args(["30s","openssl","dgst","-sha256","-keyform","DER","-verify"])
            .arg(scratch.join("public.der")).arg("-signature").arg(scratch.join("signature.bin"))
            .arg(scratch.join("message.bin")).env("LC_ALL","C").output().map_err(|e|e.to_string())?;
        if !output.status.success() {return Err(format!("vbmeta RSA signature verification failed: {:?}",output.status.code()));}
        // Public SPKI fingerprint independently derived from upstream AVB's
        // published test fixture at 5b9967317241775cdf985c9236741ac4243de420.
        let known_test_key = hex(&Sha256::digest(&der)) == "27f501a05553b8086eaea2ddabeb46c96b3ca30cd6ceb0d4f30e5bc0c543d507";
        Ok(format!("scope=vbmeta-authentication-with-embedded-key-not-trust\nvbmeta_authentication_digest_matches=true\nvbmeta_rsa2048_signature_valid_with_embedded_key=true\nembedded_avb_key_sha256={}\nembedded_spki_sha256={}\nmatches_known_upstream_avb_test_public_key={known_test_key}\nmontgomery_acceleration_fields_verified=false\npublisher_key_identity_verified=false\ndevice_key_trust_verified=false\nfec_verified=false\nboot_approved=false\n",hex(&Sha256::digest(key)),hex(&Sha256::digest(&der))))
    })();
    fs::remove_dir_all(scratch).map_err(|e|e.to_string())?;result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn der_lengths_and_profile_refusals() {
        assert_eq!(tlv(2,&[1,0,1]),vec![2,3,1,0,1]);
        assert_eq!(&tlv(4,&[0;256])[..4],&[4,0x82,1,0]);
        assert!(verify(&[]).is_err());assert!(verify(&[0;256]).is_err());
        let mut key=vec![0;520];key[..4].copy_from_slice(&2048u32.to_be_bytes());key[8]=0x80;key[263]=1;
        let der=public_der(&key).unwrap();assert_eq!(der.len(),294);
        key[263]=0;assert!(public_der(&key).is_err());
        assert!(slice(&[0;5],u64::MAX,2).is_err());
    }
    #[test]
    fn malformed_authentication_regions_are_refused() {
        let mut data=vec![0;256];data[..4].copy_from_slice(b"AVB0");data[28..32].copy_from_slice(&1u32.to_be_bytes());
        data[12..20].copy_from_slice(&320u64.to_be_bytes());
        assert!(verify(&data).unwrap_err().contains("out of bounds"));
    }
    #[test]
    fn generated_key_fixture_accepts_signature_and_rejects_independent_mutations() {
        let root=std::env::temp_dir().join(format!("doxaiz-auth-fixture-{}",std::process::id()));
        fs::create_dir(&root).unwrap();
        let keypath=root.join("ephemeral-test-key.pem");
        let status=Command::new("openssl").args(["genpkey","-algorithm","RSA","-pkeyopt","rsa_keygen_bits:2048","-out"])
            .arg(&keypath).output().unwrap(); assert!(status.status.success());
        let modulus=Command::new("openssl").args(["rsa","-noout","-modulus","-in"]).arg(&keypath).output().unwrap();
        assert!(modulus.status.success());
        let text=String::from_utf8(modulus.stdout).unwrap();
        let digits=text.trim().strip_prefix("Modulus=").unwrap();assert_eq!(digits.len(),512);
        let n:Vec<u8>=(0..512).step_by(2).map(|i|u8::from_str_radix(&digits[i..i+2],16).unwrap()).collect();
        let mut key=vec![0;520]; key[..4].copy_from_slice(&2048u32.to_be_bytes());key[8..264].copy_from_slice(&n);
        let mut header=vec![0;256];header[..4].copy_from_slice(b"AVB0");
        for (at,value) in [(12,320u64),(20,576),(32,0),(40,32),(48,32),(56,256),(64,0),(72,520)] {
            header[at..at+8].copy_from_slice(&value.to_be_bytes());
        }
        header[28..32].copy_from_slice(&1u32.to_be_bytes());
        let mut aux=vec![0;576];aux[..520].copy_from_slice(&key);
        let mut message=header.clone();message.extend_from_slice(&aux);
        fs::write(root.join("message"),&message).unwrap();
        let sign=Command::new("openssl").args(["dgst","-sha256","-sign"]).arg(&keypath).arg("-out").arg(root.join("sig")).arg(root.join("message")).output().unwrap();
        assert!(sign.status.success());let sig=fs::read(root.join("sig")).unwrap();assert_eq!(sig.len(),256);
        let mut auth=vec![0;320];auth[..32].copy_from_slice(&Sha256::digest(&message));auth[32..288].copy_from_slice(&sig);
        let mut vbmeta=header;vbmeta.extend_from_slice(&auth);vbmeta.extend_from_slice(&aux);
        let report=verify(&vbmeta).unwrap();assert!(report.contains("signature_valid_with_embedded_key=true"));
        assert!(report.contains("publisher_key_identity_verified=false"));
        let mut changed=vbmeta.clone();changed[256]^=1;
        assert!(verify(&changed).unwrap_err().contains("digest mismatch"));
        let mut changed=vbmeta.clone();changed[288]^=1;
        assert!(verify(&changed).unwrap_err().contains("RSA signature verification failed"));
        // Change signed header and recompute its plain digest: RSA still fails.
        let mut changed=vbmeta.clone();changed[112]^=1;
        let mut message=changed[..256].to_vec();message.extend_from_slice(&changed[576..]);
        changed[256..288].copy_from_slice(&Sha256::digest(&message));
        assert!(verify(&changed).unwrap_err().contains("RSA signature verification failed"));
        fs::remove_dir_all(root).unwrap();
    }

}
