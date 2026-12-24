# Benchmarks

The scripts behind the [benchmark page](https://muhammad-owais-warsi.github.io/arc/benchmark). They install Arc, Postman, Insomnia, Bruno, Yaak and Hoppscotch on one Windows machine and measure each one the same way.

## Run it on GitHub

1. Fork this repository.
2. Open **Actions**, then **Benchmark**, then **Run workflow**.
3. Pick a mode:
   - `measure`: start time, memory, processes and install size, five runs each.
   - `large`: send each app 1, 10 and 50 MB of JSON, three times each, and take the median of how long it stays busy.
   - `walk`: click past each app's first screens and send one request.
   - `probe`: screenshot each app's first screens.
4. To measure unreleased Arc, run **Builds** first and put its run number in `arc_build`.
5. Before `measure` and `large`, text cursor blinking is turned off in Windows, for every app alike, so a blinking cursor is not counted as work.
6. The results show on the run's summary page, and every file is in the `benchmark-windows` download.

## Run it on your own machine

`install.ps1` installs all six apps and writes into `C:\bench`. Use a throwaway Windows machine or virtual machine, not the one you work on.

```powershell
python -m pip install -r bench\requirements.txt
```

```powershell
bench\install.ps1
```

```powershell
python bench\measure.py C:\bench\apps.json bench-results
```

`large` and `walk` need the test server running in another window first:

```powershell
python bench\server.py
```

```powershell
python bench\large.py C:\bench\apps.json bench-results
```

Set `GH_TOKEN` to a GitHub token if the installer hits GitHub's rate limit.

## The files

| File | What it does |
|---|---|
| `install.ps1` | Downloads the latest release of each app and writes `C:\bench\apps.json` |
| `measure.py` | Start time, memory, processes and install size |
| `large.py` | How each app copes with large responses |
| `walk.py` | Clicks past first screens and sends one request |
| `probe.py` | Screenshots of first screens |
| `server.py` | Local test server on port 4200 that serves JSON of any size |
