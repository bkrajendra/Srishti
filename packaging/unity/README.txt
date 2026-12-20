Srishti Unity client for Windows x64: a 3D window onto a running Srishti world.

It does not run a world itself. Start a Srishti host first (srishti-windows-x86_64.zip,
start.cmd), then double-click Srishti.exe. It connects to ws://127.0.0.1:8080 by default.

Another host: open Settings (bottom left) and enter its address, or start it with
  Srishti.exe -srishti-host 192.168.1.20:8080
A host behind a path works too, e.g. https://srishti.rajendrakhope.com/live

Settings keep the host address and admin token as plain, unencrypted text in your user
profile (registry key HKCU\Software\Srishti\Srishti).

Tuned for a GTX 1050 Ti class GPU (4 GB) at 1080p on Medium quality.
Windows: if SmartScreen warns about an unrecognised app, choose "More info", then "Run anyway".

Docs and source: https://github.com/bkrajendra/Srishti
