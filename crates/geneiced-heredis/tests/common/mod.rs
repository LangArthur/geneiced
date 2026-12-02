//! The fictional Heredis files of `src/fixture.rs`, for the tests of this
//! crate (they cannot enable its `test-support` feature).

#[allow(dead_code)]
#[path = "../../src/fixture.rs"]
mod fixture;

#[allow(unused_imports)]
pub use fixture::heredis_file;
