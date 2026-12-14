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
are applied by the **Update Airfoil** tool.

Version **0.4.1**, for SolidCraft **0.57.0** or newer.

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
| **Points** | Number of points around the closed profile, upper and lower together. Must be even, 16–200. The leading and trailing edges are shared. |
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
| `Wing_coordinates` | text | Only for custom profiles; applied by **Update Airfoil**. |

Every parameter has a comment explaining what it does. When the sketch name is
not an identifier (for example `Panel Wing`), the parameter prefix replaces
anything other than a letter, digit or underscore with `_` (`Panel_Wing`).

## Update an existing sketch

1. Run **Update Airfoil**.
2. **Click a curve or the profile** of the airfoil sketch in the viewport. The
   dialog reads the sketch’s current parameters and fills in every field.
3. Edit the chord, tilt, origin X/Y, point count, profile, NACA code,
   coordinates, plane (including **Pick a face…** to move it onto a planar face),
   or **Flip profile** as needed.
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
- The leading edge is the origin and the tilt pivot. A sharp or closed trailing
  edge is shared between the upper and lower splines; an open trailing edge is
  closed with a short line.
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
cases). The Rust crate also has 14 unit tests for the dialog-hook patches and
panel rows:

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
match, then push a tag named `v0.4.1` (or `0.4.1`). The Workshop reads the files
at that tag. See
[Publishing on the SolidCraft Workshop](https://workshop.solidcraft.io/docs/publishing).
