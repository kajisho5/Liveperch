<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/logo-on-dark.svg">
    <img src="assets/logo/logo-on-light.svg" height="64" alt="Liveperch">
  </picture>
</p>

**A read-only watcher for Blackmagic streaming encoders.** It sits next to a Web Presenter HD / 4K or Streaming Encoder HD / 4K on your LAN, reads its state, and shows whether the cache is starting to fill.

[Design document (Japanese)](docs/design.ja.md) · [Roadmap (Japanese)](ROADMAP.md) · [Screen mock-ups](docs/design/screens/) · [日本語](docs/ja/README.md)

> **Status: design draft, waiting for approval (the logo is decided). Nothing is built and there is nothing to download.**
> The design document, the logo and the screen mock-ups were made on 2026-12-04. No application code exists in this repository yet.

![Design mock-up of the Liveperch window: a line runs from the unit through a cache gauge to the destination, above a chart of bitrate and cache](docs/design/screens/P2-Filling.png)

<sub>A design mock-up, not a screenshot. The application does not exist yet, and the numbers in the picture are drawn, not measured.</sub>

## What it is meant to do

- Read four things from the unit once a second: its state (Idle, Connecting, Streaming, Flushing, Interrupted), bitrate, cache use and stream duration.
- Draw bitrate and cache on one time axis.
- Tell you when the cache starts to fill, and when the unit reports Interrupted.
- Keep a record you can export afterwards, to explain to a client what happened and when.

## What it will never do

- **Change the unit.** It does not start or stop a stream and does not change settings. It only sends read requests.
- **Read the stream key.** It never asks the unit for its platform settings, which is where the key is.
- **Talk to anything else.** Only the units you register, by IP address, inside your LAN. No usage data, no cloud.
- **Guess.** A value is either read or not read. A unit that cannot be read is never shown as fine.
- **Overstate a number.** Blackmagic's documents do not define whether the reported bitrate is what the encoder made or what left for the line. Liveperch says so on screen and in the report, and reads bitrate together with the cache.

## Family

Liveperch is the fourth of a small family of tools for live streaming sites: [Livecanary](https://github.com/kajisho5/Livecanary) watches the streaming PC and OBS, [Livecarrier](https://github.com/kajisho5/Livecarrier) sends, and [Livenest](https://github.com/kajisho5/Livenest) prepares the PC.

## Not affiliated

Liveperch is an independent project. It is not affiliated with, endorsed by or supported by Blackmagic Design. Web Presenter and Streaming Encoder are products of Blackmagic Design.

## Licence

MIT. See [LICENSE](LICENSE).
