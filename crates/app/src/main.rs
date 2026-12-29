// SPDX-License-Identifier: Apache-2.0
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    paceborne_app::run();
}
