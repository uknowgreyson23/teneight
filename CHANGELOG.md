# Changelog

## v0.0.4

The project is now called **TenEight** (10-8: "in service" on the police radio). It was Badge305
up to v0.0.3. Every file is renamed (`TenEight.exe`, `TenEight.*.asi`, `TenEight.*.toml`) and it
installs to `<game folder>\mods\TenEight\`. Versions are written with a v everywhere now.

- **Uniform** (`TenEight.Uniform.asi`): O next to a police officer copies their look (their
  model and every piece of their uniform) and changes you into it. It's saved, so every shift
  after that starts in uniform. Ctrl+O on and off; going off duty gives you your character back.
  `mode = "clothes"` keeps your character and only puts the uniform on.
- **Backup** (`TenEight.Backup.asi`): B calls two officers in your uniform, armed, with blips.
  They walk with you, ride with you and fight anyone who goes for you. B again sends them off.
- **Duty**: the police leave you alone while you're on duty. F10 ends the shift and starts it
  again. The banner shows the version.
- **Loadout**: waits until you're in uniform (changing models leaves the old body's weapons
  behind).
- **Launcher**: an icon, version details in the file's properties, the version in the title.
- New files: `TenEight.Duty.toml`, `TenEight.Uniform.toml`, `TenEight.Backup.toml`,
  `CHANGELOG.txt`, `VERSION.txt`; in the repository `docs/` and `tools/make-icon.ps1`.

## v0.0.3

- **Patrol car** (K): your car next to you with a map blip, brought back when you've left it.
- **Stop and detain** (U, L): stop someone, detain them, put them in the back of a car, let
  them go. Some run.

## v0.0.2

- **ID check** (I): the person's Leonida driver license, the game's own card with their details
  printed on. `Make-IdCard.ps1` makes the card from your copy of the game.

## v0.0.1

- The launcher with Go On Duty, "Loading your patrol officer...", ON DUTY, and the duty kit
  (baton, taser, Glock).
