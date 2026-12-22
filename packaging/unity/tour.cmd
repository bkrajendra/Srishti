@echo off
rem The drone tour in a borderless 1080p window at 30 frames a second, for watching or streaming.
start "" "%~dp0Srishti.exe" -srishti-tour -srishti-fps 30 -popupwindow -screen-fullscreen 0 -screen-width 1920 -screen-height 1080
