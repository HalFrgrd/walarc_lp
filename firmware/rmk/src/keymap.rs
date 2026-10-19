//! Walarc 44-key (5x10) split keymap, combos, forks, and behavior configuration for RMK.
//! Ported from `firmware/zmk/config/walarc.keymap`.

use embassy_time::Duration;
use rmk::config::{
    BehaviorConfig, CombosConfig, ForksConfig, MorsesConfig, OneShotConfig,
    OneShotModifiersConfig,
};
use rmk::heapless;
use rmk::keyboard::combo::{Combo, ComboConfig};
use rmk::types::action::KeyAction;
use rmk::types::constants::COMBO_MAX_NUM;
use rmk::types::fork::{Fork, StateBits};
use rmk::types::led_indicator::LedIndicator;
use rmk::types::modifier::ModifierCombination;
use rmk::types::morse::{MorseMode, MorseProfile};
use rmk::types::mouse_button::MouseButtons;
use rmk::{a, k, kbctrl, layer, lm, mo, mt, osm, shifted, user, wm};

pub const ROW: usize = 5;
pub const COL: usize = 10;
pub const NUM_LAYER: usize = 5;

pub const LAYER_DEFAULT: u8 = 0;
#[allow(dead_code)]
pub const LAYER_SHIFT: u8 = 1;
#[allow(dead_code)]
pub const LAYER_SECONDARY: u8 = 2;
#[allow(dead_code)]
pub const LAYER_ADJUST: u8 = 3;
#[allow(dead_code)]
pub const LAYER_SETTINGS: u8 = 4;

#[rustfmt::skip]
pub const fn get_default_keymap() -> [[[KeyAction; COL]; ROW]; NUM_LAYER] {
    [
        // Layer 0: DEFAULT
        layer!([
            [k!(Kc1), k!(Kc2), k!(Kc3), k!(Kc4), k!(Kc5), k!(Kc6), k!(Kc7), k!(Kc8), k!(Kc9), k!(Kc0)],
            [k!(Q), k!(W), k!(E), k!(R), k!(T), k!(Y), k!(U), k!(I), k!(O), k!(P)],
            [k!(A), k!(S), k!(D), k!(F), k!(G), k!(H), k!(J), k!(K), k!(L), k!(Enter)],
            [mt!(Z, ModifierCombination::LCTRL), k!(X), k!(C), k!(V), k!(B), k!(N), k!(M), k!(Comma), k!(Dot), k!(Slash)],
            [a!(No), a!(No), a!(No), mo!(2), k!(Space), k!(Backspace), lm!(1, ModifierCombination::LSHIFT), a!(No), a!(No), a!(No)]
        ]),
        // Layer 1: SHIFT (activated with LSHIFT by right thumb `shift_layer`; left thumb `mo!(2)` forks to `mo!(3)` without Shift)
        layer!([
            [a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [a!(No), a!(No), a!(No), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(No), a!(No), a!(No)]
        ]),
        // Layer 2: SECONDARY
        layer!([
            [osm!(ModifierCombination::LGUI), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [shifted!(Kc1), shifted!(Quote), k!(Quote), a!(Transparent), a!(Transparent), k!(Grave), shifted!(Grave), shifted!(Kc8), shifted!(Equal), shifted!(Semicolon)],
            [osm!(ModifierCombination::LALT), k!(Tab), osm!(ModifierCombination::LSHIFT), osm!(ModifierCombination::LCTRL), osm!(ModifierCombination::LGUI), k!(Left), k!(Down), k!(Up), k!(Right), k!(Semicolon)],
            [wm!(Z, ModifierCombination::LCTRL), wm!(X, ModifierCombination::LCTRL), wm!(C, ModifierCombination::LCTRL), wm!(V, ModifierCombination::LCTRL), wm!(A, ModifierCombination::LCTRL), k!(Equal), k!(Minus), shifted!(Minus), shifted!(Backslash), k!(Backslash)],
            [a!(No), a!(No), a!(No), a!(Transparent), a!(Transparent), a!(Transparent), mo!(3), a!(No), a!(No), a!(No)]
        ]),
        // Layer 3: ADJUST
        layer!([
            [k!(F2), k!(F3), k!(F4), k!(F5), k!(F6), k!(F7), k!(F8), k!(F9), k!(F10), k!(F11)],
            [k!(F1), a!(Transparent), k!(MouseUp), a!(Transparent), a!(Transparent), a!(Transparent), k!(MouseBtn1), k!(MouseBtn3), k!(MouseBtn2), k!(F12)],
            [a!(Transparent), k!(MouseLeft), k!(MouseDown), k!(MouseRight), a!(Transparent), k!(Home), k!(PageDown), k!(PageUp), k!(End), a!(Transparent)],
            [a!(Transparent), k!(MouseWheelLeft), k!(MouseWheelUp), k!(MouseWheelDown), k!(MouseWheelRight), a!(Transparent), k!(KbVolumeDown), k!(KbVolumeUp), a!(Transparent), a!(Transparent)],
            [a!(No), a!(No), a!(No), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(No), a!(No), a!(No)]
        ]),
        // Layer 4: SETTINGS (5 BLE profiles: user!(0..4) = BT_SEL 0..4, user!(7) = BT_CLR, user!(8) = OUT_TOG)
        layer!([
            [user!(0), user!(1), user!(2), user!(3), user!(4), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [user!(7), user!(0), a!(Transparent), a!(Transparent), user!(8), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [kbctrl!(Bootloader), kbctrl!(Reboot), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), kbctrl!(Reboot), kbctrl!(Bootloader)],
            [a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent)],
            [a!(No), a!(No), a!(No), a!(Transparent), a!(Transparent), a!(Transparent), a!(Transparent), a!(No), a!(No), a!(No)]
        ]),
    ]
}

/// Build the complete Walarc `BehaviorConfig` (10 combos, `secdOrAdj` fork, `hm` hold-tap, sticky modifiers).
pub fn get_behavior_config() -> BehaviorConfig {
    let mut combos: [Option<Combo>; COMBO_MAX_NUM] = core::array::from_fn(|_| None);

    // 1. E + R -> ESC
    combos[0] = Some(Combo::new(ComboConfig::new([k!(E), k!(R)], k!(Escape), None)));
    // 2. R + T -> '{' (LBRC)
    combos[1] = Some(Combo::new(ComboConfig::new(
        [k!(R), k!(T)],
        shifted!(LeftBracket),
        None,
    )));
    // 3. D + F -> '(' (LPAR, layer 0)
    combos[2] = Some(Combo::new(ComboConfig::new(
        [k!(D), k!(F)],
        shifted!(Kc9),
        Some(LAYER_DEFAULT),
    )));
    // 4. F + G -> '[' (LBKT, layer 0)
    combos[3] = Some(Combo::new(ComboConfig::new(
        [k!(F), k!(G)],
        k!(LeftBracket),
        Some(LAYER_DEFAULT),
    )));
    // 5. S + D -> DEL
    combos[4] = Some(Combo::new(ComboConfig::new([k!(S), k!(D)], k!(Delete), None)));
    // 6. H + J -> ']' (RBKT)
    combos[5] = Some(Combo::new(ComboConfig::new(
        [k!(H), k!(J)],
        k!(RightBracket),
        None,
    )));
    // 7. Y + U -> '}' (RBRC)
    combos[6] = Some(Combo::new(ComboConfig::new(
        [k!(Y), k!(U)],
        shifted!(RightBracket),
        None,
    )));
    // 8. J + K -> ')' (RPAR, layer 0)
    combos[7] = Some(Combo::new(ComboConfig::new(
        [k!(J), k!(K)],
        shifted!(Kc0),
        Some(LAYER_DEFAULT),
    )));
    // 9. Z + X -> MO(SETTINGS) (layer 0)
    combos[8] = Some(Combo::new(ComboConfig::new(
        [mt!(Z, ModifierCombination::LCTRL), k!(X)],
        mo!(4),
        Some(LAYER_DEFAULT),
    )));
    // 10. DOT + FSLH -> MO(SETTINGS)
    combos[9] = Some(Combo::new(ComboConfig::new(
        [k!(Dot), k!(Slash)],
        mo!(4),
        None,
    )));

    // `secdOrAdj` fork: when LSHIFT or RSHIFT is active (e.g., via `shift_layer` on right thumb),
    // pressing left thumb `mo!(2)` activates `mo!(3)` (ADJUST) and strips Shift (`kept_modifiers = none`).
    let mut forks = heapless::Vec::new();
    let _ = forks.push(Fork::new(
        mo!(2),
        mo!(2),
        mo!(3),
        StateBits::new_from(
            ModifierCombination::LSHIFT | ModifierCombination::RSHIFT,
            LedIndicator::default(),
            MouseButtons::default(),
        ),
        StateBits::default(),
        ModifierCombination::new(),
        false,
    ));

    // One-shot modifier + Mouse Click forks: when an explicit/one-shot modifier (`osm!`) is active,
    // clicking `MouseBtn1..3` upgrades to `wm!(MouseBtn*, mod)` so the modifier keyboard report is sent
    // around the mouse click (and the one-shot modifier is consumed), while `MouseWheel*` scroll keys
    // remain unaffected.
    for (btn_key, wm_ctrl, wm_shift, wm_alt, wm_gui) in [
        (
            k!(MouseBtn1),
            wm!(MouseBtn1, ModifierCombination::LCTRL),
            wm!(MouseBtn1, ModifierCombination::LSHIFT),
            wm!(MouseBtn1, ModifierCombination::LALT),
            wm!(MouseBtn1, ModifierCombination::LGUI),
        ),
        (
            k!(MouseBtn2),
            wm!(MouseBtn2, ModifierCombination::LCTRL),
            wm!(MouseBtn2, ModifierCombination::LSHIFT),
            wm!(MouseBtn2, ModifierCombination::LALT),
            wm!(MouseBtn2, ModifierCombination::LGUI),
        ),
        (
            k!(MouseBtn3),
            wm!(MouseBtn3, ModifierCombination::LCTRL),
            wm!(MouseBtn3, ModifierCombination::LSHIFT),
            wm!(MouseBtn3, ModifierCombination::LALT),
            wm!(MouseBtn3, ModifierCombination::LGUI),
        ),
    ] {
        for (mod_comb, wm_out) in [
            (ModifierCombination::LCTRL, wm_ctrl),
            (ModifierCombination::LSHIFT, wm_shift),
            (ModifierCombination::LALT, wm_alt),
            (ModifierCombination::LGUI, wm_gui),
        ] {
            let _ = forks.push(Fork::new(
                btn_key,
                btn_key,
                wm_out,
                StateBits::new_from(mod_comb, LedIndicator::default(), MouseButtons::default()),
                StateBits::default(),
                mod_comb,
                false,
            ));
        }
    }

    BehaviorConfig {
        combo: CombosConfig {
            combos,
            timeout: Duration::from_millis(35),
            prior_idle_time: Some(Duration::from_millis(200)),
        },
        fork: ForksConfig { forks },
        morse: MorsesConfig {
            enable_flow_tap: true,
            prior_idle_time: Duration::from_millis(150),
            default_profile: MorseProfile::new(
                Some(false),
                Some(MorseMode::PermissiveHold),
                Some(280u16),
                Some(175u16),
            ),
            profiles: heapless::Vec::new(),
            morses: heapless::Vec::new(),
        },
        one_shot: OneShotConfig {
            timeout: Duration::from_millis(1000),
        },
        one_shot_modifiers: OneShotModifiersConfig {
            activate_on_keypress: false,
            quick_release: true,
        },
        ..Default::default()
    }
}
