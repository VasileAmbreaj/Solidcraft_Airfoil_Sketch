# Development aids

This folder holds optional tools and reference data used while developing the
plugin. Nothing here is needed to build, test or install it.

- `control_client.py` — a small client for a running SolidCraft window's control
  channel (reads `current.port` and its token). It is useful for opening a plugin
  dialog and checking `ui.inspect.preview` in the real UI:

  ```sh
  python3 tests/control_client.py ui.inspect
  python3 tests/control_client.py ui.handles '{}'
  ```

- `refdata/` — UIUC NACA reference coordinates used to validate the NACA 4/5
  implementations.

The real plugin test cases live in `airfoil-sketch/tests/` and are run with:

```sh
solidcraft-cli plugin test airfoil-sketch
```
