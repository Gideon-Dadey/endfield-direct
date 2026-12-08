# endfield-direct

Start *Arknights: Endfield* without opening the launcher window.

The program creates the official `Games.exe` in a suspended state and runs `Endfield.exe` as its child. The game still sees that official starter as its parent, so the launcher check passes and the launcher interface stays closed.

## Usage

### Executable

```text
endfield-direct.exe [-- <game_args...>]
endfield-direct.exe <starter_path> <game_path> [-- <game_args...>]
```

When both paths are omitted, saved locations are read from the registry. If they are missing or no longer valid, a file dialog asks for them and stores the choice under `HKCU\Software\endfield-direct`.

- **`<starter_path> <game_path>`**: Paths given on the command line. Each one may be an `.exe` file or a directory.
- **`-- <game_args...>`**: Copied through to `Endfield.exe` unchanged.

### Library

#### Rust (`rlib`)

```rust
use std::ffi::OsStr;

let exit_code = endfield_direct::launch(
    r"C:\Program Files\Hypergryph Launcher",
    r"D:\Games\Arknights Endfield",
    Some(OsStr::new("-launcher_lang=zh-cn -force-d3d11")),
)?;
```

#### C (`staticlib`)

See [`include/endfield_direct.h`](include/endfield_direct.h):

```c
#include "endfield_direct.h"

uint32_t exit_code = 0;
int32_t rc = endfield_direct_launch(
    "C:\\Program Files\\Hypergryph Launcher",
    "D:\\Games\\Arknights Endfield",
    "-launcher_lang=zh-cn -force-d3d11",
    &exit_code
);
```

## Common launch arguments

With no arguments, `Endfield.exe` uses Vulkan and the system locale. These flags change that:

| Flag | Description |
| --- | --- |
| `-launcher_lang=<lang>` | Game language (`zh-cn`, `zh-tw`, `en-us`, `ja-jp`, `ko-kr`) |
| `-force-d3d11` | Use Direct3D 11 instead of Vulkan |
| `-BeyondGameDeepProfiler` | Turn on deep profiler diagnostics |
| `-launcher_sub_channel=<id>` | Launcher sub-channel id |
| `-tracking_code="<code_str>"` | Launcher tracking code |
| `-wid=<hwnd>` | Parent launcher window handle, the same value the official launcher passes |

## Build

```bash
cargo build-all
```

Release files are written to `target/x86_64-pc-windows-gnu/release/`:

- `libendfield_direct.rlib`
- `libendfield_direct.a`
- `endfield-direct.exe`

# Credits

[LLauncher](https://github.com/AugustLigh/LLauncher) — original implementation.

This project is distributed under the MIT license. See [LICENSE](LICENSE). Copyright (c) 2026 Aliorpse.
