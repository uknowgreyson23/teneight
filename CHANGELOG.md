# Changelog

## v0.4.0

Fixes

- **No more naked officer.** Two causes. Right after dressing, TenEight handed the outfit back to
  the game, which then unloads the clothes: the officer was dressed for a moment, then bare. The
  outfit is now held for as long as it's worn. And some saved pieces (the shirt, trousers and the
  like) can only be copied whole from someone wearing them, never rebuilt one by one: the uniform
  is read whole from a real officer (O, or going on duty with one near) and kept for the rest of
  the game, so every change puts all of it on. Each change is checked once it has settled; if the
  uniform didn't stay on you get your own look back and a message. Go on duty no longer leaves
  copies of you standing around.
- **Patrol delivery checks every seat.** The game can add occupants while a vehicle initializes.
  TenEight waits for setup, clears NPCs, and checks twice before marking a car ready. It prefers
  your existing vehicle or a real police car of the saved model to preserve its livery.
- **Shift+K keeps that very car.** The car you're in is your patrol car from then on: the game
  keeps it (it isn't cleared away as traffic), it gets the blue blip, and K or going on duty
  brings that same car to you on the road, police livery and all, instead of spawning a plain one.
  Sitting in a car of the saved model makes it the patrol car too, and it's remembered when Go on
  duty loads the mods again.
- **ELS works in your car.** The lights and sirens only took cars with police words in their name
  or the car Patrol had just brought, so in the police Lowline (and any car you saved) every ELS
  key said "Lights and sirens work in a police car". On duty they now work in any car
  (`police_cars_only = true` in TenEight.ELS.toml for police cars only).
- **The duty kit's baton.** The game refuses every melee weapon for the player (Baton,
  Flashlight, knives, bats), so "Kit issued, but no baton was found" no longer shows every shift.
- The patrol log no longer lists all 327 vehicles every shift.

New

- **ELS:** the game's own traffic and people react to your siren as to a real one; takedowns put
  the high beams on; **Shift+,** / **Shift+.** turn signals, **Shift+-** hazards, **Shift+J** the
  light inside the car, **Ctrl+J** everything off at once. The panel shows the new keys.
- **Ctrl+K** repairs and cleans your patrol car (in it or next to it).
- **Shift+O** (saves your current look as the uniform) is in the key list.

## v0.3.9

- **The patrol car is a real police car when one is near.** The car TenEight learned from the
  police is the right model (the Vapid Montagne) but came out in civilian paint: the game's list
  of a car's installed parts reads empty, so the police livery and light bar were never saved, and
  there's no livery command in the NativeDB. Now, going on duty (or K) takes a real police car of
  that model from within 250 m, takes its officers out and puts it on the road next to you, with
  its own livery, light bar and lights. With none near, a plain one comes as before (and the
  message says so). `take_real_police_car` in TenEight.Patrol.toml turns it off.

## v0.3.8

- **No more invisible officer.** Since v0.3.5 going on duty hid "your own character" left
  standing aside, but the handle used for it meant the player, so you went invisible (only the
  gun showed). That's gone, and the player is made visible after changing, which also fixes a
  game left that way.
- **Shift+O: this look is my uniform.** The model and clothes you have on right now (whoever you
  play as, from any mod or trainer) are saved as the uniform, exactly as they are. Every shift
  starts in it.
- **Shift+K: this car is my patrol car.** In a car, Shift+K saves it (model, paint, livery, light
  bar, every installed part). K brings one like it.
- **Going on duty brings the patrol car** onto the nearest road near you, a few seconds after the
  uniform change (`bring_on_duty` in TenEight.Patrol.toml).

## v0.3.7

- **Every shift starts as a cop.** O used to copy anyone when no officer was near, so the saved
  "uniform" could be a civilian's, and going on duty made you that civilian. Now only police
  officers (the game's COP group, within 80 m) are copied, and a look saved by an older version
  is only used if it was copied from one. With no officer near and no uniform yet, you start in
  the officer model of the game's police (the one whose uniform showed in full in testing).
- **The DETAIN prompt, the ELS panel and the ID cards show again after TenEight is loaded a
  second time into the same game** (going on duty again after restarting TenEight.exe). Their
  pictures kept the names of the first load, and the game refused a second picture of the same
  name ("a texture dictionary by that name is loaded"), so the prompt never showed.

## v0.3.6

- **Messages no longer stay on screen.** On Darner the game never counted a hint's time down,
  so "They're running! Catch them and press U to tackle." (and every other TenEight hint) stayed
  up for good. Z-ROX now takes each hint down itself when its time is up, unless a newer one
  replaced it.
- **The arrest gets time to play.** The game's own arrest had 1.5 s to start, and giving up then
  also cleared your tasks, cutting off an arrest that was only slow to begin (the officer walks
  over first, and a tackled runner is still on the ground). It now has 6 s and your tasks are left
  alone. The game's arrest still may not start with the player as the officer: the log
  (`teneight-detain.log`) says which way it went. A full arrest animation of our own needs the
  game's play-animation command, which isn't known for GTA VI yet (animation names are hashes
  and the NativeDB has no TASK_PLAY_ANIM), so with no game arrest the cuffs go on by hand.

## v0.3.5

The uniform no longer leaves you (or your own character) standing there bare.

- **Uniform pieces go over the body's own clothes** instead of replacing the whole outfit. Up to
  v0.3.4 a piece that didn't fit the body (10 of 31 in the test) left bare skin where it went, so
  going on duty could leave the officer model with no clothes on.
- **Your own character is hidden while you play as the officer** (it used to stand next to you
  in your clothes), and comes back when you go off duty or press Ctrl+O. Uses the game's
  `SET_ENTITY_VISIBLE` (confirmed in the game by the NativeDB).
- **DETAIN is a real controller button now**, drawn like the game's own prompts (JACK, LOCAL):
  in their column at the bottom right, the button on a white disc, a thin line under the row.
  Aiming at someone, press **D-pad right** (the game's `INPUT_CONTEXT`, E on the keyboard) to
  stop them; U still works. `aim_button` and `aim_button_glyph` in TenEight.Detain.toml pick
  another button. (The game's own prompt list, `_UI_PROMPT_*`, can't take a DETAIN entry yet:
  the NativeDB has no way to set a prompt's text, and those names aren't checked in the game.)
- Tested in the game on the Darner engine: heads, faces and hair draw right (0 dropped draws).

## v0.3.4

- **Spillman CAD 6.3 comes in the zip**: `ten_eight\cad\SpillmanCAD-6.3`, the CAD app ready to run
  (SpillmanCAD.exe), for the CAD link from v0.3.0. Only the app: the Motorola Flex manuals are
  left out (Help > Spillman Flex Library is empty), so are the Motorola logos, and no password is stored in it (the personal
  Flex Mobile profile signs in with any password). See `READ-FIRST-TenEight.txt` in that folder.
- The setup exe doesn't carry it: the CAD isn't copied into the game folder.
- `tools\Pack-SpillmanCAD.ps1` makes that copy from the installed CAD; `build.ps1` adds it to the zip.

## v0.3.3

The arrest animations.

- **Arrests now play the game's own arrest**, the one its police do to Jason: the grab, down on
  the ground, a knee in the back and the cuffs, with you as the officer. Up to v0.3.2 there was
  no animation at all: the cuffs just appeared. The game's arrest did nothing for the player in
  v0.3.1, so while it runs you're put in the game's police group (COP), and put back after.
  A tackled runner gets the arrest on the ground. If the game doesn't start it within 1.5 s the
  cuffs go on by hand as before, and the log says which happened.
- **Cuffed people hold their hands behind their back** (the game's handcuffed pose) while they
  walk with you and sit in the car; letting them go takes it off.
- `arrest_animation = false` in `TenEight.Detain.toml` goes back to cuffs by hand.

Not tested in the game yet: the arrest animation and the cuffed pose.

## v0.3.2

- **DETAIN when you aim at someone.** Aim a gun at a person (up to 30 m) and a DETAIN (U) prompt
  shows at the bottom right, above the game's own JACK and LOCAL ones. U stops whoever you're
  aiming at: hands up, and at gunpoint nobody runs. U again arrests them as before.
  `aim_prompt = false` in `TenEight.Detain.toml` hides the prompt.
- **The uniform works without standing next to a cop.** O now copies the nearest of the game's
  police (relationship group COP) within 80 m, and only falls back to whoever is next to you
  when there's none. Going on duty with no uniform saved yet copies an officer nearby by itself.
  The log lists the groups of the people it looked at.
- **The patrol car was the Brute Police Riot truck**: "Police" in the car list matched it first.
  The list is now four-door cars and SUVs (Vapid Stanier G2 first), and the car learns from the
  road: when one of the game's police drives past within 120 m while you're on duty, its model
  and paint are saved and K brings one like it from then on (`learn_from_police`). Setup moves
  an unchanged old car list to the new one.
- Stopping, ID checks and the uniform skip animals (birds and dogs are peds too).
- Tackles: the runner is knocked flat the way you're going and cuffed once they're down, from
  4.5 m; the game's arrest task did nothing with the player as the officer. Runners sprint
  away properly instead of standing still.

Not tested in the game yet: the DETAIN prompt, the uniform search and the learned patrol car.

## v0.3.1

Bug fixes, from playing it on Darner (lowest settings, keyboard only).

- **No TenEight key did anything on Darner.** Z-ROX read keys only from the game's own keyboard
  table, which Darner never fills while it turns the keyboard into a gamepad. Keys are now also
  read from Windows while the game window is in front (and only then, so typing elsewhere does
  nothing in the game).
- **Cards, citations and the ELS panel were drawn at half size in the top-left quarter** on
  runtimes whose UI is 3840 x 2160 (Darner's is). Images now scale to the game's UI size: the ID
  card sits at the right, centred, at the size it was meant to be.
- **Everything was dated 1970.** GTA VI's clock starts on 1 January 1970 and never sets a year,
  so ages, license issue and expiry dates, citation due dates, the record check and the CAD's
  date were all off by decades. When the game has no real year, the PC's date is used.
- **The ticket key Y got you in and out of cars**, on every runtime's keyboard pad. The ticket is
  now **V** and the written warning **Shift+V**.
- **The air horn H was a stick click on Darner** (look behind while driving). The horn is now
  **5**, next to the siren tones.
- **No baton and no taser in the duty kit.** GTA VI has no "Taser": its stun gun is the Coil
  Shocker, and its Baton is one the player can't carry. The kit now tries each name in turn
  until the game takes one, so you get a Flashlight, the Coil Shocker and a Pistol, and the
  message says what you got. When a piece can't be found, `teneight-loadout.log` lists every
  weapon the game has.
- **Updating kept your old settings files as they were**, so new settings never showed up and
  defaults that changed (like the ticket key) stayed old. Setup now brings each
  `TenEight.*.toml` up to date: the new file, with what you changed put back in.
- **The patrol car could land on a balcony or inside a house**: it was placed six metres ahead
  at your height. It now asks the game for the nearest road within 60 m and parks there, facing the
  way the road runs; with no road that close it's six metres ahead as before (`game_commands =
  false` in `TenEight.Patrol.toml` turns the road off). The log lists every vehicle the game has,
  for picking another car.
- TenEight.exe looks for mandy's `leonida.exe` first too, along with VIctory and Darner.
- The CAD's heading could read 360; it's 0 to 359 now.

Tested in the game on Darner: going on duty, the duty kit, the VCPD card (Shift+I), asking a
person for ID (I) with the record check, holding I to turn the card over, the patrol car (K),
the CAD's live file. Not tested yet: tackles and arrests, traffic stops, ELS in a car, backup,
the uniform.

## v0.3.0

- **The CAD: GTA VI linked to Spillman CAD 6.3.** With TenEight.exe open, the CAD you run beside
  the game follows what you do:
  - Your unit logs on when you go on duty (off when you go off) and moves on the CAD map.
  - A traffic stop opens a TRAFFIC STOP call with you on scene. The ID check, the citation number
    and amount (or the written warning) go into it, and it closes as CIT or WARN.
  - A stop on foot opens a SUSPICIOUS call: ID check, cuffs, back seat, release, closed as ARR or
    ADV. Runners, tackles and backup requests are noted in whatever call is open.
  - A call dispatched to your unit in the CAD sets your waypoint in the game and tells you what
    it is.
  - The CAD's maps show Vice City. Positions are placed on Miami (Leonida is Florida). With the
    game's map exported as `cad\vice_city_map.png` and `map_world` set in `TenEight.Cad.toml`, the
    map itself becomes Vice City.
- New part `TenEight.Cad.asi` (the game side), the link server in TenEight.exe
  (`http://127.0.0.1:8190`, this PC only), and `cad\Link-SpillmanCAD.ps1`, which adds the link
  script to the installed CAD's pages (with backups; `-Remove` undoes it). Setup offers to link
  Spillman CAD when it finds it installed.
- Ctrl+M in the game shows where you are in game positions, for lining up the map.
- New export `ten_eight` / `officer` (your name and badge number).
- Spillman CAD isn't part of TenEight and nothing of it is in the repository or the release;
  TenEight links the copy you have installed.

## v0.2.2

- **ELS, emergency lights and sirens** (`TenEight.ELS.asi`), for your patrol car or any police
  car, modelled on ELS-V:
  - **J** light stages: 1 the amber traffic advisor sweeping across the back, 2 red and blue on
    the light bar, 3 everything (bar, grille, back) flashing fast with wig-wag headlights.
  - **N** flash patterns: alternate, quad flash, sweep, strobe, wig-wag.
  - **Comma** cruise lights, **Period** takedowns, **Minus** scene lights.
  - **G** siren, **1** to **4** wail, yelp, phaser, hi-lo, **H** (hold) air horn. The tones are
    made by TenEight, not recorded, and loop without a click.
  - Cars ahead pull over to the right while the siren is on (`traffic_yields`).
  - A control panel at the bottom of the screen shows the stage, the siren tone, the horn and
    the extra lights (**P** hides it).
  - Settings in `TenEight.ELS.toml`: keys, light range and brightness, light bar height, siren
    volume, `any_vehicle`.
- The lights use the game's `DRAW_LIGHT_WITH_RANGE` and the wig-wag `SET_VEHICLE_LIGHTS`, from
  the GTA VI NativeDB (not checked by Z-ROX yet). If the lights don't show, try
  `draw_as_script = false`.
- New export `teneight-els` / `state`.

## v0.2.1

- **Citations, eSummons style.** Y at a traffic stop writes a Uniform Traffic Citation the way
  eSummons v0.4.6.1 (https://esummons.web.app) writes one, and Shift+Y a Written Warning:
  agency header, citation number (`VCPD-2026-1204-0381`), the driver (the same person as their
  ID card), the vehicle (its make and model from the game, a plate), the offense, the amount due
  or a court date, your signature (the one you drew in TenEight.exe) and theirs, a barcode and
  the copy line. It comes up on screen like the ID card.
- **Real Florida Statutes**: 316.183(2) unlawful speed (with the posted and clocked speed and
  the fine for how far over), 316.075(1)(c)1 red light, 316.123(2)(a) stop sign, 316.221(1)
  tail lamp, 316.614(5) seatbelt, 320.07(3)(a) expired registration, 316.0895(1) following too
  closely, 316.305(3)(a) wireless device, 316.155(1) turn signal, 316.217(1)(a) headlamps,
  316.089(1) single lane, 316.1925(1) careless driving, 316.646(1) proof of insurance, and the
  criminal ones that need a court date: 316.192(1)(a) reckless driving, 316.1935(1) fleeing
  (anyone who ran from the stop), 322.03(1) and 322.34(2). Amounts are typical Florida county
  totals.
- **eSummons `.ticket` files**: every citation and warning is also saved to
  `mods\ten_eight\citations\<number>.ticket`, in eSummons' own ticket format, so it opens in
  eSummons.
- `teneight.stop_ended` has a third value, the citation number. New export `ten_eight` /
  `write_citation` for other mods.

## v0.2.0

- **Arrests**: U on someone you've stopped arrests them the way the game's own police do, and
  they're in handcuffs from then on, walking behind you. L takes the cuffs off and lets them go.
- **Tackles**: anyone who runs, from a stop or just legging it past you, gets tackled when you
  catch up and press U, then cuffed on the ground.
- **Hands up**: someone you stop puts their hands up and waits.
- **The back of the card**: hold I and the ID card turns over to show its back; let go and it
  turns back, and a tap puts it away. The backs are the game's own: the Leonida license, the
  Liberty State license (with the person's machine-readable lines and number on it, and a
  placeholder for the small photo) and your VCPD ID (with your name). Shift+I's card turns over
  the same way. `flip_key` in `TenEight.IdCheck.toml` if you've moved I.
- `Make-IdCard.ps1` makes the backs too (`*_back.bmp` and `.toml`): run it again in the `ids`
  folder. The VCPD card's front no longer loses its right edge.
- Cards can print text centred and in fixed-width letters (the layout's align field: `center`,
  `mono`).
- New event `teneight.tackled`. The arrest, the cuffs and the hands up use the game's own
  commands from the GTA VI NativeDB; `game_commands = false` in `TenEight.Detain.toml` goes back
  to plain stops.

## v0.1.1

- **Traffic stops** (`TenEight.Traffic.asi`). In your car, T pulls over the car in front of you:
  the driver pulls onto the shoulder, stops and turns the engine off, and there's a blip on the
  car. Walk up: I checks their license as usual, T orders them out (hands up, by the car) or
  back in, and U detains them once they're out. Y writes a ticket, Shift+Y gives a warning, and
  they drive on. Every stop has a reason and a fine. About one driver in ten takes off instead
  (`run_percent`); T next to the car once it's stopped ends the chase. T in your car calls a
  stop off. Settings in `TenEight.Traffic.toml`.
- New events for other mods: `teneight.pulled_over`, `teneight.stop_fled`,
  `teneight.stop_ended`, and an export `teneight-traffic` / `stopped`.
- The driver's hands up and keeping them calm through the stop use two of the game's own
  commands that Z-ROX doesn't wrap yet, taken from the GTA VI NativeDB in ScriptHook VI
  (CC BY 4.0). `game_commands = false` turns them off.

## v0.1.0

- **TenEight Setup** (`TenEight-Setup-v0.1.0.exe`): a setup wizard with everything inside. It
  finds the game (or you point it there), makes the mods folder for you or lets you pick it, and
  installs TenEight into `<game folder>\mods\ten_eight\`. Extras: desktop and Start menu
  shortcuts, and making your ID cards from a folder of exported textures. It shows up in
  Installed apps, where you can remove it again (keeping your settings, signature and cards if
  you like).
- **New folder**: TenEight now lives in `mods\ten_eight` instead of `mods\TenEight`. Setup moves
  an older install over with your settings, ID cards, signature and made-up officer, and removes
  the old folder (and `mods\Badge305`, if it's still there).
- The release zip's folder is `ten_eight` too, so extracting it into `mods\` puts it in the
  right place.

## v0.0.6

- **The launcher is a patrol sign-in sheet now.** Fill in your first and last name, rank and
  badge number ("New number" makes one up), and sign with the mouse. Your VCPD ID card is right
  next to it, filled in as you type, the way the game will show it. It's saved when you go on
  duty or close the window.
- **Your signature on your card**: Shift+I in the game shows your VCPD ID signed with what you
  drew (`signature.txt` next to TenEight.exe; delete it and the card is signed from your name
  instead). Name, rank and badge number go in `TenEight.IdCheck.toml` as before.
- Sharp on high-DPI screens.

## v0.0.5

The ID check, done properly.

- **Three cards**: the Leonida license, a Liberty State license for people visiting from out of
  state (about one in eight, `out_of_state_percent`), and your own VCPD ID card.
  `Make-IdCard.ps1` now makes all three: put the exported PNGs in the `ids` folder and run it
  with no arguments.
- **Printed like the real thing**: the game's own type weight and letter spacing, and ink that
  sits in the card instead of on top of it.
- **Signatures**: everyone signs their card by hand. Each one is written letter by letter in
  cursive, in that person's own slant and size; some sign their whole name, some just the
  initial and surname. The same person always signs the same way.
- **Held up to you**: the card comes up turned a little, with a soft shadow (`tilt`, `shadow`).
- **Record check**: under the card, the result from the car's computer: name, date of birth and
  age, license, status, warrants and priors, with a red, amber or green stripe down the side
  (`record_check`). Some people have warrants out (`warrant_percent`); the help text tells you
  when they do.
- **Your VCPD ID** (Shift+I): your name, rank, badge number and signature. Set them in
  `TenEight.IdCheck.toml` (`officer_name`, `officer_rank`, `badge_number`), or leave them empty
  and they're made up once and kept.
- `teneight.id_checked` has a third value: what the warrant is for, or empty.
- Fixed: pressing I while the card was still being made could leave it on screen.
- In the repository: `tools/card-preview` draws every card with sample people, and
  `tools/Make-Screenshots.ps1` makes the pictures in the README from that.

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
