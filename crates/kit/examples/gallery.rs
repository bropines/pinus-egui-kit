//! egui's widgets in each preset, with the system's accent.
//!
//! ```text
//! cargo run --example gallery -- [options]
//!   --preset P         fluent, mac, breeze or adwaita (default: this desktop's)
//!   --dark, --light    the variant (default: the system's)
//!   --own-accent       the preset's accent instead of the system's
//!   --frame            draw the title bar (`chrome`)
//!   --screenshot FILE  save a PNG of the window and exit
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use eframe::egui::{self, ViewportCommand};
use pinus_egui_kit::platform::appearance;
use pinus_egui_kit::style::{self, color32, Options};
use pinus_egui_kit::theme::{Preset, Theme, WidgetState};
use pinus_egui_kit::{chrome, platform};

const TITLE: &str = "pinus-egui-kit gallery";

struct Gallery {
    preset: Preset,
    dark: bool,
    own_accent: bool,
    frame: bool,
    screenshot: Option<String>,
    frames: u32,
    theme: Theme,
    /// The system's accent or scheme changed.
    changed: Arc<AtomicBool>,
    checked: bool,
    value: f32,
    text: String,
}

impl Gallery {
    fn restyle(&mut self, ctx: &egui::Context) {
        self.theme = self.preset.theme(self.dark);
        if !self.own_accent {
            self.theme.resolve_system_accent(appearance::system_accent().as_ref());
        }
        style::apply(ctx, &self.theme, &Options::default());
    }

    fn widgets(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            for p in Preset::ALL {
                changed |= ui.selectable_value(&mut self.preset, p, format!("{p:?}")).changed();
            }
            changed |= ui.checkbox(&mut self.dark, "Dark").changed();
        });
        ui.separator();
        ui.heading(&self.theme.name);
        ui.label("Body text, as in a settings page.");
        ui.weak("A hint under a setting.");
        ui.hyperlink_to("A link", "https://github.com/bropines/pinus-egui-kit");
        ui.horizontal(|ui| {
            let _ = ui.button("Button");
            let primary = self.theme.primary_button(WidgetState::Normal);
            let text = egui::RichText::new("Primary").color(color32(primary.text));
            let _ = ui.add(egui::Button::new(text).fill(color32(primary.back)));
            ui.add_enabled(false, egui::Button::new("Disabled"));
            ui.checkbox(&mut self.checked, "Check box");
            ui.radio_value(&mut self.checked, true, "Radio");
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.text).desired_width(160.0));
            ui.add(egui::Slider::new(&mut self.value, 0.0..=100.0));
            egui::ComboBox::from_id_salt("combo").selected_text("Combo box").show_ui(ui, |ui| {
                for i in 1..=3 {
                    let _ = ui.selectable_label(i == 1, format!("Item {i}"));
                }
            });
        });
        egui::Frame::group(ui.style()).fill(ui.visuals().faint_bg_color).show(ui, |ui| {
            ui.colored_label(color32(self.theme.success), "Connected");
            ui.colored_label(color32(self.theme.warning), "Key expires soon");
            ui.colored_label(color32(self.theme.error), "Not reachable");
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for i in 1..=30 {
                ui.label(format!("Row {i}"));
            }
        });
        if changed {
            self.restyle(ui.ctx());
        }
    }

    fn take_screenshot(&mut self, ctx: &egui::Context, path: &str) {
        self.frames += 1;
        if self.frames == 10 {
            let (path, done) = (path.to_owned(), ctx.clone());
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |shot| {
                let [w, h] = shot.size;
                let rgba: Vec<u8> = shot.pixels.iter().flat_map(|p| p.to_array()).collect();
                match image::save_buffer(&path, &rgba, w as u32, h as u32, image::ExtendedColorType::Rgba8) {
                    Ok(()) => println!("{path}"),
                    Err(e) => eprintln!("{path}: {e}"),
                }
                done.send_viewport_cmd(ViewportCommand::Close);
            })));
        }
        ctx.request_repaint();
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.changed.swap(false, Ordering::Relaxed) {
            self.dark = appearance::system_prefers_dark().unwrap_or(self.dark);
            self.restyle(ui.ctx());
        }
        if self.frame {
            if self.frames == 0 && self.screenshot.is_none() {
                self.frames = 1;
                let border = self.theme.window.border;
                if let Err(e) = platform::backdrop::style_frame_of(frame, Some((border.r, border.g, border.b))) {
                    eprintln!("window frame: {e}");
                }
            }
            chrome::frame(ui, &self.theme, &Options::default(), &chrome::Caption::new(TITLE));
        }
        egui::CentralPanel::default().show(ui, |ui| self.widgets(ui));
        if let Some(path) = self.screenshot.clone() {
            self.take_screenshot(&ui.ctx().clone(), &path);
        }
    }
}

fn main() -> eframe::Result {
    let mut g = Gallery {
        preset: appearance::native_preset(),
        dark: appearance::system_prefers_dark().unwrap_or(true),
        own_accent: false,
        frame: false,
        screenshot: None,
        frames: 0,
        theme: Preset::Fluent.theme(true),
        changed: Arc::default(),
        checked: true,
        value: 40.0,
        text: "Text field".into(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--preset" => {
                let name = args.next().unwrap_or_default();
                match Preset::ALL.into_iter().find(|p| format!("{p:?}").eq_ignore_ascii_case(&name)) {
                    Some(p) => g.preset = p,
                    None => eprintln!("unknown preset {name:?}"),
                }
            }
            "--dark" => g.dark = true,
            "--light" => g.dark = false,
            "--own-accent" => g.own_accent = true,
            "--frame" => g.frame = true,
            "--screenshot" => g.screenshot = args.next(),
            other => eprintln!("unknown argument {other:?}"),
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size([620.0, 480.0])
            .with_decorations(!g.frame),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            g.restyle(&cc.egui_ctx);
            // Linux: follow the desktop's accent and scheme as they change.
            let (ctx, changed) = (cc.egui_ctx.clone(), g.changed.clone());
            appearance::watch(move || {
                changed.store(true, Ordering::Relaxed);
                ctx.request_repaint();
            });
            Ok(Box::new(g))
        }),
    )
}
