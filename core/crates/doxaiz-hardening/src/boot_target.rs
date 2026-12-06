//! Narrow ELF-vs-current-lab architecture rejection, NOT device compatibility.
use std::{fs::File, io::Read, path::Path};
#[derive(Debug,PartialEq)]
struct Runtime { bits:u8, machine:u16 }
fn parse(header:&[u8])->Result<Runtime,String> {
    if header.len()<52 || &header[..4]!=b"\x7fELF" || header[5]!=1 || header[6]!=1 {
        return Err("unsupported/truncated little-endian ELF runtime header".into());
    }
    let bits=match header[4] {1=>32,2=>64,_=>return Err("invalid ELF class".into())};
    if bits==64 && header.len()<64 {return Err("short ELF64 header".into());}
    let machine=u16::from_le_bytes([header[18],header[19]]);
    if !matches!((bits,machine),(32,40)|(64,183)|(64,62)) {return Err("unsupported runtime ELF class/machine pair".into());}
    Ok(Runtime{bits,machine})
}
pub(crate) fn inspect(path:&Path)->Result<String,String> {
    let meta=std::fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !meta.is_file() || meta.len()<52 || meta.len()>16*1024*1024 {return Err("bounded regular runtime ELF required".into());}
    let mut file=File::open(path).map_err(|e|e.to_string())?;
    let mut bytes=[0u8;64];let mut used=0;
    while used<bytes.len() {
        let n=file.read(&mut bytes[used..]).map_err(|e|e.to_string())?;
        if n==0 {break;} used+=n;
    }
    let runtime=parse(&bytes[..used])?;
    // This refers to the repository's actual current reference workflow target,
    // NOT a promise that any x86_64 image can boot with arbitrary CF vendor.
    let mismatch=runtime.machine!=62;
    Ok(format!("scope=runtime-vs-current-free-reference-target-only\nruntime_elf_bits={}\nruntime_elf_machine={}\ncurrent_reference_target=aosp_cf_x86_64_only_phone-userdebug\nreference_guest_machine=62\nreference_acceleration=KVM-on-x86_64\ndirect_boot_architecture_mismatch={mismatch}\narchitecture_match_would_not_prove_boot=true\nreference_kernel_vendor_compatible=false\nphone_abi_verified=false\narm_full_system_emulation_tested=false\nboot_attempted=false\nboot_approved=false\n",runtime.bits,runtime.machine))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn elf(class:u8,machine:u16)->Vec<u8> {
        let mut b=vec![0;64];b[..4].copy_from_slice(b"\x7fELF");b[4]=class;b[5]=1;b[6]=1;b[18..20].copy_from_slice(&machine.to_le_bytes());b
    }
    #[test]
    fn runtime_header_architectures_and_refusals() {
        assert_eq!(parse(&elf(1,40)).unwrap(),Runtime{bits:32,machine:40});
        assert_eq!(parse(&elf(2,183)).unwrap(),Runtime{bits:64,machine:183});
        assert_eq!(parse(&elf(2,62)).unwrap(),Runtime{bits:64,machine:62});
        assert!(parse(&elf(2,40)).is_err());assert!(parse(&elf(1,62)).is_err());
        assert!(parse(&elf(2,62)[..52]).is_err());assert!(parse(&elf(1,40)[..20]).is_err());
        let mut b=elf(1,40);b[5]=2;assert!(parse(&b).is_err());
        b=elf(1,40);b[0]=0;assert!(parse(&b).is_err());
    }
}
