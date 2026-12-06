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
}
#[no_mangle]
extern "C" fn fixture_main()->! {
    let text=b"DOXAIZ_ARM32_RUST_INIT_EXECUTED_NOT_ANDROID\n";
    // Linux ARM EABI syscalls, invoked only inside disposable QEMU guest.
    unsafe {let written=linux_write(1,text.as_ptr(),text.len());linux_exit(if written==text.len() as isize{0}else{1})}
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>)->!{unsafe{linux_exit(99)}}
