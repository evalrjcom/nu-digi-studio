//! Nu-Digi-Studio: the production edition of nu-digi-core.
//! All engine and UI code lives in https://github.com/evalrjcom/nu-digi-core.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use nu_digi_core::edition::Edition;

fn main() {
    nu_digi_core::run(Edition {
        version: env!("CARGO_PKG_VERSION"),
        ..Edition::STUDIO
    });
}
