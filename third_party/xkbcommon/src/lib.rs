// Upstream elides lifetimes in return types; keep its signatures as they are.
#![allow(mismatched_lifetime_syntaxes)]

extern crate libc;
#[cfg(feature = "wayland")]
extern crate memmap2;

mod dynamic;
pub mod xkb;

pub use dynamic::LoadError;
