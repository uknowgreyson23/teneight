# Badge305

Police patrol for GTA VI story mode. Pick up a shift from a small launcher, load in as an
officer and get your duty kit.

**Status: 0.0.1, early.** Right now it covers the start of a shift only:

- **Badge305.exe**: a launcher with a Go On Duty button. It finds the running game and links the
  Badge305 mods into it.
- **Badge305.Duty.asi**: "Loading your patrol officer...", then the ON DUTY banner.
- **Badge305.Loadout.asi**: a baton, a taser and a Glock, configurable in `Badge305.Loadout.toml`.

Callouts, traffic stops, backup and the rest are planned.

## Requirements

- Your own copy of the Xbox Series game, version 1.0.2.1 (`game_scarlett_master.exe`).
- A VIctory-based runtime to play it on Windows (VIctory, Darner, ...).

Badge305 doesn't touch game files or saves. Everything happens in memory while the game runs.

## Install

Download the release zip and extract the `Badge305` folder to `<game folder>\mods\Badge305\`.
Start the game, load into the story, run `Badge305.exe` and click **Go On Duty**.

## Building

Needs Rust (stable, MSVC toolchain) with the `x86_64-pc-windows-msvc` target.

```powershell
.\build.ps1            # builds into dist\Badge305
.\build.ps1 -Install   # and copies it into C:\Games\GTA6\Grand Theft Auto VI\mods\Badge305
```

Layout:

| Path | What |
| --- | --- |
| `launcher/` | Badge305.exe (Win32 window, links and hooks the mods into the running game) |
| `mods/duty/` | Badge305.Duty.asi |
| `mods/loadout/` | Badge305.Loadout.asi |
| `config/` | default settings and the player README |
| `third_party/zrox/` | the Z-ROX mod runtime and linker Badge305 is built on |

The `.asi` files are Z-ROX mods (freestanding DLLs with no imports and no entry point). The
launcher links them, plus any other mod DLLs in `<game folder>\mods`, into a copy of the game
file in memory and writes the result into the game process, the same way Z-ROX's injector does.

## License

GPL-3.0-or-later, like Z-ROX, which it includes under `third_party/zrox`.

Not affiliated with Rockstar Games, Take-Two, Microsoft, or the VIctory or Z-ROX projects.
