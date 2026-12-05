TenEight v0.4.0
===============

Police patrol for GTA VI story mode (Xbox Series 1.0.2.1, your own copy, on a VIctory-based
runtime such as VIctory or Darner). 10-8 is radio code for "in service".

Up to v0.0.3 this was called Badge305. Setup removes the old mods\Badge305 folder; by hand,
delete it yourself.


Install
-------
The easy way: run TenEight-Setup-v0.4.0.exe (from the same releases page). It finds the game,
makes the mods folder if there isn't one, puts TenEight in <game folder>\mods\ten_eight\, and
can make shortcuts and your ID cards. Remove it again from Settings > Apps > Installed apps.

By hand: copy this whole ten_eight folder to

    <game folder>\mods\ten_eight\

so that TenEight.exe ends up next to the .asi files, two folders below game_scarlett_master.exe.
If you had TenEight in mods\TenEight before (v0.0.4 to v0.0.6), move your .toml files,
signature.txt, store.txt and the ids folder over, then delete mods\TenEight. Setup does this for
you.


Play
----
1. Start the game the way you usually do and load into the story.
2. Run TenEight.exe. The first time, fill in your name, rank and badge number and sign in the
   box with the mouse: that goes on your VCPD ID card (Shift+I in the game). Then click
   Go on duty.
3. In the game: "Loading your patrol officer...", then ON DUTY, then your kit.

Keys (change them in the .toml files, open them in Notepad):

    O        copy the uniform of the officer next to you, and change into it
    Shift+O  your look right now (model and clothes) becomes the uniform
    Ctrl+O   uniform on / off
    K        your patrol car
    Shift+K  in a car: that very car is your patrol car (K and going on duty bring it)
    Ctrl+K   repair and clean your patrol car (in it or next to it)
    I        ask the person next to you for ID; hold I to turn the card over (a tap puts
             it away)
    Shift+I  show your own VCPD ID card
    U        stop the person next to you (hands up); U again: arrest them (cuffs on, they
             walk behind you); next to someone running: tackle them;
             U next to a car: into the back seat
    L        let them go (cuffs off)
    B        call backup (B again sends them back)
    T        in your car: pull over the car in front (see Traffic stops)
    V        write a citation at a traffic stop (Shift+V: a written warning)
    J, G, 5  lights, siren, horn in your car (see Lights and sirens)
    Ctrl+M   where you are, in game positions (for the CAD map)
    F10      end the shift / start it again

On duty the police don't come after you.


The CAD (Spillman CAD)
----------------------
TenEight links the game to Spillman CAD 6.3 on this PC: your unit logs on when you go on duty
and moves on the CAD map, your traffic stops and stops on foot become calls with you on scene
(ID checks, citations, cuffs and releases written into them, closed as CIT, WARN, ARR or ADV),
and a call dispatched to your unit in the CAD sets your waypoint in the game.

1. Link it once: setup does it for you if it finds Spillman CAD, or close the CAD, open the cad
   folder here, right-click > Open in Terminal, and run:

     powershell -ExecutionPolicy Bypass -File .\Link-SpillmanCAD.ps1

   (-Remove undoes it; the CAD's pages are kept as they were in .teneight-backup files.)
2. Open TenEight.exe (it runs the link while it's open), then Spillman CAD, then go on duty.

Your call sign is unit in TenEight.Cad.toml (1-ADAM-12 to start with).

The map: your positions are put on Miami, so the CAD's map shows the real streets. For the game's
own map, export it from your game as cad\vice_city_map.png and set map_world in
TenEight.Cad.toml to the game positions of its left, bottom, right and top edges (Ctrl+M in the
game shows where you are).


Lights and sirens (ELS)
-----------------------
In any car while on duty (police_cars_only = true: only police cars and your patrol car):

    J        light stage: 1 traffic advisor (amber, back), 2 light bar, 3 everything, then off
    G        siren on / off
    1 2 3 4  siren tone: wail, yelp, phaser, hi-lo
    5        air horn (hold)
    N        next flash pattern
    ,        cruise lights      .  takedown lights      -  scene lights
    P        show / hide the control panel
    Shift+,  Shift+.  left / right turn signal      Shift+-  hazards
    Shift+J  light inside the car                  Ctrl+J   everything off

With the siren on, the cars ahead pull over to the right, and the game's own traffic and people
react to it as to a real siren. Takedowns turn the high beams on. The siren and horn are made by
TenEight and played through Windows; siren_volume in TenEight.ELS.toml sets how loud.


Traffic stops
-------------
Drive up behind a car and press T. They pull onto the shoulder a little way ahead and stop.
Walk up to the driver's window:

    I        their license, and the record check
    T        "Step out of the car": they stand by it with their hands up (T again: back in)
    U        once they're out: detain them (TenEight.Detain)
    V        write them a citation (Florida Statutes, eSummons style); they drive on
    Shift+V  a written warning instead; they drive on

Some drivers floor it instead of stopping. Chase them; once the car has stopped, T next to it.
T while you're in your car calls a stop off.

The citation comes up on screen and is saved in the citations folder as an eSummons .ticket
file (open it in eSummons, https://esummons.web.app). It cites the real Florida Statute for
the offense; the amounts are typical Florida county totals.


Your uniform
------------
The game's police aren't one model you can pick; they're ordinary people in police uniforms. So
TenEight copies a real one: find a police officer (around a police station, or get a wanted
level and wait for them), stand right next to them and press O. You change into them, and every
shift after that starts in that uniform. Your backup wears it too.

Want to stay your own character and just wear the clothes? Set mode = "clothes" in
TenEight.Uniform.toml (some pieces may not fit the story characters). F10 (off duty) gives you
your character back either way.


The ID cards
------------
The ID check shows the game's own cards, filled in: the Leonida driver license, the Liberty State
license (for people visiting from out of state) and, on Shift+I, your own VCPD ID. Those pictures
belong to the game, so they aren't included: make them once from your own copy.

1. Export these textures from your game as PNGs and put them all in the ids folder:

     leonida_drivers_license_generic.png   data\ttdb\props\ttdb_props_3_3.ttpf, texture 31
     leonida_drivers_license_jason.png     ttdb_props_1_3, texture 1040     (these three make
     leonida_drivers_license_andy.png      ttdb_props_1_3, texture 9131      the Leonida card
     leonida_drivers_license_donnie.png    ttdb_props_0_3, texture 3228      cleaner)
     liberty_state_drivers_license_lucia.png
     vice_city_police_id.png

   The last two: export them from your game files under those names. Any of them can be left
   out; that card just won't show (without the Liberty one everyone has a Leonida license).
2. In the ids folder, right-click > Open in Terminal, and run:

     powershell -ExecutionPolicy Bypass -File .\Make-IdCard.ps1

   It writes leonida_license, liberty_license and vcpd_id (.bmp and .toml), each with its back
   (_back.bmp and .toml: what holding I turns the card over to), and a _preview.png
   of each to look at.

Your own card: fill it in in TenEight.exe (name, rank, badge number, signature). Left empty,
a name and badge number are made up the first time and kept. They are saved in
TenEight.IdCheck.toml (officer_name, officer_rank, badge_number) and signature.txt.

Any other card works too: a 24- or 32-bit BMP plus a layout file saying where each value goes
(look at leonida_license.toml for the format), named in TenEight.IdCheck.toml.

TenEight doesn't change any game files or saves. It lasts until you close the game.


Files
-----
TenEight.exe            the launcher
TenEight.Duty.asi       the shift (on / off duty, police leave you alone)
TenEight.Uniform.asi    your uniform
TenEight.Loadout.asi    hands out the kit
TenEight.Patrol.asi     your patrol car
TenEight.IdCheck.asi    ask for ID
TenEight.Detain.asi     stop, detain, release
TenEight.Backup.asi     call backup
TenEight.Traffic.asi    traffic stops
TenEight.ELS.asi        lights and sirens
TenEight.Cad.asi        the CAD link (your unit and what you do, for Spillman CAD)
cad\                    Link-SpillmanCAD.ps1, and your vice_city_map.png if you export one
cadink-spillmancad.ps1 links spillman cad to the game
TenEight.*.toml         the settings and keys of each part
CHANGELOG.txt           what changed in each version
VERSION.txt             which version this is
signature.txt           your signature, once you have drawn one in TenEight.exe
TenEight Setup.exe      takes TenEight out again (when setup installed it)
ids\Make-IdCard.ps1     makes the ID cards from your game's textures
citations\              every citation and warning you write, as eSummons .ticket files


Problems
--------
zrox.log (and mods\*.log) next to the game say what each part did.

- The kit is missing a weapon: the log names what it looked for; change the names in
  TenEight.Loadout.toml to what the game calls it.
- "No ID card picture": ids\leonida_license.bmp isn't there yet (see above). "No VCPD ID
  picture": the same for ids\vcpd_id.bmp.
- K brings an odd car, or none: the log lists the vehicles whose names sound like police ones
  ("police-looking vehicles"); put one of those names in TenEight.Patrol.toml.
- O copied the wrong person: press O again next to the right one. The saved uniform is in
  mods\teneight-uniform\store.txt; delete that file to start over.
- "Get out of the car to change": changing into the uniform only works on foot.
- Arrests go wrong (no cuffs, you get stuck in the arrest, odd moves): set game_commands = false
  in TenEight.Detain.toml. Stops then work as before, with a shove for a tackle and no cuffs.
- The CAD shows nothing from the game: TenEight.exe has to be open (its status line says "The
  CAD link is on"), and the CAD linked (cad\Link-SpillmanCAD.ps1). If another program uses port
  8190, close it.
- The ELS lights don't show: set draw_as_script = false in TenEight.ELS.toml. No siren sound:
  zrox.log says whether Windows' sound player was found ("siren: ...").
- A pulled-over driver acts oddly (hands up wrong, or not at all): set game_commands = false in
  TenEight.Traffic.toml. That leaves out the two game commands Z-ROX hasn't checked yet.

Other mod DLLs in <game folder>\mods are linked in along with TenEight, so they keep running.

Built on Z-ROX (GPL-3.0-or-later). TenEight is GPL-3.0-or-later as well; the source is at
https://github.com/uknowgreyson23/teneight
