# TenEight

Police patrol for GTA VI story mode. Pick up a shift from a small launcher, change into a
uniform, get your kit and your car, and work the street: stop people, check their ID, detain
them, call backup.

10-8 is radio code for "in service". Up to v0.0.3 this was called Badge305.

**Status: v0.3.1, early.** What's in it:

| Part | Key | What it does |
| --- | --- | --- |
| `TenEight.exe` | | The launcher, a patrol sign-in sheet: your name, rank, badge number and signature for your VCPD ID, and Go on duty, which finds the running game and links the parts into it. |
| `TenEight.Duty.asi` | F10 | "Loading your patrol officer...", ON DUTY. The police leave you alone on duty. F10 ends the shift and starts it again. |
| `TenEight.Uniform.asi` | O, Ctrl+O | O near a police officer (80 m) copies their uniform (model and clothes) and puts you in it; every shift after starts in it. |
| `TenEight.Loadout.asi` | | Baton, taser and Glock, once you're in uniform. |
| `TenEight.Patrol.asi` | K | Your patrol car, parked on the road with a blip; it copies a real police car once one drives past. |
| `TenEight.IdCheck.asi` | I, Shift+I | The person's driver license on screen, filled in and signed, with their record check under it. Hold I to turn it over. Shift+I shows your own VCPD ID. |
| `TenEight.Detain.asi` | U, L | Stop someone (hands up), arrest them the way the game's police do (handcuffs; they walk behind you), tackle anyone who runs, put them in the back of the car, let them go. |
| `TenEight.Backup.asi` | B | Two officers in your uniform, armed. They stay with you and fight for you. |
| `TenEight.ELS.asi` | J, G, 1-5, N, P | Emergency lights and sirens: light stages, flash patterns, wig-wag headlights, cruise, takedown and scene lights, wail / yelp / phaser / hi-lo and an air horn, traffic pulling over, a control panel. |
| `TenEight.Cad.asi` | Ctrl+M | The CAD link: your unit and everything you do, live in Spillman CAD (calls opened and closed for your stops, ID checks, citations and arrests; your unit on the map; calls dispatched to you set your waypoint). |
| `TenEight.Traffic.asi` | T, V, Shift+V | Traffic stops: T behind a car pulls it over to the shoulder. Walk up, check their license, order them out; V writes an eSummons-style citation under the Florida Statutes, Shift+V a written warning. Some floor it. |

Callouts, a radio and booking at the station are planned. See
[CHANGELOG.md](CHANGELOG.md) for what changed in each version.

## The launcher

TenEight.exe is the sign-in sheet for your shift. Put in your name, rank and badge number and
sign with the mouse: that's what goes on your VCPD ID card in the game (Shift+I), and the card
next to the form shows it as you go. Then start the game and click Go on duty.

![The TenEight launcher](docs/screenshots/launcher.png)

## Arrests

U next to someone stops them: they put their hands up and wait. U again and they're under
arrest: you do what the game's police do to Jason (grab them, take them to the ground, knee in
the back, cuffs), and they walk a step behind you from then on, hands cuffed behind them.
U next to a car puts them in the back, and L lets them go (cuffs off). Anyone who runs, whether
from a stop or just legging it past you, gets tackled: catch up and press U.

Aiming a gun at someone (up to 30 m) brings up a DETAIN (U) prompt above the game's own
prompts. U then stops whoever you're aiming at, and at gunpoint nobody runs.

## The CAD

TenEight links GTA VI to Spillman CAD 6.3 (Personal), the CAD you run beside the game. It isn't
part of TenEight; TenEight talks to the copy you have installed.

- Go on duty and your unit logs on in the CAD. It moves on the CAD's map as you drive.
- Pull a car over and a TRAFFIC STOP call opens with you on scene. The ID check goes into it
  (with any warrant), and so do the citation number and amount. The call closes with the right
  disposition (CIT, WARN).
- Stop someone on foot and a SUSPICIOUS call opens. The ID check, the cuffs, the back seat and
  the release go into it, and it closes as ARR or ADV. Runners, tackles and backup are noted too.
- Dispatch a call with a location to your unit in the CAD and the game sets your waypoint there
  and tells you what it is.
- The CAD's maps show Vice City. Your positions are placed on Miami, since Leonida is Florida.
  Export the game's map as `cad\vice_city_map.png`, set `map_world` in `TenEight.Cad.toml` (Ctrl+M
  in the game reads positions), and the map becomes the game's own.

How it fits together:
- `TenEight.Cad.asi` in the game writes your unit and what happens.
- TenEight.exe passes that on at `http://127.0.0.1:8190`, on this PC only.
- A small script in the CAD's pages, added by setup or `cad\Link-SpillmanCAD.ps1`, turns it into
  the CAD's own actions.

Close TenEight.exe and the CAD works as it always did. `Link-SpillmanCAD.ps1 -Remove` takes the
script out again.

## Lights and sirens

ELS for your police car, in the spirit of ELS-V on GTA V:

- **J** steps through the light stages: 1 the amber traffic advisor across the back, 2 the red
  and blue on the light bar, 3 everything flashing hard with the headlights wig-wagging.
- **G** turns the siren on. **1** to **4** pick wail, yelp, phaser or hi-lo, and holding **5**
  sounds the air horn.
- **N** changes the flash pattern: alternate, quad flash, sweep, strobe, wig-wag.
- **Comma**, **Period** and **Minus** add cruise lights, takedowns and scene lights.
- With the siren on, the cars ahead pull over to the right. A control panel at the bottom of the
  screen shows what's on (**P** hides it).

The game's own siren isn't something a mod can switch yet, so the lights are drawn into the
world every frame and the siren tones are made by TenEight itself and played through Windows.

## Traffic stops

Pull up behind a car and press T. The driver pulls onto the shoulder a little way ahead, stops
and turns the engine off. Walk up to the window: I asks for their license (and runs the record
check), T orders them out of the car, where they stand with their hands up, and U from there
detains them. V writes them a citation, Shift+V a written warning, and they get back in and
drive on. Now and then a driver floors it instead of stopping: catch them, and T once the car
has stopped (they're cited for fleeing).

The citation is written the way [eSummons](https://esummons.web.app) (v0.4.6.1) writes one:
agency header, citation number, the driver (the same person their ID card shows), the vehicle,
the offense with the real Florida Statute (Leonida is Florida: 316.183(2) unlawful speed with
the posted and clocked speed, 316.075(1)(c)1 red light, 316.614(5) seatbelt, 320.07(3)(a)
expired registration, 316.1935(1) fleeing, ...), the amount due or a court date, your signature
and theirs, and a barcode. It comes up on screen, and it's saved as an eSummons `.ticket` file
in `mods\ten_eight\citations\` that eSummons opens. The amounts are typical Florida county
totals and vary from county to county.

![A citation for speeding](docs/screenshots/citation.png)

## The uniform

The game has no police officer model to ask for: its officers are ordinary people models dressed
in police clothes. So TenEight copies a real one. Find an officer (around a station, or get
wanted and wait) and press O: the nearest officer within 80 m is copied, or whoever is next to
you if there is none. Going on duty with no uniform yet copies one nearby by itself. [docs/uniform.md](docs/uniform.md) has what
was found in the game files and how the swap works.

## The ID card

Press I next to someone and they hand over their license. It comes up on the right of the
screen, held a little crooked with a shadow under it, and the record check from the car's
computer comes up below: license status, warrants, priors, with a red, amber or green stripe so
you can tell at a glance. Most people carry a Leonida license; about one in eight is visiting
from Liberty State and carries theirs. Shift+I shows your own VCPD ID.

In the game (Darner, lowest settings), and the same card held over with I:

![Asking someone for ID in the game](docs/screenshots/in-game-id-check.png)

![The back of the license in the game](docs/screenshots/in-game-card-back.png)

![A Leonida license with the record check under it](docs/screenshots/leonida.png)

![A Liberty State license from someone visiting](docs/screenshots/liberty.png)

![Your own VCPD ID card](docs/screenshots/vcpd.png)

Hold I and the card turns over to its back; let go and it turns back. A tap of I puts it away.
The backs are the game's too, with that person's details on them:

![The back of a Liberty State license](docs/screenshots/liberty_back.png)

![The back of your VCPD ID](docs/screenshots/vcpd_back.png)

(Sample people made up by the mod, drawn by `tools/card-preview` with the same code.)

The cards are the game's own: the blank Leonida license, Lucia's Liberty State license and the
VCPD officer ID, with the values printed on in the weight and spacing the game uses. Everyone
signs their card by hand: the signature is written letter by letter from a cursive alphabet,
joined up, in that person's own slant and size, so no two look alike and the same person always
signs the same way. Their photo is a grey placeholder.

Those textures belong to the game and aren't in this repository: `tools/Make-IdCard.ps1` (also
in the release, under `ids`) makes the cards from your own exported copies. It cuts out each
front, takes the sample values off (rebuilding the background from the other licenses), and
writes where each value goes, measured from the game's own text.

Any other card works as well: a 24/32-bit BMP and a layout file
(`name = "x,y,h,w,style,width,spacing,ink,align"` per value), named in `TenEight.IdCheck.toml`.
`tools/card-preview` draws a card with a sample person to check one.

## Requirements

- Your own copy of the Xbox Series game, version 1.0.2.1 (`game_scarlett_master.exe`).
- A VIctory-based runtime to play it on Windows (VIctory, Darner, ...).

TenEight doesn't touch game files or saves. Everything happens in memory while the game runs.

### Keys on Darner's keyboard

Darner turns the keyboard into a gamepad, and some of its keys are TenEight's too. TenEight's
defaults stay off the ones that would get in the way (that's why the ticket is V and the air horn
5), but a few still do double duty:

- With no controller plugged in, Darner uses I, J, K and L for the camera, so asking for ID (I,
  and holding it to turn the card over), the light stages (J), the patrol car (K) and letting go
  (L) also move the camera a little.
- Shift is a stick click (crouch on foot) and Ctrl another, so Shift+I, Shift+V, Ctrl+O and
  Ctrl+M crouch or look as well.

With a controller these are free. Any key can be changed in the `[keys]` part of the
`TenEight.*.toml` files in `mods\ten_eight`.

## Install

Download `TenEight-Setup-v0.3.1.exe` from the releases and run it. It finds the game (or you
point it there), makes the mods folder if there isn't one or lets you pick it, and puts TenEight
in `<game folder>\mods\ten_eight\`. It can also make the desktop and Start menu shortcuts, and
your ID cards if you've exported the card textures. An older TenEight in `mods\TenEight` is moved
over with your settings, cards and signature. To take it out again, use Settings > Apps >
Installed apps.

![TenEight Setup](docs/screenshots/setup.png)

Without setup: extract the `ten_eight` folder from `TenEight-v0.3.1.zip` into
`<game folder>\mods\`.

Then start the game, load into the story, run `TenEight.exe` and click **Go on duty**.

## Building

Needs Rust (stable, MSVC toolchain) with the `x86_64-pc-windows-msvc` target. The icons, version
details and setup's manifest need `rc.exe` from the Windows SDK (it builds without them
otherwise).

```powershell
.\build.ps1            # dist\ten_eight, dist\TenEight-v<version>.zip and dist\TenEight-Setup-v<version>.exe
.\build.ps1 -Install   # and installs it with setup (quietly) into C:\Games\GTA6\Grand Theft Auto VI
```

Layout:

| Path | What |
| --- | --- |
| `launcher/` | TenEight.exe (Win32 window, links and hooks the mods into the running game; `link.rs` is the CAD link server); `res/teneight.ico` |
| `setup/` | TenEight-Setup.exe, the install wizard; `build.rs` packs `dist\ten_eight` into it |
| `mods/duty/` | TenEight.Duty.asi |
| `mods/uniform/` | TenEight.Uniform.asi |
| `mods/loadout/` | TenEight.Loadout.asi |
| `mods/patrol/` | TenEight.Patrol.asi |
| `mods/idcheck/` | TenEight.IdCheck.asi (`font.rs` is generated by `tools/make-font.ps1` from DejaVu Sans) |
| `mods/detain/` | TenEight.Detain.asi |
| `mods/backup/` | TenEight.Backup.asi |
| `mods/traffic/` | TenEight.Traffic.asi |
| `mods/els/` | TenEight.ELS.asi (`siren.rs` makes the siren tones) |
| `mods/cad/` | TenEight.Cad.asi, the game side of the CAD link |
| `cad-link/` | `teneight-cad-link.js`, the Spillman CAD side (TenEight.exe serves it; `tools/Link-SpillmanCAD.ps1` adds it to the CAD) |
| `mods/shared/` | `game_commands.rs`: game commands from the GTA VI NativeDB, used by detain, traffic stops and ELS |
| `config/` | default settings and the player README |
| `docs/` | how the uniform works, events and exports for other mods, the card pictures |
| `tools/` | Make-IdCard.ps1, card-preview, Make-Screenshots.ps1, make-font.ps1, make-icon.ps1 |
| `assets/fonts/` | DejaVu Sans (see `DejaVu-LICENSE`) |
| `third_party/zrox/` | the Z-ROX mod runtime and linker TenEight is built on |

The `.asi` files are Z-ROX mods (freestanding DLLs with no imports and no entry point). The
launcher links them, plus any other mod DLLs in `<game folder>\mods`, into a copy of the game
file in memory and writes the result into the game process, the same way Z-ROX's injector does.
Other mods can listen to TenEight's events and ask it things: [docs/modding.md](docs/modding.md).

## License

GPL-3.0-or-later, like Z-ROX, which it includes under `third_party/zrox`. DejaVu Sans is under
its own free license (`assets/fonts/DejaVu-LICENSE`).

The few game commands Z-ROX doesn't wrap yet (`mods/shared/game_commands.rs`) are called by the
names, hashes and argument layouts in the GTA VI NativeDB from
[ScriptHook VI](https://github.com/modpapi/scripthook-vi), licensed
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

Not affiliated with Rockstar Games, Take-Two, Microsoft, or the VIctory or Z-ROX projects.
