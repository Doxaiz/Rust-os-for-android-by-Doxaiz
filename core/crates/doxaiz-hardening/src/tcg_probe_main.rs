//! ARM32 bare-metal instruction smoke ONLY, not Linux/Android/firmware boot.
//! All guest bytes below are authored here; no downloaded executable is run.
#![forbid(unsafe_code)]
use std::{fs,io::Write,process::{Command,ExitCode}};
fn guest(exit:u32)->Vec<u8> {
    // QEMU virt AArch32 raw kernel load address: 0x40010000.
    // SYS_EXIT_EXTENDED(0x20), param block reason ADP_Stopped_ApplicationExit,
    // requested host exit status. Literal and param addresses are fixed here.
    [0xe3a00020u32,0xe59f1004,0xef123456,0xeafffffe,0x40010018,0,
        0x20026,exit].iter().flat_map(|v|v.to_le_bytes()).collect()
}
fn run()->Result<(),String> {
    let root=std::env::temp_dir().join(format!("doxaiz-tcg-{}",std::process::id()));
    fs::create_dir(&root).map_err(|e|e.to_string())?;
    let result=(|| {
        let version=Command::new("qemu-system-arm").arg("--version").output().map_err(|e|e.to_string())?;
        if !version.status.success() || version.stdout.len()>4096 {return Err("QEMU version probe failed".into());}
        println!("scope=authored-arm32-bare-metal-tcg-smoke-not-android\nhost_arch={}\nqemu_version={}\nacceleration=tcg\nboard=virt\ncpu=cortex-a15\nguest_memory_mib=128",std::env::consts::ARCH,String::from_utf8_lossy(&version.stdout).lines().next().unwrap_or("unknown"));
        for expected in [0u32,37] {
            let binary=root.join(format!("exit-{expected}.bin"));
            let mut file=fs::OpenOptions::new().create_new(true).write(true).open(&binary).map_err(|e|e.to_string())?;
            file.write_all(&guest(expected)).map_err(|e|e.to_string())?;drop(file);
            let output=Command::new("timeout").args(["20s","qemu-system-arm","-accel","tcg","-machine","virt","-cpu","cortex-a15","-m","128M",
                "-display","none","-monitor","none","-serial","none","-nic","none","-no-reboot",
                "-semihosting-config","enable=on,target=native","-kernel"])
                .arg(&binary).env("LC_ALL","C").output().map_err(|e|e.to_string())?;
            if output.status.code()!=Some(expected as i32) {
                return Err(format!("ARM32 TCG expected exit {expected}, observed {:?}: {}",output.status.code(),String::from_utf8_lossy(&output.stderr).chars().take(1500).collect::<String>()));
            }
            println!("guest_requested_exit={expected}\nqemu_observed_exit={expected}");
        }
        println!("arm32_authored_instructions_executed=true\nkvm_used=false\nlinux_kernel_booted=false\nandroid_boot_attempted=false\nselected_gsi_loaded=false\nbinder_abi_verified=false\nboot_approved=false\nperformance_measured=false");
        Ok(())
    })();
    fs::remove_dir_all(root).map_err(|e|e.to_string())?;result
}
fn main()->ExitCode {
    match run() {Ok(())=>ExitCode::SUCCESS,Err(error)=>{eprintln!("TCG smoke failed: {error}");ExitCode::FAILURE}}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn instruction_fixture_has_explicit_little_endian_layout_and_exit_value() {
        let data=guest(37);assert_eq!(data.len(),32);
        assert_eq!(&data[..4],&[0x20,0,0xa0,0xe3]);
        assert_eq!(&data[8..12],&[0x56,0x34,0x12,0xef]);
        assert_eq!(&data[16..20],&0x40010018u32.to_le_bytes());
        assert_eq!(&data[24..28],&0x20026u32.to_le_bytes());
        assert_eq!(&data[28..],&37u32.to_le_bytes());
        assert_ne!(guest(0),data);
    }
}
