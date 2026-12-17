//! Settings → Process Viewer: what Serein is using right now. Its own
//! process and any helpers it started (such as the embedded login browser),
//! with memory, processor use and threads for each, the last minute as
//! graphs, and a button that hands unused memory back to the system.
//!
//! Nothing is sampled unless the page is open; then once a second.

use crate::{design, i18n};
use diagnostics::ProcessInfo;
use egui::{
	Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2,
};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// How much history the graphs show: one sample a second.
const HISTORY: usize = 60;
const SAMPLE_EVERY: Duration = Duration::from_secs(1);
const WIDE_LAYOUT: f32 = 520.0;

#[derive(Default)]
pub struct Viewer {
	/// Serein first, then its helpers.
	processes: Vec<ProcessInfo>,
	/// Each process's share of the whole processor since the last sample, 0–100.
	cpu: HashMap<u32, f32>,
	sampled: Option<Instant>,
	/// Processor seconds per process at the last sample.
	cpu_before: HashMap<u32, f64>,
	/// Totals over the last minute: memory in MB, processor in percent.
	memory_history: VecDeque<f32>,
	cpu_history: VecDeque<f32>,
	/// What "Free unused memory" last gave back, and when.
	freed: Option<(i64, Instant)>,
	/// Working set before a requested handback, and when the button was pressed.
	trim_pending: Option<(u64, Instant)>,
}

impl Viewer {
	fn sample(&mut self) {
		let now = Instant::now();
		let elapsed = self
			.sampled
			.map(|at| now.saturating_duration_since(at).as_secs_f64());
		let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
		let processes = diagnostics::process_tree();
		let mut cpu = HashMap::new();
		if let Some(dt) = elapsed.filter(|dt| *dt > 0.05 && *dt <= 10.0) {
			for process in &processes {
				if let Some(before) = self.cpu_before.get(&process.pid) {
					cpu.insert(
						process.pid,
						(((process.cpu_seconds - before).max(0.0) / dt / cores) * 100.0) as f32,
					);
				}
			}
		}
		self.cpu_before = processes
			.iter()
			.map(|process| (process.pid, process.cpu_seconds))
			.collect();
		self.cpu = cpu;
		self.sampled = Some(now);
		for (history, value) in [
			(
				&mut self.memory_history,
				processes.iter().map(memory).sum::<u64>() as f32 / (1024.0 * 1024.0),
			),
			(&mut self.cpu_history, self.cpu.values().sum::<f32>()),
		] {
			history.push_back(value);
			while history.len() > HISTORY {
				history.pop_front();
			}
		}
		self.processes = processes;
	}

	/// Draws the page. Returns true when the owner asked to hand unused memory back.
	pub fn show(&mut self, ui: &mut Ui) -> bool {
		if self.sampled.is_none_or(|at| at.elapsed() >= SAMPLE_EVERY) {
			self.sample();
		}
		ui.ctx().request_repaint_after(SAMPLE_EVERY);
		let colors = design::palette(ui);
		let width = ui.available_width();
		let wide = width >= WIDE_LAYOUT;
		let gap = 10.0;
		let mut trim_requested = false;

		ui.spacing_mut().item_spacing.y = 10.0;
		ui.add(
			egui::Label::new(
				RichText::new(i18n::translate("process-viewer-description"))
					.size(13.0)
					.color(colors.muted),
			)
			.wrap(),
		);

		// ---- the four figures ----
		let total_memory: u64 = self.processes.iter().map(memory).sum();
		let total_in_ram: u64 = self.processes.iter().map(|p| p.working_set).sum();
		let total_cpu: f32 = self.cpu.values().sum();
		let threads: u32 = self.processes.iter().map(|p| p.threads).sum();
		let tiles = [
			(
				mb(total_memory),
				"process-viewer-memory",
				i18n::translate("process-viewer-memory-hint"),
			),
			(
				mb(total_in_ram),
				"process-viewer-in-ram",
				i18n::translate("process-viewer-in-ram-hint"),
			),
			(
				percent(total_cpu),
				"process-viewer-processor",
				i18n::translate("process-viewer-processor-hint"),
			),
			(
				threads.to_string(),
				"process-viewer-threads",
				i18n::translate("process-viewer-threads-hint"),
			),
		];
		let columns = if wide { 4 } else { 2 };
		let tile_width = ((width - gap * (columns as f32 - 1.0)) / columns as f32).max(80.0);
		for chunk in tiles.chunks(columns) {
			let (row, _) = ui.allocate_exact_size(vec2(width, 70.0), Sense::hover());
			for (column, (value, label_key, tip)) in chunk.iter().enumerate() {
				let rect = Rect::from_min_size(
					pos2(row.left() + (tile_width + gap) * column as f32, row.top()),
					vec2(tile_width, 70.0),
				);
				tile(ui, &colors, rect, value, &i18n::translate(label_key));
				let _ = ui
					.interact(
						rect,
						ui.id().with(("process-viewer-tile", label_key)),
						Sense::hover(),
					)
					.on_hover_text(tip);
			}
		}

		// ---- the last minute ----
		let memory_top = ceiling_for(
			self.memory_history.iter().copied().fold(0.0f32, f32::max),
			&[
				50.0, 100.0, 150.0, 200.0, 300.0, 400.0, 600.0, 800.0, 1200.0, 1600.0,
			],
		);
		let cpu_top = ceiling_for(
			self.cpu_history.iter().copied().fold(0.0f32, f32::max),
			&[5.0, 10.0, 25.0, 50.0, 100.0],
		);
		let memory_label = format!("{memory_top:.0} MB");
		let cpu_label = format!("{cpu_top:.0}%");
		let graph_width = if wide {
			(width - gap) * 0.5
		} else {
			width
		};
		if wide {
			let (row, _) = ui.allocate_exact_size(vec2(width, 118.0), Sense::hover());
			graph(
				ui,
				Rect::from_min_size(row.min, vec2(graph_width, 118.0)),
				"process-viewer-memory-last-minute",
				&self.memory_history,
				memory_top,
				memory_label.as_str(),
				colors.accent,
			);
			graph(
				ui,
				Rect::from_min_size(
					pos2(row.left() + graph_width + gap, row.top()),
					vec2(graph_width, 118.0),
				),
				"process-viewer-processor-last-minute",
				&self.cpu_history,
				cpu_top,
				cpu_label.as_str(),
				colors.positive,
			);
		} else {
			for (title, values, ceiling, top_label, color) in [
				(
					"process-viewer-memory-last-minute",
					&self.memory_history,
					memory_top,
					memory_label.as_str(),
					colors.accent,
				),
				(
					"process-viewer-processor-last-minute",
					&self.cpu_history,
					cpu_top,
					cpu_label.as_str(),
					colors.positive,
				),
			] {
				let (row, _) = ui.allocate_exact_size(vec2(width, 118.0), Sense::hover());
				graph(
					ui,
					row,
					title,
					values,
					ceiling,
					top_label,
					color,
				);
			}
		}
		// ---- the processes ----
		ui.label(
			design::semibold(ui, i18n::translate("process-viewer-processes"), 16.0)
				.color(colors.text_strong),
		);
		if self.processes.is_empty() {
			ui.label(
				RichText::new(i18n::translate("process-viewer-unavailable"))
					.size(13.0)
					.color(colors.muted),
			);
		} else if wide {
			self.process_table(ui, &colors, width);
		} else {
			self.process_list(ui, &colors, width);
		}

		// ---- Serein itself, in more detail ----
		if let Some(me) = self.processes.first() {
			ui.label(
				design::semibold(ui, i18n::translate("process-viewer-detail"), 16.0)
					.color(colors.text_strong),
			);
			let uptime = ui.input(|input| input.time).max(0.0) as u64;
			let uptime = if uptime >= 3600 {
				i18n::translate_args(
					"process-viewer-uptime-hm",
					&[
						("h", &(uptime / 3600).to_string()),
						("m", &(uptime % 3600 / 60).to_string()),
					],
				)
			} else if uptime >= 60 {
				i18n::translate_args(
					"process-viewer-uptime-ms",
					&[
						("m", &(uptime / 60).to_string()),
						("s", &(uptime % 60).to_string()),
					],
				)
			} else {
				i18n::translate_args(
					"process-viewer-uptime-s",
					&[("s", &uptime.to_string())],
				)
			};
			let rows = [
				(
					"process-viewer-reserved",
					mb(me.committed),
					i18n::translate("process-viewer-reserved-hint"),
				),
				(
					"process-viewer-peak",
					mb(me.peak_working_set),
					i18n::translate("process-viewer-peak-hint"),
				),
				(
					"process-viewer-cpu-time",
					format!("{:.1} s", me.cpu_seconds),
					i18n::translate("process-viewer-cpu-time-hint"),
				),
				(
					"process-viewer-handles",
					me.handles.to_string(),
					i18n::translate("process-viewer-handles-hint"),
				),
				("process-viewer-running-for", uptime, String::new()),
			];
			for (label_key, value, tip) in rows {
				let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
				let painter = ui.painter_at(rect);
				painter.text(
					pos2(rect.left() + 2.0, rect.center().y),
					Align2::LEFT_CENTER,
					i18n::translate(label_key),
					FontId::proportional(13.0),
					colors.text,
				);
				painter.text(
					pos2(rect.right() - 2.0, rect.center().y),
					Align2::RIGHT_CENTER,
					value,
					FontId::new(13.0, design::medium_family(ui.ctx())),
					colors.text_strong,
				);
				painter.hline(
					rect.x_range(),
					rect.bottom(),
					Stroke::new(1.0, colors.border),
				);
				if !tip.is_empty() {
					let _ = response.on_hover_text(tip);
				}
			}
		}

		// ---- hand memory back ----
		let mut clicked = false;
		ui.horizontal_wrapped(|ui| {
			if design::button(ui, "process-viewer-free-memory", design::ButtonKind::Outline)
				.clicked()
			{
				clicked = true;
			}
			if let Some((freed, _)) = self
				.freed
				.filter(|(_, at)| at.elapsed() < Duration::from_secs(8))
			{
				let text = if freed > 0 {
					i18n::translate_args(
						"process-viewer-freed",
						&[("freed", &freed.to_string())],
					)
				} else {
					i18n::translate("process-viewer-nothing-freed")
				};
				ui.label(RichText::new(text).size(13.0).color(colors.muted));
			} else if self.trim_pending.is_some() {
				ui.label(
					RichText::new(i18n::translate("process-viewer-requested"))
						.size(13.0)
						.color(colors.muted),
				);
			}
		});
		ui.add(
			egui::Label::new(
				RichText::new(i18n::translate("process-viewer-free-memory-hint"))
					.size(12.0)
					.color(colors.muted),
			)
			.wrap(),
		);
		if clicked {
			self.trim_pending = Some((diagnostics::working_set_bytes(), Instant::now()));
			self.freed = None;
			trim_requested = true;
			ui.ctx().request_repaint_after(Duration::from_millis(200));
		}
		if let Some((before, at)) = self.trim_pending {
			if at.elapsed() >= Duration::from_millis(450) {
				self.trim_pending = None;
				self.sample();
				let after = diagnostics::working_set_bytes();
				self.freed = Some((before as i64 - after as i64, Instant::now()));
			} else {
				ui.ctx().request_repaint_after(Duration::from_millis(200));
			}
		}
		trim_requested
	}

	fn process_table(&self, ui: &mut Ui, colors: &design::Palette, width: f32) {
		let columns = [
			("process-viewer-pid", 64.0),
			("process-viewer-processor", 82.0),
			("process-viewer-memory", 88.0),
			("process-viewer-threads", 64.0),
		];
		let figures: f32 = columns.iter().map(|(_, width)| *width).sum();
		let (head, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
		let painter = ui.painter_at(head);
		painter.text(
			pos2(head.left() + 8.0, head.center().y),
			Align2::LEFT_CENTER,
			i18n::translate("process-viewer-name"),
			FontId::new(11.5, design::semibold_family(ui.ctx())),
			colors.muted,
		);
		let mut x = head.right() - 8.0 - figures;
		for (key, column_width) in columns {
			x += column_width;
			painter.text(
				pos2(x, head.center().y),
				Align2::RIGHT_CENTER,
				i18n::translate(key),
				FontId::new(11.5, design::semibold_family(ui.ctx())),
				colors.muted,
			);
		}
		painter.hline(
			head.x_range(),
			head.bottom(),
			Stroke::new(1.0, colors.border),
		);
		for (index, process) in self.processes.iter().enumerate() {
			let (row, response) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
			if response.hovered() {
				ui.painter().rect_filled(row, 6.0, colors.hover);
			}
			let indent = if index == 0 { 0.0 } else { 16.0 };
			let name_rect = Rect::from_min_max(
				row.min,
				pos2(row.right() - 8.0 - figures - 6.0, row.bottom()),
			);
			let name = self.describe(process, index == 0);
			ui.painter_at(name_rect).text(
				pos2(row.left() + 8.0 + indent, row.center().y),
				Align2::LEFT_CENTER,
				name,
				FontId::new(14.0, design::medium_family(ui.ctx())),
				if index == 0 {
					colors.text_strong
				} else {
					colors.text
				},
			);
			let cells = [
				process.pid.to_string(),
				self.cpu.get(&process.pid).map_or_else(
					|| "–".to_owned(),
					|value| percent(*value),
				),
				mb(memory(process)),
				process.threads.to_string(),
			];
			let mut x = row.right() - 8.0 - figures;
			for ((_, column_width), text) in columns.iter().zip(cells) {
				x += column_width;
				ui.painter().text(
					pos2(x, row.center().y),
					Align2::RIGHT_CENTER,
					text,
					FontId::proportional(13.0),
					colors.text,
				);
			}
			let _ = response.on_hover_text(self.tooltip(process));
			ui.painter().hline(
				row.x_range(),
				row.bottom(),
				Stroke::new(1.0, colors.border),
			);
		}
	}

	fn process_list(&self, ui: &mut Ui, colors: &design::Palette, width: f32) {
		for (index, process) in self.processes.iter().enumerate() {
			let (row, response) = ui.allocate_exact_size(vec2(width, 48.0), Sense::hover());
			if response.hovered() {
				ui.painter().rect_filled(row, 6.0, colors.hover);
			}
			let indent = if index == 0 { 0.0 } else { 14.0 };
			let name = self.describe(process, index == 0);
			let name_rect = Rect::from_min_max(
				row.min,
				pos2(row.right() - 94.0, row.bottom()),
			);
			ui.painter_at(name_rect).text(
				pos2(row.left() + 4.0 + indent, row.center().y - 8.0),
				Align2::LEFT_CENTER,
				name,
				FontId::new(14.0, design::medium_family(ui.ctx())),
				if index == 0 {
					colors.text_strong
				} else {
					colors.text
				},
			);
			ui.painter_at(name_rect).text(
				pos2(row.left() + 4.0 + indent, row.center().y + 9.0),
				Align2::LEFT_CENTER,
				i18n::translate_args(
					"process-viewer-pid-threads",
					&[
						("pid", &process.pid.to_string()),
						("threads", &process.threads.to_string()),
					],
				),
				FontId::proportional(11.0),
				colors.muted,
			);
			ui.painter().text(
				pos2(row.right() - 2.0, row.center().y - 8.0),
				Align2::RIGHT_CENTER,
				mb(memory(process)),
				FontId::new(13.0, design::medium_family(ui.ctx())),
				colors.text,
			);
			ui.painter().text(
				pos2(row.right() - 2.0, row.center().y + 9.0),
				Align2::RIGHT_CENTER,
				self.cpu.get(&process.pid).map_or_else(
					|| "–".to_owned(),
					|value| percent(*value),
				),
				FontId::proportional(11.5),
				colors.positive,
			);
			let _ = response.on_hover_text(self.tooltip(process));
			ui.painter().hline(
				row.x_range(),
				row.bottom(),
				Stroke::new(1.0, colors.border),
			);
		}
	}

	fn describe(&self, process: &ProcessInfo, main: bool) -> String {
		if main {
			return i18n::translate("process-viewer-serein");
		}
		let lower = process.name.to_ascii_lowercase();
		if lower.contains("webkit") || lower.contains("serein") {
			i18n::translate("process-viewer-helper")
		} else if process.name.is_empty() {
			"–".to_owned()
		} else {
			process.name.clone()
		}
	}

	fn tooltip(&self, process: &ProcessInfo) -> String {
		i18n::translate_args(
			"process-viewer-tooltip",
			&[
				("name", &process.name),
				("shared", &mb(process.working_set)),
				("commit", &mb(process.committed)),
				("handles", &process.handles.to_string()),
			],
		)
	}
}

/// A process's memory as the system's monitor counts it, or all of its pages in RAM where the
/// platform does not separate them.
fn memory(process: &ProcessInfo) -> u64 {
	process
		.private_working_set
		.unwrap_or(process.working_set)
}

fn mb(bytes: u64) -> String {
	let value = bytes as f64 / (1024.0 * 1024.0);
	if value >= 100.0 {
		format!("{value:.0} MB")
	} else {
		format!("{value:.1} MB")
	}
}

fn percent(value: f32) -> String {
	if value < 0.05 {
		"0%".into()
	} else if value < 10.0 {
		format!("{value:.1}%")
	} else {
		format!("{value:.0}%")
	}
}

fn tile(ui: &Ui, colors: &design::Palette, rect: Rect, value: &str, label: &str) {
	let painter = ui.painter_at(rect);
	painter.rect(
		rect,
		8.0,
		colors.raised,
		Stroke::new(1.0, colors.border),
		egui::StrokeKind::Inside,
	);
	painter.text(
		pos2(rect.left() + 12.0, rect.top() + 24.0),
		Align2::LEFT_CENTER,
		value,
		FontId::new(20.0, design::semibold_family(ui.ctx())),
		colors.text_strong,
	);
	painter.text(
		pos2(rect.left() + 12.0, rect.top() + 49.0),
		Align2::LEFT_CENTER,
		label,
		FontId::new(11.5, design::medium_family(ui.ctx())),
		colors.muted,
	);
}

fn graph(
	ui: &mut Ui,
	rect: Rect,
	title_key: &str,
	values: &VecDeque<f32>,
	ceiling: f32,
	top_label: &str,
	color: Color32,
) {
	let colors = design::palette(ui);
	let painter = ui.painter_at(rect);
	painter.rect(
		rect,
		8.0,
		colors.raised,
		Stroke::new(1.0, colors.border),
		egui::StrokeKind::Inside,
	);
	painter.text(
		pos2(rect.left() + 12.0, rect.top() + 15.0),
		Align2::LEFT_CENTER,
		i18n::translate(title_key),
		FontId::new(12.0, design::medium_family(ui.ctx())),
		colors.muted,
	);
	painter.text(
		pos2(rect.right() - 12.0, rect.top() + 15.0),
		Align2::RIGHT_CENTER,
		top_label,
		FontId::proportional(11.0),
		colors.muted,
	);
	let plot = Rect::from_min_max(
		pos2(rect.left() + 12.0, rect.top() + 28.0),
		pos2(rect.right() - 12.0, rect.bottom() - 10.0),
	);
	painter.hline(
		plot.x_range(),
		plot.bottom(),
		Stroke::new(1.0, colors.border),
	);
	if values.len() < 2 {
		return;
	}
	let step = plot.width() / (HISTORY - 1) as f32;
	let first = plot.right() - step * (values.len() - 1) as f32;
	let points: Vec<Pos2> = values
		.iter()
		.enumerate()
		.map(|(index, value)| {
			pos2(
				first + step * index as f32,
				plot.bottom()
					- (value / ceiling.max(0.001)).clamp(0.0, 1.0) * plot.height(),
			)
		})
		.collect();
	let fill = color.gamma_multiply(0.18);
	for pair in points.windows(2) {
		painter.add(Shape::convex_polygon(
			vec![
				pair[0],
				pair[1],
				pos2(pair[1].x, plot.bottom()),
				pos2(pair[0].x, plot.bottom()),
			],
			fill,
			Stroke::NONE,
		));
	}
	painter.add(Shape::line(points, Stroke::new(1.5, color)));
}

fn ceiling_for(peak: f32, steps: &[f32]) -> f32 {
	steps
		.iter()
		.copied()
		.find(|step| *step >= peak * 1.15)
		.unwrap_or_else(|| (peak * 1.25 / 100.0).ceil() * 100.0)
}
