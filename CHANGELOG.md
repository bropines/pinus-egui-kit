# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Fixed

- Windows: a message handed to the running copy could arrive twice. The
  listener closed the pipe before the sender had read its `OK`, so the
  sender saw a failure and tried again. It now waits for the answer to be
  read first.

### Added

- `pinus-egui-kit-theme`, `pinus-egui-kit-platform` and `pinus-egui-kit`,
  taken out of [Glossa](https://github.com/bropines/glossa) 0.1.3: theme
  data with the Fluent and macOS presets, the system's accent and dark mode,
  backdrops, single instance, autostart, installed fonts, tray clicks, the
  egui style and the drawn title bar; and eframe 0.37.0 with its fixes.
- Linux: the accent colour and colour scheme from the XDG desktop portal
  (`org.freedesktop.appearance`), and `appearance::watch` for their changes.
- The Breeze (KDE) and Adwaita (GNOME) presets, and
  `appearance::native_preset`.
