// SPDX-License-Identifier: Apache-2.0
//! The coach. `advice` works on the device with rules that anybody can read here, and every piece of
//! advice says what it is based on. `chat` is optional: it prepares a question for a language model at
//! an address that somebody enters, and it is off until then.

pub mod advice;
pub mod chat;
pub mod notes;
mod rules;

pub use advice::{advise, Action, Advice, Known};
