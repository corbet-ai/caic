//! The way in for JavaScript. `rude.js` is the only caller and knows this layout.
//!
//! WebAssembly passes numbers only, so a text goes through the room: JavaScript writes it there and calls with its length. The
//! room is made of atomic bytes, because those may be changed from outside without an unsafe block here. There is one thread,
//! and a call is over before the next one writes.
//!
//! [`crate::name`] is not offered here: its Unicode tables would add 350 KB to the 480, and no JavaScript app asks for it yet.
#![allow(unsafe_code)] // for `no_mangle` alone

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use crate::Rude;

const SIZE: usize = 1 << 16;
static ROOM: [AtomicU8; SIZE] = [const { AtomicU8::new(0) }; SIZE];

#[unsafe(no_mangle)]
pub extern "C" fn room() -> *const AtomicU8 {
    ROOM.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn room_size() -> usize {
    SIZE
}

/// The number of the category found, counted from 1 in the order of [`Rude`]; 0 for none, -1 for a text that could not be read.
/// Bit 0 of `refuse` asks for the first category, bit 1 for the second, and so on.
#[unsafe(no_mangle)]
pub extern "C" fn rude(length: usize, refuse: u32) -> i32 {
    let bytes = ROOM.iter().take(length).map(|byte| byte.load(Relaxed));
    let Ok(text) = String::from_utf8(bytes.collect()) else {
        return -1;
    };
    let mut categories = vec![Rude::Offensive, Rude::Mean, Rude::Profane, Rude::Sexual];
    categories.retain(|category| refuse & (1 << *category as u32) != 0);
    crate::rude(&text, &categories).map_or(0, |category| category as i32 + 1)
}
