Srishti Unity client for Windows x64: a 3D window onto a running Srishti world.

It does not run a world itself. Double-click Srishti.exe and it opens the public world
at https://srishti.rajendrakhope.com/live.

Your own world: start a Srishti host (srishti-windows-x86_64.zip, start.cmd), then open
Settings and enter 127.0.0.1:8080, or start the client with
  Srishti.exe -srishti-host 127.0.0.1:8080
Any other host works the same way, e.g. 192.168.1.20:8080.

Keys: press ? (or the ? button at the bottom) for the keys card. It opens by itself the
first time a world loads.

Settings keep the host address and admin token as plain, unencrypted text in your user
profile (registry key HKCU\Software\Srishti\Srishti).

Tuned for a GTX 1050 Ti class GPU (4 GB) at 1080p on Medium quality.
Windows: if SmartScreen warns about an unrecognised app, choose "More info", then "Run anyway".

Docs and source: https://github.com/bkrajendra/Srishti
