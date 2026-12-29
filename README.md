# Task Manager (`Leven-OS/tasks`)

Task Manager for [Leven OS](https://github.com/Leven-OS), designed for ordinary people rather than system administrators. It helps answer two everyday questions — **"How do I close a frozen app?"** and **"Why is my computer slow?"** — without exposing raw system internals by default.

Licensed under **GPL-3.0-or-later**.

![Tasks](docs/screenshot.png)

## Screenshots

> **Note:** These previews are captured from the approved design prototype (`Leven-OS/docs#5`) and will be replaced with live Wayland captures after building in the test environment.

### Applications (default view — dark & light)

![Applications view in dark theme](docs/screenshots/applications-dark.png)

![Applications view in light theme](docs/screenshots/applications-light.png)

### Performance

![Performance view in dark theme](docs/screenshots/performance-dark.png)

### Processes

![Processes view in dark theme](docs/screenshots/processes-dark.png)

## Features

- **Applications (default view):**
  - Plain-language status card at the top that identifies bottlenecks (processor, single busy core, memory pressure, disk) and offers a **Show it** button to jump straight to the culprit.
  - Minimal default columns (**Name**, **Processor**, **Memory**) so the table stays readable on small and 150%-scaled screens.
  - Click **Details** (or double-click an app) for process count, disk activity, and a shortcut to view only that app's processes.
  - **System and background** is grouped into a single non-terminable row at the bottom with an explanation of why it cannot be ended.
- **Performance:**
  - Compact resource selector cards with icons for **Processor**, **Memory**, **Disk**, **Network**, and **Graphics** (when available), paired with plain-language status words (*Calm / Working / High*, *Enough / Running low*, *Connected / Offline*).
  - One large, readable live graph for the selected component, an optional **Show individual cores** toggle for the processor, and clear hardware details below.
- **Processes:**
  - Flat **List** and hierarchical **Tree** views, instant search (`Ctrl+F`), per-app filtering, and app icons for processes belonging to an application (neutral system glyph for background/system processes).
  - Automatically hides secondary technical columns (**PID**, **User**, **Command**) on narrow or heavily scaled windows.
- **Safety & system protection:**
  - Ending an app or process sends `SIGTERM` first (allowing apps to save state) and only offers **Force quit** (`SIGKILL`) if it stops responding after 5 seconds.
  - Uses Linux `pidfd` and process start-time verification to guard against PID reuse races.
  - Critical desktop/system processes (`systemd`, `kwin_wayland`, `leven-shell`, `dbus`, `pipewire`, etc.), other users' processes, and Task Manager itself are protected in both the UI and the Rust core.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+1`, `Ctrl+2`, `Ctrl+3` | Switch between Applications, Performance, and Processes |
| `Ctrl+F` | Search applications or processes |
| `Enter` | Open or close Details for the selected application |
| `Del` | End the selected application or process |
| `Esc` | Clear search, close Details, or clear selection |
| `Ctrl+W`, `Ctrl+Q` | Close Task Manager |

## Architecture

- `core/` — Rust library with no Qt or root requirement; reads `/proc` and `/sys`, groups processes into `.desktop` apps via systemd cgroups, monitors PSI pressure, and handles safe termination.
- `src/` — Thin C++ / `cxx` bridge exposing `Jobs` and `List` models to QML.
- `qml/` — Qt 6 / QML UI built exclusively with shared components and tokens from [`Leven-OS/design`](https://github.com/Leven-OS/design).
- `translations/` — English source strings with Czech translations (`tasks_cs.ts`).

## Install
Ubuntu 26.04. Download `leven-tasks` from [Releases](https://github.com/Leven-OS/tasks/releases) and `leven-design` from [design](https://github.com/Leven-OS/design/releases), then:

```bash
sudo apt install ./leven-design_*.deb ./leven-tasks_*.deb
```

Flatpak: no: a sandbox hides the processes it should show.

## Build and test

```bash
cmake -S . -B build -G Ninja && ninja -C build && ctest --test-dir build
```

Shared parts (`platform` and `design`) are fetched from `Leven-OS`; pass `-DPARTS=<folder>` to use local checkouts side by side.
