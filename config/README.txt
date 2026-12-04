TenEight v0.0.4
===============

Police patrol for GTA VI story mode (Xbox Series 1.0.2.1, your own copy, on a VIctory-based
runtime such as VIctory or Darner). 10-8 is radio code for "in service".

Up to v0.0.3 this was called Badge305. If you had it, delete the old mods\Badge305 folder.


Install
-------
Copy this whole TenEight folder to:

    <game folder>\mods\TenEight\

so that TenEight.exe ends up next to the .asi files, two folders below game_scarlett_master.exe.


Play
----
1. Start the game the way you usually do and load into the story.
2. Run TenEight.exe and click Go On Duty.
3. In the game: "Loading your patrol officer...", then ON DUTY, then your kit.

Keys (change them in the .toml files, open them in Notepad):

    O        copy the uniform of the officer next to you, and change into it
    Ctrl+O   uniform on / off
    K        your patrol car
    I        ask the person next to you for ID (I again puts the card away)
    U        stop the person next to you; U again: detain (they walk behind you);
             U next to a car: into the back seat
    L        let them go
    B        call backup (B again sends them back)
    F10      end the shift / start it again

On duty the police don't come after you.


Your uniform
------------
The game's police aren't one model you can pick; they're ordinary people in police uniforms. So
TenEight copies a real one: find a police officer (around a police station, or get a wanted
level and wait for them), stand right next to them and press O. You change into them, and every
shift after that starts in that uniform. Your backup wears it too.

Want to stay your own character and just wear the clothes? Set mode = "clothes" in
TenEight.Uniform.toml (some pieces may not fit the story characters). F10 (off duty) gives you
your character back either way.


The ID card picture
-------------------
The ID check shows the game's own Leonida driver license, filled in. That picture belongs to the
game, so it isn't included: make it once from your own copy.

1. Export the blank license texture from your game: data\ttdb\props\ttdb_props_3_3.ttpf,
   texture 31, as a PNG (leonida_drivers_license_generic.png). The licenses of Jason, Andy and
   Donnie (ttdb_props_1_3 #1040 and #9131, ttdb_props_0_3 #3228) make the result cleaner.
2. In the ids folder, right-click > Open in Terminal, and run:

     powershell -ExecutionPolicy Bypass -File .\Make-IdCard.ps1 -From <generic.png> -Others "<jason.png>,<andy.png>,<donnie.png>" -Out .

   It writes leonida_license.bmp and leonida_license.toml next to it.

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
TenEight.*.toml         the settings and keys of each part
CHANGELOG.txt           what changed in each version
VERSION.txt             which version this is
ids\Make-IdCard.ps1     makes the card from your game's texture


Problems
--------
zrox.log (and mods\*.log) next to the game say what each part did.

- The kit is missing a weapon: the log names what it looked for; change the names in
  TenEight.Loadout.toml to what the game calls it.
- "No ID card picture": ids\leonida_license.bmp isn't there yet (see above).
- K brings an odd car, or none: the log lists the vehicles whose names sound like police ones
  ("police-looking vehicles"); put one of those names in TenEight.Patrol.toml.
- O copied the wrong person: press O again next to the right one. The saved uniform is in
  mods\teneight-uniform\store.txt; delete that file to start over.
- "Get out of the car to change": changing into the uniform only works on foot.

Other mod DLLs in <game folder>\mods are linked in along with TenEight, so they keep running.

Built on Z-ROX (GPL-3.0-or-later). TenEight is GPL-3.0-or-later as well; the source is at
https://github.com/uknowgreyson23/teneight
