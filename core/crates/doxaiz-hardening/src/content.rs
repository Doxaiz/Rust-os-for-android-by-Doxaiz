//! Inode-based regular-file comparison, not a complete filesystem audit.
//! Numeric dump destinations only: no image pathname becomes a host path.
use std::{collections::BTreeMap, fs::{self, File, OpenOptions}, io::{Read, Seek, SeekFrom, Write}, path::Path};

fn at(file: &mut File, offset: u64, len: usize) -> Result<Vec<u8>, String> {
    file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut data = vec![0; len];
    file.read_exact(&mut data).map_err(|e| e.to_string())?;
    Ok(data)
}
fn word(data: &[u8], index: usize) -> u32 {
    u32::from_le_bytes(data[index..index+4].try_into().unwrap())
}
fn short(data: &[u8], index: usize) -> u16 {
    u16::from_le_bytes(data[index..index+2].try_into().unwrap())
}
#[cfg(test)]
fn regular_inodes(image: &Path) -> Result<BTreeMap<u32, u64>, String> {
    Ok(scan_inodes(image)?.0)
}

type InodeScan = (BTreeMap<u32, u64>, BTreeMap<u32, Vec<u8>>, BTreeMap<u32, u64>, usize, usize);
fn scan_inodes(image: &Path) -> Result<InodeScan, String> {
    let mut file = File::open(image).map_err(|e| e.to_string())?;
    let sb = at(&mut file, 1024, 1024)?;
    if short(&sb, 56) != 0xef53 || word(&sb, 24) != 2 { return Err("4096-byte ext4 required".into()); }
    let inodes = word(&sb, 0);
    let per_group = word(&sb, 40);
    let inode_size = short(&sb, 88) as u64;
    let incompatible = word(&sb, 96);
    // meta_bg changes descriptor placement; inline/encrypted data are not
    // supported by this audit. Fail rather than silently omit files.
    if incompatible & 2 == 0 || incompatible & (0x10 | 0x400 | 0x8000 | 0x10000) != 0 { return Err("unsupported ext4 layout/data feature".into()); }
    if inodes == 0 || inodes > 100000 || per_group == 0 || inode_size < 128 || inode_size > 4096 {
        return Err("unsupported inode geometry".into());
    }
    let desc_size = if incompatible & 0x80 != 0 { short(&sb, 254) as u64 } else { 32 };
    if ![32, 64].contains(&desc_size) { return Err("unsupported descriptor size".into()); }
    let mut result = BTreeMap::new();
    let mut metadata = BTreeMap::new();
    let mut directories = BTreeMap::new();
    let mut symlinks = 0;
    let mut xattr_count = 0;
    for group in 0..inodes.div_ceil(per_group) {
        let desc = at(&mut file, 4096 + group as u64 * desc_size, desc_size as usize)?;
        if short(&desc, 18) & 1 != 0 { continue; } // INODE_UNINIT: no allocated inodes
        let high = |offset| if desc_size == 64 { (word(&desc, offset) as u64) << 32 } else { 0 };
        let bitmap_block = word(&desc, 4) as u64 | high(36);
        let table_block = word(&desc, 8) as u64 | high(40);
        if per_group > 32768 || bitmap_block == 0 || table_block == 0 { return Err("invalid inode descriptor".into()); }
        let bitmap = at(&mut file, bitmap_block * 4096, 4096)?;
        for local in 0..per_group.min(inodes - group * per_group) {
            if bitmap[local as usize / 8] & (1 << (local % 8)) == 0 { continue; }
            let inode = at(&mut file, table_block * 4096 + local as u64 * inode_size, inode_size as usize)?;
            let mode = short(&inode, 0);
            let number = group * per_group + local + 1;
            // Root inode 2 is user-visible even though it is reserved.
            if number == 2 || number >= 11 {
                let mut fields = semantic_inode_fields(&inode)?;
                // EXTENTS and INDEX are physical layout; every other flag is
                // compared. INDEX is excluded ONLY for directory inodes.
                let mask = if mode & 0xf000 == 0x4000 { !0x81000u32 } else { !0x80000u32 };
                fields.extend_from_slice(&(word(&inode, 32) & mask).to_le_bytes());
                let mut attrs = crate::xattrs::Attributes::new();
                if inode.len() > 128 {
                    let extra = short(&inode, 128) as usize;
                    if extra != 0 {
                        let header = 128 + extra;
                        if header + 4 > inode.len() { return Err("invalid inline xattr header bounds".into()); }
                        let magic = word(&inode, header);
                        if magic == 0xea020000 {
                            crate::xattrs::parse(&inode, header+4, header+4, &mut attrs)?;
                        } else if magic != 0 { return Err("unknown inline xattr magic".into()); }
                    }
                }
                let block = word(&inode, 104) as u64 | ((short(&inode, 118) as u64) << 32);
                if block != 0 {
                    let external = at(&mut file, block * 4096, 4096)?;
                    if word(&external, 0) != 0xea020000 || word(&external, 8) != 1 {
                        return Err("unsupported external xattr header".into());
                    }
                    crate::xattrs::parse(&external, 32, 0, &mut attrs)?;
                }
                xattr_count += attrs.len();
                crate::xattrs::append_canonical(&attrs, &mut fields);
                if mode & 0xf000 == 0x4000 {
                    let size = word(&inode, 4) as u64;
                    if size == 0 || size > 16 * 1024 * 1024 || size % 4096 != 0 {
                        return Err("unsupported directory size".into());
                    }
                    directories.insert(number, size);
                }
                if mode & 0xf000 == 0xa000 {
                    let size = word(&inode, 4) as usize;
                    if size > 60 || word(&inode, 28) != 0 {
                        return Err("non-fast symlink not supported by target audit".into());
                    }
                    fields.extend_from_slice(&inode[40..40+size]);
                    symlinks += 1;
                }
                // Device encoding is logical data, unlike regular extents.
                if matches!(mode & 0xf000, 0x2000 | 0x6000) {
                    fields.extend_from_slice(&inode[40..100]);
                }
                metadata.insert(number, fields);
            }
            if mode & 0xf000 != 0x8000 { continue; }
            // Reserved resize inode holds filesystem layout metadata, not a
            // user regular file. It changes when the filesystem grows.
            if number < 11 { continue; }
            let size = word(&inode, 4) as u64 | ((word(&inode, 108) as u64) << 32);
            if size > 1024 * 1024 * 1024 { return Err("regular file exceeds audit bound".into()); }
            result.insert(number, size);
        }
    }
    if result.is_empty() { return Err("no regular files found".into()); }
    let directory_bytes: u64 = directories.values().sum();
    if directories.len() > 10000 || directory_bytes > 512 * 1024 * 1024 {
        return Err("directory audit exceeds disk bound".into());
    }
    let bytes: u64 = result.values().sum();
    if result.len() > 10000 || bytes > 4 * 1024 * 1024 * 1024 {
        return Err("regular content audit exceeds file/disk bound".into());
    }
    Ok((result, metadata, directories, symlinks, xattr_count))
}

// Explicit field selection, NOT raw-inode equality: physical extents, block
// count, checksum, xattr block locations and directory sizes can change.
fn semantic_inode_fields(inode: &[u8]) -> Result<Vec<u8>, String> {
    if inode.len() < 128 { return Err("short inode".into()); }
    let mode = short(inode, 0) & 0xf000;
    let mut fields = Vec::new();
    for (start, end) in [(0,4), (8,28), (100,104), (120,124)] {
        fields.extend_from_slice(&inode[start..end]);
    }
    if mode != 0x4000 { // directory byte sizes can change during reindexing
        fields.extend_from_slice(&inode[4..8]);
        fields.extend_from_slice(&inode[108..112]);
    }
    if inode.len() >= 160 {
        let extra = short(inode, 128) as usize;
        if extra > inode.len() - 128 { return Err("invalid extra inode size".into()); }
        // Timestamp precision, birth time, high version, project identifier
        // only when declared present, not padding interpreted as metadata.
        for (start, end) in [(132,136), (136,140), (140,144), (144,148), (148,152), (152,156), (156,160)] {
            if end <= 128 + extra { fields.extend_from_slice(&inode[start..end]); }
        }
    }
    Ok(fields)
}

// Parse ext4_dir_entry_2 per block; physical record padding, htree index
// payloads (hidden behind inode=0/padding), and checksum tails are not names.
fn directory_entries(bytes: &[u8]) -> Result<BTreeMap<Vec<u8>, (u32, u8)>, String> {
    if bytes.is_empty() || bytes.len() % 4096 != 0 { return Err("invalid directory blocks".into()); }
    let mut result = BTreeMap::new();
    for block in bytes.chunks_exact(4096) {
        let mut offset = 0;
        while offset < 4096 {
            if offset + 8 > 4096 { return Err("short directory record".into()); }
            let inode = word(block, offset);
            let len = short(block, offset+4) as usize;
            let name_len = block[offset+6] as usize;
            let kind = block[offset+7];
            if len < 8 || len % 4 != 0 || offset + len > 4096 || name_len > len-8 {
                return Err("invalid directory record bounds".into());
            }
            if inode != 0 {
                let name = block[offset+8..offset+8+name_len].to_vec();
                if name.is_empty() || name.contains(&0) || name.contains(&b'/') || kind > 7 {
                    return Err("invalid directory name/type".into());
                }
                if result.insert(name, (inode, kind)).is_some() { return Err("duplicate directory name".into()); }
            }
            offset += len;
        }
    }
    if !result.contains_key(&b"."[..]) || !result.contains_key(&b".."[..]) {
        return Err("directory dot entries missing".into());
    }
    Ok(result)
}

fn equal_streams(mut a: impl Read, mut b: impl Read) -> Result<bool, String> {
    let mut left = [0u8; 65536];
    let mut right = [0u8; 65536];
    loop {
        // fill each chunk to handle short reads independently.
        let fill = |source: &mut dyn Read, buffer: &mut [u8]| -> Result<usize, String> {
            let mut count = 0;
            while count < buffer.len() {
                let n = source.read(&mut buffer[count..]).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                count += n;
            }
            Ok(count)
        };
        let x = fill(&mut a, &mut left)?;
        let y = fill(&mut b, &mut right)?;
        if x != y || left[..x] != right[..y] { return Ok(false); }
        if x == 0 { return Ok(true); }
    }
}

pub(crate) fn compare(before: &Path, after: &Path, root: &Path) -> Result<String, String> {
    let (baseline, before_metadata, before_dirs, symlinks, xattr_count) = scan_inodes(before)?;
    let (after_regular, after_metadata, after_dirs, after_symlinks, after_xattr_count) = scan_inodes(after)?;
    if before_dirs.keys().ne(after_dirs.keys()) || symlinks != after_symlinks {
        return Err("directory/symlink inode sets changed".into());
    }
    if before_metadata != after_metadata || xattr_count != after_xattr_count {
        return Err("allocated inode core semantic metadata changed".into());
    }
    let metadata_count = before_metadata.len();
    if baseline != after_regular { return Err("allocated regular inode identities/sizes changed".into()); }
    let dump_root = root.join("content-dumps");
    fs::create_dir(&dump_root).map_err(|e| e.to_string())?;
    let result = (|| {
        for (label, image) in [("before", before), ("after", after)] {
            let dir = dump_root.join(label);
            fs::create_dir(&dir).map_err(|e| e.to_string())?;
            let script = root.join(format!("dump-{label}.commands"));
            let mut commands = OpenOptions::new().create_new(true).write(true).open(&script).map_err(|e| e.to_string())?;
            // Paths controlled by this operator, not image directory entries.
            for path in [&dir, &script, image] {
                let text = path.to_str().ok_or("UTF-8 host path required")?;
                if !text.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c)) {
                    return Err("debugfs host path requires plain safe characters".into());
                }
            }
            for inode in baseline.keys().chain(before_dirs.keys()) {
                writeln!(commands, "dump <{inode}> {}/{inode}", dir.display()).map_err(|e| e.to_string())?;
            }
            commands.sync_all().map_err(|e| e.to_string())?;
            super::image::normalization_stage(root, &format!("dump-{label}"), "debugfs", &["-f", script.to_str().unwrap(), image.to_str().unwrap()])?;
        }
        let mut bytes = 0u64;
        for (inode, size) in &baseline {
            let paths = [dump_root.join(format!("before/{inode}")), dump_root.join(format!("after/{inode}"))];
            for path in &paths {
                let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
                if !meta.is_file() || meta.len() != *size { return Err(format!("missing/incomplete numeric dump for inode {inode}")); }
            }
            if !equal_streams(File::open(&paths[0]).map_err(|e| e.to_string())?, File::open(&paths[1]).map_err(|e| e.to_string())?)? {
                return Err(format!("regular file content differs: inode {inode}"));
            }
            bytes += size;
        }
        let mut entries = 0;
        for (inode, size) in &before_dirs {
            let mut maps = Vec::new();
            for (label, expected) in [("before", *size), ("after", after_dirs[inode])] {
                let path = dump_root.join(format!("{label}/{inode}"));
                let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
                if !meta.is_file() || meta.len() != expected { return Err("incomplete directory dump".into()); }
                maps.push(directory_entries(&fs::read(path).map_err(|e| e.to_string())?)?);
            }
            if maps[0] != maps[1] { return Err(format!("directory entries changed: inode {inode}")); }
            entries += maps[0].len();
        }
        let directories = before_dirs.len();
        Ok(format!("regular_files_compared={}\nlogical_bytes_compared={bytes}\nregular_file_bytes_equal=true\ncore_inode_metadata_compared={metadata_count}\ncore_inode_metadata_equal=true\nxattr_values_compared={xattr_count}\nxattr_namespace_name_value_equal=true\nsemantic_inode_flags_equal=true\nphysical_extents_and_directory_index_flags_excluded=true\ndirectories_compared={directories}\ndirectory_entries_compared={entries}\ndirectory_name_inode_type_equal=true\nfast_symlink_targets_compared={symlinks}\nnonfast_symlinks_refused=true\ndirectory_sizes_and_physical_layout_excluded=true\nregular_content_reserved_inodes_excluded=1-10\nmetadata_reserved_inodes_excluded=1,3-10\nfull_inode_and_xattr_semantics_verified=false\nall_metadata_xattrs_verified=false\n", baseline.len()))
    })();
    fs::remove_dir_all(&dump_root).map_err(|e| e.to_string())?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streaming_comparison_detects_length_and_late_byte_changes() {
        let data = vec![13u8; 150000];
        assert!(equal_streams(&data[..], &data[..]).unwrap());
        assert!(!equal_streams(&data[..], &data[..149999]).unwrap());
        let mut changed = data.clone(); changed[149999] = 14;
        assert!(!equal_streams(&data[..], &changed[..]).unwrap());
        assert!(equal_streams(&b""[..], &b""[..]).unwrap());
    }
    #[test]
    fn metadata_selection_detects_permissions_owner_links_but_not_physical_extents() {
        let mut inode = vec![0u8; 256];
        inode[..2].copy_from_slice(&0x81a4u16.to_le_bytes());
        inode[128..130].copy_from_slice(&32u16.to_le_bytes());
        let baseline = semantic_inode_fields(&inode).unwrap();
        for offset in [0, 2, 8, 12, 16, 20, 24, 26, 100, 120, 122, 132, 144, 156] {
            let mut changed = inode.clone(); changed[offset] ^= 1;
            assert_ne!(baseline, semantic_inode_fields(&changed).unwrap(), "field {offset}");
        }
        for offset in [28, 40, 104, 124] {
            let mut changed = inode.clone(); changed[offset] ^= 1;
            assert_eq!(baseline, semantic_inode_fields(&changed).unwrap(), "layout {offset}");
        }
        assert!(semantic_inode_fields(&inode[..100]).is_err());
    }

    #[test]
    fn directory_size_is_layout_but_regular_size_is_semantic() {
        let mut dir = vec![0u8; 128];
        dir[..2].copy_from_slice(&0x41edu16.to_le_bytes());
        let before = semantic_inode_fields(&dir).unwrap();
        dir[4..8].copy_from_slice(&8192u32.to_le_bytes());
        assert_eq!(before, semantic_inode_fields(&dir).unwrap());
        dir[..2].copy_from_slice(&0x81edu16.to_le_bytes());
        let before = semantic_inode_fields(&dir).unwrap();
        dir[4..8].copy_from_slice(&4096u32.to_le_bytes());
        assert_ne!(before, semantic_inode_fields(&dir).unwrap());
    }

    #[test]
    fn directory_parser_checks_bounds_names_and_inode_targets() {
        let mut block = vec![0u8; 4096];
        block[..4].copy_from_slice(&2u32.to_le_bytes());
        block[4..6].copy_from_slice(&12u16.to_le_bytes());
        block[6] = 1; block[7] = 2; block[8] = b'.';
        block[12..16].copy_from_slice(&2u32.to_le_bytes());
        block[16..18].copy_from_slice(&4084u16.to_le_bytes());
        block[18] = 2; block[19] = 2; block[20..22].copy_from_slice(b"..");
        let baseline = directory_entries(&block).unwrap();
        assert_eq!(baseline.len(), 2);
        let mut changed = block.clone(); changed[12] = 3;
        assert_ne!(baseline, directory_entries(&changed).unwrap());
        let mut changed = block.clone(); changed[4..6].copy_from_slice(&0u16.to_le_bytes());
        assert!(directory_entries(&changed).is_err());
        let mut changed = block.clone(); changed[20..22].copy_from_slice(b"./");
        assert!(directory_entries(&changed).is_err());
        assert!(directory_entries(&block[..4095]).is_err());
    }

    #[test]
    fn endian_fields_are_explicit() {
        assert_eq!(short(&[1,2,3,4], 0), 513);
        assert_eq!(word(&[1,2,3,4], 0), 67305985);
    }
    #[test]
    fn synthetic_inode_bitmap_selects_only_allocated_nonreserved_regular_files() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("doxaiz-inode-test-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
        let mut bytes = vec![0u8; 5 * 4096];
        bytes[1024..1028].copy_from_slice(&32u32.to_le_bytes());
        bytes[1048..1052].copy_from_slice(&2u32.to_le_bytes());
        bytes[1064..1068].copy_from_slice(&32u32.to_le_bytes());
        bytes[1080..1082].copy_from_slice(&0xef53u16.to_le_bytes());
        bytes[1112..1114].copy_from_slice(&128u16.to_le_bytes());
        bytes[1120..1124].copy_from_slice(&2u32.to_le_bytes());
        bytes[4100..4104].copy_from_slice(&2u32.to_le_bytes()); // inode bitmap
        bytes[4104..4108].copy_from_slice(&3u32.to_le_bytes()); // inode table
        // Reserved regular inode 7, allocated regular 11, directory 12;
        // regular inode 13 has bytes in the table but is NOT allocated.
        for (inode, mode) in [(7, 0x8000u16), (11, 0x8000), (12, 0x4000), (13, 0x8000)] {
            let offset = 3 * 4096 + (inode - 1) * 128;
            bytes[offset..offset+2].copy_from_slice(&mode.to_le_bytes());
            let size = if inode == 12 { 4096u32 } else { 123u32 };
            bytes[offset+4..offset+8].copy_from_slice(&size.to_le_bytes());
            if inode != 13 { bytes[2 * 4096 + (inode-1)/8] |= 1 << ((inode-1)%8); }
        }
        let mut file = OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
        file.write_all(&bytes).unwrap(); drop(file);
        assert_eq!(regular_inodes(&path).unwrap(), BTreeMap::from([(11, 123)]));
        // meta_bg is not silently interpreted using the wrong descriptor map.
        bytes[1120..1124].copy_from_slice(&0x10u32.to_le_bytes());
        fs::write(&path, &bytes).unwrap();
        assert!(regular_inodes(&path).unwrap_err().contains("unsupported ext4"));
        bytes.truncate(1050);
        fs::write(&path, &bytes).unwrap();
        assert!(regular_inodes(&path).is_err());
        fs::remove_file(path).unwrap();
    }

}
