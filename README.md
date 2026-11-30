# pinus-egui-kit

Make an [egui](https://github.com/emilk/egui) desktop application look at
home on Windows 11, macOS, KDE Plasma and GNOME, and fit into the desktop
around it. Taken out of [Glossa](https://github.com/bropines/glossa).

egui draws every widget itself, so this is a likeness, not native widgets:
the desktop's colours, accent, radii, sizes, shadows and scroll bars.

| crate | what | depends on |
|---|---|---|
| `pinus-egui-kit-theme` | Themes as plain data: colours, accent shades, backdrop kinds; the Fluent, macOS, Breeze and Adwaita presets, dark and light. Optional `serde`. | nothing |
| `pinus-egui-kit-platform` | The system's accent and dark mode, dark or light system menus, backdrops (Mica, Acrylic, vibrancy, KWin blur), finding and rounding your own windows, Snap Layouts, single instance with a hand-over channel, autostart, installed fonts, tray clicks. | the OS, no GUI toolkit |
| `pinus-egui-kit` | A theme applied to egui, and a drawn title bar with resize edges for undecorated windows. Re-exports the other two. | egui 0.37 |
| `third_party/eframe` | eframe 0.37.0 with fixes for tray applications, backdrops and screenshots ([what and why](third_party/README.md)). | |

What each system supports is in the table at the top of
[`crates/platform/src/lib.rs`](crates/platform/src/lib.rs).

## Use

It is not on crates.io. Pin one revision for the kit and for eframe:

```toml
[dependencies]
pinus-egui-kit = { git = "https://github.com/bropines/pinus-egui-kit", rev = "…" }

[patch.crates-io]
eframe = { git = "https://github.com/bropines/pinus-egui-kit", rev = "…" }
```

The `[patch]` goes into your workspace's top `Cargo.toml`; Cargo ignores it
anywhere else.

```rust
use pinus_egui_kit::{platform::appearance, style};

let dark = appearance::system_prefers_dark().unwrap_or(true);
let mut theme = appearance::native_preset().theme(dark);
theme.resolve_system_accent(appearance::system_accent().as_ref());
style::apply(&cc.egui_ctx, &theme, &style::Options::default());
```

- **Fonts** are yours to load: `theme.fonts` names them and
  `platform::fonts::find_family` finds the files (slow the first time, so on
  a worker thread).
- **Backdrops** need a transparent window. Call
  `platform::backdrop::apply`, and `Theme::apply_backdrop` before
  `style::apply`.
- **Linux** reads the accent and the colour scheme from the desktop portal
  (`org.freedesktop.appearance`; the accent needs Plasma 6 or GNOME 47). The
  first read waits at most 250 ms for it; `appearance::watch` reports later
  answers and changes.
- **Single instance and autostart** take your application's names
  (`instance::Id`, `autostart::App`). Those names end up in the user's
  system, so keep them the same between versions.

## Try it

```bash
cargo run --example gallery -- --preset breeze --light
```

```bash
cargo run --example backdrop
```

## Status

Windows and macOS code is what Glossa ships. The Linux code is checked and
tested by machine only: the portal, the Breeze and Adwaita presets and KWin's
blur have not been tried on a real desktop, nor compared side by side with
KDE or GNOME applications.

## Licence

MIT or Apache-2.0, at your option ([MIT](LICENSE-MIT),
[Apache-2.0](LICENSE-APACHE)). See [NOTICE](NOTICE) for what comes from
elsewhere.
