//! Phone and touchscreen behaviour for Bellatrix, where a finger is delivered as a mouse
//! pointer and no native touch events necessarily reach egui.
use egui::Ui;
use std::{env, sync::OnceLock, time::Duration};

/// Whether this is a phone screen, where the pointer is a finger. The wrapper sets these
/// environment variables just like Altair's.
pub fn phone_screen() -> bool {
	static PHONE: OnceLock<bool> = OnceLock::new();
	*PHONE.get_or_init(|| {
		[
			"SEREIN_PHONE_MODE",
			"SEREIN_TOUCH_SCROLL",
			"ALTAIR_PHONE_MODE",
			"ALTAIR_TOUCH_SCROLL",
		]
		.iter()
		.any(|name| env::var_os(name).is_some())
	})
}

fn is_touch_event(event: &egui::Event) -> bool {
	matches!(event, egui::Event::Touch { .. })
}

fn touch_event(ui: &Ui) -> bool {
	ui.input(|input| input.events.iter().any(is_touch_event))
}

/// Whether the current interaction behaves like touch: phone mode, an active finger, or a
/// touchscreen that has delivered touch input. Hover toolbars and text dragging are suppressed.
pub fn touch_mode(ui: &Ui) -> bool {
	phone_screen()
		|| ui.input(|input| input.any_touches() || input.has_touch_screen())
		|| touch_event(ui)
}

/// Whether a drag should scroll instead of starting a row/folder drag. Held fingers and touch
/// move events count on a touchscreen; phone wrappers always take this path because Bellatrix
/// turns a finger into a mouse pointer.
pub fn touch_drag(ui: &Ui) -> bool {
	phone_screen() || ui.input(|input| input.any_touches()) || touch_event(ui)
}

/// Base scale on a phone before the user's reading zoom preference is applied.
pub fn base_zoom() -> f32 {
	if phone_screen() { 0.85 } else { 1.0 }
}

/// Picks the phone-sized budget on a phone and the desktop one everywhere else.
pub fn scaled(desktop: usize, phone: usize) -> usize {
	if phone_screen() { phone } else { desktop }
}

/// Picks the phone-sized duration on a phone and the desktop one everywhere else.
pub fn scaled_duration(desktop: Duration, phone: Duration) -> Duration {
	if phone_screen() { phone } else { desktop }
}
