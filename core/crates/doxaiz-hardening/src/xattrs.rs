//! Strict ext4 xattr values, excluding physical locations/checksums/hashes.
//! EA_INODE values are deliberately unsupported, never silently omitted.
use std::collections::BTreeMap;
pub(crate) type Attributes = BTreeMap<(u8, Vec<u8>), Vec<u8>>;
fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(data[offset..offset+2].try_into().unwrap())
}
fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset+4].try_into().unwrap())
}
pub(crate) fn parse(data: &[u8], entries: usize, value_base: usize, attrs: &mut Attributes) -> Result<(), String> {
    let mut cursor = entries;
    let mut ranges = Vec::new();
    loop {
        if cursor + 4 > data.len() { return Err("unterminated xattr entries".into()); }
        if data[cursor..cursor+4] == [0; 4] { break; }
        if cursor + 16 > data.len() { return Err("short xattr entry".into()); }
        let length = data[cursor] as usize;
        let namespace = data[cursor+1];
        let next = cursor + ((16 + length + 3) & !3);
        if namespace == 0 || next > data.len() { return Err("invalid xattr name bounds/namespace".into()); }
        if u32_at(data, cursor+4) != 0 { return Err("EA_INODE xattr values unsupported".into()); }
        let size = u32_at(data, cursor+8) as usize;
        let start = value_base.checked_add(u16_at(data, cursor+2) as usize).ok_or("xattr offset overflow")?;
        let end = start.checked_add(size).ok_or("xattr size overflow")?;
        if end > data.len() { return Err("xattr value outside storage".into()); }
        if size != 0 { ranges.push((start, end)); }
        let name = data[cursor+16..cursor+16+length].to_vec();
        if name.contains(&0) { return Err("NUL in xattr name".into()); }
        if attrs.insert((namespace, name), data[start..end].to_vec()).is_some() {
            return Err("duplicate xattr key".into());
        }
        cursor = next;
    }
    for (start, _) in &ranges {
        if *start < cursor + 4 { return Err("xattr value overlaps entries".into()); }
    }
    // Shared identical value storage is permitted; arbitrary overlaps refused.
    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        if pair[0].1 > pair[1].0 && pair[0] != pair[1] { return Err("overlapping xattr values".into()); }
    }
    Ok(())
}
pub(crate) fn append_canonical(attrs: &Attributes, fields: &mut Vec<u8>) {
    fields.extend_from_slice(&(attrs.len() as u32).to_le_bytes());
    for ((namespace, name), value) in attrs {
        fields.push(*namespace);
        fields.extend_from_slice(&(name.len() as u32).to_le_bytes());
        fields.extend_from_slice(name);
        fields.extend_from_slice(&(value.len() as u32).to_le_bytes());
        fields.extend_from_slice(value);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(base: usize) -> Vec<u8> {
        let mut data = vec![0u8; 128];
        data[4] = 7; data[5] = 6; // security.selinux
        data[6..8].copy_from_slice(&((100-base) as u16).to_le_bytes());
        data[12..16].copy_from_slice(&4u32.to_le_bytes());
        data[20..27].copy_from_slice(b"selinux");
        data[100..104].copy_from_slice(b"ctx\0");
        data
    }
    #[test]
    fn relative_offsets_and_binary_values_are_preserved() {
        for base in [0, 4] {
            let mut attrs = Attributes::new();
            parse(&sample(base), 4, base, &mut attrs).unwrap();
            assert_eq!(attrs[&(6, b"selinux".to_vec())], b"ctx\0");
            let mut canonical = Vec::new(); append_canonical(&attrs, &mut canonical);
            let mut changed = attrs.clone(); changed.get_mut(&(6, b"selinux".to_vec())).unwrap()[0] = b'x';
            let mut other = Vec::new(); append_canonical(&changed, &mut other);
            assert_ne!(canonical, other);
        }
    }
    #[test]
    fn external_header_layout_and_canonical_key_order() {
        let inline = sample(0);
        let mut external = vec![0u8; 4096];
        external[..4].copy_from_slice(&0xea020000u32.to_le_bytes());
        external[8..12].copy_from_slice(&1u32.to_le_bytes());
        external[32..56].copy_from_slice(&inline[4..28]);
        external[100..104].copy_from_slice(b"ctx\0");
        let mut attrs = Attributes::new();
        parse(&external, 32, 0, &mut attrs).unwrap();
        assert_eq!(attrs[&(6, b"selinux".to_vec())], b"ctx\0");
        attrs.insert((6, b"capability".to_vec()), vec![0, 255, 0]);
        let reverse: Attributes = attrs.iter().rev().map(|(k,v)| (k.clone(), v.clone())).collect();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        append_canonical(&attrs, &mut a); append_canonical(&reverse, &mut b);
        assert_eq!(a, b);
    }

    #[test]
    fn invalid_values_and_duplicates_are_refused() {
        let mut attrs = Attributes::new(); let data = sample(0);
        parse(&data, 4, 0, &mut attrs).unwrap();
        assert!(parse(&data, 4, 0, &mut attrs).is_err());
        for (offset, bytes) in [(8, 1u32.to_le_bytes()), (12, 1000u32.to_le_bytes())] {
            let mut data = sample(0); data[offset..offset+4].copy_from_slice(&bytes);
            assert!(parse(&data, 4, 0, &mut Attributes::new()).is_err());
        }
        let mut data = sample(0); data[6..8].copy_from_slice(&4u16.to_le_bytes());
        assert!(parse(&data, 4, 0, &mut Attributes::new()).is_err());
        assert!(parse(&sample(0)[..22], 4, 0, &mut Attributes::new()).is_err());
    }
}
