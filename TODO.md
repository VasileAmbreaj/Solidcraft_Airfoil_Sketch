# Airfoil Sketch Plugin — TODO

## Requested changes (0.4.1)
- [x] Split the profile choice: the **Profile** picker now has **NACA 4/5-digit**
      and **Add your own…** as explicit options, with the **NACA code** box shown
      for NACA and **Coordinates** shown for **Add your own…**.
- [x] Parse pasted `.dat` coordinates when the host's single-line **Coordinates**
      box collapses the file's newlines into spaces (pair every run of numbers
      on a line). Reproduced with `FAD24.dat`.
- [x] Bump to 0.4.1, rebuild the wasm and repackage.

## Requested changes (0.4.0)
- [x] Add a pen/Edit action to each **Airfoil Sketches** panel row that opens the
      **Update Airfoil** dialog for that managed sketch. The host table has no
      per-row button widget, so the pen is a column and a single click on the row
      runs the edit entry.
- [x] Add a general **+ Airfoil** button to the panel toolbar that opens the
      **Airfoil Sketch** (Create) dialog.
- [x] Add the `forms@0.1` capability and `new`/`edit` panel entries; keep
      `runtime.ui` and `describe()` in sync; add tests, rebuild and repack.
- [x] Add a docked **Airfoil Sketches** panel listing every managed sketch and
      its profile (Sketch, Profile, Points), with a **Refresh** button, opened
      from its own ribbon tool.
- [x] Give the ribbon tools distinguishable icons: an airfoil with a **+** for
      Create, an airfoil with a **pencil** for Update, and a list badge for the
      panel tool.
- [x] Rebuild `airfoil-sketch.wasm` and `airfoil-sketch.zip`; the 12 unit tests
      pass. `plugin check` / `plugin test` could not run here (the installed CLI
      wrapper points at a missing app), so the new `panel`, `new` and `edit` cases
      still need a CLI run.

## Requested changes (0.2.0 → 0.3.0)
- [x] Default plane is always **XZ** (dialog default and plugin fallback)
- [x] Fix XZ orientation: the airfoil is upside down. XZ sketches are created
      with `flip: true`, so sketch +y is world +Z; positive tilt stays nose-up.
- [x] Allow the sketch plane to be a **construction plane**, by name or feature
      id, in the Create dialog (with a Flip profile option)
- [x] Update tool: select the sketch by **clicking a curve or its profile**
      (`sketch_curve` / `profile` selection; resolves `sketch` id or
      `sketch_name`)
- [x] Update tool: **fetch the selected sketch's current parameters** and
      prefill the form via the `dialog@0.1` hook (chord, tilt, origin X/Y,
      points, airfoil, named airfoil, coordinates)
- [x] Update tool: edit **all** values there and apply them on Finish, then
      redraw the sketch; the plane can also be changed with `sketch.redefine`
- [x] Prefill mechanism: `dialog@0.1` dialog hook (`update-fields`)
- [x] Cap the point count at **200** (schema, plugin validation, README, tests)
- [x] Keep the dialog schema inside the host's supported subset (no `pattern`,
      no `multipleOf` on integers)
- [x] Re-run `plugin check` / `plugin test`, bump to 0.3.0, repackage
- [x] Add unit tests for the dialog hook patches (10 tests)

## Later / UI polish (0.3.0)
- [x] Pick a plane by clicking it **in the viewport and in the browser** (Create and
      Update): Plane › **Pick a face…** uses a `face` selection field
      (`plane_face`) and passes the pick to `sketch.create` / `sketch.redefine`.
      Construction planes still use the name/id field because the host's plugin
      form API has no `plane` selection category (0.57).
- [ ] Pick an existing sketch **in the browser**. **Blocked by the host API**
      for the same reason; the viewport `sketch_curve` / `profile` pick works in
      Update and in Create's existing-sketch mode.
- [x] Create tool: **Add to existing sketch** toggle. With it on, click a curve
      or profile of an existing sketch in the viewport and the airfoil is added
      to it. The parameter prefix is the sketch name with non-identifier
      characters replaced by `_`; Update removes only the airfoil's own curves.
- [x] Make the dialog **Preview** work. The host (0.57) paints previewed sketch
      curves only for its native sketch tools, not for plugin dialogs. In a
      dialog preview the plugin therefore patches the redrawn profile into a
      zero-thickness surface on the sketch plane, in the throwaway preview
      session only; Run makes the real sketch and no surface. The preview also
      calls `view.fit` once. Verified in the live UI on 0.57.0.
- [x] Add the **Flip profile** checkbox to the Update dialog; it turns the
      sketch in place with `sketch.redefine`.
- [ ] Use a **slider plus editable value box** for bounded numbers (`points`,
      `tilt`). **Blocked by the host API**: a plugin number field is drawn as one
      editable box; the host has no slider field or annotation in 0.57.
- [x] Fix dialog **field order and section grouping**: only the first field of
      each group carries `x-solidcraft-section`, so Sketch, Profile and
      Placement each appear once, in the intended order.
- [x] Investigate host support: plane/browser picks and slider fields need host
      API additions; preview and viewport sketch picks are supported.
- [x] Create dialog hook: offer a free default name (`Airfoil_2`, …) and a hint
      when a typed name's parameters already exist, so a preview works at once
      on a design that already has an `Airfoil` sketch.

## Discovery / groundwork
- [x] Read the SolidCraft plugin developer manual
- [x] Find the installed SolidCraft CLI (`/usr/bin/solidcraft-cli`) and Rust toolchain
- [x] Obtain the plugin WIT (`craft:plugin@0.2.0`) from upstream
- [x] Study a working plugin manifest (Airfoils & Wings) for dialog/ribbon syntax
- [x] Prove that sketch point expressions can reference user parameters and rebuild
- [x] Prove that two fit-point splines sharing endpoints form one closed profile
- [x] Prove that `sketch.edit` → `sketch.delete(curves)` → redraw works for updates

## Airfoil data / geometry
- [x] NACA 4-digit formulas (camber + thickness, closed trailing edge)
- [x] NACA 5-digit formulas (simple and reflexed camber lines)
- [x] Validate NACA 4/5-digit output against UIUC reference coordinates
- [x] Bundle a small catalog of named profiles (MH 30, MH 32, MH 33, MH 43,
      MH 45, MH 60, RG 15, RG 14, RG 12, SD7037, S1223, E387, FX 63-137,
      Clark Y)
- [x] Add a `named_airfoil` dropdown in the dialog for the bundled special
      profiles (they have no closed-form equation, unlike NACA)
- [x] Parse custom Selig and Lednicer `.dat` coordinate text
- [x] Resample any profile to the requested number of points
- [x] Split a profile into upper/lower surfaces with shared LE/TE
- [x] Close open trailing edges with a line

## Plugin behaviour
- [x] Create user parameters named `{sketch}_{parameter}` with comments
  - [x] `chord`, `tilt`, `origin_x`, `origin_y` drive the sketch live
  - [x] `points` records the point count for Update
  - [x] `airfoil` text parameter records the profile (used by Update)
  - [x] `coordinates` text parameter for custom profiles
- [x] Create the sketch on the selected plane (XZ default, XY, YZ, or a
      construction plane), with XZ flipped upright
- [x] Parameterize every spline point by chord, tilt, origin expressions
- [x] Add an "Update Airfoil" entry that selects a sketch by clicking, prefills
      every parameter, and redraws it
- [x] Friendly validation and errors (bad name, unknown airfoil, duplicates, bad coords)
- [x] Manifest: ribbon tool(s), dialog fields (name, plane, plane name, flip,
      airfoil, chord, tilt, origin X/Y, point count, custom coordinates),
      dialog hook, limits, permissions

## Build / verify / ship
- [x] Build the wasm32 module and wrap it as a component
- [x] `solidcraft-cli plugin check` — no problems
- [x] Add and run `solidcraft-cli plugin test` cases (NACA 4, NACA 5 simple and
      reflexed, MH 60, RG 15 rebuild, planes, construction plane, custom Selig,
      custom Lednicer with open TE, adding to an existing sketch with a space
      in its name, every update field, plane change, flip, 200-point cap, bad
      input) — 25 passed
- [x] Add and run 10 unit tests for the dialog-hook patch output
- [x] Package the `.zip` and write a README (`airfoil-sketch.zip`, `README.md`)
- [x] Add the Workshop listing manifest (`solidcraft-workshop.json`) with the
      `airfoil-sketch.zip` package and `docs/cover.png`; publishing still needs a
      `v0.4.0` tag on the default branch.
- [x] `cargo clippy` clean
- [x] Install the plugin in the SolidCraft UI and try both ribbon tools
      (0.3.0: Create preview and Update on 0.57.0).

## Possible follow-ups
- [ ] Optional tilt pivot parameter (currently the leading edge)
- [ ] More named profiles, or loading a user `.dat` file through a folder grant
- [ ] Give named profiles their own dialog section: pick the profile family
      (MH, RG, …) in one dropdown, then a second dropdown listing that family's
      available profiles.
- [ ] Query an airfoil online from a search box in the dialog, against an online
      coordinate database (needs a network permission, which the Workshop does
      not currently offer).
- [x] A panel listing the managed sketches and their profiles (0.4.0)
- [ ] Host-side: let `preview::paint_sketches` paint the sketches of the plugin
      dialog being previewed (`app.plugin_menu.previewed`), so plugin previews
      show real sketch curves instead of the zero-thickness surface stand-in.
