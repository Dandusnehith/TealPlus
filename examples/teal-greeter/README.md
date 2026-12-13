# Teal+ Go executable example

This example was scaffolded with Teal+ and built with its Go toolchain integration.

From this directory, run:

```powershell
teal sdk install go
teal test
teal build
.\build\teal-greeter.exe Ada Lovelace
```

The executable prints `Welcome, Ada Lovelace!`. With no name, it greets `developer`.

Teal+ uses the official Go compiler to create the Windows executable; TX projects are interpreted and do not compile to `.exe`.

Download the [prebuilt Windows executable](https://github.com/Dandusnehith/TealPlus/releases/latest/download/teal-greeter-windows-x64.exe).
