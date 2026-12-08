//! Program 0: transport-agnostic program-ID invocation proxy.
//! ABI 3.1, no kernel application policy,
//! no CLI, no old `eval_delegate` / `fs_delegate_scope` imports.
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
mod invoke;
#[cfg(any(target_arch = "wasm32", test))]
mod repository;
#[cfg(test)]
mod tests;
