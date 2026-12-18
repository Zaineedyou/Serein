//! Pace callback batches into 20 ms packets without discarding normal speech.
use crate::Frame;
use std::sync::mpsc::Receiver;

/// Frames (20 ms each) every queue between the devices and the media loop holds: 960 ms,
/// so a thread that wakes late under load catches up instead of losing speech.
pub const QUEUE: usize = 48;

#[derive(Default)]
pub(crate) struct CapturePacer {
	// One frame of lookahead absorbs callback/worker jitter. The input channel
	// remains capped at 48 frames: at most 49 frames / 188,160 PCM bytes total.
	pending: Option<Frame>,
}

impl CapturePacer {
	/// Local detection while alone: consume audio without retaining it for transmission.
	pub fn preview(&mut self, input: &Receiver<Frame>) -> Option<Frame> {
		self.pending = None;
		let mut latest = None;
		for _ in 0..QUEUE {
			let Ok(frame) = input.try_recv() else {
				break;
			};
			latest = Some(frame);
		}
		latest
	}

	pub fn next(&mut self, input: &Receiver<Frame>, enabled: bool, stalled: bool) -> Option<Frame> {
		if !enabled || stalled {
			self.pending = None;
			for _ in 0..QUEUE {
				if input.try_recv().is_err() {
					break;
				}
			}
			return None;
		}
		let frame = self.pending.take();
		self.pending = input.try_recv().ok();
		frame
	}
}
