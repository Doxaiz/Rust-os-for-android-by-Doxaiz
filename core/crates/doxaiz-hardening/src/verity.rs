//! Narrow AVB SHA-256 / 4096-byte dm-verity-v1 tree verification.
//! Uses RustCrypto SHA-256 rather than a handwritten cryptographic primitive.
use sha2::{Digest, Sha256};
use std::{fs::File, io::{Read, Seek, SeekFrom}};
const BLOCK: usize = 4096;
const MAX_TREE: usize = 32 * 1024 * 1024;
fn hash(salt: &[u8], data: &[u8]) -> [u8;32] {
    let mut h=Sha256::new(); h.update(salt);h.update(data);h.finalize().into()
}
fn next_level(mut input: impl Read, size: u64, salt: &[u8]) -> Result<Vec<u8>,String> {
    let blocks=size.div_ceil(BLOCK as u64);
    let bytes=blocks.checked_mul(32).ok_or("tree size overflow")?;
    let padded=bytes.div_ceil(BLOCK as u64)*BLOCK as u64;
    if padded>MAX_TREE as u64 { return Err("hash level exceeds memory bound".into()); }
    let mut out=vec![0u8;padded as usize];let mut remaining=size;
    for digest in out[..bytes as usize].chunks_exact_mut(32) {
        let mut block=[0u8;BLOCK];let n=remaining.min(BLOCK as u64) as usize;
        input.read_exact(&mut block[..n]).map_err(|e|e.to_string())?;
        digest.copy_from_slice(&hash(salt,&block));remaining-=n as u64;
    }
    Ok(out)
}
pub(crate) fn verify(file: &mut File, image_size: u64, tree_offset: u64, tree_size: u64, salt: &[u8], root: &[u8]) -> Result<String,String> {
    if image_size<BLOCK as u64 || image_size>4*1024*1024*1024 || image_size%BLOCK as u64!=0
        || salt.len()>64 || root.len()!=32 || tree_size>MAX_TREE as u64 || tree_offset<image_size {
        return Err("unsupported SHA-256 verity verification geometry".into());
    }
    let mut sizes=Vec::new();let mut size=image_size;let mut expected=0u64;
    while size>BLOCK as u64 {
        size=(size.div_ceil(BLOCK as u64)*32).div_ceil(BLOCK as u64)*BLOCK as u64;
        expected+=size;sizes.push(size);
    }
    if expected!=tree_size { return Err("descriptor tree size differs from derived geometry".into()); }
    let file_len=file.metadata().map_err(|e|e.to_string())?.len();
    if tree_offset.checked_add(tree_size).filter(|end|*end<=file_len).is_none() { return Err("stored tree truncated".into()); }
    file.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;
    let mut previous=if sizes.is_empty() {
        let mut block=vec![0;BLOCK];file.read_exact(&mut block).map_err(|e|e.to_string())?;block
    } else { next_level(&mut *file,image_size,salt)? };
    let mut offset=tree_size;
    for (level, level_size) in sizes.iter().enumerate() {
        if level>0 { previous=next_level(std::io::Cursor::new(&previous),previous.len() as u64,salt)?; }
        if previous.len() as u64!=*level_size { return Err("derived hash level size mismatch".into()); }
        offset-=level_size;
        file.seek(SeekFrom::Start(tree_offset+offset)).map_err(|e|e.to_string())?;
        let mut stored=vec![0u8;previous.len()];file.read_exact(&mut stored).map_err(|e|e.to_string())?;
        if stored!=previous { return Err(format!("stored verity tree differs at level {level}")); }
    }
    if hash(salt,&previous).as_slice()!=root { return Err("descriptor root digest mismatch".into()); }
    Ok(format!("scope=sha256-verity-v1-payload-and-tree-only\nverified_payload_bytes={image_size}\nverified_stored_tree_bytes={tree_size}\nverified_tree_levels={}\nstored_tree_matches_recomputed=true\nroot_digest_matches_recomputed=true\nfec_verified=false\nverity_module_does_not_verify_vbmeta_signature=true\ntrusted_key_verified=false\nboot_approved=false\n",sizes.len()))
}
/// Lab-only tree appended after a previously verified compact filesystem.
/// No vbmeta/footer/signature/FEC is created and no partition fit is implied.
pub(crate) fn append_lab_tree(path: &std::path::Path) -> Result<String,String> {
    use std::io::Write;
    let mut file=std::fs::OpenOptions::new().read(true).append(true).open(path).map_err(|e|e.to_string())?;
    let payload=file.metadata().map_err(|e|e.to_string())?.len();
    if payload<=BLOCK as u64 || payload>4*1024*1024*1024 || payload%BLOCK as u64!=0 {
        return Err("unsupported laboratory tree payload size".into());
    }
    // Public deterministic LAB salt; not a signing key or secrecy mechanism.
    let salt=Sha256::digest(b"DoxaizOS UNBOOTED lab tree experiment v1");
    file.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;
    let before=prefix_sha(&mut file,payload)?;
    file.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;
    let mut levels=vec![next_level(&mut file,payload,&salt)?];
    while levels.last().unwrap().len()>BLOCK {
        let previous=levels.last().unwrap();
        levels.push(next_level(std::io::Cursor::new(previous),previous.len() as u64,&salt)?);
    }
    let tree_bytes:usize=levels.iter().map(Vec::len).sum();
    if tree_bytes>MAX_TREE {return Err("laboratory complete tree exceeds bound".into());}
    let root=hash(&salt,levels.last().unwrap());
    for level in levels.iter().rev() {file.write_all(level).map_err(|e|e.to_string())?;}
    file.sync_all().map_err(|e|e.to_string())?;
    file.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;
    if before!=prefix_sha(&mut file,payload)? {return Err("payload changed while appending lab tree".into());}
    if file.metadata().map_err(|e|e.to_string())?.len()!=payload+tree_bytes as u64 {
        return Err("laboratory tree output size mismatch".into());
    }
    let verified=verify(&mut file,payload,payload,tree_bytes as u64,&salt,&root)?;
    let lab_metadata=crate::lab_vbmeta::build(payload,tree_bytes as u64,&salt,&root)?;
    let metadata_tree=crate::avb_descriptors::verify_system_tree(&lab_metadata[256..],&mut file)?;
    if !metadata_tree.contains("root_digest_matches_recomputed=true") { return Err("lab descriptor verification incomplete".into()); }
    let hex=|b:&[u8]|->String {b.iter().map(|v|format!("{v:02x}")).collect()};
    Ok(format!("scope=generated-tree-for-patched-laboratory-copy-not-avb-package\npayload_bytes={payload}\ntree_offset={payload}\ntree_bytes={tree_bytes}\nfile_bytes={}\npayload_prefix_unchanged=true\nsalt_hex={}\nroot_digest_hex={}\nunsigned_lab_vbmeta_created=true\nunsigned_lab_vbmeta_hex={}\nvbmeta_algorithm=NONE\nvbmeta_signature_present=false\navb_footer_created=false\nimage_signed=false\nfec_created=false\npartition_fit_verified=false\nrelease_approved=false\n{verified}",payload+tree_bytes as u64,hex(&salt),hex(&root),hex(&lab_metadata)))
}
fn prefix_sha(file:&mut File, mut count:u64)->Result<[u8;32],String> {
    let mut h=Sha256::new();let mut buffer=[0u8;65536];
    while count!=0 {
        let size=count.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..size]).map_err(|e|e.to_string())?;
        h.update(&buffer[..size]);count-=size as u64;
    }
    Ok(h.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256_known_vector_and_salt_prefix() {
        assert_eq!(hash(b"",b"abc"),[0xba,0x78,0x16,0xbf,0x8f,0x01,0xcf,0xea,0x41,0x41,0x40,0xde,0x5d,0xae,0x22,0x23,0xb0,0x03,0x61,0xa3,0x96,0x17,0x7a,0x9c,0xb4,0x10,0xff,0x61,0xf2,0x00,0x15,0xad]);
        assert_eq!(hash(b"a",b"bc"),hash(b"",b"abc"));
    }
    #[test]
    fn synthetic_tree_detects_payload_tree_and_root_mutation() {
        use std::io::Write;
        let path=std::env::temp_dir().join(format!("doxaiz-verity-{}",std::process::id()));
        let payload=vec![7u8;8192];let salt=b"salt";
        let mut level=vec![0u8;BLOCK];
        level[..32].copy_from_slice(&hash(salt,&payload[..BLOCK]));
        level[32..64].copy_from_slice(&hash(salt,&payload[BLOCK..]));
        let root=hash(salt,&level);
        let mut file=std::fs::OpenOptions::new().create_new(true).write(true).read(true).open(&path).unwrap();
        file.write_all(&payload).unwrap();file.write_all(&level).unwrap();
        assert!(verify(&mut file,8192,8192,4096,salt,&root).unwrap().contains("root_digest_matches_recomputed=true"));
        assert!(verify(&mut file,8192,8192,4096,salt,&[0;32]).is_err());
        file.seek(SeekFrom::Start(9000)).unwrap();file.write_all(&[1]).unwrap();
        assert!(verify(&mut file,8192,8192,4096,salt,&root).is_err());
        file.seek(SeekFrom::Start(8192)).unwrap();file.write_all(&level).unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();file.write_all(&[1]).unwrap();
        assert!(verify(&mut file,8192,8192,4096,salt,&root).is_err());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn multilevel_storage_is_top_first_not_leaf_first() {
        use std::io::Write;
        let path=std::env::temp_dir().join(format!("doxaiz-verity-multi-{}",std::process::id()));
        let payload=vec![9u8;129*BLOCK];let salt=b"multi";
        let digest=hash(salt,&payload[..BLOCK]);
        let mut leaves=vec![0u8;2*BLOCK];
        for slot in leaves[..129*32].chunks_exact_mut(32) { slot.copy_from_slice(&digest); }
        let mut top=vec![0u8;BLOCK];
        top[..32].copy_from_slice(&hash(salt,&leaves[..BLOCK]));
        top[32..64].copy_from_slice(&hash(salt,&leaves[BLOCK..]));
        let root=hash(salt,&top);
        let mut file=std::fs::OpenOptions::new().create_new(true).write(true).read(true).open(&path).unwrap();
        file.write_all(&payload).unwrap();file.write_all(&top).unwrap();file.write_all(&leaves).unwrap();
        assert!(verify(&mut file,payload.len() as u64,payload.len() as u64,3*BLOCK as u64,salt,&root).unwrap().contains("verified_tree_levels=2"));
        assert!(verify(&mut file,payload.len() as u64,payload.len() as u64,2*BLOCK as u64,salt,&root).is_err());
        file.seek(SeekFrom::Start(payload.len() as u64)).unwrap();file.write_all(&leaves).unwrap();file.write_all(&top).unwrap();
        assert!(verify(&mut file,payload.len() as u64,payload.len() as u64,3*BLOCK as u64,salt,&root).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn lab_append_preserves_payload_and_has_no_signing_step() {
        let path=std::env::temp_dir().join(format!("doxaiz-lab-tree-{}",std::process::id()));
        let payload=vec![42u8;129*BLOCK];
        use std::io::Write;
        let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
        file.write_all(&payload).unwrap();drop(file);
        let report=append_lab_tree(&path).unwrap();
        assert!(report.contains("stored_tree_matches_recomputed=true"));
        assert!(report.contains("payload_prefix_unchanged=true"));
        // Independent hashlib reference: 129 blocks of byte 42, public LAB
        // salt SHA256(domain), salt||block, zero-padded level digests.
        assert!(report.contains("root_digest_hex=a2b0c82831b0fc1603163ddbe1659553f7111a296698af1b5d74b5ad5e4f4e7f"));
        assert!(report.contains("image_signed=false"));
        assert!(report.contains("avb_footer_created=false"));
        let bytes=std::fs::read(&path).unwrap();assert_eq!(&bytes[..payload.len()],payload.as_slice());
        assert_eq!(bytes.len(),payload.len()+3*BLOCK);
        std::fs::remove_file(path).unwrap();
    }

}
