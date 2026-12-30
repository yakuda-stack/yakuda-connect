# yakuda-connect

**A sleek and intuitive GUI for WiVRn: Linux VR streaming made easy.**

[![Discord](https://img.shields.io/badge/Join_Our_Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/ShNKvvZu74)
[![Ko-fi](https://img.shields.io/badge/Support_me_on_Ko--fi-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/yakuda_)
[![Version](https://img.shields.io/badge/Version-v2.0.3-81a1c1?style=for-the-badge)](https://github.com/yakuda-stack/yakuda-connect/releases)

`yakuda-connect` lets you play PC VR games on Linux with a standalone headset (Meta Quest, Pico, …) over Wi-Fi or USB and takes care of the setup that would normally need the terminal.

🦀 **Version 2 is written in Rust.** One file with 26 MB, no Python needed. [Coming from version 1?](#-coming-from-version-1)

<p align="center"><img src="assets/screenshots/theme.png" alt="Dashboard with the Synthwave design" width="820"/></p>

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/dashboard.png" alt="Dashboard" width="380"/><br><b>Dashboard</b></td>
    <td align="center"><img src="assets/screenshots/games.png" alt="Games" width="380"/><br><b>Games</b></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/controls.png" alt="Controls" width="380"/><br><b>Controls</b></td>
    <td align="center"><img src="assets/screenshots/tools.png" alt="Tools" width="380"/><br><b>Tools</b></td>
  </tr>
</table>

<details>
<summary><b>More pictures</b></summary>

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/game-settings.png" alt="Game settings" width="380"/><br><b>Settings of a game</b></td>
    <td align="center"><img src="assets/screenshots/modding.png" alt="Modding" width="380"/><br><b>Modding</b></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/installation.png" alt="Installation" width="380"/><br><b>Installation</b></td>
    <td align="center"><img src="assets/screenshots/streaming.png" alt="Streaming" width="380"/><br><b>Streaming</b></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/settings.png" alt="Settings" width="380"/><br><b>Settings</b></td>
    <td align="center"><img src="assets/screenshots/design.png" alt="Designs" width="380"/><br><b>Designs</b></td>
  </tr>
</table>

<sub>Pictures with example data, the game covers are placeholders.</sub>

</details>

---

## 🚀 Features

| | Feature | What that means |
|---|---|---|
| 🥽 | **Start VR with one click** | Server on, headset on, play. If WiVRn doesn't start, **Fix** repairs known errors. |
| 🛠️ | **Sets everything up** | WiVRn, xrizer and OpenComposite, firewall, network buffers and VR priority. It can also put the WiVRn app onto your headset by USB. |
| 🎮 | **All your VR games in one place** | Covers, favorites, Proton versions, launch options, "Optimize all" and backups per game. |
| 🕹️ | **Change controller buttons** | One view for OpenVR and OpenXR games ([xrBinder](https://gitlab.com/mittorn/xrBinder)): profiles, deadzone, tilting, turning with the stick, XR HOTAS. |
| 🧩 | **Modding page** | Beat Saber, Portal 2, Left 4 Dead 2, Cyberpunk 2077, Dead Space, Jedi Academy, Jedi Outcast and X4, with a backup before each mod. Shows new mod versions and updates them with one click. For Cyberpunk 2077 also the rear-view mirror [VR-RearView](https://github.com/yakuda-stack/VR-RearView), if you want it. Your own launch options are fine: "Play" stays, "Optimize" is only an offer. |
| 🧰 | **VR tools** | Install, update, start and remove WayVR, SlimeVR, VRCX and many more. Add your own from GitHub, the AUR or Flathub. |
| ⚙️ | **Autostart** | Programs start as soon as the headset connects (WayVR first) or when a game runs, and close when it is gone. |
| 🔊 | **Sound** | Microphone and output switch to the headset and back by themselves. |
| 👤 | **Profiles** | Save, switch, lock, export and import all settings. |
| 🎨 | **16 designs** | Your own colors and background picture too. |
| ⌨️ | **Without a window** | `yc-help` lists the terminal commands. They save memory while you're in VR. |

The app speaks **English, German and French**. The size of the interface can be set from 50 to 200 % (Settings → Language & rendering).

---

## 📦 Installation

### Method 1: AUR (Arch, CachyOS, EndeavourOS, Manjaro)

| Package | |
|---|---|
| `paru -S yakuda-connect-bin` | Ready-made program, installed in seconds |
| `paru -S yakuda-connect` | Built on your PC, takes 5 to 30 minutes and about 7 GB of free memory |

Both are the same app with the same settings, only one can be installed at a time. Switch to the ready-made package:

```bash
sudo pacman -R yakuda-connect && paru -S yakuda-connect-bin
```

### Method 2: One line (Fedora, Debian, Ubuntu, Linux Mint, openSUSE, …)

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/yakuda-stack/yakuda-connect/main/install.sh)
```

It downloads the ready-made program and installs it to `/usr/local/bin`. If that doesn't run on your system, it is built from source. The same command also **updates** the app.

Remove it again:

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/yakuda-stack/yakuda-connect/main/install.sh) uninstall
```

### Method 3: AppImage

Download it from the [releases page](https://github.com/yakuda-stack/yakuda-connect/releases/latest), make it executable and start it:

```bash
chmod +x yakuda-connect-*.AppImage
./yakuda-connect-*.AppImage
```

It needs glibc 2.35 or newer (Ubuntu 22.04, Mint 21, Debian 12) and works with fuse2 and fuse3.

### Method 4: From source

```bash
git clone https://github.com/yakuda-stack/yakuda-connect
cd yakuda-connect
./install.sh
```

Needs Rust 1.95 or newer; the script sets it up for your user if it is missing.

### Updates

The app shows a yellow button on the dashboard when a new version is out, and updates itself with one click (AppImage, AUR and one-line installation).

---

## 🔄 Coming from version 1

Update the way you always do. Your settings, paired headsets and WiVRn stay as they are.

| Installed with | How to update |
|---|---|
| **AUR** | `paru -Syu` or `yay -Syu`. The package is now built on your PC (5 to 30 minutes, about 7 GB of free memory). Faster: [switch to `yakuda-connect-bin`](#method-1-aur-arch-cachyos-endeavouros-manjaro). |
| **One-line command** | Press the update arrow in the old app, or run the command from [Method 2](#method-2-one-line-fedora-debian-ubuntu-linux-mint-opensuse-) again. |
| **AppImage** | Press the update arrow in the old app. It replaces the file and starts the new version. The file keeps its name, so your shortcuts keep working. Or download the new one yourself. |
| **From source** | `git pull`, then `./install.sh` |

**On the first start** the app asks whether to take over your autostart programs, game list, design and tools. You can also do that later in **Settings → Setup → Import old settings**.

**Good to know**

* The old settings stay in `~/.config/yakuda-connect/`, the new ones are in `~/.config/yakuda-connect-rust/`.
* The commands are now called `yc-…`. `YC-…` still works.
* Resolution, bitrate and codec are now set in the headset (since WiVRn 25.12).
* Not included any more: Shelly, VRCVideoCacher and the Advanced Mode.
* **You want to go back?** The last Python version is [v1.6.3](https://github.com/yakuda-stack/yakuda-connect/releases/tag/v1.6.3), its source code is in [`legacy/`](legacy/).

---

## 🐧 Systems

| System | Status |
|---|---|
| **Arch, CachyOS** | ✅ Main development system |
| **Fedora** | ✅ Tested in a virtual machine |
| **Linux Mint 27, LMDE 7** | ✅ Tested in a virtual machine |
| **Bazzite, Silverblue, Kinoite** | ✅ WiVRn as a Flatpak, Bazzite tested in a virtual machine |
| **Gentoo** | 🧪 Supported (GURU), not tested yet |
| **SteamOS** | 🧪 AppImage only, WiVRn as a Flatpak, not tested yet |

---

## 🔒 Privacy

* **No telemetry, no account, no analytics.**
* **Something is only sent when you press send:** feedback, bug reports and suggestions for games, mods and tools go to my Discord. You see the diagnostics before you attach them, and your user name is replaced in them.
* **What the app loads by itself:** the check for new versions of the app, tools, mods and Proton and, if you allow it, the lists of tools, games and mods from GitHub, plus game covers and icons. Both checks can be turned off in the settings.
* **Never as root:** single steps such as the firewall ask for your password in the usual system dialog or in a visible terminal.
* **Your settings** are in `~/.config/yakuda-connect-rust/`.

WiVRn uses port 9757 (TCP and UDP) and 5353 (UDP) so that the headset finds your PC.

---

## 💬 Community and support

Questions, bugs, ideas or just showing off your VR setup: join the [Discord](https://discord.gg/ShNKvvZu74), or use the **Feedback** button on the dashboard.

yakuda-connect is a free hobby project. If it saved you time, you can [buy me a coffee](https://ko-fi.com/yakuda_).

---

## 📝 More

* [CHANGELOG.md](CHANGELOG.md): everything that changed (English and German)
* [legacy/CHANGELOG.md](legacy/CHANGELOG.md): changes of the Python version 1.x
* [ARCHITEKTUR.md](ARCHITEKTUR.md): which file does what (German)
* License: [GPL-3.0-or-later](LICENSE)

---

<p align="center"><sub>🤖 <b>Transparency note:</b> This project and its documentation are developed with the support of AI coding assistants (<b>Claude by Anthropic</b> &amp; <b>Gemini</b>). <b>Idea, architecture &amp; UX/UI design:</b> conceived, designed and architected entirely by me.</sub></p>
