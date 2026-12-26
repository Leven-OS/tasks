# tasks

Task manager. Part of [Leven OS](https://github.com/Leven-OS). GPL-3.0-or-later.

```bash
cmake -S . -B build -G Ninja && ninja -C build && ctest --test-dir build
```
Shared parts are fetched from Leven-OS; `-DPARTS=<folder>` uses local copies.
