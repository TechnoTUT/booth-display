# booth-display

A controller system that drives a tiled booth display built from LG Display LD290EJS-FPN1 panels (1920x540) and keeps them in sync.

It crops a single virtual canvas into one region per display and streams all of them at once over low-latency UDP (H.264 Annex-B). It is made of three parts:

- **Backend (Go, `controller/`)**: the `display-controller` binary. HTTP/WebSocket API, `config.yaml`, and it runs and supervises the media core. The Web GUI is embedded in it.
- **Media core (Rust, `core/`)**: the `booth-core` binary. NDI input, canvas mixer, per-display H.264 encoding and UDP streaming. NDI goes through the `ndi` crate of [moip-engine](https://github.com/TechnoTUT/moip-engine), included as a git submodule (`moip-engine/`).
- **Frontend (Vue 3, `controller/frontend/`)**: the Web GUI.

See [docs/](docs/) for the architecture and protocol details:
- System architecture: [docs/architecture.md](docs/architecture.md)
- Video streaming protocol: [docs/streaming-protocol.md](docs/streaming-protocol.md)
- Development notes and environment setup: [docs/development.md](docs/development.md)

## Requirements

- OS: Linux (Debian 12+, Ubuntu 22.04+, AlmaLinux / RHEL 9+, Fedora 39+, etc.)
- Go: 1.26 or later
- Rust: stable (cargo), with a C compiler (`gcc`)
- Node.js: 20 or later
- libx264 runtime library (`libx264-164` on Debian/Ubuntu, `x264-libs` from RPM Fusion): the software encoder, used when VA-API is unavailable. booth-core loads it at run time and does not bundle it.
- FFmpeg: 6.0 or later, only for video-file and rainbow input and the `vaapi-ffmpeg` comparison encoder. Without it, test pattern, logo, Meitetsu display and NDI input and both regular encoders still work.
- A Japanese font (`fonts-noto-cjk`), only for the Meitetsu display
- Intel VA-API driver for fast encoding at low CPU load: `intel-media-driver` (iHD) on 5th-gen Broadwell and newer, or the legacy `i965` driver on 3rd/4th-gen Ivy Bridge / Haswell (the reference target is a Core i5-3470)
- NDI runtime (`libndi.so.6`) for NDI input: installed from the official NDI SDK for Linux with `make setup-ndi` (see [NDI runtime](#ndi-runtime))
- uv: Python package manager (only for the client simulator)
- To build the Android client:
  - JDK 17 or later
  - Android SDK (`platforms;android-34`, `build-tools;34.0.0`)
  - Point to the SDK with `sdk.dir=...` in `android-client/local.properties` or with the `ANDROID_HOME` environment variable

---

## Setup

On a new machine, in this order (each step is explained in its own section below):

```bash
# 0. Clone with the moip-engine submodule (or, in an existing clone:
#    git submodule update --init; make build also does this)
git clone --recurse-submodules https://github.com/TechnoTUT/booth-display.git

# 1. VA-API driver, libx264 and (optionally) FFmpeg
#    → see "Encoders (VA-API and libx264) setup"

# 2. NDI runtime: downloads the official NDI SDK for Linux, shows its license,
#    installs libndi.so.6 to /usr/local/lib and registers it with the dynamic linker (sudo)
make setup-ndi

# 3. Frontend dependencies (once, and after package-lock.json changes)
npm --prefix controller/frontend ci

# 4. Build and run
make build
./controller/bin/display-controller -config config.yaml
```

Then open the Web GUI at `http://<host>:8080/` (the port is `server.http_port` in `config.yaml`).

Optional, for development:

- `make run-simulator`: client simulator, a stand-in for the displays (needs `uv`; its Python dependencies are installed automatically)
- `make ndi-stamp-sender`: NDI test sender for measuring NDI latency (see [docs/development.md](docs/development.md))

Python and a `.venv` are not needed to run the controller.

---

## Encoders (VA-API and libx264) setup

The media core encodes in hardware through **VA-API** on Intel integrated graphics (Intel HD / UHD Graphics), calling libva directly (no ffmpeg in between). This keeps CPU load and latency to a minimum and makes simultaneous real-time 30 fps output to several displays stable. On systems without VA-API it automatically falls back to CPU software encoding with libx264, also driven in-process. Only the libva runtime, the driver and the libx264 runtime are needed; building needs no headers for either.

### 1. Install packages

#### AlmaLinux / Rocky Linux / RHEL / Fedora
```bash
# Enable the RPM Fusion / EPEL repositories (if not already enabled)
sudo dnf install -y epel-release
sudo dnf install -y --nogpgcheck https://mirrors.rpmfusion.org/free/el/rpmfusion-free-release-$(rpm -E %rhel).noarch.rpm

# Install the VA-API driver, diagnostic tools, libx264 and FFmpeg (FFmpeg is optional)
sudo dnf install -y libva-utils intel-media-driver x264-libs ffmpeg
```

#### Ubuntu / Debian
```bash
sudo apt update
sudo apt install -y vainfo intel-media-va-driver-non-free libx264-164 ffmpeg   # ffmpeg is optional
# (for the open-source driver, use intel-media-driver or intel-media-va-driver instead)
```

#### Ivy Bridge / Haswell (e.g. Core i5-3470)

The iHD driver does not support these GPUs. Install the legacy i965 driver instead and select it:

```bash
# AlmaLinux / RHEL / Fedora (RPM Fusion)
sudo dnf install -y libva-intel-driver
# Ubuntu / Debian
sudo apt install -y i965-va-driver

# Only needed when both drivers are installed
export LIBVA_DRIVER_NAME=i965
```

`vainfo` should then list `VAProfileH264ConstrainedBaseline : VAEntrypointEncSlice`. The i965 driver prints a `Not using hybrid_drv_video.so` notice; it is harmless. If VA-API cannot start, the controller falls back to libx264, which keeps up with three 1920x540 outputs on a Core i5-2400S (about 1.5 cores).

> **Ivy Bridge (the i5-3470 target) has not been tested yet.** VA-API with the i965 driver has run on Skylake and Sandy Bridge.

### VT-d (IOMMU) must be off for the integrated GPU

On a Sandy Bridge machine with VT-d enabled, VA-API encoding for three displays froze the whole machine within seconds, leaving nothing in the logs. Turn VT-d off in the BIOS, or keep it and exclude the GPU with the kernel parameter `intel_iommu=igfx_off` (not tested yet). `sudo dmesg | grep 'VT-d active for gfx'` prints nothing when the GPU is excluded.

### 2. Verify

```bash
# Check that a VA-API device is present (e.g. renderD128)
ls -l /dev/dri/renderD*

# Check for H.264 encode support (VAEntrypointEncSlice)
vainfo

# Optional: check that FFmpeg has the VA-API encoder (only for encoder: vaapi-ffmpeg)
ffmpeg -hide_banner -encoders | grep h264_vaapi
```

After `make build`, the controller log shows which encoder runs, e.g. `[encoder] VA-API: Intel i965 driver ... (EncSlice, derived image)`, and `/api/status` reports it as `pipeline.encoder` (`vaapi`, `vaapi-ffmpeg` or `libx264`). `LIBVA_DRIVER_NAME=i965` or `iHD` forces a driver.

> **Note**: The user running the controller needs access to `/dev/dri/renderD128`. If needed, add the user to the `render` (or `video`) group with `sudo usermod -aG render $USER` and log in again.

---

## Building

The Makefile in the repository root builds the frontend (Vue 3), the media core (Rust) and the backend (Go) together. The frontend build output is embedded into the Go binary.

```bash
# Build frontend and backend
make build

# Run tests
make test
```

The build produces `controller/bin/display-controller` and, next to it, `controller/bin/booth-core`. Keep the two together: the controller looks for `booth-core` in its own directory, then on `PATH` (or pass `-core /path/to/booth-core`).

Individual targets for development:
```bash
make build-frontend  # Build the frontend only
make build-core      # Build the Rust media core only (initializes the submodule if needed)
make build-backend   # Build the Go controller only
make dev-frontend    # Start the frontend dev server (Vite)
```

---

## Running

Run the binary with a config file:

```bash
# Start normally
./controller/bin/display-controller -config config.yaml

# Or start via make
make run
```

Then open the dashboard in a browser:
- Web GUI dashboard: `http://localhost:8080`

---

## Container image and Kubernetes

[Containerfile](Containerfile) builds one image with `display-controller` and `booth-core`, the VA-API drivers (iHD and i965), libx264, FFmpeg and Noto Sans CJK (for the Meitetsu display). It runs as UID 10001 and keeps `config.yaml` on the `/data` volume: on the first start the entrypoint copies it from `/etc/booth-display/config.yaml` (the image's default, or a ConfigMap mounted there), and from then on the Web GUI saves its changes to `/data/config.yaml`. Video files go in `/data/assets/`. Arguments are passed on to `display-controller` (e.g. `-auto-start`).

```bash
git submodule update --init
podman build -t booth-display -f Containerfile .
```

The NDI runtime is **not** in the image, because of the NDI SDK license. `install-ndi-sdk.sh` is: with `NDI_LIB_DIR=/ndi` it only copies `libndi.so*` there (no sudo, no ldconfig), and the image already sets `NDI_RUNTIME_DIR_V6=/ndi`.

Pushing a controller release tag `controller-vX.Y.Z` makes GitHub Actions ([image.yml](.github/workflows/image.yml)) push `ghcr.io/technotut/booth-display:X.Y.Z`, and `:latest` unless the version has a pre-release suffix. Pull requests that touch the image only build it.

[deploy/k8s/](deploy/k8s/) is a sample for the TechnoTUT cluster (kustomize, in the style of [TechnoTUT/Infra](https://github.com/TechnoTUT/Infra)'s `k8s/manifest`):

- An init container fetches the NDI runtime from the official SDK on every start (`NDI_ACCEPT_LICENSE=yes`: whoever deploys it accepts the NDI SDK license). Without WAN access the pod still starts, without NDI input.
- Multus attaches the pod to the AV VLAN (`kube-public/vlan20-bridge`) for NDI, and `ndi-config.v1.json` points NDI at the Discovery Server. Video to the displays leaves through the pod network and is routed; the displays answer to the source address and port, so their control messages come back through conntrack.
- `config.yaml` (the seed; set the displays' IPs) and the data volume (NFS PVC). Replace `/data/config.yaml` on the PVC, or delete it, to apply a changed seed.
- `vaapi-patch.yaml` hands the node's Intel GPU to the pod (hostPath `/dev/dri`, privileged, the node's `render` group ID, a node label). Remove it from `kustomization.yaml` to encode with libx264 only.

`kubectl kustomize deploy/k8s` shows the result.

---

## Android client app (android-client/)

The app that receives and displays the video on the LG Display LD290EJS-FPN1 (Android 7.1 / 1920x540).

### Features
- Hardware H.264 decoding with MediaCodec, rendering directly to a SurfaceView
- Low-memory design for 1 GB RAM (no intermediate Bitmaps, which avoids OOM)
- Immersive full-screen mode and auto-start on boot (BOOT_COMPLETED)

### Building
Set up the Android SDK listed under Requirements first.

```bash
cd android-client

# Debug build (signed, so it can be installed on the device as is)
./gradlew assembleDebug
```
Output: `android-client/app/build/outputs/apk/debug/app-debug.apk`

```bash
# Install on the device
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

> The release build (`./gradlew assembleRelease`) has no signing config, so it produces `app-release-unsigned.apk`, which cannot be installed until you sign it.

## NDI runtime

The media core (`booth-core`) receives NDI through the NDI SDK library (`libndi`), loaded at runtime by moip-engine's `ndi` crate, so building needs no SDK. Install it once per machine from the official NDI SDK for Linux:

```bash
make setup-ndi   # scripts/install-ndi-sdk.sh: downloads the SDK, shows its license, installs libndi.so.6 to /usr/local/lib (sudo)
```

The script registers `/usr/local/lib` with the dynamic linker (`/etc/ld.so.conf.d/ndi-sdk.conf`) when it is not searched already, as on Fedora/RHEL. `PREFIX=/opt/ndi make setup-ndi` installs elsewhere. On further machines, `NDI_ACCEPT_LICENSE=yes make setup-ndi` skips the license prompt once you have accepted it.

The library is looked for in this order:

1. `$NDI_RUNTIME_DIR_V6/libndi.so.6` (the NDI SDK's environment variable)
2. `libndi.so.6` / `libndi.so` on the system library path
3. `/usr/local/lib/libndi.so.6`, then `/usr/lib/libndi.so.6`

Without it, everything except NDI input works, and the GUI shows why NDI is unavailable.

NDI finds senders over mDNS (UDP 5353). If a firewall blocks it, list sender addresses in the NDI configuration file (`~/.ndi/ndi-config.v1.json`, or the directory named by `NDI_CONFIG_DIR`):

```json
{"ndi": {"networks": {"ips": "192.168.1.20,192.168.1.21"}}}
```

## Client simulator (tools/simulator/)

Lets you check the stream without real hardware: it decodes the H.264 stream received over UDP and shows it in a web browser. Its Python dependencies are declared inside the script (inline script metadata), and `uv run` installs them into a cached environment on first run.

```bash
# Start the simulator for display-1 (UDP :8554), then open http://localhost:9001
make run-simulator
```

## Configuration (config.yaml)

Sets the server ports, the virtual canvas resolution, and each display's destination IP/port and crop position.

> `ip: "127.0.0.1"` in the example below is for local testing with the simulator. For real hardware, change it to the actual IP address of each display (Android client).

```yaml
server:
  http_port: 8080
  default_stream_port: 8554
  ws_ping_interval_sec: 5

canvas:
  width: 5760
  height: 540
  fps: 30

displays:
  - id: "display-1"
    name: "Display Left"
    ip: "127.0.0.1"
    port: 8554
    width: 1920
    height: 540
    crop_x: 0
    crop_y: 0
    bezel_padding_right: 0

  - id: "display-2"
    name: "Display Center"
    ip: "127.0.0.1"
    port: 8555
    width: 1920
    height: 540
    crop_x: 1920
    crop_y: 0
    bezel_padding_right: 0

  - id: "display-3"
    name: "Display Right"
    ip: "127.0.0.1"
    port: 8556
    width: 1920
    height: 540
    crop_x: 3840
    crop_y: 0
    bezel_padding_right: 0

media:
  default_mode: "testpattern" # "testpattern", "video", or "ndi"
  video_file: ""

pipeline:
  encoder: "auto" # "auto" (prefer VA-API, fall back automatically), "vaapi", "vaapi-ffmpeg" (VA-API through ffmpeg, for comparison) or "software"
  vaapi_device: "/dev/dri/renderD128" # VA-API device node
  send_rate_mbps: 0 # pacing of each display's packets in Mbps; 0 = default (80), -1 = off

train: # the Meitetsu display source (`train`), see below (every field is optional)
  plmux_url: "http://plmux:8080" # the BPM comes from here; empty shows ---
```

### Meitetsu display (`train` source)

The `train` source (Source: *Meitetsu Display*, or the *Meitetsu Display* tile in Scenes) draws the information display above the doors of a Meitetsu (名鉄) train over the whole canvas: the car number, a no-smoking mark and the toilet pictogram, the service type and destination with their station number badges, the next station, and a scrolling English ticker. The texts cycle through **kanji, hiragana and English** (4 seconds each by default). Where the train shows its speed, it shows the **BPM of the tempo master deck of [plmux](https://github.com/TechnoTUT/plmux)** in red seven-segment digits (`---` when there is no master deck or plmux cannot be reached). The source is called `train` in the API and in `config.yaml`.

The texts are edited in the Web GUI (Config tab, *Meitetsu Display*), or in the `train:` section of `config.yaml`. The Web GUI has presets for the service types (特急, 快速特急, 急行, 快速急行, 準急, 普通) and for the stations: choose a line (the five routes of the 1200 series, every station with its station number), then the destination and the next station from it; a preset only fills the form until it is saved. Each of `kind`, `destination`, `destination_suffix`, `destination_prefix`, `next_label` and `station` has a `kanji`, `hiragana` and `english` text; one left empty shows the kanji (the English suffix is empty on purpose: "For Shin Unuma").

| Key | Shown as |
|---|---|
| `car` | car number (`号車` is added) |
| `kind`, `kind_color` | service type badge: white for a rapid limited express (快速特急) and a rapid express, a color for the others |
| `destination`, `destination_suffix`, `destination_prefix` | destination badge, with a small "For" in English |
| `destination_code`, `destination_number`, `destination_color` | the destination's number badge (IY 17 for Shin-Unuma), hidden when the code and number are empty |
| `next_label`, `station`, `station_code`, `station_number`, `station_color` | the next station and its number badge |
| `toilet_car` | the car with the toilet; the pictogram is hidden when empty |
| `ticker` | scrolling English text |
| `cycle_sec` | seconds each script stays on screen |
| `font_path` | Japanese font file; empty uses Noto Sans CJK Bold (`fonts-noto-cjk`, already in the image). Config file only |
| `plmux_url` | base URL of plmux; the controller follows its `/ws` and reads `masterBpm` of the `state` messages. Config file only, read at startup |

The controller reconnects to plmux with a backoff, and shows `---` while it is away. The three groups (car number, no-smoking mark and toilet; text; BPM and ticker) are one display wide each, so that no element is cut by a bezel; this assumes three displays. Without a Japanese font, playing the source fails with a message that names the font.

How the display was checked against Meitetsu:

| Fact | Evidence |
|---|---|
| Every station of the routes of the 1200 series, with the reading, the English name and the station number: the Nagoya Main Line (60 stations), the Tokoname Line from Jingu-mae to Ota-gawa (10), the Kowa Line and the Chita-shin Line (25), the Inuyama Line (20), the Tsushima and Bisai lines from Sukaguchi to Saya (10) | The routes: the Japanese Wikipedia article on the 1000 series (its section on operation, for the timetable of 16 March 2024 on: a secondary source, as Meitetsu's page on the 1200 series gives its make-up but not its lines), and an AI-assisted lookup that gives the same lines; the Kakamigahara and Hiromi lines have no regular service of the 1200 series. The stations: Meitetsu's own line and station pages, read by `tools/lines/meitetsu.py` into `controller/frontend/src/data/meitetsu-lines.json`. The numbers come from the file names of the number icons (the alt text of one icon was wrong; a few icons have a `_1` in the name). The English names are those of the station pages with the macrons dropped and the capitals of Meitetsu's English site: every word has one, and what follows a hyphen has none (`Higashi Okazaki`, `Jingu-mae`); 83 of the 119 names are on that site's barrier-free page and match it exactly (the others are not on that page). A junction station is listed once per route. `go test` checks that every name is complete, that every station has a number, that no number is used twice in a route, that there are no capitals after a hyphen, and that NH 01-60, TA 01-09, KC 01-24, IY 01-17 and TB 01-09 have no gaps |
| Station numbers (NH 01 Toyohashi, NH 13 Higashi Okazaki, NH 19 Chiryu, NH 34 Kanayama, NH 36 Meitetsu Nagoya, NH 60 Meitetsu Gifu, IY 11 Kashiwamori, IY 15 Inuyama, IY 17 Shin-Unuma, TA 22 Tokoname) | The numbering icons on Meitetsu's own station pages (meitetsu.co.jp/train/station_info) and a second lookup agree; NH 13 and IY 11 are also on the two photos the display is traced from. Shin-Unuma is on the Inuyama Line, so its code is IY, not KG |
| Number badge: the line symbol in white on the line color above, the number in dark on white below | Both photos; a second lookup agrees |
| Line colors: NH red, IY green | Both photos. The other line colors in the Web GUI presets are approximations: Meitetsu does not publish color values |
| Service types: limited express red, express blue, semi express green | A published article on train type colors (trafficnews.jp); the red limited express badge is on one photo |
| 快速特急 is a white badge with dark text | The first photo (measured: text RGB 50, 48, 67). The article says the text takes the type color; the photo does not show that, so the photo is followed |
| English: Limited Express, Rapid Limited Express, Express, Rapid Express, Semi Express, Local; `For` + destination; `Next` + station | One AI-assisted lookup (not found on a Meitetsu page); `For Toyohashi`, `Next Kashiwamori` and `Limited Express` are on the second photo |
| The speed readout (`ただいま` ... `km/h`) that the BPM replaces | The first photo; the lookup says the older LED displays show it |
| Kanji, hiragana and English in turn, the seconds each stays, the text of the ticker | Not confirmed; the order is as requested, `cycle_sec` is configurable, and the ticker's default is the visible part of the photo |

### Shinkansen display

The `shinkansen` source draws the information screen above the doors of an N700S, traced from a photo: the car number and its seat type, the train name and number, the destination and a no-smoking mark in the top row, and the stops in the lower row. The Scenes tab has a tile for each pattern (the source's target is `nozomi`, `hikari` or `kodama`, so the patterns switch live with a transition). The sign alternates **Japanese and English**; after each stop list (which scrolls when it does not fit) it shows the **BPM of the tempo master deck of plmux** (`---` without one), as the real sign has no speed to show. The top row's cells are one display wide each, so the lines between them fall on the bezels.

The trains are edited in the Web GUI (Config tab, *Shinkansen Display*) or in the `shinkansen:` section of `config.yaml`. The defaults are one pattern of each service from Tokyo to Shin-Osaka:

| Pattern | Number | Stops after Tokyo |
|---|---|---|
| `nozomi` | 233 | 品川, 新横浜, 名古屋, 京都, 新大阪 |
| `hikari` | 633 | 品川, 新横浜, 豊橋, 名古屋, 岐阜羽島, 米原, 京都, 新大阪 |
| `kodama` | 813 | every station: 品川, 新横浜, 小田原, 熱海, 三島, 新富士, 静岡, 掛川, 浜松, 豊橋, 三河安城, 名古屋, 岐阜羽島, 米原, 京都, 新大阪 |

The Web GUI also holds the whole line: *Pick the stops from the Tokaido Shinkansen* lists its 17 stations (`controller/frontend/src/data/shinkansen-lines.json`, with the distance from Tokyo) as check boxes, for a train to Shin-Osaka or to Tokyo, with one click for the stops of a Nozomi, of a Hikari (one pattern) and of a Kodama (every station). Picking stops sets the stops of the selected train and its destination. The station data is built by `tools/lines/tokaido_shinkansen.py` from the station table of the Japanese Wikipedia article (a secondary source: JR Central publishes no such table as text); the script stops if the table is not exactly these 17 stations in this order. The English names are JR Central's usual spelling; the nine stations that are also on the Tokaido Line (Atami, Mishima, Shizuoka, Kakegawa, Hamamatsu, Toyohashi, Mikawa-Anjo, Nagoya, Maibara) agree with JR Central's official station numbering map. `go test` checks the count, the order and the distances.

The numbers are examples inside the blocks of the Tokaido Shinkansen (のぞみ 230-293, ひかり 630-660 台, こだま 800-857), not trains looked up in the timetable. Each train has its `name`, `number`, `car`, `seat` (`reserved`, `non_reserved` or `green`; set per train, because the non-reserved cars change with the service and the season), `destination` and `stops`, each text in Japanese (`ja`) and English (`en`). `hold_sec`, `bpm_sec`, `scroll_px_per_sec`, the colors (`#rrggbb`) and `font_path` (Noto Sans CJK Regular by default) are shared. The font and `plmux_url` of the Meitetsu display (above) are read from `config.yaml` only.

### JR Central 313 series display

The `jr313` source (Source: *JR Central 313 Series*, or the *JR Central 313 Series* tile in Scenes) is the one-line LED display above the doors of a 313 series train of JR Central, as it is seen in videos of the Tokaido Line: a black bezel with a dot matrix of orange LEDs. The display is one long matrix over all the displays (the text goes across the bezels), or, with `layout: each`, one matrix on each of the three, with the same text, as a train has one above each door. The text is rasterized at the height of the matrix and thresholded into dots, so it looks like the 16-dot fonts of the real display.

It announces a trip along the line, one station per round: the station the train is at (fixed; two-character names are set apart, "舞　阪"), `この列車は、普通列車 豊橋 行きです。 次は 弁天島 です。` scrolling, then in English (`This is the local train bound for Toyohashi(CA-42) stopping at all stations. The next stop is Bentenjima(CA-37).`), `次は　弁天島` fixed, the BPM (`ただいま 128 BPM`, as on the Shinkansen display: the real display has no speed), and `まもなく、 弁天島 です。 Arriving at Bentenjima(CA-37).` scrolling. The next round is for the next station, and the end of the route goes back to the start.

The Web GUI (Config tab, *JR Central 313 Series Display*) picks the trip: the line (the whole Tokaido Main Line of JR Central, Atami CA00 to Maibara CA83, 84 stations in `controller/frontend/src/data/jrc-lines.json`), the station to start from and the destination (in either direction), the stops between them (check boxes: all stops for a local train; a new rapid train stops only where you tick), the station where the display starts, whether it goes on to the next station, the timing and the color of the LEDs. `jr313:` in `config.yaml` holds the same fields (`route` is the list of stops in order, each with `ja`, `en` and `code`).

| Fact | Evidence |
|---|---|
| A one-line LED of orange dots in a black bezel, no station number badge, no car number, no speed | Videos of the display, read with an AI-assisted lookup that gave the video URLs and the times where the display is best seen (e.g. youtube.com/watch?v=BphjcKju7RI at 0:03-0:55, jTOJxu6ehGk at 0:00-0:32 and 3:04-5:27, d-NEef9ppJU at 0:25-0:52, TBaNMscVpF8 at 0:55-3:14), and the thumbnails of those videos, checked by eye |
| The messages, their order and the English sentences (`This is the local train bound for ...`, `The next stop is ...`, `Arriving at ...`, `次は`, `まもなく、 ... です。`) | The same lookup. How long a message stays is from it (about 10 s for the Japanese and 17 s for the English at the speed of the real panel), not measured by me |
| The station numbers are written `(CA-42)` after the English name, not in a badge; some videos show none | The same lookup; the numbers are on the English text only |
| `新快速` with `new rapid train ... with limited stops` | The same lookup (one video). Other types (快速, 特別快速, 区間快速) are not in the videos, so there are no presets for them |
| Stations, readings, English names, CA00-CA83, the line symbol `CA` and the orange line color | JR Central's own station numbering map (the second page of its press release of 13 December 2017, jr-central.co.jp/news/release/_pdf/000035928.pdf), read by eye for all 84 stations except CA30 (Mikuriya, opened in 2020 with the number JR Central had left free, as the Japanese Wikipedia says). `tools/lines/jrc_tokaido.py` checks every number and name against the station tables of the Japanese Wikipedia articles on the Tokaido Line and stops on a difference. The macrons of the official map are dropped, as a dot matrix cannot show them. `go test` checks CA00 to CA83 without a gap |
| The panel has 22 rows of dots with the text 16 rows high, and the scroll speed | Not confirmed: from how the display looks in the thumbnails. `scroll_cols_per_sec` is configurable |

---

## License

[MIT License](LICENSE)
