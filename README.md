<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/logo-on-dark.svg">
    <img src="assets/logo/logo-on-light.svg" height="64" alt="Liveperch">
  </picture>
</p>

**A read-only watcher for Blackmagic streaming encoders.** It sits next to a Web Presenter HD / 4K or Streaming Encoder HD / 4K on your LAN, reads its state, and shows whether the cache is starting to fill.

[Page](https://kajisho5.github.io/Liveperch/) · [Download](https://github.com/kajisho5/Liveperch/releases) · [Manual](docs/manual.md) · [Design document (Japanese)](docs/design.ja.md) · [Roadmap (Japanese)](ROADMAP.md) · [日本語](docs/ja/README.md)

> **Status: a trial version (0.3.1). It has not yet been tried with a real unit.**
> So far it has only been run against a made-up server that answers the way Blackmagic's documents describe. The notice thresholds are provisional. The Windows installer is not signed. The Mac `.dmg` is signed and notarized by Apple from the version after 0.2.0. What has been checked and what has not is in the [manual](docs/manual.md#checked-and-not-checked).

![The Liveperch window: a line runs from the unit through a cache gauge to the destination, above a graph of bitrate and cache](docs/screenshots/18/main-en.png)

<sub>The window reading a made-up unit. The numbers come from that test server, not from a real unit.</sub>

## Download

[Releases](https://github.com/kajisho5/Liveperch/releases): `Liveperch_<version>_x64-setup.exe` for Windows (64-bit), `Liveperch-<version>.dmg` for Macs with Apple silicon (0.2.0 is `Liveperch_0.2.0_aarch64.dmg`). There is no build for Intel Macs yet. The [manual](docs/manual.md#installing-and-opening) says how to open what is not signed.

## What it does

- Read four things from the unit once a second: its state (Idle, Connecting, Streaming, Flushing, Interrupted), bitrate, cache use and stream duration.
- Draw bitrate and cache on one time axis.
- Tell you when the cache starts to fill, and when the unit reports Interrupted.
- Keep a record of each stream, and export it as CSV or as an HTML report to print, to explain to a client what happened and when.

## What it will never do

- **Change the unit.** It does not start or stop a stream and does not change settings. It only sends read requests.
- **Read the stream key.** It never asks the unit for its platform settings, which is where the key is.
- **Talk to anything else.** Only the units you register, by IP address, inside your LAN. No usage data, no cloud. The one exception is looking for a new version, only if you turn it on: at most once a day, and only when no unit is streaming, Liveperch asks GitHub one question. It downloads nothing ([manual](docs/manual.md#new-versions)).
- **Guess.** A value is either read or not read. A unit that cannot be read is never shown as fine.
- **Overstate a number.** Blackmagic's documents do not define whether the reported bitrate is what the encoder made or what left for the line. Liveperch says so on screen and in the report, and reads bitrate together with the cache.

## Keep the unit on its own LAN

Blackmagic's REST API document says nothing about authentication, and the same API can start and stop a stream. Anything on the unit's LAN may be able to control it. Put the unit on a LAN that holds only the streaming equipment ([manual](docs/manual.md#before-you-start-keep-the-unit-on-its-own-lan)). Liveperch cannot prevent this; it only reads.

## Family

Liveperch is the fourth of a small family of tools for live streaming sites: [Livecanary](https://github.com/kajisho5/Livecanary) watches the streaming PC and OBS, [Livecarrier](https://github.com/kajisho5/Livecarrier) sends, and [Livenest](https://github.com/kajisho5/Livenest) prepares the PC.

## Not affiliated

Liveperch is an independent project. It is not affiliated with, endorsed by or supported by Blackmagic Design. Web Presenter and Streaming Encoder are products of Blackmagic Design.

## Licence

MIT. See [LICENSE](LICENSE). The parts Liveperch is built with, and their licences, are listed on its "About" screen and in [THIRD-PARTY-LICENSES.txt](src-tauri/licenses/THIRD-PARTY-LICENSES.txt), which the installers put next to the app.
