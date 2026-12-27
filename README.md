<p align="center">
  <img src="assets/cover.svg" width="100%" alt="Tê Tê: a pixel-art lake under a full moon. A pangolin walks along the shore, curls into a ball and rolls away.">
</p>

<h3 align="center">A calm caretaker for your PC, right in the terminal</h3>

<p align="center">
  See how healthy the machine is, clear what is provably junk,<br>
  and put it back if you change your mind.
</p>

<p align="center">
  <img alt="Status: early build" src="https://img.shields.io/badge/status-early_build-e8b765?style=for-the-badge&labelColor=10212b">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built_with-Rust-b06f38?style=for-the-badge&labelColor=10212b&logo=rust&logoColor=ece8d4">
  <img alt="Windows first" src="https://img.shields.io/badge/Windows-first-5b9bab?style=for-the-badge&labelColor=10212b">
  <a href="LICENSE"><img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-86c79a?style=for-the-badge&labelColor=10212b"></a>
</p>

<p align="center"><b>English</b> · <a href="README.vi.md">Tiếng Việt</a></p>

<br>

<p align="center">
  <img src="assets/demo-en.webp" width="100%" alt="Demo: Tê Tê checks the PC, moves 10.4 GB of junk to the Recycle Bin, deletes it, and the moon grows full.">
</p>

<p align="center"><sub>The moon is your health score. Clear the junk, the moon fills up, and the pangolin comes out for a walk.</sub></p>

> [!NOTE]
> This is a beta. Get the Windows program from [Releases](https://github.com/bavanchun/tete/releases): unzip it and run `tete.exe` in Windows Terminal. The pictures come from the interactive prototype and show example data.

## Try it

To build it yourself, you need [Rust](https://rustup.rs); the right version is picked up from the project.

```powershell
git clone https://github.com/bavanchun/tete
cd tete
cargo run --release -p tete -- --demo
```

`--demo` uses invented data and touches nothing on your PC. Leave it out to look at your own machine: the app then reads your disk, and can move files to the Recycle Bin, delete them from there, and switch startup apps, always after you ask it to. It has had little use on real PCs so far, so read what it lists before you say yes.

## Four screens, no maze

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/health-en.png" alt="Health screen with a score of 68, a half moon and a short list of things worth a look">
      <p><b>Health.</b> One score and a short list of what is worth your time. The near ridge is CPU load, the lake is RAM.</p>
    </td>
    <td width="50%" valign="top">
      <img src="assets/cleanup-en.png" alt="Cleanup screen with files grouped by how sure Tê Tê is that they are junk">
      <p><b>Cleanup.</b> Files are grouped by how sure Tê Tê is about them. Each row says what it is, why it can go, and what happens next.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/startup-en.png" alt="Startup screen listing the apps that open with the PC">
      <p><b>Startup.</b> Choose what opens with the PC. Pin the apps you need and they cannot be switched off by accident.</p>
    </td>
    <td width="50%" valign="top">
      <img src="assets/drawings-en.png" alt="Drawings screen with a list of Revit and AutoCAD files and a floor plan preview">
      <p><b>Drawings.</b> Find Revit and AutoCAD files, preview them, and see which version saved them before you open one.</p>
    </td>
  </tr>
</table>

## Careful by design

A pangolin rolls into a ball when it is unsure. Tê Tê does the same: when it cannot tell, it leaves the file alone.

- **Evidence before action.** Only what passes every check is ticked for you. Everything else waits for your decision.
- **The Recycle Bin comes first.** Deleting for good is a separate step that asks again, with the safe answer selected.
- **Undo and a log.** Every change is written down, and the ones that can be undone say so.
- **Honest numbers.** Moving files to the bin does not free any space, so Tê Tê never claims that it does.
- **Quit means quit.** Nothing stays behind in the background.

## At home in the terminal

- Scenery placed dot by dot, with motion that stops when you stop. Press <kbd>M</kbd> to keep it still.
- English and Vietnamese, switched with <kbd>L</kbd>. Shortcuts are designed to work while a Vietnamese keyboard is on.
- Works with the keyboard or the mouse, in windows as small as 80 × 24.

## Roadmap

- [x] Health screen
- [x] Cleanup, with the Recycle Bin, undo and a log
- [x] Startup apps
- [x] Drawings
- [ ] More trials on real Windows PCs
- [x] A beta you can download
- [ ] A stable release
- [ ] macOS and Linux

## Contributing

The house rules are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and licence

Tê Tê is Vietnamese for pangolin. Its approach to cleaning is inspired by [Mole](https://github.com/tw93/Mole) by tw93 and its contributors. Tê Tê is a separate project and is not affiliated with Mole.

Released under the [GPL-3.0](LICENSE) licence.
