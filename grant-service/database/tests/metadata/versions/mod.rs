use super::*;
use skrynia_grant_database::Error;

mod abandoned;
mod budget;
mod commit;
mod leases;

fn budgeted() -> (Fixture, [String; 2]) {
    let f = Fixture::new();
    f.metadata.configure_staging(100, 2).unwrap();
    let names = [0; 2].map(|now| f.metadata.reserve_version(now).unwrap());
    assert_eq!(f.metadata.reserve_version(0), Err(Error::Busy));
    (f, names)
}

fn charged(f: &Fixture) -> (u64, u64) {
    let budget = f.metadata.staging_budget().unwrap();
    (budget.bytes, budget.uploads)
}
