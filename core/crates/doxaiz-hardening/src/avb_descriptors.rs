//! Bounded AVB descriptor structure facts, never digest/signature verification.
fn u32be(b: &[u8], p: usize) -> u32 { u32::from_be_bytes(b[p..p+4].try_into().unwrap()) }
fn u64be(b: &[u8], p: usize) -> u64 { u64::from_be_bytes(b[p..p+8].try_into().unwrap()) }
fn hex(b: &[u8]) -> String { b.iter().map(|v| format!("{v:02x}")).collect() }
fn text(b: &[u8]) -> String { // safe notice/report text; no control characters
    b.iter().flat_map(|v| std::ascii::escape_default(*v)).map(char::from).collect()
}
fn variable<'a>(b: &'a [u8], start: usize, lengths: &[u32]) -> Result<Vec<&'a [u8]>, String> {
    let mut at = start;
    let mut out = Vec::new();
    for len in lengths {
        let end = at.checked_add(*len as usize).ok_or("descriptor length overflow")?;
        if end > b.len() { return Err("descriptor variable data truncated".into()); }
        out.push(&b[at..end]); at = end;
    }
    if b.len()-at > 7 || b[at..].iter().any(|v| *v != 0) { return Err("descriptor padding invalid".into()); }
    Ok(out)
}
fn range(offset: u64, size: u64, limit: u64) -> Result<(), String> {
    if offset.checked_add(size).filter(|v| *v <= limit).is_none() { return Err("descriptor image region outside file".into()); }
    Ok(())
}
pub(crate) fn inspect(bytes: &[u8], image_len: u64) -> Result<String, String> {
    if bytes.len() > 1024*1024 { return Err("descriptor audit bound exceeded".into()); }
    let mut at = 0; let mut count = 0; let mut report = String::new();
    while at < bytes.len() {
        if count == 128 || bytes.len()-at < 16 { return Err("descriptor count/header invalid".into()); }
        let tag = u64be(bytes,at); let following = u64be(bytes,at+8);
        let total = following.checked_add(16).ok_or("descriptor size overflow")?;
        if total % 8 != 0 || total > (bytes.len()-at) as u64 { return Err("descriptor size/alignment invalid".into()); }
        let b=&bytes[at..at+total as usize];
        report.push_str(&format!("descriptor_{count}_tag={tag}\n"));
        let details = match tag {
            0 => {
                if b.len()<32 { return Err("short property descriptor".into()); }
                let key=u64be(b,16); let value=u64be(b,24);
                if key>4096 || value>65536 { return Err("property length bound exceeded".into()); }
                let parts=variable(b,32,&[key as u32,1,value as u32,1])?;
                if parts[1]!=[0] || parts[3]!=[0] { return Err("property missing NUL terminator".into()); }
                format!("property_key={}\nproperty_value={}\n",text(parts[0]),text(parts[2]))
            }
            1 => {
                if b.len()<180 { return Err("short hashtree descriptor".into()); }
                if b[120..180].iter().any(|v| *v!=0) { return Err("hashtree reserved bytes nonzero".into()); }
                let parts=variable(b,180,&[u32be(b,104),u32be(b,108),u32be(b,112)])?;
                let image=u64be(b,20); let tree=u64be(b,28); let tree_size=u64be(b,36);
                range(0,image,image_len)?;range(tree,tree_size,image_len)?;range(u64be(b,56),u64be(b,64),image_len)?;
                let algorithm=&b[72..104];let end=algorithm.iter().position(|v| *v==0).ok_or("unterminated hashtree algorithm")?;
                format!("hashtree_partition={}\ndm_verity_version={}\nimage_bytes={image}\ntree_offset={tree}\ntree_bytes={tree_size}\ndata_block_bytes={}\nhash_block_bytes={}\nfec_roots={}\nfec_offset={}\nfec_bytes={}\nhash_algorithm={}\nsalt_hex={}\nroot_digest_hex={}\nflags={}\n",text(parts[0]),u32be(b,16),u32be(b,44),u32be(b,48),u32be(b,52),u64be(b,56),u64be(b,64),text(&algorithm[..end]),hex(parts[1]),hex(parts[2]),u32be(b,116))
            }
            2 => {
                if b.len()<132 { return Err("short hash descriptor".into()); }
                if b[72..132].iter().any(|v| *v!=0) { return Err("hash reserved bytes nonzero".into()); }
                let parts=variable(b,132,&[u32be(b,56),u32be(b,60),u32be(b,64)])?;
                format!("hash_partition={}\nimage_bytes={}\nsalt_hex={}\ndigest_hex={}\nflags={}\n",text(parts[0]),u64be(b,16),hex(parts[1]),hex(parts[2]),u32be(b,68))
            }
            4 => {
                if b.len()<92 { return Err("short chain descriptor".into()); }
                if b[32..92].iter().any(|v| *v!=0) { return Err("chain reserved bytes nonzero".into()); }
                let parts=variable(b,92,&[u32be(b,20),u32be(b,24)])?;
                format!("chain_partition={}\nrollback_index_location={}\npublic_key_bytes={}\nflags={}\n",text(parts[0]),u32be(b,16),parts[1].len(),u32be(b,28))
            }
            _ => format!("unparsed_descriptor_tag={tag}\nbytes={total}\n"),
        };
        // Frame each record without unsafe/raw line injection from image bytes.
        report.push_str(&format!("descriptor_{count}_details_begin\n{details}descriptor_{count}_details_end\n"));
        count+=1;at+=total as usize;
    }
    report.push_str(&format!("descriptor_count={count}\ndescriptor_structures_only=true\ndescriptor_parser_does_not_verify_hashes=true\n"));
    Ok(report)
}
/// Called only after inspect() has validated record boundaries/layouts.
pub(crate) fn verify_system_tree(bytes: &[u8], file: &mut std::fs::File) -> Result<String,String> {
    let mut at=0;let mut found=false;let mut result=String::new();
    while at<bytes.len() {
        if bytes.len()-at<16 { return Err("short descriptor for verification".into()); }
        let following=u64be(bytes,at+8);
        let total=following.checked_add(16).filter(|v|*v<=(bytes.len()-at) as u64).ok_or("invalid verification descriptor length")? as usize;
        let b=&bytes[at..at+total];
        if u64be(b,0)==1 {
            if b.len()<180 { return Err("short hashtree".into()); }
            let parts=variable(b,180,&[u32be(b,104),u32be(b,108),u32be(b,112)])?;
            if found || parts[0]!=b"system" || u32be(b,16)!=1 || u32be(b,44)!=4096 || u32be(b,48)!=4096
                || &b[72..79]!=b"sha256\0" || u32be(b,116)!=0 {
                return Err("unsupported/multiple hashtree verification profile".into());
            }
            result=crate::verity::verify(file,u64be(b,20),u64be(b,28),u64be(b,36),parts[1],parts[2])?;
            found=true;
        }
        at+=total;
    }
    if !found { return Err("system hashtree descriptor required for payload verification".into()); }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn property_lengths_padding_and_escaping() {
        let mut data=vec![0u8;40];data[8..16].copy_from_slice(&24u64.to_be_bytes());
        data[16..24].copy_from_slice(&1u64.to_be_bytes());data[24..32].copy_from_slice(&1u64.to_be_bytes());
        data[32]=b'k'; data[34]=b'\n';
        assert!(inspect(&data,4096).unwrap().contains("property_value=\\n"));
        data[35]=1;assert!(inspect(&data,4096).is_err());
        data[8..16].copy_from_slice(&u64::MAX.to_be_bytes());assert!(inspect(&data,4096).is_err());
        assert!(inspect(&[0;15],4096).is_err());
    }
    #[test]
    fn hashtree_variable_data_and_regions_are_bounded() {
        let mut data=vec![0u8;184];data[..8].copy_from_slice(&1u64.to_be_bytes());
        data[8..16].copy_from_slice(&168u64.to_be_bytes());data[72..78].copy_from_slice(b"sha256");
        data[104..108].copy_from_slice(&1u32.to_be_bytes());data[180]=b's';
        assert!(inspect(&data,4096).unwrap().contains("hashtree_partition=s"));
        data[28..36].copy_from_slice(&u64::MAX.to_be_bytes());data[36..44].copy_from_slice(&1u64.to_be_bytes());
        assert!(inspect(&data,4096).is_err());
    }
    #[test]
    fn unknown_tags_are_explicit_and_records_must_consume_the_buffer() {
        let mut data=vec![0u8;16]; data[..8].copy_from_slice(&999u64.to_be_bytes());
        assert!(inspect(&data,4096).unwrap().contains("unparsed_descriptor_tag=999"));
        data.push(0); assert!(inspect(&data,4096).is_err());
        data.truncate(16); data[8..16].copy_from_slice(&1u64.to_be_bytes());
        assert!(inspect(&data,4096).is_err());
    }
    #[test]
    fn hash_and_chain_variable_lengths_are_not_trusted() {
        let mut hash=vec![0u8;136];hash[..8].copy_from_slice(&2u64.to_be_bytes());
        hash[8..16].copy_from_slice(&120u64.to_be_bytes());
        assert!(inspect(&hash,4096).unwrap().contains("hash_partition="));
        hash[56..60].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(inspect(&hash,4096).is_err());
        let mut chain=vec![0u8;96];chain[..8].copy_from_slice(&4u64.to_be_bytes());
        chain[8..16].copy_from_slice(&80u64.to_be_bytes());
        assert!(inspect(&chain,4096).unwrap().contains("chain_partition="));
        chain[32]=1; assert!(inspect(&chain,4096).is_err());
    }

}
