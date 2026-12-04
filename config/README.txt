Badge305 0.0.3
==============

Police patrol for GTA VI story mode (Xbox Series 1.0.2.1, your own copy, on a VIctory-based
runtime such as VIctory or Darner).

What's in it so far: start a shift (your officer loads in, ON DUTY, baton, taser and Glock),
bring your patrol car, ask people for ID (their driver license pops up), stop and detain people.


Install
-------
Copy this whole Badge305 folder to:

    <game folder>\mods\Badge305\

so that Badge305.exe ends up next to the .asi files, two folders below game_scarlett_master.exe.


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
(look at leonida_license.toml for the format), named in Badge305.IdCheck.toml.


Play
----
1. Start the game the way you usually do and load into the story.
2. Run Badge305.exe and click Go On Duty.
3. In the game: "Loading your patrol officer...", then ON DUTY, then your kit.
4. Walk up to someone and press I: their license comes up on the right. I again puts it away.
   K brings your patrol car. U stops someone, U again detains them, U next to the car puts them
   in the back, L lets them go.

Badge305 doesn't change any game files or saves. It lasts until you close the game.


Files
-----
Badge305.exe            the launcher
Badge305.Duty.asi       starts the shift
Badge305.Loadout.asi    hands out the kit
Badge305.IdCheck.asi    ask for ID
Badge305.Patrol.asi     your patrol car
Badge305.Detain.asi     stop, detain, release
Badge305.Loadout.toml   which weapons and how much ammo (open it in Notepad)
Badge305.IdCheck.toml   key, card picture, how long it stays up
Badge305.Patrol.toml    which car (if the car it picks looks wrong, see Problems)
Badge305.Detain.toml    keys, how close, how often people run
ids\Make-IdCard.ps1     makes the card from your game's texture


Problems
--------
zrox.log (and mods\*.log) next to the game say what each part did. If the kit is missing a weapon,
the log names what it looked for; change the names in Badge305.Loadout.toml to what the game calls
it. "No ID card picture" means ids\leonida_license.bmp isn't there yet (see above).
If K brings an odd car, or none: the log lists the vehicles whose names sound like police ones
("police-looking vehicles"); put one of those names in Badge305.Patrol.toml.

Other mod DLLs in <game folder>\mods are linked in along with Badge305, so they keep running.

Built on Z-ROX (GPL-3.0-or-later). Badge305 is GPL-3.0-or-later as well; the source is at
https://github.com/uknowgreyson23/badge305
