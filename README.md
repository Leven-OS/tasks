# Task manager

Shows what is running and how busy the computer is. Part of [Leven OS](https://github.com/Leven-OS).

## What it does
- Applications and processes, as a list or a tree, with search
- End a task; offers force quit when it does not respond; protects parts of the system
- Graphs of processor, memory, disk, network and graphics

## Layout
| Folder | Contents |
|---|---|
| `qml/` | window, sidebar, table, graphs |
| `src/` | bridge between QML and the core |
| `core/` | Rust: processes, cgroups, performance, ending tasks |

Translations are in `translations/` folders; texts in code are English.

## Depends on
[design](https://github.com/Leven-OS/design) (elements and colours), [platform](https://github.com/Leven-OS/platform) (build recipes).

## Build and test
Ubuntu 26.04 with Qt 6 and KF6.

```bash
cmake -S . -B build -G Ninja && ninja -C build && ctest --test-dir build
```
The shared parts are downloaded from Leven-OS. To use local copies, add `-DPARTS=<folder with design and platform>`.
Click tests that need the whole system are in [leven](https://github.com/Leven-OS/leven).

## Before you change it
Look and behaviour: [9. Design language of the apps](https://github.com/Leven-OS/docs/blob/main/docs/specification/09-app-language.md). Shared elements belong to `design`, no private copies here.

Licence: GPL-3.0-or-later.
