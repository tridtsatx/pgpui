#![cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;

pub use linux::{check_display_libraries, current_platform, linux_platform};
