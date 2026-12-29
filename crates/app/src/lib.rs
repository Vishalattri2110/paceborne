// SPDX-License-Identifier: Apache-2.0
//! The screens. Everything they show and do comes from the other crates.

mod app;
mod model;
mod options;
mod run;
mod screens;
mod sim;
pub mod system;
mod ui;

/// Starts the app, and returns when it is closed.
pub fn run() {
    let options = options::Options::from_env();
    if options.help {
        println!("{}", options::HELP);
        return;
    }
    if options.version {
        println!("paceborne {}", version());
        return;
    }
    app::launch(options);
}

/// The version of the package, or of the source when it was built by hand.
pub fn version() -> &'static str {
    option_env!("PACEBORNE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}
