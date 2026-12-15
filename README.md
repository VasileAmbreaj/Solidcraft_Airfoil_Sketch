# Airfoil Sketch

![Airfoil Sketch](docs/cover.png)

A SolidCraft command plugin that draws a **parametric airfoil sketch** from:

- a **NACA 4-digit** code (NACA 0012, NACA 2412, NACA 4415, …), generated from
  the standard equations;
- a **NACA 5-digit** code (NACA 23012, NACA 23112, …), including simple and
  reflexed camber lines;
- one of the **bundled named profiles** — MH 30, MH 32, MH 33, MH 43, MH 45,
  MH 60, RG 15, RG 14, RG 12, SD7037, S1223, E387, FX 63-137, Clark Y;
- or **custom Selig / Lednicer coordinates** pasted from any `.dat` file.

The sketch is not a frozen picture. Every spline point is an expression that
references user parameters, so changing the chord, tilt or origin moves the
profile live. The profile name and point count are stored as parameters too and
are applied by the **Update Airfoil** tool. The trailing edge can keep the
profile's own edge, close it with a straight segment at an exact gap in mm, or
stay open.

Version **0.5.0**, for SolidCraft **0.57.0** or newer.

## What’s new in 0.5.0

- **Trailing edge** is now a choice: **Keep** leaves the profile's own edge,
  **Closed** joins the two surfaces with a straight segment, and **Open** leaves
  the contour unjoined.
- **Trailing edge gap** sets the exact distance in mm between the two
  trailing-edge points, for any source — including a `.dat` whose trailing edge
  already has a gap. It is applied by **Update Airfoil**, like the point count.
- **Trailing edge points** adds evenly spaced points on the straight closing
  line, for matching point counts in lofts. `0` keeps just its two ends; `1`
  adds the midpoint.
- The gap is exact at the chord it was applied with, and follows the profile
  when it is scaled, tilted or moved.
- 25 unit tests.

## What’s new in 0.4.1

- The **Profile** picker now has **NACA 4/5-digit** and **Add your own…** as
  explicit options. The **NACA code** box appears only for NACA, and the
  **Coordinates** box only for **Add your own…** — no more typing `custom`.
- Pasted `.dat` coordinates now parse when the host's single-line **Coordinates**
  box collapses the file's newlines into spaces, so profiles such as `FAD24.dat`
  no longer fail with "fewer than four pairs of numbers".
- 14 unit tests.

## What’s new in 0.4.0

- A docked **Airfoil Sketches** panel lists every managed sketch with its
  profile and point count. Open it from its ribbon tool; **Refresh** rereads the
  design.
- Each panel row has a **✎** edit cell: click the row to open **Update Airfoil**
  for that sketch. The toolbar **+ Airfoil** button opens **Airfoil Sketch**
  (Create).
- The Create, Update and panel tools now have distinct icons.
- Bundle the **MH 30**, **MH 33** and **MH 43** named profiles.
- 28 plugin test cases and 13 unit tests.


## Install

1. Build the package (see *Build from source*) or use the provided
   `airfoil-sketch.zip`.
2. In SolidCraft open **Preferences › Plugins**, choose **Install plugin…** and
   pick `airfoil-sketch.zip`.
3. The tools appear in **Model › Plugins**:
   - **Airfoil Sketch** — create a new sketch.
   - **Update Airfoil** — redraw an existing managed sketch.
   - **Airfoil Sketches** — open the panel that lists the managed sketches and
     their profiles.

The plugin requests no folder, network or command-group permissions: it only
runs design commands on the open design.

## Create a sketch

| Field | Meaning |
| --- | --- |
| **Add to existing sketch** | Off creates a new sketch. On adds the airfoil to a sketch you already have. |
| **Existing sketch** | Shown when adding to an existing sketch: click a curve or the profile of the sketch in the viewport. |
| **Sketch name** | The sketch name and the prefix of its parameters (default `Airfoil`). Letters, digits and underscores; must start with a letter or underscore. If `Airfoil` is taken, the dialog offers the next free name (`Airfoil_2`, …) and a hint names a collision. |
| **Plane** | `XZ` (the default), `XY`, `YZ`, **Pick a face…**, or a construction plane. The sketch's own axes are used for the origin and tilt. |
| **Picked plane** | Shown when Plane is **Pick a face…**: click a planar face in the viewport or the browser. A face has its own upward direction, so **Flip profile** is hidden for it. |
| **Construction plane** | Name or feature id of the construction plane, shown when Plane is `Construction plane…`. |
| **Flip profile** | Turns the airfoil over about the sketch X axis when it appears upside down. On XZ the default is already flipped upright, so this inverts it; on an existing sketch it flips the sketch in place. |
| **Profile** | Pick **NACA 4/5-digit**, one of the bundled profiles, or **Add your own…** to paste coordinates. |
| **NACA code** | The NACA 4/5-digit code, shown when Profile is **NACA 4/5-digit**. |
| **Coordinates** | Selig or Lednicer `.dat` text (normalized x from 0 to 1), shown when Profile is **Add your own…**. |
| **Points** | Number of points around the profile, upper and lower together. Must be even, 16–200. The leading edge is shared; a closed zero-gap trailing edge is shared too. |
| **Trailing edge** | **Keep** leaves the profile's own trailing edge (a `.dat` gap stays as it is). **Closed** joins the upper and lower surfaces, with a straight segment when the gap is above zero. **Open** leaves the contour unjoined. |
| **Trailing edge gap** | Shown when **Trailing edge** is **Closed** or **Open**: distance in mm between the two trailing-edge points at the current chord. `0` makes them meet. Must be below the chord; **Open** needs a value above zero. |
| **Trailing edge points** | Shown unless **Trailing edge** is **Open**: evenly spaced points on the straight closing line, from 0 to 64. `0` draws only the line's two ends; `1` adds the midpoint. Ignored when no closing line is drawn (a shared trailing-edge point). |
| **Chord** | Chord length in mm; must be greater than zero. |
| **Tilt** | Nose-up rotation in degrees about the origin (the leading edge), from −90 to +90. |
| **Origin X / Y** | Sketch-plane position of the leading edge in mm. |
| **Preview** | On when the dialog opens: draws the profile on a scratch copy without creating the sketch. See *Preview* below. |

For a sketch named `Wing`, the plugin creates:

| Parameter | Unit | Behaviour |
| --- | --- | --- |
| `Wing_chord` | mm | Live: scales the profile. |
| `Wing_tilt` | deg | Live: rotates the profile about the origin, positive = nose-up. |
| `Wing_origin_x` | mm | Live: moves the leading edge along sketch X. |
| `Wing_origin_y` | mm | Live: moves the leading edge along sketch Y. |
| `Wing_points` | — | Applied by **Update Airfoil**. |
| `Wing_airfoil` | text | Applied by **Update Airfoil**. |
| `Wing_te_mode` | text | `keep`, `closed` or `open`; applied by **Update Airfoil**. |
| `Wing_te_gap` | mm | Only for `closed` and `open`; the exact gap at the chord it was applied with. Applied by **Update Airfoil**. |
| `Wing_te_points` | — | Only when above `0`; points on the straight closing line. Applied by **Update Airfoil**. |
| `Wing_coordinates` | text | Only for custom profiles; applied by **Update Airfoil**. |

Every parameter has a comment explaining what it does. When the sketch name is
not an identifier (for example `Panel Wing`), the parameter prefix replaces
anything other than a letter, digit or underscore with `_` (`Panel_Wing`).

## Update an existing sketch

1. Run **Update Airfoil**.
2. **Click a curve or the profile** of the airfoil sketch in the viewport. The
   dialog reads the sketch’s current parameters and fills in every field.
3. Edit the chord, tilt, origin X/Y, point count, profile, NACA code,
   coordinates, trailing edge (**Keep**, **Closed**, **Open** and its gap), plane
   (including **Pick a face…** to move it onto a planar face), or **Flip
   profile** as needed.
4. Press **Finish** (the dialog’s Run button). The plugin writes the new values
   to the `{prefix}_{parameter}` parameters and redraws the sketch.

You can also change `Wing_airfoil` or `Wing_points` in **Change Parameters**
first, then run **Update Airfoil** and press Finish; the dialog starts with those
current values.

The tool re-opens the managed sketch, applies the values, removes the airfoil's
own curves, redraws the new profile at the current chord, tilt and origin, and
finishes the sketch. Other geometry in the same sketch is left alone. If you
chose a new **Plane**, it moves the sketch there first with **Redefine Sketch
Plane**; downstream features rebuild from the same sketch feature.

## List the managed sketches

Run **Airfoil Sketches** to open the docked panel. It lists one row per
`{prefix}_airfoil` parameter:

| Column | Meaning |
| --- | --- |
| **Sketch** | The parameter prefix, which is the sketch name for identifier names. |
| **Profile** | The stored `{prefix}_airfoil` value (a NACA code, named profile or `custom`). |
| **Points** | The stored `{prefix}_points` value. |
| **Edit** | A pen: click the row to open **Update Airfoil** for that sketch. |

The toolbar **+ Airfoil** button opens the **Airfoil Sketch** (Create) dialog;
**Refresh** rereads the design. The host's panel table has no separate per-row
button widget, so the pen is an edit cell and the whole row is its button.

The panel is a snapshot: press **Refresh** in its toolbar after creating,
updating or deleting sketches. A sketch deleted without removing its parameters
is still listed until the `{prefix}_*` parameters are removed.

## Notes and limitations

- The **Airfoil Sketches** panel is a snapshot: press **Refresh** after a change.
  It lists `{prefix}_airfoil` parameters, so a deleted sketch whose parameters
  remain is still shown, under its parameter prefix.
- A panel row’s **✎** opens **Update Airfoil** for that row’s prefix. A sketch whose
  name needed sanitizing (`Panel Wing` → `Panel_Wing`) does not resolve by the
  prefix, so the form opens without a sketch pick; select the sketch in the
  viewport instead.
- The tool treats only the airfoil’s own curves as managed: **Update Airfoil**
  deletes those and leaves any other geometry in the same sketch.
- Adding to an existing sketch (**Add to existing sketch**) inserts the airfoil
  and its parameters beside what is already there; nothing is deleted.
- Select the sketch by clicking one of its curves or its closed profile. Sketch
  curve and point ids repeat between sketches, so the selection names the whole
  sketch.
- The tool finds a managed sketch by its `{prefix}_airfoil` parameter, where the
  prefix is the sketch name with non-identifier characters replaced by `_`. If
  you rename the sketch feature, rename its parameter prefix to match (or create
  a new sketch).
- The leading edge is the origin and the tilt pivot. **Keep** preserves the
  source trailing edge: a sharp one is shared between the two splines, and a
  source gap is closed with a short line. **Closed** sets an exact gap (0 makes
  the two surfaces meet, with no line). **Open** leaves the two surfaces
  unjoined.
- The closing segment is a single straight line. **Trailing edge points** can
  split it into evenly spaced, collinear segments (0–64 interior points; `1`
  puts one in the middle) when a loft needs a particular point count along the
  trailing edge. The setting is ignored when no line is drawn.
- The trailing edge gap is set in mm at the chord used when the sketch is
  created or updated. Changing `Wing_chord` live scales the whole profile, gap
  included; run **Update Airfoil** to re-apply the exact gap at the new chord.
  To return to a source `.dat` edge after using a gap, set **Trailing edge** to
  **Keep** and run Update Airfoil.
- On **XZ** the sketch’s own +y axis points along world −Z, so the plugin flips
  XZ sketches by default to keep the airfoil’s upper surface up. A construction
  plane has its own orientation; use **Flip profile** if it comes in upside
  down. **Update Airfoil** also has **Flip profile**, which turns the sketch in
  place (except on a picked face, where the face sets the direction).
- The point count is capped at **200**. An old sketch with more points is
  clamped to 200 the next time the Update dialog prefills it.
- Custom coordinates are expected normalized (x from 0 to 1, y as a fraction of
  chord). Both Selig (one loop from the trailing edge) and Lednicer (two point
  counts, then each surface from the leading edge) layouts are read. The
  **Coordinates** box is drawn on one line in SolidCraft 0.57, so pasting a
  multi-line `.dat` file is accepted whether the host keeps or collapses its
  newlines.
- NACA profiles use a closed trailing edge (the −0.1036 thickness coefficient),
  which differs from the classic −0.1015 open edge by a fraction of a percent.
- The bundled named profiles are public coordinate tables from the
  [UIUC Airfoil Coordinates Database](https://m-selig.ae.illinois.edu/ads/coord_database.html);
  they cannot be generated from a formula.
- The dialog’s **Preview** runs the tool on a scratch copy of the design. The new
  profile is shown as a **zero-thickness surface** on its sketch plane, built
  from the same profile in that throwaway preview only; **Run** makes the real
  sketch and no surface. This is needed because SolidCraft 0.57 paints previewed
  sketch curves only for its own sketch tools, not for a plugin dialog. If the
  kernel cannot patch the profile (for example heavily self-intersecting custom
  coordinates), the preview still frames the sketch but draws no virtual face.
  An **Open** trailing edge has no closed profile to patch, so its preview also
  frames the sketch without a virtual face.
- A scripted `plugin.run` with `preview: true` runs that same preview path on the
  session, so it also makes the preview surface as part of its one undo step.
- Choosing a **construction plane** or an existing **sketch in the browser**, and
  slider widgets for bounded numbers, are not part of SolidCraft 0.57's plugin
  form API yet. A **planar face** can be clicked in the viewport or the browser;
  use the construction-plane name field, the sketch pick, and the editable value
  boxes (the integer/angle arrows step them) for the rest.

## Build from source

Requirements:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-tools --locked
```

Build and check:

```sh
./build.sh
```

`build.sh` and `package.sh` use `solidcraft-cli` on `PATH`. If you use a
specific build, set `SOLIDCRAFT_CLI=/path/to/solidcraft-cli` before the command.

or manually:

```sh
cd airfoil-sketch-src
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new \
  target/wasm32-unknown-unknown/release/airfoil_sketch.wasm \
  -o ../airfoil-sketch/airfoil-sketch.wasm
cd ..
solidcraft-cli plugin check airfoil-sketch
```

## Tests

The plugin ships test cases in `airfoil-sketch/tests`:

```sh
solidcraft-cli plugin test airfoil-sketch
```

They cover NACA 4-digit, NACA 5-digit simple and reflexed, MH 60, RG 15 rebuild,
XZ/XY/YZ planes, a construction plane, a picked planar face, adding to an
existing sketch (including a name with a space), custom Selig coordinates, custom
Lednicer coordinates with an open trailing edge, updating every parameter,
changing the plane, flipping, the 200-point cap, prefilling from the dialog hook,
the Airfoil Sketches panel and its create/edit actions, and invalid input (28
cases). The Rust crate also has 25 unit tests for the dialog-hook patches, the
trailing-edge gap and point geometry and panel rows:

```sh
cd airfoil-sketch-src && cargo test --release
```

Optionally, check lints:

```sh
cd airfoil-sketch-src && cargo clippy --release --target wasm32-unknown-unknown
```

Development aids (a control-channel client and NACA reference coordinates) are in
`tests/` and are not part of the package.

## Package

```sh
./package.sh
```

This writes `airfoil-sketch.zip` with `plugin.json`, `airfoil-sketch.wasm` and
`icons/`, without the tests. Set `SOLIDCRAFT_CLI` as above if needed.

## Publishing

`solidcraft-workshop.json` at the repository root lists this plugin on the
[SolidCraft Workshop](https://workshop.solidcraft.io). It uses
`airfoil-sketch.zip` as the package and `docs/cover.png` as the cover. To publish
a version, rebuild the zip from the same `plugin.json`, commit it with this file
and the cover on the default branch, make `solidcraft-workshop.json`'s `version`
match, then push a tag named `v0.5.0` (or `0.5.0`). The Workshop reads the files
at that tag. See
[Publishing on the SolidCraft Workshop](https://workshop.solidcraft.io/docs/publishing).
