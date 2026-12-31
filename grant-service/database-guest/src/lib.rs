//! Experimental concurrent grant guest. No shared request lock.
#[cfg(target_arch = "wasm32")]
mod guest;
