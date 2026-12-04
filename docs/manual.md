# Liveperch manual

For Liveperch 0.2.0. [日本語](ja/manual.md)

Liveperch reads the state of Blackmagic streaming encoders (Web Presenter HD / 4K, Streaming Encoder HD / 4K) over the LAN and shows it. It only reads: it does not change the unit's settings, and it does not start or stop a stream.

Liveperch is not affiliated with, endorsed by or supported by Blackmagic Design. Web Presenter and Streaming Encoder are products of Blackmagic Design.

> **Not yet tried with a real unit.** This manual is written from Blackmagic's published documents and from tests against a made-up server that answers like a unit. What has been checked and what has not is listed under [Checked and not checked](#checked-and-not-checked).

## Before you start: keep the unit on its own LAN

Blackmagic's REST API document says nothing about authentication, and the same API can start and stop the stream and change the stream key. So anything on the same LAN as the unit may be able to control it.

Put the unit on a LAN that holds only the equipment for the stream. Do not plug it straight into the venue's LAN, a client's LAN or open Wi-Fi.

This is how the unit is made; Liveperch cannot prevent it. Liveperch itself sends the unit only read requests (`GET`).

## Installing and opening

Download it from the [releases page](https://github.com/kajisho5/Liveperch/releases): the `.exe` for Windows (64-bit), the `.dmg` for a Mac with Apple silicon. There is no build for Intel Macs yet.

- Windows: the installer is not signed, so Windows stops it the first time. When "Windows protected your PC" appears, press "More info", then "Run anyway"
- Mac: from the version after 0.2.0, the `.dmg` is signed with a Developer ID and notarized by Apple. In the automatic checks, the Mac's own check (Gatekeeper) judged it "Notarized Developer ID", so it should open without "Open Anyway". It has not been tried on a real Mac yet. The 0.2.0 `.dmg` is not signed: if it does not open, press "Open Anyway" under System Settings → Privacy & Security

The Windows installer downloads WebView2 (Microsoft's part that draws the window) from Microsoft only if the PC does not have it. Windows 11 comes with it ([Microsoft's page](https://learn.microsoft.com/microsoft-edge/webview2/concepts/evergreen-vs-fixed-version#windows-11-devices-and-windows-10-devices)). That download is the installer's, while installing; Liveperch itself does not do it.

## Registering a unit

1. Press "Units" at the bottom
2. Press "Add a unit" and write a name and the IP address. "Sends to" is your own note; it is not read from the unit
3. "Test" checks, in turn, whether the unit can be reached, whether its REST API answers, and whether the stream state can be read

- Up to 4 units. The main screen shows the first one
- Only addresses inside a LAN: 10.x.x.x, 172.16–31.x.x, 192.168.x.x, 169.254.x.x and IPv6 fc00::/7. IPv6 addresses starting with fe80:: are not accepted for now. Names are not accepted
- Liveperch does not search for units

## Reading the screen

The line at the top is the road from the unit to the destination. The box on it is the cache, filled from the left by how much of it is used. Below, the graph shows the last 10 minutes: bitrate above, cache below.

The unit's words for its state (Idle, Connecting, Streaming, Flushing, Interrupted) are shown as the unit gives them.

| Unit's state | Line and mark |
|---|---|
| Streaming | solid white |
| Connecting | dashed amber |
| Flushing | dashed amber (its meaning is not published) |
| Interrupted | dashed red |
| Idle | dotted (not streaming) |
| Not read | dotted (with the time it was last read) |

### What the numbers mean

- **Bitrate** is the number the unit returns. Blackmagic does not define whether it is what the encoder made or what left for the line. Do not read it as "upload speed" or "line speed"; read it together with the cache
- **Cache** is the share of the cache in use (%), as the unit returns it. The cache is a small built-in memory that holds the picture when the line slows down; Blackmagic's manual says the picture is damaged when it reaches 100%. The size of that memory is not published, so Liveperch does not turn the share into seconds or bytes. For a unit that does not return it, Liveperch says "Not returned by this unit"
- **Stream length** is the unit's own count since the stream started
- **Times** are this PC's clock

### Notices

| Notice | When |
|---|---|
| Look at this | The cache rose 10 points or more above its lowest value in the last 30 seconds |
| Look at this | The cache stayed at 25% or more for 10 seconds |
| Look at this | The unit could not be read while streaming |
| Right now | The unit reports Interrupted |
| Right now | The cache reached 80% or more |
| Right now | At the rise of the last 10 seconds, the cache would reach 100% within 60 seconds |

**Every cache number above is provisional.** None has an official basis; they will be set again after measuring real units.

While the unit reports Flushing or Connecting, the line and the mark are amber.

When a notice is raised, "I have seen this" appears at the top right. Once pressed, the same happening is not noticed again; the mark and the line stay until it recovers.

Outside the window, the only notices are a sound and the tray mark. Both start off; turn them on under "Notices". Liveperch never shows the system's notifications, so nothing appears over the stream. If this PC's sound goes into the stream, leave the sound off.

## When a unit cannot be read

After 3 seconds without an answer, Liveperch shows "Not read". It never keeps showing the last numbers as if they were current. Not read is not the same as stopped: Liveperch may just be unable to see the unit, so it is not shown in red.

"Test" on the units screen shows where it stops.

| It says | Check |
|---|---|
| Could not connect | The unit's power, the IP address, and whether the PC and the unit are on the same LAN. Liveperch cannot tell which it is |
| No answer | Nothing came back within 3 seconds. Liveperch cannot tell whether it reached the unit |
| The REST API did not answer | The REST API came with the unit's software 3.4; units with older software cannot be read. Update the unit with Blackmagic's own utility. Liveperch does not update units |
| Could not read the REST API's answer | The address may be another device |

## The record and exports

When the unit starts to stream, Liveperch keeps one record per stream: every second's state, bitrate, cache and stream length, and what happened (state changes, notices, times it could not read, "I have seen this"). Where it could not read, the record is left empty and not filled from the numbers either side.

The stream key, passphrase and destination URL are never in a record: Liveperch does not read them from the unit.

"Record" at the bottom shows the stream going on, or the last one.

- **Save as CSV**: every second's numbers and the happenings, for a spreadsheet
- **Save a report**: one HTML file, to open in a browser and print on A4 if needed. It always carries the notes on what the numbers mean, and it fetches nothing when opened

Both are written only where you choose in the system's Save window.

### Self-check, and when Liveperch stopped unexpectedly

Each time it starts, Liveperch checks its own files and typefaces (the self-check). "Self-check" at the bottom shows what it found. It checks the typefaces inside the app, the files of registered units and settings, and the records folder. It only says what it found: it fetches nothing and fixes nothing.

When Liveperch, or a part of it such as reading a unit, stops unexpectedly, it keeps the time, its version, the system and the error text in the `crashes` folder on this PC. It sends them nowhere. Some ways of stopping leave no record, such as a forced quit or a power cut.

When there is a record you have not seen, or the self-check found something to look at, one line says so at the top of the main screen. It shows only when no unit is registered, or every registered unit is read and reports Idle. It never shows while a unit streams.

"Write to a file" on the self-check screen puts the results and the records into one text file, where you choose in the Save window. The error text can hold folder names from this PC. Read the file before you hand it to anyone.

### Where things are kept, and how to delete them

The records, the registered units and the settings are in this folder:

- Windows: `%APPDATA%\com.seventhwell.liveperch\`
- Mac: `~/Library/Application Support/com.seventhwell.liveperch/`

| What | Where |
|---|---|
| Records (one per stream) | the `records` folder |
| Registered units | `units.json` |
| Sound and tray mark settings | `settings.json` |
| The last good copy of the two files above | `units.json.good`, `settings.json.good` |
| A file that could not be read | `units.json.damaged` and so on. A file written by a newer Liveperch is kept as `units.json.format-2` and so on |
| Whether to look for new versions, and GitHub's last answer | `updates.json` (and its copy, `updates.json.good`) |
| Records of Liveperch stopping unexpectedly | the `crashes` folder. Those older than 30 days, and beyond the newest 50, are deleted at start |

Liveperch never deletes a file that could not be read. It sets the file aside under the names above, puts the last good copy in its place, and says so in the window. A file that is there but cannot be opened (for example, while another program holds it) is left where it is and is not written over. If `updates.json` could not be read, Liveperch asks nothing until you choose again whether to look for new versions.

When it starts, Liveperch deletes the records last written more than 30 days before. To delete them sooner, close Liveperch and delete the files in `records`. Deleting the whole folder also deletes the registered units and the settings.

## New versions

Liveperch can tell you when a new version is out. It is off until you turn it on: until then, Liveperch asks nothing. Until you choose, a line at the top of the main screen asks you to.

- Turn it on in **About** → **Updates** → **Look for new versions**. You can turn it off there at any time
- When it is on, Liveperch asks GitHub at most once a day, and only when it can tell that no unit is streaming: no unit is registered, or every unit is read and reports Idle. While a unit streams, or while a unit cannot be read, it does not ask. **Look now** does not wait a day, but waits for the same conditions
- GitHub gets this PC's IP address, the time and the name "Liveperch". Liveperch sends no version, system, unit address or name
- A new version shows as one line at the top of the main screen, without colour, sound or tray mark. The line waits while a unit may be streaming
- Liveperch downloads nothing and changes nothing. **Open the release page** opens Liveperch's page on GitHub in your browser. Download the installer there, close Liveperch, and install it by hand
- A new major version (such as 1.0.0) is shown with a request to read the release notes first
- A new version is published as a test version first, and becomes the one Liveperch tells about 3 days later. A test version is never shown

## Who it talks to

- Only the units you registered, and only with read requests (`GET`)
- It reads two places on the unit: `/system/product` (product name and software version) and `/livestreams/0` (the stream state)
- It never reads `/livestreams/0/activePlatform`, which holds the stream key and passphrase, and never connects to TCP 9977, which sends the stream key as soon as anything connects
- The exchange is plain `http://`, not encrypted, as in every example in Blackmagic's documents. Only the state numbers go over it
- It does not search for units. It sends no usage data
- The one exception is looking for a new version, only if you turn it on (see [New versions](#new-versions))
- The typefaces are inside the app, not fetched

## Checked and not checked

### Checked

- How it works against a made-up server that answers in the shape of Blackmagic's documents. Automatic tests also check that it sends nothing but `GET`, reads nothing but the places above, and never asks for the stream key
- On Windows and macOS, the automatic checks build the app, open it and take screenshots
- Opening a saved report causes no network traffic (checked in Chromium)

### Not checked

- Any real unit: Web Presenter HD / 4K and Streaming Encoder HD / 4K have not been tried yet
- The notice thresholds: all provisional
- Receiving state changes over WebSocket: not in yet
- Whether reading once a second affects the unit's stream
- Sound, the tray mark and the Save window on real Windows and Mac PCs
- The CSV in Excel; the report in browsers other than Chromium
- The Windows installer putting WebView2 in
- Opening the signed and notarized `.dmg` on a real Mac (Apple's notarization check passed in the automatic checks)

## Licences

Liveperch is under the MIT licence. The parts it is built with and their licences are on the "About" screen and in `THIRD-PARTY-LICENSES.txt`, installed with the app.
