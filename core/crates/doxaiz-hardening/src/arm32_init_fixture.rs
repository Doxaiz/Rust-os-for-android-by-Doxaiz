//! Linux ARM EABI init fixture, no Android services and no dependencies.
//! Compiled separately for armv7a-none-eabi, NOT as a Cargo host binary.
#![no_std]
#![no_main]
#![forbid(unsafe_op_in_unsafe_fn)]
use core::arch::global_asm;
global_asm!(r#"
.syntax unified
.arm
.global _start
.type _start,%function
_start:
    bl fixture_main
1:  b 1b
.global linux_write
.type linux_write,%function
linux_write:
    push {{r7, lr}}
    mov r7, #4
    svc #0
    pop {{r7, pc}}
.global linux_mkdir
.type linux_mkdir,%function
linux_mkdir:
    push {{r7, lr}}
    mov r7, #39
    svc #0
    pop {{r7, pc}}
.global linux_mount
.type linux_mount,%function
linux_mount:
    push {{r4, r7, lr}}
    ldr r4, [sp, #12]
    mov r7, #21
    svc #0
    pop {{r4, r7, pc}}
.global linux_open
.type linux_open,%function
linux_open:
    push {{r7, lr}}
    mov r7, #5
    svc #0
    pop {{r7, pc}}
.global linux_ioctl
.type linux_ioctl,%function
linux_ioctl:
    push {{r7, lr}}
    mov r7, #54
    svc #0
    pop {{r7, pc}}
.global linux_unlink
.type linux_unlink,%function
linux_unlink:
    push {{r7, lr}}
    mov r7, #10
    svc #0
    pop {{r7, pc}}
.global linux_exit
.type linux_exit,%function
linux_exit:
    mov r7, #1
    svc #0
2:  b 2b
"#);
unsafe extern "C" {
    fn linux_write(fd:u32,ptr:*const u8,len:usize)->isize;
    fn linux_exit(code:u32)->!;
    fn linux_mkdir(path:*const u8,mode:u32)->isize;
    fn linux_mount(source:*const u8,target:*const u8,kind:*const u8,flags:u32,data:*const u8)->isize;
    fn linux_open(path:*const u8,flags:u32,mode:u32)->isize;
    fn linux_ioctl(fd:u32,request:u32,arg:*mut u8)->isize;
    fn linux_unlink(path:*const u8)->isize;
}
#[repr(C)]
struct BinderDevice {name:[u8;256],major:u32,minor:u32}
fn say(text:&[u8]) {unsafe {if linux_write(1,text.as_ptr(),text.len())!=text.len() as isize{linux_exit(90)}}}
fn require(ok:bool,marker:&[u8]) {if !ok{say(marker);unsafe{linux_exit(91)}}}
#[no_mangle]
extern "C" fn fixture_main()->! {
    say(b"DOXAIZ_ARM32_RUST_INIT_EXECUTED_NOT_ANDROID\n");
    // All syscalls affect only this disposable guest; no host binder access.
    unsafe {
        require(linux_mkdir(b"/binderfs\0".as_ptr(),0o755)==0,b"BINDER_MKDIR_FAILED\n");
        require(linux_mount(b"binder\0".as_ptr(),b"/binderfs\0".as_ptr(),b"binder\0".as_ptr(),0,core::ptr::null())==0,b"BINDER_MOUNT_FAILED\n");
        let control=linux_open(b"/binderfs/binder-control\0".as_ptr(),2,0);
        require(control>=0,b"BINDER_CONTROL_OPEN_FAILED\n");
        let mut device=BinderDevice{name:[0;256],major:0,minor:0};
        device.name[..5].copy_from_slice(b"probe");
        // Linux binderfs.h _IOWR('b',1,struct binderfs_device), sizeof=264.
        require(core::mem::size_of::<BinderDevice>()==264,b"BINDER_LAYOUT_FAILED\n");
        require(linux_ioctl(control as u32,0xc1086201,(&mut device as *mut BinderDevice).cast())==0,b"BINDER_CREATE_FAILED\n");
        let fd=linux_open(b"/binderfs/probe\0".as_ptr(),2,0);
        require(fd>=0,b"BINDER_DEVICE_OPEN_FAILED\n");
        let mut version:i32=-1;
        // binder.h _IOWR('b',9,struct binder_version), sizeof=4.
        require(linux_ioctl(fd as u32,0xc0046209,(&mut version as *mut i32).cast())==0,b"BINDER_VERSION_IOCTL_FAILED\n");
        require(version==8,b"BINDER_PROTOCOL_NOT_8\n");
        say(b"DOXAIZ_ARM32_BINDER_VERSION_8_CONFIRMED\n");
        // Wrong-size ioctl and invalid fd must fail. Never treat any error as PASS.
        require(linux_ioctl(fd as u32,0xc0086209,(&mut version as *mut i32).cast())==-22,b"BINDER_WRONG_SIZE_CONTROL_FAILED\n");
        require(linux_ioctl(u32::MAX,0xc0046209,(&mut version as *mut i32).cast())==-9,b"BINDER_BAD_FD_CONTROL_FAILED\n");
        say(b"DOXAIZ_BINDER_NEGATIVE_CONTROLS_EINVAL_EBADF_CONFIRMED\n");
        require(linux_ioctl(fd as u32,0xc0046209,core::ptr::null_mut())==-22,b"BINDER_NULL_POINTER_CONTROL_FAILED\n");
        require(linux_ioctl(control as u32,0xc1086201,(&mut device as *mut BinderDevice).cast())==-17,b"BINDER_DUPLICATE_CONTROL_FAILED\n");
        say(b"DOXAIZ_BINDER_NULL_EINVAL_DUPLICATE_EEXIST_CONFIRMED\n");
        // A separate binderfs mount is a separate device set, not a new Linux namespace.
        require(linux_mkdir(b"/binderfs2\0".as_ptr(),0o755)==0,b"BINDER_SECOND_MKDIR_FAILED\n");
        require(linux_mount(b"binder\0".as_ptr(),b"/binderfs2\0".as_ptr(),b"binder\0".as_ptr(),0,core::ptr::null())==0,b"BINDER_SECOND_MOUNT_FAILED\n");
        require(linux_open(b"/binderfs2/probe\0".as_ptr(),2,0)==-2,b"BINDER_ISOLATION_CONTROL_FAILED\n");
        let control2=linux_open(b"/binderfs2/binder-control\0".as_ptr(),2,0);
        require(control2>=0,b"BINDER_SECOND_CONTROL_FAILED\n");
        require(linux_ioctl(control2 as u32,0xc1086201,(&mut device as *mut BinderDevice).cast())==0,b"BINDER_SECOND_CREATE_FAILED\n");
        let fd2=linux_open(b"/binderfs2/probe\0".as_ptr(),2,0);
        require(fd2>=0,b"BINDER_SECOND_OPEN_FAILED\n");
        version=-1;
        require(linux_ioctl(fd2 as u32,0xc0046209,(&mut version as *mut i32).cast())==0 && version==8,b"BINDER_SECOND_VERSION_FAILED\n");
        say(b"DOXAIZ_BINDER_MOUNT_INSTANCE_ISOLATION_CONFIRMED\n");
        require(linux_unlink(b"/binderfs/probe\0".as_ptr())==0,b"BINDER_UNLINK_FAILED\n");
        require(linux_open(b"/binderfs/probe\0".as_ptr(),2,0)==-2,b"BINDER_UNLINK_PATH_CONTROL_FAILED\n");
        version=-1;
        require(linux_ioctl(fd as u32,0xc0046209,(&mut version as *mut i32).cast())==0 && version==8,b"BINDER_OPEN_FD_AFTER_UNLINK_FAILED\n");
        require(linux_open(b"/binderfs2/probe\0".as_ptr(),2,0)>=0,b"BINDER_SECOND_INSTANCE_AFFECTED_FAILED\n");
        say(b"DOXAIZ_BINDER_UNLINK_LIFETIME_CONFIRMED\n");
        linux_exit(0)
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>)->!{unsafe{linux_exit(99)}}
