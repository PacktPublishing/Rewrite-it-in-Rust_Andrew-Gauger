//! V1's C modules, as the kernel links and calls them. V1's own
//! Makefile builds them into `libcairn_v1.a` (`make lib`), and
//! bindgen writes `bindings.rs` from V1's own source files. The
//! build fails if `bindings.rs` no longer matches V1 (see build.rs).

#![no_std]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

mod bindings;
pub use bindings::*;
