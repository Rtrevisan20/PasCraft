<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="imagens/logo/pascraft-fundo-escuro.svg">
    <img src="imagens/logo/pascraft-fundo-claro.svg" alt="PasCraft" width="480">
  </picture>
</p>

[Português](README.md)

A Pascal IDE written from scratch in Rust. It uses the FPC compiler and the LCL components, and
saves ordinary `.pas` and `.lfm` files that Lazarus can open too.

**Status: early version.** The interface is in Brazilian Portuguese only, for now.

> **Warning:** until version 1.0, a new release may change names, properties and folders, and a project made with
> an earlier one may need adjustments, especially with LMX and CraftDAC. Keep a copy of your project before updating.

## Install

You need 64-bit Windows 10 or later and about 1.2 GB of disk space. Lazarus is not required:
PasCraft ships Free Pascal 3.2.4, the LCL from Lazarus 4.8 and the most used packages, and
always uses those.

Get the installer or the `.zip` from the
[releases page](https://github.com/Rtrevisan20/PasCraft/releases). The files are not digitally
signed, so Windows may show a warning before running them.

The first time you open a form, the IDE compiles its designer with FPC. This takes a few seconds.

## What it does

- Form designer with the real LCL components: multiple selection, copy and paste compatible with
  Lazarus, alignment, main menu, collections, tree nodes and list items.
- Code editor with completion, go to declaration, errors as you type, find and replace in the
  whole project, visual line wrap, minimap, changed-line marks, colored block lines, routine
  folding, code formatter, the Lazarus templates and your own (or imported from Delphi) and two files
  side by side.
- Debugger with breakpoints, stepping, variables, expressions and the call stack.
- 32-bit and 64-bit programs, for Windows and Linux, in Debug and Release, each in its own folder like in
  Delphi. Linux programs are built on Windows, and run and debugged through WSL or on another Linux
  machine over SSH. They can be console programs or use LMX; LCL forms are Windows only.
- Project groups with several programs, saved in the `.lpg` format of Lazarus, and a right-click menu on
  each project to compile, build, clean, reorder and more.
- CraftDAC, database components for SQLite, PostgreSQL, Firebird, MySQL and MariaDB, and data modules.
- CraftArgon2 (password hashing with Argon2) and CraftLog (logging), ready in any project: just add the unit
  to `uses`.
- LMX, an early prototype of a visual framework drawn in pure Pascal by CraftSkia, without the LCL or any DLL.
- Component packages (`.lpk`) and plugins, which can be written in Pascal.
- Themes, colors, fonts and keyboard shortcuts, in Delphi, Lazarus or VS Code style.

## Build

    cargo run --release
    cargo test

## License

GPL-3.0-or-later. The `host`, `plugins` and `componentes` folders are MIT, so commercial
components and plugins are welcome. The LCL and the Lazarus packages, in the
`source` folder of the installed IDE, keep their own licenses. The programs you create belong to you.
The JetBrains Mono and IBM Plex Sans fonts in `assets` are under the SIL OFL 1.1.
