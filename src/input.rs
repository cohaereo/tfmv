use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

pub struct KeyboardState {
    keystates: [bool; 256],
}

impl Default for KeyboardState {
    fn default() -> Self {
        KeyboardState {
            keystates: [false; 256],
        }
    }
}

impl KeyboardState {
    pub fn process_keyevent(&mut self, event: KeyEvent) {
        if let PhysicalKey::Code(c) = event.physical_key {
            self.keystates[c as usize] = event.state == ElementState::Pressed;
        }
    }
    
    pub fn is_pressed(&self, key: KeyCode) -> bool {
        self.keystates.get(key as usize).copied().unwrap_or(false)
    }
}
