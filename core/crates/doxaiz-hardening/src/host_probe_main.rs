//! One-shot host capability observation; no VM, ioctl, installs or device writes.
#![forbid(unsafe_code)]
use std::{fs::{self,OpenOptions},io::Read};
fn main() {
    let mut data=String::new();
    if let Ok(file)=fs::File::open("/proc/meminfo") {
        let _=file.take(65537).read_to_string(&mut data);
    }
    let memory=if data.len()<=65536 {
        data.lines().find_map(|line|line.strip_prefix("MemTotal:").and_then(|s|s.split_whitespace().next()).and_then(|s|s.parse::<u64>().ok()))
    } else {None};
    let exists=fs::symlink_metadata("/dev/kvm").is_ok();
    // Open only; never invoke KVM_CREATE_VM or modify host configuration.
    let (opened,errno)=match OpenOptions::new().read(true).write(true).open("/dev/kvm") {
        Ok(_)=>(true,0),Err(error)=>(false,error.raw_os_error().unwrap_or(-1)),
    };
    println!("scope=free-host-capability-observation-not-android-boot\nhost_arch={}\nhost_os={}\nlogical_cpus={}\nhost_mem_total_kib={}\nkvm_path_exists={exists}\nkvm_open_read_write={opened}\nkvm_open_errno={errno}\nkvm_api_ioctl_tested=false\nvm_created=false\narm32_guest_execution_verified=false\narm_kernel_vendor_kit_verified=false\nandroid_boot_attempted=false\nboot_approved=false\n",std::env::consts::ARCH,std::env::consts::OS,std::thread::available_parallelism().map(usize::from).unwrap_or(0),memory.map(|v|v.to_string()).unwrap_or_else(||"unknown".into()));
}
