//! Program 0: transport-agnostic program-ID dispatcher.
//! ABI 3.3, no kernel application policy, no gateway: it reads the
//! program ID, coherently loads code, and calls `eval` directly.
#[cfg(any(target_arch = "wasm32", test))]
mod abi;
#[cfg(any(target_arch = "wasm32", test))]
mod alloc;
#[cfg(any(target_arch = "wasm32", test))]
mod code;
#[cfg(any(target_arch = "wasm32", test))]
mod entry;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod fake;
#[cfg(any(target_arch = "wasm32", test))]
mod repository;
#[cfg(test)]
mod tests;
