//! Native-format Darts-clone read-only lookup and Octagram scoring.
//! Derived from lotem/librime-octagram and amzxyz/librime-evo-octagram
//! (BSD-3-Clause; see licenses/BSD-3-Clause.txt). No allocation on the query path.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod core;
mod ffi;
