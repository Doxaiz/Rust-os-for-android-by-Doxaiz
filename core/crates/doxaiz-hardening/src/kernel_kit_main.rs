//! Static Android boot/kernel compatibility observation, never executes guest code.
#![forbid(unsafe_code)]
use std::{fs,io::Read,process::{Command,Stdio,ExitCode}};
const MAX:usize=64*1024*1024;
fn word(b:&[u8],o:usize)->Result<usize,String>{Ok(u32::from_le_bytes(b.get(o..o+4).ok_or("short header")?.try_into().unwrap()) as usize)}
fn kernel(b:&[u8])->Result<&[u8],String>{
    if b.len()>MAX || b.get(..8)!=Some(b"ANDROID!"){return Err("not bounded Android boot image".into())}
    let version=word(b,40)?;
    if !(3..=4).contains(&version){return Err(format!("unsupported boot header {version}"))}
    let header=word(b,20)?;
    if header!=if version==3{1580}else{1584}{return Err("unexpected header size".into())}
    let size=word(b,8)?;
    if size<64{return Err("short kernel".into())}
    b.get(4096..4096usize.checked_add(size).ok_or("overflow")?).ok_or_else(||"truncated kernel".into())
}
fn ramdisk(b:&[u8])->Result<&[u8],String>{
    let k=kernel(b)?;
    let start=4096usize.checked_add(k.len()).and_then(|v|v.checked_add(4095)).ok_or("ramdisk offset overflow")? & !4095;
    let size=word(b,12)?;
    if size==0{return Err("empty ramdisk".into())}
    b.get(start..start.checked_add(size).ok_or("ramdisk size overflow")?).ok_or_else(||"truncated ramdisk".into())
}
fn config_gzip(k:&[u8])->Result<&[u8],String>{
    let starts:Vec<_>=k.windows(8).enumerate().filter_map(|(i,w)|(w==b"IKCFG_ST").then_some(i+8)).collect();
    if starts.len()!=1{return Err(format!("expected one embedded config marker, got {}",starts.len()))}
    let start=starts[0];let remaining=&k[start..];
    let end=remaining.windows(8).position(|w|w==b"IKCFG_ED").ok_or("missing config end")?;
    if end>1024*1024 || !remaining.starts_with(&[0x1f,0x8b]){return Err("invalid bounded config gzip".into())}
    Ok(&remaining[..end])
}
fn flag<'a>(text:&'a str,key:&str)->Result<&'a str,String>{
    let yes=format!("{key}=");let no=format!("# {key} is not set");let mut value=None;
    for line in text.lines(){let current=if line==no{Some("n")}else{line.strip_prefix(&yes)};
        if let Some(v)=current{if value.replace(v).is_some(){return Err(format!("duplicate config {key}"))}}}
    Ok(value.unwrap_or("unknown"))
}
fn run()->Result<(),String>{
    let path=std::env::args_os().nth(1).ok_or("boot image path required")?;
    let mut b=Vec::new();fs::File::open(path).map_err(|e|e.to_string())?.take((MAX+1) as u64).read_to_end(&mut b).map_err(|e|e.to_string())?;
    let k=kernel(&b)?;
    if k.get(56..60)!=Some(&[0x41,0x52,0x4d,0x64]){return Err("not uncompressed ARM64 Image magic".into())}
    // Optional explicit lab output, never execute extracted data on host.
    if let Some(destination)=std::env::args_os().nth(2) {
        use std::io::Write;
        let mut output=fs::OpenOptions::new().write(true).create_new(true).open(destination).map_err(|e|e.to_string())?;
        output.write_all(k).map_err(|e|e.to_string())?;
    }
    if let Some(destination)=std::env::args_os().nth(3) {
        use std::io::Write;
        let data=ramdisk(&b)?;
        let mut output=fs::OpenOptions::new().write(true).create_new(true).open(destination).map_err(|e|e.to_string())?;
        output.write_all(data).map_err(|e|e.to_string())?;
        println!("ramdisk_bytes={}",data.len());
    }
    let compressed=config_gzip(k)?;
    let temporary=std::env::temp_dir().join(format!("doxaiz-kernel-config-{}.gz",std::process::id()));
    use std::io::Write;
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e|e.to_string())?;
    f.write_all(compressed).map_err(|e|e.to_string())?;drop(f);
    let result=(||{
        let mut child=Command::new("timeout").args(["10s","gzip","-dc"]).arg(&temporary).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e|e.to_string())?;
        let mut decoded=Vec::new();let read=child.stdout.take().ok_or("missing stdout")?.take(1024*1024+1).read_to_end(&mut decoded);
        if read.is_err()||decoded.len()>1024*1024{let _=child.kill();let _=child.wait();return Err("config decompression exceeds limit or fails".into())}
        if !child.wait().map_err(|e|e.to_string())?.success(){return Err("config gzip failed".into())}
        let text=std::str::from_utf8(&decoded).map_err(|e|e.to_string())?;
        println!("scope=static-ready-kit-kernel-config-not-boot\nboot_header_version={}\nkernel_format=arm64-uncompressed-Image\nkernel_bytes={}\nconfig_decoded_bytes={}",word(&b,40)?,k.len(),decoded.len());
        for key in ["CONFIG_ARM64","CONFIG_COMPAT","CONFIG_ANDROID_BINDER_IPC","CONFIG_ANDROID_BINDERFS","CONFIG_ANDROID_BINDER_IPC_32BIT","CONFIG_VIRTIO","CONFIG_VIRTIO_BLK","CONFIG_VIRTIO_PCI","CONFIG_EXT4_FS","CONFIG_SECURITY_SELINUX"]{println!("{key}={}",flag(text,key)?)}
        println!("arm32_userspace_kernel_prerequisite={}\nselected_gsi_compatibility_verified=false\nandroid_boot_attempted=false\nboot_approved=false",if flag(text,"CONFIG_COMPAT")?=="y"{"present-not-sufficient"}else{"not-confirmed"});
        Ok(())
    })();
    fs::remove_file(temporary).map_err(|e|e.to_string())?;result
}
fn main()->ExitCode{match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("kernel kit probe refused: {e}");ExitCode::FAILURE}}}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn flags_are_exact_and_duplicates_refused(){assert_eq!(flag("CONFIG_COMPAT=y\n","CONFIG_COMPAT").unwrap(),"y");assert_eq!(flag("# CONFIG_COMPAT is not set","CONFIG_COMPAT").unwrap(),"n");assert_eq!(flag("CONFIG_COMPAT_OTHER=y","CONFIG_COMPAT").unwrap(),"unknown");assert!(flag("CONFIG_COMPAT=y\n# CONFIG_COMPAT is not set","CONFIG_COMPAT").is_err());}
 #[test]fn header_is_bounded(){assert!(kernel(&[]).is_err());let mut b=vec![0;4160];b[..8].copy_from_slice(b"ANDROID!");b[8..12].copy_from_slice(&64u32.to_le_bytes());b[20..24].copy_from_slice(&1584u32.to_le_bytes());b[40..44].copy_from_slice(&4u32.to_le_bytes());assert_eq!(kernel(&b).unwrap().len(),64);b.pop();assert!(kernel(&b).is_err());}
 #[test]fn ramdisk_alignment_and_bounds(){
  let mut b=vec![0;8196];b[..8].copy_from_slice(b"ANDROID!");b[8..12].copy_from_slice(&65u32.to_le_bytes());b[12..16].copy_from_slice(&4u32.to_le_bytes());b[20..24].copy_from_slice(&1584u32.to_le_bytes());b[40..44].copy_from_slice(&4u32.to_le_bytes());b[8192..].copy_from_slice(b"test");
  assert_eq!(ramdisk(&b).unwrap(),b"test");b.pop();assert!(ramdisk(&b).is_err());b[12..16].fill(0);assert!(ramdisk(&b).is_err());
 }
 #[test]fn gzip_markers_are_required_and_unique(){assert!(config_gzip(b"none").is_err());assert_eq!(config_gzip(b"IKCFG_ST\x1f\x8bxxIKCFG_ED").unwrap(),b"\x1f\x8bxx");assert!(config_gzip(b"IKCFG_ST\x1f\x8bIKCFG_STIKCFG_ED").is_err());}
}
