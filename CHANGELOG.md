# Changelog

All notable changes to Tê Tê are written down here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [0.1.0-beta.1] - 2026-12-27

The first build to try. It is a beta: read what it lists before you say yes.

### Added

- Health screen with one score and a short list of things worth a look.
- Cleanup screen that groups files by how sure Tê Tê is, moves them to the Recycle Bin, gets them back, or deletes them for good after asking again.
- Startup screen to choose what opens with the PC, with pins for the apps you need.
- Drawings screen to find Revit and AutoCAD files and preview them.
- A log of everything done, English and Vietnamese, and a `--demo` mode with invented data.

### Safety

- Deleting for good asks a second time, and that answer cannot be given by a double click.
- In the temporary folder only kinds of files that are surely throwaway come ticked. Unfamiliar files wait for you.
- Whatever you take back from the Recycle Bin comes back unticked.
