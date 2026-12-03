//! Unsigned metadata fixture ONLY, never a signed AVB package or boot approval.
fn put32(b:&mut [u8],at:usize,value:u32) {b[at..at+4].copy_from_slice(&value.to_be_bytes());}
fn put64(b:&mut [u8],at:usize,value:u64) {b[at..at+8].copy_from_slice(&value.to_be_bytes());}
pub(crate) fn build(payload:u64,tree:u64,salt:&[u8],root:&[u8])->Result<Vec<u8>,String> {
    if payload==0 || payload%4096!=0 || tree==0 || tree%4096!=0 || salt.len()!=32 || root.len()!=32 {
        return Err("unsupported lab vbmeta geometry/digest".into());
    }
    let mut descriptor=vec![0u8;256];
    put64(&mut descriptor,0,1);put64(&mut descriptor,8,240);
    put32(&mut descriptor,16,1);put64(&mut descriptor,20,payload);
    put64(&mut descriptor,28,payload);put64(&mut descriptor,36,tree);
    put32(&mut descriptor,44,4096);put32(&mut descriptor,48,4096);
    // No FEC. No do-not-use-ab/check-at-most-once flags.
    descriptor[72..78].copy_from_slice(b"sha256");
    put32(&mut descriptor,104,6);put32(&mut descriptor,108,32);put32(&mut descriptor,112,32);
    descriptor[180..186].copy_from_slice(b"system");
    descriptor[186..218].copy_from_slice(salt);descriptor[218..250].copy_from_slice(root);
    let mut header=vec![0u8;256];header[..4].copy_from_slice(b"AVB0");
    put32(&mut header,4,1); // required major 1, minor 0
    put64(&mut header,20,256); // aux block only, algorithm NONE/auth=0
    put64(&mut header,104,256); // descriptor offset 0 in aux
    let label=b"DoxaizOS UNSIGNED LAB NOT FOR FLASH";
    header[128..128+label.len()].copy_from_slice(label);
    let mut blob=header;blob.extend_from_slice(&descriptor);
    crate::avb_descriptors::inspect(&blob[256..],payload.checked_add(tree).ok_or("lab size overflow")?)?;
    Ok(blob)
}
pub(crate) fn footer(payload:u64,offset:u64,size:u64)->Result<[u8;64],String> {
    if payload==0 || payload%4096!=0 || offset<payload || offset%4096!=0 || ![512,1408].contains(&size) {return Err("unsupported lab footer geometry".into());}
    let mut bytes=[0u8;64];bytes[..4].copy_from_slice(b"AVBf");
    put32(&mut bytes,4,1);put64(&mut bytes,12,payload);put64(&mut bytes,20,offset);put64(&mut bytes,28,size);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsigned_fixture_has_no_auth_key_footer_or_disable_flags() {
        let blob=build(8192,4096,&[1;32],&[2;32]).unwrap();
        assert_eq!(blob.len(),512);assert_eq!(&blob[..4],b"AVB0");
        assert!(blob[12..20].iter().all(|v|*v==0));
        assert!(blob[28..96].iter().all(|v|*v==0));
        assert!(blob[120..128].iter().all(|v|*v==0));
        assert!(build(8193,4096,&[1;32],&[2;32]).is_err());
        assert!(build(8192,4096,&[1;31],&[2;32]).is_err());
    }
    #[test]
    fn footer_big_endian_fields_and_geometry_are_explicit() {
        let bytes=footer(8192,12288,512).unwrap();
        assert!(footer(8192,12288,1408).is_ok());
        assert_eq!(&bytes[..4],b"AVBf");
        assert_eq!(u32::from_be_bytes(bytes[4..8].try_into().unwrap()),1);
        for (offset,value) in [(12,8192u64),(20,12288),(28,512)] {
            assert_eq!(u64::from_be_bytes(bytes[offset..offset+8].try_into().unwrap()),value);
        }
        assert!(bytes[36..].iter().all(|v|*v==0));
        for (payload,offset,size) in [(0,12288,512),(8193,12288,512),(8192,4096,512),(8192,12289,512),(8192,12288,513)] {
            assert!(footer(payload,offset,size).is_err());
        }
    }

}
