Srishti: a persistent world that grows from a few founders into a civilisation.

Quick start
  Linux / macOS:  ./start.sh
  Windows:        double-click start.cmd

The launcher creates a world on first run (./data/srishti.db), runs it, and serves the
observer at http://127.0.0.1:8080/ . Press Ctrl+C to save and stop; the next start
continues the same world.

Manual commands
  srishti-host init --name Valley --seed 42 --humans 10   create a world
  srishti-host worlds                                      list worlds in the database
  srishti-host run [--world <id>]                          run a world and serve the observer
  srishti-host advance --ticks 14400 [--world <id>]        fast-forward headlessly, then exit
  srishti-host --help

Configuration
  Copy srishti.example.toml to srishti.toml in this folder to change the port, database,
  speed or language models. The browser observer in ./web is served automatically.

macOS: if the system says the app "cannot be verified", run once in this folder:
  xattr -dr com.apple.quarantine .
Windows: if SmartScreen warns about an unrecognised app, choose "More info", then "Run anyway".

Docs and source: https://github.com/bkrajendra/Srishti
