//! Supervisor entrypoint: verify, claim the registry lease, evaluate the
//! embedded mutation worker, release on every outcome, return its status.
use super::{
    Failure, Repository,
    machine::Machine,
    supervisor::{authenticated, eval_status, read_secret, supervise},
};
use skrynia_native_service::direct::{abi, write_all};

static WORKER: &[u8] = include_bytes!(env!("MGMT_WORKER_WASM"));

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    run(input_fd, output_fd)
}

fn frame(output_fd: i32, failure: Failure) -> i32 {
    match write_all(output_fd, &(failure as i32).to_le_bytes()) {
        Ok(()) => 0,
        Err(_) => -5,
    }
}

fn run(input_fd: i32, output_fd: i32) -> i32 {
    let machine = Machine::new(input_fd, output_fd);
    let secret = match read_secret(input_fd) {
        Ok(secret) => secret,
        Err(failure) => return frame(output_fd, failure),
    };
    let verified = authenticated(machine.verifier().ok().flatten(), &secret);
    let outcome = supervise(
        verified,
        || machine.try_lock(),
        || machine.unlock(),
        || unsafe {
            abi::eval(
                WORKER.as_ptr() as u64,
                WORKER.len() as u64,
                input_fd,
                output_fd,
            )
        },
    );
    let status = outcome.status();
    match outcome.frame() {
        Some(failure) => frame(output_fd, failure),
        None => eval_status(status),
    }
}
