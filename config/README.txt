Badge305 0.0.1
==============

Police patrol for GTA VI story mode (Xbox Series 1.0.2.1, your own copy, on a VIctory-based
runtime such as VIctory or Darner).

This first version only starts a shift: your officer loads in, you go on duty, and you get a
baton, a taser and a Glock. Callouts, backup and the rest come later.


Install
-------
Copy this whole Badge305 folder to:

    <game folder>\mods\Badge305\

so that Badge305.exe ends up next to the .asi files, two folders below game_scarlett_master.exe.


Play
----
1. Start the game the way you usually do and load into the story.
2. Run Badge305.exe and click Go On Duty.
3. In the game: "Loading your patrol officer...", then ON DUTY, then your kit.

Badge305 doesn't change any game files or saves. It lasts until you close the game.


Files
-----
Badge305.exe            the launcher
Badge305.Duty.asi       starts the shift
Badge305.Loadout.asi    hands out the kit
Badge305.Loadout.toml   which weapons and how much ammo (open it in Notepad)


Problems
--------
zrox.log next to the game says what each part did. If the kit is missing a weapon, the log names
what it looked for; change the names in Badge305.Loadout.toml to what the game calls it.

Other mod DLLs in <game folder>\mods are linked in along with Badge305, so they keep running.

Built on Z-ROX (GPL-3.0-or-later). Badge305 is GPL-3.0-or-later as well; the source is at the
project page.
