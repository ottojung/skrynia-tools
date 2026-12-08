//! Process lifecycle for the real full chain: current v3 kernel and public-ID dispatcher.
mod kernel;
mod kernel_fs;
mod p1;
mod pins;
mod port;
mod proc_ready;
pub use kernel::{Kernel, op_cap};
pub use p1::transport;
pub use pins::{manifest, verify, verify_all};
pub use port::free_port;
