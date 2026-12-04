# How the uniform works

Notes from working out how to put the player in a police uniform (v0.0.4), for game build
1.0.2.1 (Xbox, PE timestamp 1794606036).

## What the game has

The name tables generated from the game files (scripthook-vi, `nativedb/db/1794606036/names/`)
were searched for anything police:

- **Ped models** (`ped_models.tsv`): no `cop`, `police`, `sheriff`, `vcpd`, `swat` or `trooper`
  models at all. The player models are `player_story000_00` (`0x6B13B6B43F959856`) and
  `player_story000_01` (`0xFBF1DAE41545B75D`). The only name with "pol" in it is
  `ie_polcc_m_00` (`0xC10B46C5B409C8E8`), which goes with an SMG loadout (`LO_IE_POLCC_SMG`).
  Nothing says whether it's police or the Polilla gang that turns up in the vehicle presets, so
  TenEight doesn't use it by default.
- **Loadouts** (`loadouts.tsv`): the police do exist as loadouts, the weapons a ped is given:
  `LO_POLICE_OFFICER`, `LO_COP_SHOTGUN`, `LO_COP_TACTICAL`, `LO_LAWSTUN`, `LO_SWAT`,
  `LO_SWAT_HELI`, `LO_BIL_PRECI_DEPUTY_ARMOURY`, ...
- **Vehicles**: `polmav` (helicopter) and `riot` ("Brute Police Riot") by name; police versions
  of other cars are presets (`VEHICLEPRESET_COQUETTE4_EXCON_POLICE_CAPRI_PRESET1`, ...).

So an officer in this game is an ordinary people model, dressed in police clothes and given a
police loadout. There is no single model to ask for.

## What TenEight does

The game dresses peds from **outfit items** (one per piece of clothing, hair, badge and so on,
each a hash and a variant). Z-ROX reads them with `Outfit::of(ped)` and puts them on with
`Outfit::apply`. TenEight.Uniform copies a real officer:

1. O next to an officer: their model (`ped.model()`) and their items (`Outfit::of`) are saved
   to `mods\teneight-uniform\store.txt`, as `model = 0x...` and `outfit = hash:variant;...`.
2. To put it on (`mode = "officer"`), the player becomes a ped of that model
   (`Game::set_player_model`, the game's CHANGE_PLAYER_PED) and the items are applied to it. Your
   own character is kept aside and comes back with `Game::restore_player_model` when you go off
   duty.
3. `mode = "clothes"` keeps your character and only applies the items. The player models are
   built differently from the people models, so some pieces may not take; the log says how many.

Changing the player's ped leaves the old ped's weapons and wanted state behind. That's why
TenEight.Loadout waits for `teneight.dressed` before handing out the kit, and TenEight.Duty sets
the police-ignore flag again on the new ped.

## Finding an officer

In story mode the police are around stations and they come when you're wanted. Anyone works as
the source, so a security guard, a paramedic or a mission character can be copied the same way.

## Not done

- Picking the police loadout (`LO_POLICE_OFFICER`) instead of the TenEight.Loadout weapons: Z-ROX
  has no loadout command yet.
- Telling police peds apart automatically: Z-ROX can set a ped's relationship group but not read
  it, so there is no "nearest cop" search; you pick the officer yourself.
