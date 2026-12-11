use super::cap::{call, disk_atom, disk_read, disk_rm, disk_write, wire};
use super::support::{opened_dirs, ops, path};
mod atomic;
mod direct;
mod rename;
mod staged;
