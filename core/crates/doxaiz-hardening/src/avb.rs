//! Read-only AVB container structure inspection, NOT signature verification.
use std::{fs::File, io::{Read, Seek, SeekFrom}, path::Path};
fn be32(data: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(data[at..at+4].try_into().unwrap())
}
fn be64(data: &[u8], at: usize) -> u64 {
    u64::from_be_bytes(data[at..at+8].try_into().unwrap())
}
fn region(offset: u64, size: u64, limit: u64) -> Result<(), String> {
    if offset.checked_add(size).filter(|end| *end <= limit).is_none() {
        return Err("AVB region out of bounds/overflow".into());
    }
    Ok(())
}
#[derive(Debug, PartialEq)]
struct Footer { original: u64, offset: u64, size: u64 }
fn footer(bytes: &[u8], image_len: u64) -> Result<Option<Footer>, String> {
    if bytes.len() != 64 || image_len < 64 { return Err("short AVB footer input".into()); }
    if &bytes[..4] != b"AVBf" { return Ok(None); }
    if be32(bytes, 4) != 1 || be32(bytes, 8) != 0 || bytes[36..].iter().any(|v| *v != 0) {
        return Err("unsupported AVB footer version/reserved fields".into());
    }
    let value = Footer { original: be64(bytes, 12), offset: be64(bytes, 20), size: be64(bytes, 28) };
    region(value.offset, value.size, image_len - 64)?;
    if value.size < 256 || value.size > 16 * 1024 * 1024 || value.original > value.offset {
        return Err("unsupported AVB footer layout".into());
    }
    Ok(Some(value))
}
fn header(bytes: &[u8], available: u64) -> Result<String, String> {
    if bytes.len() != 256 || &bytes[..4] != b"AVB0" { return Err("missing AVB0 header".into()); }
    if be32(bytes, 4) != 1 || be32(bytes, 8) > 3 { return Err("unsupported required AVB version".into()); }
    let auth = be64(bytes, 12);
    let aux = be64(bytes, 20);
    if auth % 64 != 0 || aux % 64 != 0 { return Err("unaligned AVB blocks".into()); }
    let total = 256u64.checked_add(auth).and_then(|v| v.checked_add(aux)).ok_or("AVB total size overflow")?;
    if total > available { return Err("truncated AVB authentication/auxiliary blocks".into()); }
    for (at, limit) in [(32, auth), (48, auth), (64, aux), (80, aux), (96, aux)] {
        region(be64(bytes, at), be64(bytes, at+8), limit)?;
    }
    if bytes[176..].iter().any(|v| *v != 0) { return Err("unsupported AVB reserved header bytes".into()); }
    Ok(format!("vbmeta_header_structurally_valid=true\nrequired_avb_major={}\nrequired_avb_minor={}\nalgorithm_type={}\nauthentication_block_bytes={auth}\nauxiliary_block_bytes={aux}\nflags={}\nrollback_index={}\nrollback_index_location={}\ndescriptors_bytes={}\n", be32(bytes,4), be32(bytes,8), be32(bytes,28), be32(bytes,120), be64(bytes,112), be32(bytes,124), be64(bytes,104)))
}
pub(crate) fn inspect(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len < 64 { return Err("image too short for footer inspection".into()); }
    file.seek(SeekFrom::End(-64)).map_err(|e| e.to_string())?;
    let mut tail = [0u8;64]; file.read_exact(&mut tail).map_err(|e| e.to_string())?;
    let mut report = format!("scope=avb-footer-container-inspection-only\nimage_file_bytes={len}\npublisher_signature_identity_verified=false\ntrusted_key_verified=false\nall_avb_authentication_verified=false\nexternal_vbmeta_chain_known=false\ndevice_boot_policy_known=false\nboot_approved=false\n");
    match footer(&tail, len)? {
        None => report.push_str("avb_footer_at_end=false\nabsence_does_not_prove_verified_boot_disabled=true\n"),
        Some(value) => {
            report.push_str(&format!("avb_footer_at_end=true\nfooter_original_image_bytes={}\nvbmeta_offset={}\nvbmeta_bytes={}\n", value.original,value.offset,value.size));
            file.seek(SeekFrom::Start(value.offset)).map_err(|e| e.to_string())?;
            let mut data = [0u8;256]; file.read_exact(&mut data).map_err(|e| e.to_string())?;
            report.push_str(&header(&data, value.size)?);
            file.seek(SeekFrom::Start(value.offset)).map_err(|e|e.to_string())?;
            let mut vbmeta=vec![0u8;value.size as usize];
            file.read_exact(&mut vbmeta).map_err(|e|e.to_string())?;
            report.push_str(&crate::authentication::verify(&vbmeta)?);
            let auth = be64(&data, 12);
            let descriptor_offset = be64(&data, 96);
            let descriptor_size = be64(&data, 104);
            if descriptor_size > 1024 * 1024 { return Err("descriptor audit exceeds bound".into()); }
            let offset = value.offset.checked_add(256).and_then(|v| v.checked_add(auth))
                .and_then(|v| v.checked_add(descriptor_offset)).ok_or("descriptor absolute offset overflow")?;
            file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
            let mut descriptors = vec![0u8; descriptor_size as usize];
            file.read_exact(&mut descriptors).map_err(|e| e.to_string())?;
            report.push_str(&crate::avb_descriptors::inspect(&descriptors, len)?);
            report.push_str(&crate::avb_descriptors::verify_system_tree(&descriptors, &mut file)?);
        }
    }
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn valid_footer() -> [u8;64] {
        let mut data=[0u8;64]; data[..4].copy_from_slice(b"AVBf");
        data[4..8].copy_from_slice(&1u32.to_be_bytes());
        for (at, value) in [(12,4096u64),(20,4096),(28,256)] { data[at..at+8].copy_from_slice(&value.to_be_bytes()); }
        data
    }
    #[test]
    fn footer_is_big_endian_and_bounds_checked() {
        assert_eq!(footer(&valid_footer(),8192).unwrap().unwrap(), Footer{original:4096,offset:4096,size:256});
        assert_eq!(footer(&[0;64],8192).unwrap(),None);
        assert!(footer(&valid_footer(),4200).is_err());
        let mut data=valid_footer(); data[20..28].copy_from_slice(&u64::MAX.to_be_bytes());
        assert!(footer(&data,8192).is_err());
        assert!(footer(&data[..63],8192).is_err());
    }
    #[test]
    fn absent_footer_never_reports_boot_or_signature_approval() {
        let path = std::env::temp_dir().join(format!("doxaiz-avb-no-footer-{}", std::process::id()));
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
        file.write_all(&[0u8; 4096]).unwrap(); drop(file);
        let report = inspect(&path).unwrap();
        assert!(report.contains("avb_footer_at_end=false"));
        assert!(report.contains("publisher_signature_identity_verified=false"));
        assert!(report.contains("boot_approved=false"));
        assert!(report.contains("absence_does_not_prove_verified_boot_disabled=true"));
        std::fs::remove_file(path).unwrap();
        let mut data = valid_footer(); data[36] = 1;
        assert!(footer(&data,8192).is_err());
        data = valid_footer(); data[4..8].copy_from_slice(&2u32.to_be_bytes());
        assert!(footer(&data,8192).is_err());
    }

    #[test]
    fn vbmeta_header_regions_are_not_signature_attestation() {
        let mut data=[0u8;256]; data[..4].copy_from_slice(b"AVB0");data[4..8].copy_from_slice(&1u32.to_be_bytes());
        assert!(header(&data,256).unwrap().contains("algorithm_type=0"));
        data[12..20].copy_from_slice(&64u64.to_be_bytes());
        assert!(header(&data,256).is_err());
        data[40..48].copy_from_slice(&65u64.to_be_bytes());
        assert!(header(&data,320).is_err());
        assert!(header(&data[..255],320).is_err());
    }
}
