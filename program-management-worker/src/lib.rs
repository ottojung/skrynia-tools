//! Mutation worker: applies one already-authenticated request.
//!
//! The supervisor consumed the 32-byte credential, verified it and holds
//! the registry lease. This worker receives the remaining
//! `[opcode][payload]` on the same input descriptor (cursor preserved by
//! eval) and must never re-verify or re-lock.
#[cfg(target_arch = "wasm32")]
mod entry {
    use skrynia_native_service::direct::{self, write_all};
    use skrynia_program_management::{Failure, MAX_CODE, execute, machine::Machine};

    const MAX_PAYLOAD: usize = MAX_CODE + 33;

    #[unsafe(no_mangle)]
    pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
        match run(input_fd, output_fd) {
            Ok(()) => 0,
            Err(code) => code,
        }
    }

    fn run(input_fd: i32, output_fd: i32) -> Result<(), i32> {
        // Read one byte past the maximum so oversized input is rejected.
        let bytes = direct::read_all(input_fd, MAX_PAYLOAD + 1).map_err(|_| -104)?;
        if bytes.len() > MAX_PAYLOAD {
            return write_all(output_fd, &(Failure::Invalid as i32).to_le_bytes()).map_err(|_| -5);
        }
        let machine = Machine::preleased(input_fd, output_fd);
        let response = execute(&machine, &bytes);
        direct::write_all(output_fd, &response).map_err(|_| -5)
    }
}
