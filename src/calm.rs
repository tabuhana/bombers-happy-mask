// Whether Windows is set to show less movement: Settings, Accessibility, Visual effects, Animation effects off.

use std::cell::Cell;
use std::time::{Duration, Instant};

use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
use windows::core::BOOL;

// It is asked for in every frame, and hardly ever changes.
const ASKED_EVERY: Duration = Duration::from_secs(2);

thread_local! {
    static KNOWN: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
    // For the self-check, which doesn't touch what Windows is set to.
    static SAID: Cell<Option<bool>> = const { Cell::new(None) };
}

pub fn is_on() -> bool {
    if let Some(said) = SAID.get() {
        return said;
    }
    if let Some((is, _)) = KNOWN.get().filter(|(_, asked)| asked.elapsed() < ASKED_EVERY) {
        return is;
    }
    let mut moves = BOOL(1);
    let asked = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut moves).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    let is = asked.is_ok() && !moves.as_bool();
    KNOWN.set(Some((is, Instant::now())));
    is
}

pub fn say(is: Option<bool>) {
    SAID.set(is);
}
