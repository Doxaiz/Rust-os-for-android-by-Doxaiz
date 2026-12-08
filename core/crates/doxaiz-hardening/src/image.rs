//! Narrow raw-ext4 data-only experiment. NOT a general image editor or signer.
//! No mounts, root, device paths, image executables, inode or xattr modification.
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::{ORIGINAL_RC, ORIGINAL_SCRIPT, REPLACEMENT_RC, REPLACEMENT_SCRIPT};

const INPUT_SHA: &str = "74d8cc04bd140e173ad5e94e4216bb8769939b4290cd76727f3f877ccf05df08";
const FILES: [(&str, &[u8], &str); 2] = [
    ("/system/etc/init/phh-remotectl.rc", ORIGINAL_RC, REPLACEMENT_RC),
    ("/system/bin/phh-remotectl.sh", ORIGINAL_SCRIPT, REPLACEMENT_SCRIPT),
];

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let result = Command::new("timeout").arg("120s").arg(program).args(args)
        .env("LC_ALL", "C").output().map_err(|e| e.to_string())?;
    if !result.status.success() || result.stdout.len() > 1024 * 1024 || result.stderr.len() > 1024 * 1024 {
        return Err(format!("{program} failed or output too large: {:?}", result.status.code()));
    }
    String::from_utf8(result.stdout).map_err(|e| e.to_string())
}

fn sha(path: &str) -> Result<String, String> {
    let value = command("sha256sum", &["--", path])?;
    let hash = value.split_whitespace().next().ok_or("missing SHA-256")?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid SHA-256 output".into());
    }
    Ok(hash.to_owned())
}

fn value_after<'a>(text: &'a str, key: &str) -> Result<&'a str, String> {
    text.split_once(key).and_then(|(_, tail)| tail.split_whitespace().next())
        .ok_or_else(|| format!("missing stat field: {key}"))
}

/// Only a single unshared extent holding one small regular file is supported.
/// Any format/flags/layout change fails closed instead of guessing a block.
fn location(stat: &str, size: usize) -> Result<u64, String> {
    if value_after(stat, "Type:")? != "regular"
        || value_after(stat, "Flags:")? != "0x80000"
        || value_after(stat, "Links:")? != "1"
        || value_after(stat, "Size:")?.parse::<usize>().map_err(|e| e.to_string())? != size {
        return Err("unsupported inode type/flags/links/size".into());
    }
    let extents = stat.split_once("EXTENTS:\n").ok_or("missing extent map")?.1.trim();
    let physical = extents.strip_prefix("(0):").ok_or("not a single first extent")?;
    if physical.is_empty() || !physical.bytes().all(|b| b.is_ascii_digit()) {
        return Err("multi-block/shared/unrecognized extent map refused".into());
    }
    let block = physical.parse::<u64>().map_err(|e| e.to_string())?;
    if block == 0 { return Err("zero block refused".into()); }
    block.checked_mul(4096).ok_or_else(|| "block offset overflow".into())
}

fn read_at(file: &mut File, offset: u64, size: usize) -> Result<Vec<u8>, String> {
    file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut bytes = vec![0; size];
    file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Output is deliberately an UNBOOTED experiment, never a flash/release bundle.
/// Parent/inputs must belong to this operator. Local race attacks are out of scope.
pub fn experiment(input: &Path, output: &Path) -> Result<(), String> {
    for path in input.ancestors().chain(output.parent().unwrap_or(Path::new(".")).ancestors()) {
        if !path.as_os_str().is_empty() && fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_symlink() {
            return Err("symlink path refused".into());
        }
    }
    let meta = fs::symlink_metadata(input).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() != 1815896064 { return Err("only pinned regular raw image accepted".into()); }
    if output.exists() || fs::symlink_metadata(output).is_ok() { return Err("new output directory required".into()); }
    let input_str = input.to_str().ok_or("UTF-8 input path required")?;
    if sha(input_str)? != INPUT_SHA { return Err("raw image differs from reviewed candidate".into()); }
    let mut original = File::open(input).map_err(|e| e.to_string())?;
    if read_at(&mut original, 1080, 2)? != [0x53, 0xef]
        || read_at(&mut original, 1048, 4)? != [2, 0, 0, 0] {
        return Err("only 4096-byte-block ext4 accepted".into());
    }
    let ro_features = read_at(&mut original, 1124, 4)?;
    let ro_features = u32::from_le_bytes(ro_features.try_into().map_err(|_| "invalid feature word")?);
    if ro_features & 0x4000 != 0 {
        return Err("shared_blocks filesystem refused: cannot prove exclusive file data ownership".into());
    }
    command("e2fsck", &["-f", "-n", input_str])?;
    data_only_copy(input, output, INPUT_SHA)
}

// Private: only original guard or verified normalization pipeline may call it.
// Not an alternate CLI accepting caller-provided baseline hashes.
fn data_only_copy(input: &Path, output: &Path, baseline_sha: &str) -> Result<(), String> {
    let input_str = input.to_str().ok_or("UTF-8 input path required")?;
    let meta = fs::metadata(input).map_err(|e| e.to_string())?;
    if sha(input_str)? != baseline_sha { return Err("baseline SHA mismatch".into()); }
    let mut original = File::open(input).map_err(|e| e.to_string())?;
    let flags = read_at(&mut original, 1124, 4)?;
    if u32::from_le_bytes(flags.try_into().map_err(|_| "feature word")?) & 0x4000 != 0 {
        return Err("shared_blocks copy editing refused".into());
    }
    let mut mappings = Vec::new();
    for (path, reviewed, replacement) in FILES {
        if reviewed.len() > 4096 || replacement.len() > reviewed.len() {
            return Err("replacement must fit original small file".into());
        }
        let stat = command("debugfs", &["-R", &format!("stat {path}"), input_str])?;
        let offset = location(&stat, reviewed.len())?;
        if offset.checked_add(4096).filter(|end| *end <= meta.len()).is_none()
            || read_at(&mut original, offset, reviewed.len())? != reviewed {
            return Err("mapped data does not match reviewed bytes".into());
        }
        let mut padded = vec![b' '; reviewed.len()];
        padded[..replacement.len()].copy_from_slice(replacement.as_bytes());
        // Keep a final newline; shell exits before padding, rc has comments only.
        *padded.last_mut().ok_or("empty reviewed file")? = b'\n';
        mappings.push((path, offset, padded, stat));
    }
    if mappings[0].1 == mappings[1].1 { return Err("shared data block refused".into()); }
    fs::create_dir(output).map_err(|e| e.to_string())?;
    let raw = output.join("UNBOOTED-NOT-FOR-FLASH.img");
    let mut copy = OpenOptions::new().create_new(true).read(true).write(true).open(&raw).map_err(|e| e.to_string())?;
    original.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    if std::io::copy(&mut original, &mut copy).map_err(|e| e.to_string())? != meta.len() {
        return Err("short image copy".into());
    }
    for (_, offset, data, _) in &mappings {
        copy.seek(SeekFrom::Start(*offset)).map_err(|e| e.to_string())?;
        copy.write_all(data).map_err(|e| e.to_string())?;
    }
    copy.sync_all().map_err(|e| e.to_string())?;
    let raw_str = raw.to_str().ok_or("UTF-8 output path required")?;
    for (path, offset, data, old_stat) in &mappings {
        let after = command("debugfs", &["-R", &format!("stat {path}"), raw_str])?;
        if &after != old_stat || read_at(&mut copy, *offset, data.len())? != *data {
            return Err("inode or readback differs unexpectedly".into());
        }
        let content = command("debugfs", &["-R", &format!("cat {path}"), raw_str])?;
        if content.as_bytes() != data.as_slice() { return Err("filesystem readback mismatch".into()); }
    }
    let fsck = command("e2fsck", &["-f", "-n", raw_str])?;
    // Byte-for-byte prove that no inode, xattr, directory or other data changed.
    original.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    copy.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut left = [0u8; 65536];
    let mut right = [0u8; 65536];
    let mut position = 0u64;
    let mut changed = 0u64;
    while position < meta.len() {
        let count = (meta.len() - position).min(left.len() as u64) as usize;
        original.read_exact(&mut left[..count]).map_err(|e| e.to_string())?;
        copy.read_exact(&mut right[..count]).map_err(|e| e.to_string())?;
        if left[..count] != right[..count] {
            for index in 0..count {
                if left[index] != right[index] {
                    let absolute = position + index as u64;
                    if !mappings.iter().any(|(_, offset, data, _)| absolute >= *offset && absolute < *offset + data.len() as u64) {
                        return Err("unexpected byte change outside reviewed file ranges".into());
                    }
                    changed += 1;
                }
            }
        }
        position += count as u64;
    }
    if changed == 0 || copy.metadata().map_err(|e| e.to_string())?.len() != meta.len() {
        return Err("empty edit or image size change".into());
    }
    if sha(input_str)? != baseline_sha { return Err("original changed during experiment".into()); }
    let hash = sha(raw_str)?;
    if hash == baseline_sha { return Err("expected modified image hash".into()); }
    // Completion marker last. Original metadata/data outside two byte ranges
    // are not intentionally changed; ext4 data checksums/AVB are NOT repaired.
    let report = format!("scope=unbooted-two-file-data-only-experiment\ninput_sha256={baseline_sha}\noutput_sha256={hash}\ne2fsck_exit=0\ninode_stat_unchanged=true\noutside_two_file_ranges_unchanged=true\nchanged_bytes={changed}\nboot_tested=false\navb_verified=false\nrelease_approved=false\n{fsck}");
    fs::write(output.join("result.txt"), report).map_err(|e| e.to_string())?;
    Ok(())
}

/// Read-only unshare allocation simulation on the one reviewed raw image.
/// A completed diagnostic may report infeasible; it is NOT normalization.
pub fn unshare_feasibility(input: &Path, output: &Path) -> Result<(), String> {
    for path in input.ancestors().chain(output.parent().unwrap_or(Path::new(".")).ancestors()) {
        if !path.as_os_str().is_empty() && fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_symlink() {
            return Err("symlink path refused".into());
        }
    }
    if !fs::symlink_metadata(input).map_err(|e| e.to_string())?.is_file()
        || fs::metadata(input).map_err(|e| e.to_string())?.len() != 1815896064 {
        return Err("only reviewed regular raw image accepted".into());
    }
    if fs::symlink_metadata(output).is_ok() { return Err("new report directory required".into()); }
    let name = input.to_str().ok_or("UTF-8 input path required")?;
    if sha(name)? != INPUT_SHA { return Err("raw image SHA mismatch".into()); }
    let mut source = File::open(input).map_err(|e| e.to_string())?;
    if read_at(&mut source, 1080, 2)? != [0x53, 0xef] { return Err("ext4 required".into()); }
    let flags = read_at(&mut source, 1124, 4)?;
    let flags = u32::from_le_bytes(flags.try_into().map_err(|_| "invalid feature word")?);
    if flags & 0x4000 == 0 { return Err("reviewed shared_blocks layout expected".into()); }
    // -n opens the FS read-only and simulates allocation. No -y/-p, mount,
    // resize, feature-bit override or image mutation is available in this mode.
    let mut child = Command::new("timeout").args(probe_args(name))
        .env("LC_ALL", "C").stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("stdout pipe missing")?;
    let stderr = child.stderr.take().ok_or("stderr pipe missing")?;
    // Drain BOTH streams concurrently with bounded memory; e2fsck may emit
    // megabytes of repeated allocation prompts even with read-only -n.
    let out = std::thread::spawn(move || drain_excerpt(stdout));
    let err = std::thread::spawn(move || drain_excerpt(stderr));
    let status = child.wait().map_err(|e| e.to_string())?;
    let (stdout, stdout_bytes, stdout_truncated) = out.join().map_err(|_| "stdout reader panicked")??;
    let (stderr, stderr_bytes, stderr_truncated) = err.join().map_err(|_| "stderr reader panicked")??;
    if sha(name)? != INPUT_SHA { return Err("input changed during read-only diagnostic".into()); }
    let code = status.code().ok_or("e2fsck supervisor terminated by signal")?;
    let completed = matches!(code, 0 | 1 | 2 | 4);
    fs::create_dir(output).map_err(|e| e.to_string())?;
    write_probe_file(&output.join("e2fsck.stdout.txt"), &stdout)?;
    write_probe_file(&output.join("e2fsck.stderr.txt"), &stderr)?;
    let conclusion = if code == 0 { "dry-run-exit-zero-not-actual-unshare" } else { "nonzero-inconclusive-or-infeasible-see-diagnostics" };
    let report = format!("scope=read-only-unshare-feasibility\ninput_sha256={INPUT_SHA}\ninput_unchanged=true\nsupervisor_exit={code}\ndiagnostic_completed={completed}\nstdout_bytes={stdout_bytes}\nstdout_excerpt={stdout_truncated}\nstderr_bytes={stderr_bytes}\nstderr_excerpt={stderr_truncated}\nassessment={conclusion}\nimage_modified=false\nnormalized_image_created=false\nboot_tested=false\nrelease_approved=false\n");
    write_probe_file(&output.join("result.txt"), report.as_bytes())
}

/// Disposable layout feasibility only. Never accepts an arbitrary image or
/// feeds a normalized image into the pinned-original data editor.
pub fn normalize_experiment(input: &Path, output: &Path) -> Result<(), String> {
    // Reuse the full source/path/SHA guard and record the original dry run.
    unshare_feasibility(input, output)?;
    let runtime = output.join("runtime-app-process32.elf");
    let runtime_path = runtime.to_str().ok_or("UTF-8 runtime dump path")?;
    let input_path = input.to_str().ok_or("UTF-8 input path")?;
    // Both paths are operator-controlled, not image directory entries. debugfs
    // command parser does not accept shell quoting semantics safely.
    for path in [runtime_path,input_path] {
        if !path.bytes().all(|c|c.is_ascii_alphanumeric() || b"/._-".contains(&c)) {
            return Err("safe plain host paths required for runtime dump".into());
        }
    }
    command("debugfs", &["-R", &format!("dump /system/bin/app_process32 {runtime_path}"),input_path])?;
    let architecture = crate::boot_target::inspect(&runtime);
    if runtime.exists() {fs::remove_file(&runtime).map_err(|e|e.to_string())?;}
    write_probe_file(&output.join("boot-target.txt"),architecture?.as_bytes())?;
    let avb_source = crate::avb::inspect(input)?;
    write_probe_file(&output.join("avb-original.txt"), avb_source.as_bytes())?;
    let name = input.to_str().ok_or("UTF-8 input path required")?;
    let target = output.join("UNBOOTED-NOT-FOR-FLASH.img");
    let target_str = target.to_str().ok_or("UTF-8 output path required")?;
    let result = (|| {
        let mut copy = OpenOptions::new().write(true).create_new(true).open(&target).map_err(|e| e.to_string())?;
        let mut source = File::open(input).map_err(|e| e.to_string())?;
        let copied = std::io::copy(&mut source, &mut copy).map_err(|e| e.to_string())?;
        if copied != 1815896064 { return Err("copy length mismatch".into()); }
        copy.sync_all().map_err(|e| e.to_string())?;
        if sha(target_str)? != INPUT_SHA { return Err("copy SHA mismatch".into()); }
        // Lab file size only; NEVER a claim about a device partition budget.
        copy.set_len(4 * 1024 * 1024 * 1024).map_err(|e| e.to_string())?;
        copy.sync_all().map_err(|e| e.to_string())?;
        drop(copy);
        normalization_stage(output, "resize", "resize2fs", &[target_str])?;
        normalization_stage(output, "unshare", "e2fsck", &["-f", "-y", "-E", "unshare_blocks", target_str])?;
        normalization_stage(output, "pre-shrink-fsck", "e2fsck", &["-f", "-n", target_str])?;
        // -M minimizes this disposable regular host file, NEVER a partition.
        // No -f override: resize2fs must accept the filesystem itself.
        normalization_stage(output, "shrink", "resize2fs", &["-M", target_str])?;
        normalization_stage(output, "final-fsck", "e2fsck", &["-f", "-n", target_str])?;
        let mut normalized = File::open(&target).map_err(|e| e.to_string())?;
        let flags = read_at(&mut normalized, 1124, 4)?;
        if u32::from_le_bytes(flags.try_into().map_err(|_| "invalid feature word")?) & 0x4000 != 0 {
            return Err("shared_blocks still present".into());
        }
        let superblock = read_at(&mut normalized, 1024, 1024)?;
        let compact_bytes = compact_geometry(&superblock, normalized.metadata().map_err(|e| e.to_string())?.len())?;
        let delta = compact_bytes as i64 - 1815896064i64;
        let size_report = format!("scope=host-filesystem-size-not-device-partition-fit\noriginal_file_bytes=1815896064\nlab_growth_file_bytes=4294967296\ncompacted_file_bytes={compact_bytes}\ncompacted_minus_original_bytes={delta}\nresize2fs_minimize_completed=true\nmathematical_minimum_proven=false\nphone_partition_size_known=false\npartition_fit_verified=false\n");
        write_probe_file(&output.join("size-experiment.txt"), size_report.as_bytes())?;
        for (index, (path, original, _)) in FILES.iter().enumerate() {
            let data = command("debugfs", &["-R", &format!("cat {path}"), target_str])?;
            if data.as_bytes() != *original { return Err("reviewed file changed during normalization".into()); }
            for (label, image) in [("before", name), ("after", target_str)] {
                let stat = command("debugfs", &["-R", &format!("stat {path}"), image])?;
                let attrs = command("debugfs", &["-R", &format!("ea_list {path}"), image])?;
                write_probe_file(&output.join(format!("file-{index}-{label}-stat.txt")), stat.as_bytes())?;
                write_probe_file(&output.join(format!("file-{index}-{label}-xattrs.txt")), attrs.as_bytes())?;
            }
        }
        let audit = crate::content::compare(input, &target, output)?;
        write_probe_file(&output.join("content-comparison.txt"), audit.as_bytes())?;
        let avb_compact = crate::avb::inspect(&target)?;
        write_probe_file(&output.join("avb-compact.txt"), avb_compact.as_bytes())?;
        let hash = sha(target_str)?;
        let patched_dir = output.join("patched");
        let patch_result = data_only_copy(&target, &patched_dir, &hash);
        // Always remove any partial/complete unbooted patch copy as well.
        let patched_image = patched_dir.join("UNBOOTED-NOT-FOR-FLASH.img");
        let avb_patched = if patch_result.is_ok() {
            crate::avb::inspect(&patched_image)
        } else { Ok("patch_failed=true\n".to_owned()) };
        let lab_tree = if patch_result.is_ok() {
            crate::verity::append_lab_tree(&patched_image)
        } else { Err("patch did not complete".to_owned()) };
        let independent_tree = (|| {
            let report = lab_tree.as_ref().map_err(|e| e.clone())?;
            let report_path = output.join("generated-tree.txt");
            write_probe_file(&report_path, report.as_bytes())?;
            command("python3", &["scripts/check-lab-verity.py",
                patched_image.to_str().ok_or("UTF-8 patched image path required")?,
                report_path.to_str().ok_or("UTF-8 report path required")?])
        })();
        let upstream_tool = if independent_tree.is_ok() {
            upstream_lab_check(&patched_image, lab_tree.as_ref().map(String::as_str).unwrap_or(""))
        } else { Err("independent tree check did not complete".to_owned()) };
        if fs::symlink_metadata(&patched_image).is_ok() {
            fs::remove_file(&patched_image).map_err(|e| e.to_string())?;
        }
        patch_result?;
        write_probe_file(&output.join("avb-patched.txt"), avb_patched?.as_bytes())?;
        lab_tree?;
        write_probe_file(&output.join("independent-tree.txt"), independent_tree?.as_bytes())?;
        write_probe_file(&output.join("upstream-tool.txt"), upstream_tool?.as_bytes())?;
        let patch_report = fs::read(patched_dir.join("result.txt")).map_err(|e| e.to_string())?;
        write_probe_file(&output.join("patch-experiment.txt"), &patch_report)?;
        Ok(hash)
    })();
    if sha(name)? != INPUT_SHA { return Err("ORIGINAL INPUT CHANGED: discard experiment".into()); }
    let (status, details) = match &result {
        Ok(hash) => ("completed-layout-only", format!("normalized_sha256={hash}")),
        Err(error) => ("failed-discard-copy", format!("error={error}")),
    };
    let patch_completed = result.is_ok();
    let report = format!("scope=disposable-normalization-feasibility\nstatus={status}\n{details}\nsource_unchanged=true\nall_files_metadata_verified=false\npatch_experiment_completed={patch_completed}\nboot_tested=false\npartition_fit_verified=false\nrelease_approved=false\n");
    write_probe_file(&output.join("normalization.txt"), report.as_bytes())?;
    // No large invalid or unbooted output survives the host diagnostic.
    fs::remove_file(&target).map_err(|e| e.to_string())?;
    result.map(|_| ())
}

// Temporary unsigned full LAB layout. Original / compact baseline untouched.
fn upstream_lab_check(image:&Path, report:&str)->Result<String,String> {
    let tool="reports/ready-base/upstream-avbtool.py";
    if sha(tool)?!="2f8dfbf118e37566d8e3cf54fa252614955b7acc12c233a6b232068a3fae8f9f" {
        return Err("upstream avbtool checksum mismatch".into());
    }
    let field=|key:&str|->Result<&str,String> {
        report.lines().find_map(|line|line.strip_prefix(key)).ok_or_else(||format!("missing lab report {key}"))
    };
    let encoded=field("unsigned_lab_vbmeta_hex=")?;
    if encoded.len()!=1024 {return Err("lab metadata must be exactly 512 bytes".into());}
    let bytes:Vec<u8>=(0..encoded.len()).step_by(2).map(|i|u8::from_str_radix(&encoded[i..i+2],16).map_err(|e|e.to_string())).collect::<Result<_,_>>()?;
    let payload=field("payload_bytes=")?.parse::<u64>().map_err(|e|e.to_string())?;
    let expected=field("file_bytes=")?.parse::<u64>().map_err(|e|e.to_string())?;
    let mut file=OpenOptions::new().read(true).append(true).open(image).map_err(|e|e.to_string())?;
    if file.metadata().map_err(|e|e.to_string())?.len()!=expected {return Err("lab pre-footer length mismatch".into());}
    let footer=crate::lab_vbmeta::footer(payload,expected,512)?;
    let mut metadata_block=[0u8;4096];metadata_block[..512].copy_from_slice(&bytes);
    let mut footer_block=[0u8;4096];footer_block[4032..].copy_from_slice(&footer);
    file.write_all(&metadata_block).map_err(|e|e.to_string())?;
    file.write_all(&footer_block).map_err(|e|e.to_string())?;
    file.sync_all().map_err(|e|e.to_string())?;drop(file);
    // Upstream resolves a descriptor named system using sibling system.img.
    // New hardlink only to our disposable owned image, never image filenames.
    let alias=image.parent().ok_or("missing lab parent")?.join("system.img");
    fs::hard_link(image,&alias).map_err(|e|e.to_string())?;
    let result=(|| {
        let name=alias.to_str().ok_or("UTF-8 lab alias required")?;
        let info=command("python3",&[tool,"info_image","--image",name])?;
        let verify=command("python3",&[tool,"verify_image","--image",name])?;
        let baseline=sha(name)?;
        let mut negative=String::new();
        for (label,offset,marker) in [("payload",4096u64,"does not match descriptor"),
            ("stored-tree",payload,"contains invalid data"),
            ("descriptor-root",expected+256+218,"does not match descriptor"),
            ("footer-magic",expected+8192-64,"given image does not look like a vbmeta image")] {
            negative.push_str(&upstream_corruption_case(image,tool,name,label,offset,marker)?);
        }
        if sha(name)?!=baseline {return Err("container SHA differs after restoring negative mutations".into());}
        let restored=command("python3",&[tool,"verify_image","--image",name])?;
        let signed = signed_lab_check(image,tool,name)?;
        write_probe_file(&image.parent().and_then(Path::parent).ok_or("lab report parent")?.join("signed-lab.txt"), signed.as_bytes())?;
        negative.push_str("restored_container_sha256_equal=true\nrestored_verify_image_exit=0\n");
        let mut file=File::open(image).map_err(|e|e.to_string())?;
        file.seek(SeekFrom::End(-64)).map_err(|e|e.to_string())?;
        let mut tail=[0;64];file.read_exact(&mut tail).map_err(|e|e.to_string())?;
        if tail!=footer || file.metadata().map_err(|e|e.to_string())?.len()!=expected+8192 {
            return Err("lab footer/size readback mismatch".into());
        }
        Ok(format!("scope=unsigned-lab-container-upstream-cross-check-not-trust\navbtool_commit=5b9967317241775cdf985c9236741ac4243de420\navbtool_sha256=2f8dfbf118e37566d8e3cf54fa252614955b7acc12c233a6b232068a3fae8f9f\nlab_container_bytes={}\ninfo_image_exit=0\nverify_image_exit=0\nalgorithm=NONE\nimage_signed=false\nfec_created=false\ndevice_trust_verified=false\nboot_approved=false\nrelease_approved=false\nNEGATIVE CASES\n{negative}UPSTREAM INFO\n{info}UPSTREAM VERIFY\n{verify}UPSTREAM RESTORED VERIFY\n{restored}",expected+8192))
    })();
    fs::remove_file(alias).map_err(|e|e.to_string())?;result
}

// Ephemeral signing experiment for metadata ONLY. Not a release key/package.
fn signed_lab_check(image:&Path,tool:&str,system_alias:&str)->Result<String,String> {
    use std::os::unix::fs::DirBuilderExt;
    let parent=image.parent().ok_or("lab image parent missing")?;
    let keys=parent.join("ephemeral-lab-keys");
    fs::DirBuilder::new().mode(0o700).create(&keys).map_err(|e|e.to_string())?;
    let signed=parent.join("signed-lab.img");
    let result=(|| {
        let key=keys.join("correct.pem");let wrong=keys.join("wrong.pem");
        let key_str=key.to_str().ok_or("UTF-8 key path")?;
        let wrong_str=wrong.to_str().ok_or("UTF-8 wrong key path")?;
        for path in [key_str,wrong_str] {
            command("openssl",&["genpkey","-algorithm","RSA","-pkeyopt","rsa_keygen_bits:2048","-out",path])?;
        }
        let signed_str=signed.to_str().ok_or("UTF-8 signed fixture path")?;
        command("python3",&[tool,"make_vbmeta_image","--include_descriptors_from_image",system_alias,
            "--algorithm","SHA256_RSA2048","--key",key_str,"--output",signed_str,
            "--internal_release_string","DoxaizOS EPHEMERAL SIGNED LAB NOT FOR FLASH"])?;
        let metadata=fs::read(&signed).map_err(|e|e.to_string())?;
        if metadata.len()>16384 {return Err("signed lab vbmeta exceeds size bound".into());}
        let rust_auth=crate::authentication::verify(&metadata)?;
        let info=command("python3",&[tool,"info_image","--image",signed_str])?;
        let correct=command("python3",&[tool,"verify_image","--image",signed_str,"--key",key_str])?;
        let container = signed_container_check(image,tool,system_alias,key_str,&metadata)?;
        write_probe_file(&parent.parent().ok_or("missing container report directory")?.join("signed-container.txt"),container.as_bytes())?;
        let baseline=sha(signed_str)?;
        let output=Command::new("timeout").args(["120s","python3",tool,"verify_image","--image",signed_str,"--key",wrong_str])
            .env("LC_ALL","C").output().map_err(|e|e.to_string())?;
        if output.stdout.len()>65536 || output.stderr.len()>65536 {return Err("wrong-key diagnostics exceed bound".into());}
        let diagnostic=format!("{}{}",String::from_utf8_lossy(&output.stdout),String::from_utf8_lossy(&output.stderr));
        if !expected_corruption_refusal(output.status.code(),&diagnostic,"embedded public key does not match given key") {
            return Err(format!("wrong expected key was not semantically rejected: {:?}",output.status.code()));
        }
        let corrupt=upstream_corruption_case(&signed,tool,signed_str,"signed-vbmeta-signature",288,"signature check failed")?;
        if sha(signed_str)?!=baseline {return Err("signed metadata SHA not restored after signature mutation".into());}
        command("python3",&[tool,"verify_image","--image",signed_str,"--key",key_str])?;
        Ok(format!("scope=ephemeral-key-signed-lab-metadata-not-device-trust\nmetadata_bytes={}\nmetadata_sha256={baseline}\nalgorithm=SHA256_RSA2048\ncorrect_expected_key_verify_exit=0\nwrong_expected_key_verify_exit=1\nsignature_corruption_rejected=true\nrestored_metadata_sha_equal=true\nrestored_expected_key_verify_exit=0\nkey_generated_only_for_lab=true\nupstream_test_key_used=false\nrelease_key_created=false\nkeys_retained=false\nsigned_metadata_retained=false\ndevice_key_trust_verified=false\nboot_approved=false\nrelease_approved=false\nRUST AUTHENTICATION\n{rust_auth}UPSTREAM INFO\n{info}UPSTREAM EXPECTED KEY VERIFY\n{correct}WRONG KEY DIAGNOSTIC\n{diagnostic}SIGNATURE MUTATION\n{corrupt}",metadata.len()))
    })();
    let removed_signed=if signed.exists() {fs::remove_file(&signed).map_err(|e|e.to_string())} else {Ok(())};
    // Delete private lab keys even if any verification failed. Never artifacts.
    let removed_keys=fs::remove_dir_all(&keys).map_err(|e|e.to_string());
    removed_signed?;removed_keys?;result
}

// Temporarily replace only reserved lab metadata/footer storage, then restore
// exact bytes and require whole-file SHA equality even if verification fails.
fn signed_container_check(image:&Path,tool:&str,name:&str,key:&str,metadata:&[u8])->Result<String,String> {
    if metadata.len()!=1408 {return Err("only 1408-byte signed lab profile supported".into());}
    let before=sha(name)?;
    let mut file=OpenOptions::new().read(true).write(true).open(image).map_err(|e|e.to_string())?;
    let len=file.metadata().map_err(|e|e.to_string())?.len();
    let offset=len.checked_sub(8192).ok_or("short lab container")?;
    let backup=read_at(&mut file,offset,8192)?;
    if &backup[8128..8132]!=b"AVBf" {return Err("lab footer missing before signed experiment".into());}
    let payload=u64::from_be_bytes(backup[8140..8148].try_into().map_err(|_|"footer original size")?);
    let mut replacement=[0u8;8192];replacement[..metadata.len()].copy_from_slice(metadata);
    replacement[8128..].copy_from_slice(&crate::lab_vbmeta::footer(payload,offset,metadata.len() as u64)?);
    let result=(|| {
        file.seek(SeekFrom::Start(offset)).map_err(|e|e.to_string())?;
        file.write_all(&replacement).map_err(|e|e.to_string())?;file.sync_all().map_err(|e|e.to_string())?;
        let info=command("python3",&[tool,"info_image","--image",name])?;
        let verify=command("python3",&[tool,"verify_image","--image",name,"--key",key])?;
        let auth=crate::avb::inspect(image)?;
        write_probe_file(&image.parent().and_then(Path::parent).ok_or("signed report parent missing")?.join("signed-container-rust-inspection.txt"),auth.as_bytes())?;
        let auth_summary=auth.lines().filter(|line| ["vbmeta_authentication_digest_matches=", "vbmeta_rsa2048_signature_valid_with_embedded_key=", "embedded_spki_sha256=", "matches_known_upstream_avb_test_public_key=", "stored_tree_matches_recomputed=", "root_digest_matches_recomputed="].iter().any(|key|line.starts_with(key))).collect::<Vec<_>>().join("\n");
        let signed_sha=sha(name)?;
        let refusal=crate::release_gate::refuse_lab_release(image)?;
        if !refusal.contains(&format!("artifact_sha256={signed_sha}\n")) {
            return Err("release-refusal artifact identity differs from verified signed image".into());
        }
        write_probe_file(&image.parent().and_then(Path::parent).ok_or("release refusal report parent")?.join("release-refusal.txt"),refusal.as_bytes())?;
        let corrupt=upstream_corruption_case(image,tool,name,"container-signature",offset+288,"signature check failed")?;
        if sha(name)?!=signed_sha {return Err("signed container not restored after signature mutation".into());}
        command("python3",&[tool,"verify_image","--image",name,"--key",key])?;
        Ok(format!("scope=complete-ephemeral-signed-lab-container-not-device-trust\ncontainer_bytes={len}\nvbmeta_offset={offset}\nvbmeta_bytes={}\ncontainer_sha256={signed_sha}\nalgorithm=SHA256_RSA2048\nexpected_lab_key_verify_exit=0\nrust_auth_and_tree_check_passed=true\nsignature_mutation_rejected=true\nsigned_sha_restored_after_mutation=true\nrestored_signed_verify_exit=0\nrelease_key_created=false\ndevice_trust_verified=false\nboot_approved=false\nrelease_approved=false\nUPSTREAM INFO\n{info}UPSTREAM EXPECTED KEY VERIFY\n{verify}CONTAINER SIGNATURE NEGATIVE\n{corrupt}RUST INSPECTION SUMMARY\n{auth_summary}\n",metadata.len()))
    })();
    // Always restore the prior unsigned LAB layout; caller later unlinks it.
    file.seek(SeekFrom::Start(offset)).map_err(|e|e.to_string())?;
    file.write_all(&backup).map_err(|e|e.to_string())?;file.sync_all().map_err(|e|e.to_string())?;
    if sha(name)?!=before {return Err("whole container SHA not restored after signed-layout experiment".into());}
    result.map(|report|format!("original_unsigned_container_sha_restored=true\n{report}"))
}

fn expected_corruption_refusal(code:Option<i32>,text:&str,marker:&str)->bool {
    // timeout=124, signal=None, missing Python/executable and crashes must NOT
    // be mistaken for a semantic rejection by avbtool.
    code==Some(1) && text.to_ascii_lowercase().contains(marker)
}

fn upstream_corruption_case(image:&Path,tool:&str,name:&str,label:&str,offset:u64,marker:&str)->Result<String,String> {
    let mut file=OpenOptions::new().read(true).write(true).open(image).map_err(|e|e.to_string())?;
    if offset>=file.metadata().map_err(|e|e.to_string())?.len() {return Err("negative mutation outside lab file".into());}
    let original=read_at(&mut file,offset,1)?[0];
    file.seek(SeekFrom::Start(offset)).map_err(|e|e.to_string())?;
    file.write_all(&[original^1]).map_err(|e|e.to_string())?;
    file.sync_all().map_err(|e|e.to_string())?;
    let diagnostic=Command::new("timeout").args(["120s","python3",tool,"verify_image","--image",name])
        .env("LC_ALL","C").output();
    // Restore even when the checker could not start or returned an error.
    file.seek(SeekFrom::Start(offset)).map_err(|e|e.to_string())?;
    file.write_all(&[original]).map_err(|e|e.to_string())?;
    file.sync_all().map_err(|e|e.to_string())?;
    if read_at(&mut file,offset,1)?[0]!=original {return Err("negative case byte restoration failed".into());}
    let output=diagnostic.map_err(|e|e.to_string())?;
    if output.stdout.len()>65536 || output.stderr.len()>65536 {return Err("negative diagnostic exceeds bound".into());}
    let text=format!("{}{}",String::from_utf8_lossy(&output.stdout),String::from_utf8_lossy(&output.stderr));
    if !expected_corruption_refusal(output.status.code(),&text,marker) {
        return Err(format!("{label} corruption not semantically rejected: {:?}",output.status.code()));
    }
    let excerpt:String=text.chars().take(2000).collect();
    Ok(format!("case={label}\nmutated_offset={offset}\navbtool_exit=1\nsemantic_refusal_marker={marker}\nbyte_restored=true\nDIAGNOSTIC BEGIN\n{excerpt}DIAGNOSTIC END\n"))
}

// Scope: one 4096-byte-block ext4 filesystem exactly filling a host file.
fn compact_geometry(sb: &[u8], file_len: u64) -> Result<u64, String> {
    if sb.len() != 1024 || sb[56..58] != [0x53, 0xef]
        || u32::from_le_bytes(sb[24..28].try_into().unwrap()) != 2 {
        return Err("unsupported compact filesystem geometry".into());
    }
    let low = u32::from_le_bytes(sb[4..8].try_into().unwrap()) as u64;
    let incompat = u32::from_le_bytes(sb[96..100].try_into().unwrap());
    let high = if incompat & 0x80 != 0 { u32::from_le_bytes(sb[336..340].try_into().unwrap()) as u64 } else { 0 };
    let blocks = low | (high << 32);
    let bytes = blocks.checked_mul(4096).ok_or("filesystem size overflow")?;
    if bytes == 0 || bytes != file_len || bytes >= 4 * 1024 * 1024 * 1024 {
        return Err("compact image must exactly match filesystem and be smaller than lab file".into());
    }
    Ok(bytes)
}

pub(crate) fn normalization_stage(output: &Path, stage: &str, program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = Command::new("timeout").arg("180s").arg(program).args(args)
        .env("LC_ALL", "C").stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("stdout pipe missing")?;
    let stderr = child.stderr.take().ok_or("stderr pipe missing")?;
    let out = std::thread::spawn(move || drain_excerpt(stdout));
    let err = std::thread::spawn(move || drain_excerpt(stderr));
    let status = child.wait().map_err(|e| e.to_string())?;
    for (suffix, reader) in [("stdout", out), ("stderr", err)] {
        let (excerpt, bytes, truncated) = reader.join().map_err(|_| "reader panicked")??;
        write_probe_file(&output.join(format!("{stage}.{suffix}.txt")), &excerpt)?;
        write_probe_file(&output.join(format!("{stage}.{suffix}.counts.txt")),
            format!("bytes={bytes}\nexcerpt={truncated}\n").as_bytes())?;
    }
    write_probe_file(&output.join(format!("{stage}.exit.txt")), format!("{:?}\n", status.code()).as_bytes())?;
    let accepted = if stage == "unshare" { matches!(status.code(), Some(0 | 1)) } else { status.success() };
    if !accepted { return Err(format!("{stage} failed: {:?}; inspect bounded stage diagnostics", status.code())); }
    Ok(())
}

fn drain_excerpt(mut source: impl Read) -> Result<(Vec<u8>, u64, bool), String> {
    const HALF: usize = 16384;
    let mut head = Vec::with_capacity(HALF);
    let mut tail = Vec::with_capacity(HALF);
    let mut buffer = [0u8; 8192];
    let mut total = 0u64;
    loop {
        let count = source.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 { break; }
        total = total.saturating_add(count as u64);
        let prefix = (HALF - head.len()).min(count);
        head.extend_from_slice(&buffer[..prefix]);
        let remainder = &buffer[prefix..count];
        if tail.len() + remainder.len() > HALF {
            let excess = tail.len() + remainder.len() - HALF;
            tail.drain(..excess);
        }
        tail.extend_from_slice(remainder);
    }
    let truncated = total > (2 * HALF) as u64;
    if truncated { head.extend_from_slice(b"\n[TRUNCATED MIDDLE: bounded diagnostic excerpt]\n"); }
    head.extend_from_slice(&tail);
    Ok((head, total, truncated))
}

fn probe_args(name: &str) -> [&str; 6] {
    ["120s", "e2fsck", "-n", "-E", "unshare_blocks", name]
}

fn write_probe_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new().create_new(true).write(true).open(path).map_err(|e| e.to_string())?;
    file.write_all(bytes).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_checks_do_not_accept_timeouts_crashes_or_unrelated_failures() {
        assert!(expected_corruption_refusal(Some(1),"hashtree contains invalid data","hashtree"));
        for code in [None,Some(0),Some(2),Some(124),Some(127),Some(137)] {
            assert!(!expected_corruption_refusal(code,"hashtree failure","hashtree"));
        }
        assert!(!expected_corruption_refusal(Some(1),"unrelated failure","hashtree"));
        assert!(expected_corruption_refusal(Some(1),"Given image does not look like a vbmeta image","vbmeta"));
        assert!(expected_corruption_refusal(Some(1),"Embedded public key does not match given key.","embedded public key does not match given key"));
        assert!(expected_corruption_refusal(Some(1),"Signature check failed for SHA256_RSA2048", "signature check failed"));
        assert!(!expected_corruption_refusal(Some(124),"Signature check failed", "signature check failed"));
    }

    #[test]
    fn compact_size_rejects_trailers_truncation_zero_and_wrong_geometry() {
        let mut sb = vec![0u8; 1024];
        sb[56..58].copy_from_slice(&0xef53u16.to_le_bytes());
        sb[24..28].copy_from_slice(&2u32.to_le_bytes());
        sb[4..8].copy_from_slice(&100u32.to_le_bytes());
        assert_eq!(compact_geometry(&sb, 409600).unwrap(), 409600);
        for len in [0, 409599, 409601, 4294967296] { assert!(compact_geometry(&sb, len).is_err()); }
        assert!(compact_geometry(&sb[..100], 409600).is_err());
        sb[96..100].copy_from_slice(&0x80u32.to_le_bytes());
        sb[336..340].copy_from_slice(&1u32.to_le_bytes());
        assert!(compact_geometry(&sb, 409600).is_err());
    }

    #[test]
    fn diagnostic_capture_keeps_bounded_head_and_tail() {
        let mut bytes = vec![b'x'; 100000];
        bytes[..5].copy_from_slice(b"start");
        bytes[99997..].copy_from_slice(b"end");
        let (excerpt, count, truncated) = drain_excerpt(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(count, 100000);
        assert!(truncated);
        assert!(excerpt.len() < 33000);
        assert!(excerpt.starts_with(b"start"));
        assert!(excerpt.ends_with(b"end"));
        for bytes in [Vec::new(), b"short log".to_vec(), vec![b'y'; 32768]] {
            let (excerpt, count, truncated) = drain_excerpt(std::io::Cursor::new(&bytes)).unwrap();
            assert!(!truncated);
            assert_eq!(count, bytes.len() as u64);
            assert_eq!(excerpt, bytes);
        }
    }

    #[test]
    fn feasibility_command_is_read_only_and_has_no_repair_flags() {
        let args = probe_args("/owned/regular-file.img");
        assert_eq!(args, ["120s", "e2fsck", "-n", "-E", "unshare_blocks", "/owned/regular-file.img"]);
        assert!(!args.contains(&"-y"));
        assert!(!args.contains(&"-p"));
    }

    #[test]
    fn mapping_is_narrow_and_fail_closed() {
        let stat = "Inode: 42 Type: regular Mode: 0644 Flags: 0x80000\nSize: 123\nLinks: 1\nEXTENTS:\n(0):99\n";
        assert_eq!(location(stat, 123).unwrap(), 99 * 4096);
        for bad in [stat.replace("0x80000", "0x180000"), stat.replace("Links: 1", "Links: 2"),
                    stat.replace("regular", "symlink"), stat.replace("(0):99", "(0-1):99-100"),
                    stat.replace("(0):99", "(0):0"), stat.replace("Size: 123", "Size: 124")] {
            assert!(location(&bad, 123).is_err());
        }
    }
}
