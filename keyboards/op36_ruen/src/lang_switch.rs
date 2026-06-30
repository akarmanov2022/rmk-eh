//! RUEN language-switch controller for op36_ruen.
//!
//! The "ruen" bilingual mod keeps the firmware base layer and the host OS input
//! language in sync. Base layers: `0 = En` (English), `1 = Ru` (Russian). The Ru
//! layer sends the *same* QWERTY scancodes as En (й=Q, ц=W, …, х=`[`, ъ=`]`, ё=`` ` ``);
//! the OS renders Cyrillic only because the OS input source is switched to Russian.
//!
//! The keymap switches the firmware base layer natively with `TO(0)` / `TO(1)` (on the
//! `cmben`/`cmbru` combos and the nav-layer corner keys). This controller observes those
//! decoded actions on the controller channel and injects the OS input-source shortcut so
//! the host language follows the layer:
//!   - `TO(1)` (→ Ru base):  inject `LShift+LCtrl+2`
//!   - `TO(0)` (→ En base):  inject `LShift+LCtrl+1`
//!
//! It also replicates ZMK's `sym_act`: while on the Ru base, holding the symbol layer
//! (`MO(2)`) temporarily switches the OS to English — so the unified symbol layer's
//! English-symbol scancodes produce the expected glyphs — then back to Russian on release.
//!
//! RMK macros cannot switch layers (they only emit HID keycodes), and a combo/key emits a
//! single action, so the atomic "layer + OS shortcut" of the ruen mod cannot be expressed
//! in `keyboard.toml` alone. Doing the OS-shortcut half here, in a `controller`, keeps the
//! layer switch native while staying fully device-side (no core patch).

use embassy_time::Timer;
use rmk::channel::{ControllerSub, CONTROLLER_CHANNEL, KEYBOARD_REPORT_CHANNEL};
use rmk::controller::Controller;
use rmk::descriptor::KeyboardReport;
use rmk::event::ControllerEvent;
use rmk::hid::Report;
use rmk::types::action::{Action, KeyAction};
use rmk::types::keycode::KeyCode;

/// Base language layers.
const EN_BASE: u8 = 0;
const RU_BASE: u8 = 1;
/// Unified symbol layer (`MO(2)` / `sym_act`).
const SYM_LAYER: u8 = 2;

/// HID modifier byte: bit0 = LCtrl, bit1 = LShift. Held together for the language shortcut.
const MOD_SHIFT_CTRL: u8 = 0b0000_0011;

/// OS input-source shortcut digits (matches the ZMK config's `LS(LC(N1))` / `LS(LC(N2))`):
///   Ru = LShift+LCtrl+2, En = LShift+LCtrl+1.
const KEY_TO_RU: u8 = KeyCode::Kc2 as u8;
const KEY_TO_EN: u8 = KeyCode::Kc1 as u8;

/// Press/release timing for the injected chord (mirrors the ZMK macro tap timing).
const CHORD_HOLD_MS: u64 = 25;
const CHORD_GAP_MS: u64 = 10;

pub struct LangSwitchController {
    sub: ControllerSub,
    /// Current base language layer (`EN_BASE` / `RU_BASE`), tracked so `sym_act` only wraps
    /// the symbol layer in English while the Russian base is active.
    base: u8,
}

impl LangSwitchController {
    pub fn new() -> Self {
        Self {
            sub: defmt::unwrap!(CONTROLLER_CHANNEL.subscriber()),
            base: EN_BASE,
        }
    }
}

/// Inject a momentary `LShift+LCtrl+<digit>` chord into the host report stream.
async fn tap_lang_shortcut(keycode: u8) {
    KEYBOARD_REPORT_CHANNEL
        .send(Report::KeyboardReport(KeyboardReport {
            modifier: MOD_SHIFT_CTRL,
            keycodes: [keycode, 0, 0, 0, 0, 0],
            ..Default::default()
        }))
        .await;
    Timer::after_millis(CHORD_HOLD_MS).await;
    KEYBOARD_REPORT_CHANNEL
        .send(Report::KeyboardReport(KeyboardReport::default()))
        .await;
    Timer::after_millis(CHORD_GAP_MS).await;
}

impl Controller for LangSwitchController {
    type Event = ControllerEvent;

    async fn process_event(&mut self, event: Self::Event) {
        let ControllerEvent::Key(key_event, KeyAction::Single(action)) = event else {
            return;
        };
        let pressed = key_event.is_pressed();

        match action {
            // Base-layer switch via TO(n): sync the OS language on press.
            Action::DefaultLayer(layer) if pressed => match layer {
                RU_BASE => {
                    self.base = RU_BASE;
                    tap_lang_shortcut(KEY_TO_RU).await;
                }
                EN_BASE => {
                    self.base = EN_BASE;
                    tap_lang_shortcut(KEY_TO_EN).await;
                }
                _ => {}
            },
            // sym_act: while on the Ru base, wrap the symbol layer in English so its
            // English-symbol scancodes render correctly, then restore Russian on release.
            Action::LayerOn(SYM_LAYER) if self.base == RU_BASE => {
                if pressed {
                    tap_lang_shortcut(KEY_TO_EN).await;
                } else {
                    tap_lang_shortcut(KEY_TO_RU).await;
                }
            }
            _ => {}
        }
    }

    async fn next_message(&mut self) -> Self::Event {
        self.sub.next_message_pure().await
    }
}
