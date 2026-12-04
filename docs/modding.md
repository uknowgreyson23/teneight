# Working with TenEight from another mod

TenEight's parts are ordinary Z-ROX mods and talk over the Z-ROX event bus, so another mod can
listen in or ask them things. Module names are the crate names below.

## Events

| Event | From | Values |
| --- | --- | --- |
| `teneight.on_duty` | teneight-duty | (none) |
| `teneight.off_duty` | teneight-duty | (none) |
| `teneight.dressed` | teneight-uniform | true if the uniform went on, false if it couldn't |
| `teneight.undressed` | teneight-uniform | (none) |
| `teneight.patrol_car` | teneight-patrol | the car's name |
| `teneight.id_checked` | ten_eight (ID check) | full name, `valid` / `EXPIRED` / `SUSPENDED`, what the warrant is for (empty if none) |
| `teneight.stopped` | teneight-detain | (none) |
| `teneight.ran` | teneight-detain | (none) |
| `teneight.tackled` | teneight-detain | (none) |
| `teneight.detained` | teneight-detain | (none) |
| `teneight.in_car` | teneight-detain | (none) |
| `teneight.released` | teneight-detain | (none) |
| `teneight.backup` | teneight-backup | how many officers came |
| `teneight.pulled_over` | teneight-traffic | what for (`speeding`, ...) |
| `teneight.stop_fled` | teneight-traffic | (none) |
| `teneight.stop_ended` | teneight-traffic | `ticket` or `warning`, the fine in dollars (0 for a warning or a court date), the citation number |

```rust
m.on("teneight.id_checked", |g, a| {
    zrox::log!("{} checked: {}", a.str(0).unwrap_or("?"), a.str(1).unwrap_or("?"));
    Ok(())
});
```

## Exports

| Module | Export | Returns |
| --- | --- | --- |
| teneight-duty | `on_duty` | bool |
| teneight-duty | `version` | text, like `v0.0.4` |
| teneight-uniform | `will_dress` | bool: going on duty will change the player into the uniform |
| teneight-uniform | `wearing` | bool |
| teneight-uniform | `uniform` | model key (`0x...` text) and items (`hash:variant;...`), nothing if none |
| teneight-patrol | `car_position` | the patrol car's position, nothing if there's none |
| teneight-detain | `held` | bool: someone is stopped or detained |
| teneight-traffic | `stopped` | bool: a traffic stop is going on |
| teneight-els | `state` | light stage (0 to 3), whether the siren is on, the tone (`WAIL`, `YELP`, `PHASER`, `HI-LO`) |
| ten_eight | `write_citation` | takes the driver's model hash and pool slot, the offense (`speeding`, `red_light`, ... see `mods/idcheck/src/citation.rs`), posted and clocked mph (0 if none), make, model, location, and true for a warning; shows it and saves the `.ticket`; returns the citation number, the amount and the statute |

```rust
let on = g.call_export("teneight-duty", "on_duty", &Args::new())?.bool(0).unwrap_or(false);
```

## Settings and keys

Each part reads `[keys]` and `[mod]` from its `TenEight.<Part>.toml` next to the .asi (the
launcher passes them in). The ID check reads its card files from `<game folder>\mods\ten_eight\`
(its crate is named `ten_eight` for that reason). The uniform is kept in
`<game folder>\mods\teneight-uniform\store.txt`.

## The CAD link

TenEight.Cad writes two files in `<game folder>\mods\teneight-cad\`, which TenEight.exe passes on
at `http://127.0.0.1:8190` (this PC only, with CORS so a CAD's pages can read it):

| Path | What |
| --- | --- |
| `GET /live` | `{"connected": bool, "live": {...}}`: game `gta6`, `onDuty`, `unit`, `officer`, `badge`, `x`, `y`, `z`, `heading` (degrees, north 0, clockwise), `inVehicle`, `speed` (m/s), `lights` (ELS stage), `siren`, `trafficStop`, `holding`, `date`, `clock`. `connected` is false once the game hasn't written it for 5 seconds. |
| `GET /events` | `{"events": [...]}`: the last hundred TenEight events, each `seq`, `kind` (the event name without `teneight.`), `args` (as text), `x`, `y`, `clock`. `seq` starts over when the game does. |
| `POST /command` | One JSON object for the game: `{"cmd":"waypoint","x":..,"y":..}`, `{"cmd":"clear_waypoint"}`, `{"cmd":"notify","text":".."}`. |
| `GET /map.json`, `/map.png` | Whether there's a Vice City map image (`cad\vice_city_map.png`) and the game positions of its edges (`map_world` in TenEight.Cad.toml). |
| `GET /teneight-cad-link.js` | The Spillman CAD side of the link (`cad-link/teneight-cad-link.js`). |

Any other CAD or MDT can use the same link.
