// SPDX-License-Identifier: Apache-2.0
//! The window toolkit uses `libxdo` for the items Copy and Paste of a native menu. The app has no native menu, and
//! many Linux systems do not have the library, so that the program would not start there. This crate takes its place.

pub struct XDo;

#[derive(Debug)]
pub struct Unavailable;

impl XDo {
    pub fn new(_display: Option<&str>) -> Result<Self, Unavailable> {
        Err(Unavailable)
    }

    pub fn send_keysequence(&self, _keys: &str, _delay: u32) -> Result<(), Unavailable> {
        Err(Unavailable)
    }
}
