//! An ordinary evaluated guest on the direct ABI.
use super::{Failure, handle, machine::Machine};

fn run(input_fd: i32, output_fd: i32) -> Result<(), Failure> {
    let machine = Machine::new(input_fd, output_fd);
    let request = machine.read_request()?;
    machine.write_response(&handle(&machine, &request))
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    match run(input_fd, output_fd) {
        Ok(()) => 0,
        Err(code) => code as i32,
    }
}
