use crate::game;
use std::ptr::null_mut;
use windows_sys::Win32::UI::{
    Input::{
        KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_F8},
        XboxController::*,
    },
    WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY},
};

pub const SLOTS: usize = XUSER_MAX_COUNT as usize;
pub const KEYBOARD: usize = SLOTS;
pub const HOLD_MS: u64 = 500;
pub const VIEW: u16 = XINPUT_GAMEPAD_BACK;
pub const SHOULDERS: u16 = XINPUT_GAMEPAD_LEFT_SHOULDER | XINPUT_GAMEPAD_RIGHT_SHOULDER;

// Keep F8 available to other applications when the game is not in front.
// WM_HOTKEY also captures taps shorter than one controller polling interval.
#[derive(Default)]
pub struct Shortcut(bool);
impl Shortcut {
    pub fn focus(&mut self, active: bool) {
        unsafe {
            if self.0 {
                UnregisterHotKey(null_mut(), 1);
                self.drain();
            }
            self.0 = active && RegisterHotKey(null_mut(), 1, MOD_NOREPEAT, VK_F8 as u32) != 0;
        }
    }
    fn drain(&self) -> bool {
        let mut msg = MSG::default();
        let mut tapped = false;
        while unsafe { PeekMessageW(&mut msg, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) } != 0 {
            tapped |= msg.wParam == 1;
        }
        tapped
    }
    pub fn pressed(&self) -> bool {
        (self.0 && self.drain()) || game::down(VK_F8)
    }
}
impl Drop for Shortcut {
    fn drop(&mut self) {
        self.focus(false);
    }
}

#[derive(Default)]
pub struct Devices {
    slots: [Option<u16>; SLOTS],
    next_discovery: u64,
}
impl Devices {
    pub fn poll(&mut self, now: u64) {
        // Disconnected XInput slots can be expensive to query on Windows.
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_some() || now >= self.next_discovery {
                let mut state = XINPUT_STATE::default();
                let ok = unsafe { XInputGetState(i as u32, &mut state) } == 0;
                *slot = ok.then_some(state.Gamepad.wButtons);
            }
        }
        if now >= self.next_discovery {
            self.next_discovery = now + 1000;
        }
    }
    pub fn count(&self) -> usize {
        self.slots.iter().flatten().count()
    }
    pub fn pressed(&self, binding: u16, f8: bool) -> [Option<bool>; SLOTS + 1] {
        let mut states = [None; SLOTS + 1];
        for (state, button) in states.iter_mut().zip(self.slots) {
            *state = button.map(|b| b & binding == binding);
        }
        states[KEYBOARD] = Some(f8);
        states
    }
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    WaitForRelease,
    Ready,
    Holding(u64),
}

#[derive(Default)]
pub struct Trigger {
    state: [State; SLOTS + 1],
    blocked_until: u64,
}

impl Trigger {
    pub fn reset(&mut self) {
        self.state.fill(State::WaitForRelease);
    }
    pub fn completed(&mut self, now: u64) {
        self.reset();
        self.blocked_until = now + 1200;
    }
    // Each device owns a timer. A single shared latch keeps two players
    // holding the shortcut together from starting two menu sequences.
    pub fn update(&mut self, now: u64, pressed: [Option<bool>; SLOTS + 1]) -> Option<usize> {
        if now < self.blocked_until {
            self.reset();
            return None;
        }
        for (i, (state, key)) in self.state.iter_mut().zip(pressed).enumerate() {
            *state = match (*state, key) {
                (_, None) => State::WaitForRelease,
                (_, Some(false)) => State::Ready,
                (State::WaitForRelease, Some(true)) => State::WaitForRelease,
                (State::Ready, Some(true)) => State::Holding(now),
                (s, Some(true)) => s,
            };
            if let State::Holding(start) = *state
                && (i == KEYBOARD || now - start >= HOLD_MS)
            {
                self.completed(now);
                return Some(i);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shoulders_must_be_on_one_pad_and_jump_does_not_cancel_view() {
        let devices = Devices {
            slots: [
                Some(XINPUT_GAMEPAD_LEFT_SHOULDER),
                Some(XINPUT_GAMEPAD_RIGHT_SHOULDER),
                Some(SHOULDERS),
                Some(VIEW | XINPUT_GAMEPAD_A),
            ],
            ..Devices::default()
        };
        assert_eq!(
            devices.pressed(SHOULDERS, false),
            [
                Some(false),
                Some(false),
                Some(true),
                Some(false),
                Some(false)
            ]
        );
        assert_eq!(devices.pressed(VIEW, false)[3], Some(true));
    }
    fn pads(a: bool, b: bool) -> [Option<bool>; 5] {
        [Some(a), Some(b), None, None, Some(false)]
    }
    #[test]
    fn either_player_can_trigger() {
        let mut t = Trigger::default();
        t.update(0, pads(false, false));
        assert_eq!(t.update(10, pads(false, true)), None);
        assert_eq!(t.update(509, pads(false, true)), None);
        assert_eq!(t.update(510, pads(false, true)), Some(1));
        t.update(1800, pads(false, false));
        t.update(1810, pads(true, false));
        assert_eq!(t.update(2310, pads(true, false)), Some(0));
    }
    #[test]
    fn shared_cooldown_and_release() {
        let mut t = Trigger::default();
        t.update(0, pads(false, false));
        t.update(5, pads(true, true));
        assert_eq!(t.update(505, pads(true, true)), Some(0));
        for time in [900, 1800, 2600, 5000] {
            assert_eq!(t.update(time, pads(false, true)), None);
        }
        t.update(5001, pads(false, false));
        t.update(5010, pads(false, true));
        assert_eq!(t.update(5510, pads(false, true)), Some(1));
    }
    #[test]
    fn two_short_holds_do_not_add_up() {
        let mut t = Trigger::default();
        t.update(0, pads(false, false));
        t.update(10, pads(true, false));
        t.update(370, pads(false, true));
        assert_eq!(t.update(711, pads(false, true)), None);
        assert_eq!(t.update(900, pads(false, false)), None);
    }
    #[test]
    fn no_stale_press_after_focus_change_or_disconnect() {
        let mut t = Trigger::default();
        t.update(0, pads(false, false));
        t.update(10, pads(true, true));
        t.reset();
        assert_eq!(t.update(1100, pads(true, true)), None);
        t.update(1200, pads(false, false));
        t.update(1210, pads(false, true));
        t.update(1300, [None; 5]);
        t.update(1400, pads(false, true));
        assert_eq!(t.update(2000, pads(false, true)), None);
    }
    #[test]
    fn keyboard_works_once_without_pads() {
        let mut t = Trigger::default();
        let mut k = [None; 5];
        k[KEYBOARD] = Some(false);
        t.update(0, k);
        k[KEYBOARD] = Some(true);
        assert_eq!(t.update(1, k), Some(KEYBOARD));
        assert_eq!(t.update(2000, k), None);
    }
}
