#![no_main]
#![no_std]

mod lang_switch;

use rmk::macros::rmk_central;

#[rmk_central]
mod keyboard_central {
    use crate::lang_switch::LangSwitchController;

    // RUEN language-switch controller: syncs the host OS input language with the
    // firmware base layer (see src/lang_switch.rs). The `#[controller(event)]` attribute
    // is consumed by the rmk_central macro, which runs this on the controller event loop.
    #[controller(event)]
    fn lang_controller() {
        LangSwitchController::new()
    }
}
