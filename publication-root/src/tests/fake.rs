#[derive(Default)]
pub struct Fake {
    pub input: Vec<u8>,
    pub verifier: [u8; 32],
    pub verifier_extra: Vec<u8>,
    pub provider: i32,
    pub trap: bool,
    pub invokes: Vec<(bool, Vec<u8>)>,
    pub pos: usize,
    pub vpos: usize,
}
