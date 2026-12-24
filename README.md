# yakuda-connect

**A sleek and intuitive GUI for WiVRn — Linux VR streaming made easy.**

[![Discord](https://img.shields.io/badge/Join_Our_Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/ShNKvvZu74)
[![Ko-fi](https://img.shields.io/badge/Support_me_on_Ko--fi-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/yakuda_)
[![Version](https://img.shields.io/badge/Version-v1.6.3-81a1c1?style=for-the-badge)](https://github.com/yakuda-stack/yakuda-connect/releases)

`yakuda-connect` is a powerful configuration hub and dashboard for Linux VR. It eliminates the need for complex terminal commands, allowing you to manage, configure, and launch your WiVRn environment with a single click.

🎮 **Controller remapping for OpenVR *and* OpenXR games:** OpenVR games are edited via [obah](https://github.com/galister/obah), OpenXR games (e.g. Unreal games under Proton) via [xrBinder](https://gitlab.com/mittorn/xrBinder) — both in the same controller view in the Controls tab.



🦐 **Rust Rewrite** I'm working on rewriting it in Rust, and since I'm using less AI and Rust is also more complicated, it's taking longer. But you'll get better performance in return, my friends OwO — [see the progress](#-rust-rewrite--progress)

### 🐧 Tested systems

| System | Status | Notes |
|---|---|---|
| **Arch-based** | ✅ Tested — primary development system | Full feature set: AUR installation, all components |
| **Fedora-based** | ✅ Tested | Components come from the Fedora repos; xrizer from the COPR `@xr-sig/xrizer` or the GitHub release. The WiVRn dashboard is deliberately not offered here — yakuda-connect already provides the controls |
| **SteamOS** (Steam Deck, Desktop Mode) | 🧪 Experimental — not yet tested on real hardware | Detected automatically: WiVRn is installed as a Flatpak for your user (no password, no read-only unlock), started via `flatpak run`, settings go into the Flatpak's own config. obah / XR HOTAS can't be built there (read-only system, no compiler) — the build stops with a clear message. |
| Debian / Ubuntu / Linux Mint | ✅ Tested (Mint 22.3) | WiVRn from the Linux VR Adventures PPA (`ppa:lvra/wivrn`) where it builds, otherwise the Flathub Flatpak; xrizer straight from its GitHub release. Note: the PPA has no build for Ubuntu 24.04 `noble`, the base of Mint 22.x |

### 📸 Interface Preview

<table>
  <tr>
    <td><b>Dashboard</b><br><img src="assets/dashboard.png" alt="Dashboard" width="300"/></td>
    <td><b>Installation</b><br><img src="assets/installation.png" alt="Installation" width="300"/></td>
    <td><b>Streaming Settings</b><br><img src="assets/streaming.png" alt="Streaming" width="300"/></td>
  </tr>
  <tr>
    <td><b>Tools Hub</b><br><img src="assets/tools.png" alt="Tools" width="300"/></td>
    <td><b>General Settings</b><br><img src="assets/settings.png" alt="Settings" width="300"/></td>
    <td><b>Advanced Settings</b><br><img src="assets/settings2.png" alt="Settings 2" width="300"/></td>
  </tr>
  <tr>
    <td><b>Games Library</b><br><img src="assets/games1.png" alt="Games" width="300"/></td>
    <td><b>Game Settings</b><br><img src="assets/games2.png" alt="Games 2" width="300"/></td>
    <td><b>Controls — Controller View</b><br><img src="assets/controls1.png" alt="Controls" width="300"/></td>
  </tr>
  <tr>
    <td><b>Controls — Editing Bindings</b><br><img src="assets/controls2.png" alt="Controls 2" width="300"/></td>
    <td><b>Game Settings — Popup</b><br><img src="assets/games3.png" alt="Games 3" width="300"/></td>
  </tr>
</table>
<table>
  <tr>
    <td><b>Dashboard</b><br><img src="assets/miau.gif" alt="Dashboard" width="600"/></td>
  </tr>
</table>

All screenshots: [assets/README.md](assets/README.md)

---

## 🚀 Key Features

**In one sentence:** yakuda-connect lets you play PC VR games on Linux with a standalone headset (Meta Quest, Pico, …) over Wi-Fi or USB — and takes care of all the setup that would normally need the terminal.

### What it does for you

| | Feature | What that means in practice |
|---|---|---|
| 🥽 | **Start VR with one click** | One switch turns on the streaming server (WiVRn). Put on your headset, open the WiVRn app, connect — and start your game. |
| 🛠️ | **Sets everything up** | Installs everything VR needs on your system, opens the network port, and can put the WiVRn app onto your headset via USB cable. |
| 🎮 | **All your VR games in one place** | Finds your installed Steam VR games and shows them with cover art. Picks a working Proton version (the tool that runs Windows games on Linux) and good start options — then just press **▶ Play**. |
| 🕹️ | **Change controller buttons (bindings)** | Decide which button does what in a game — move functions to other buttons, or make tilting the stick count as a button press. Works for **both** kinds of games: **OpenVR** (older, made for SteamVR) and **OpenXR** (newer, e.g. Unreal games under Proton) — all in one picture of your controllers, no config files. |
| 🎯 | **Stop stick drift (deadzone)** | Your character walks or turns on its own? Turn up the deadzone — a small area around the stick's center that counts as “not touched”. Adjustable per stick (left, right, both) in the Controls tab, for OpenVR and OpenXR games alike. |
| 🚀 | **Start your helper apps automatically** | Apps like VRCX, WayVR or OSC tools start by themselves when your headset connects — or, with **autostart profiles** in the Streaming tab, when a specific game starts (e.g. *“when VRChat runs and the headset is on, also start VRCX”*). One after another if you like, so your game isn't slowed down while loading — and they close again afterwards. Big **Start / Stop** buttons you can easily hit from inside VR. Works with the window closed too (terminal mode). |
| 🔧 | **Fixes known server errors** | WiVRn stops right after starting, e.g. after a system update? The Dashboard shows the reason, and **Fix** rebuilds WiVRn, frees the port or resets the encoder. |
| ⚡ | **Performance Setup** | One click (or the one-time question when you first open the Dashboard) sets up everything for smooth VR: firewall, network buffers, OpenXR runtime and VR priority — with just one password prompt. |
| 📡 | **Tune the picture** | Change stream quality, video encoder and which graphics card is used, when the image stutters or looks blurry. |
| 🧰 | **Tools hub** | Install, update and start popular Linux VR tools from one list. |
| 💾 | **Backup & restore** | Save your working VR setup and bring it back if something breaks. |
| 🎨 | **Your look** | 8 themes, own colours, background image. |
| 🌐 | **Your language** | English, German and Français, switchable in **Settings → General**. Tool descriptions in the Tools tab follow your language too (French uses English there). More languages are just one file — see [locales/CONTRIBUTING.md](locales/CONTRIBUTING.md). |
| 🪶 | **Light on your PC** | Starts in under a second and uses almost no CPU while you play. Want even less? Terminal mode works without any window at all. |

<details>
<summary><b>📖 Small glossary — the words you will see</b></summary>

* **WiVRn** — the program that streams the picture from your PC to your headset.
* **OpenXR / OpenVR** — two “languages” VR games use to talk to your headset. Newer games speak OpenXR, older ones (made for SteamVR) speak OpenVR.
* **xrizer / OpenComposite** — translators that let OpenVR games run without SteamVR.
* **Proton** — lets Windows games run on Linux (part of Steam).
* **OSC** — how apps talk to VRChat (e.g. avatar effects, leash tools).
* **Autostart** — apps that start on their own. On the Dashboard: when your headset connects. As a **profile** in the Streaming tab: when a certain game runs *and* your headset is connected.

</details>

<details>
<summary><b>🔧 All features in detail (for advanced users)</b></summary>

* **Centralized Dashboard:** Start and stop your WiVRn server instantly with a clean, easy-to-use interface.
* **Server status stays up to date:** The status is checked when the app starts and when you open the Dashboard, so a server started elsewhere shows up too. **Timer Server Check** next to **Check Server Status** repeats the check at an interval you choose (30 s – 5 min, off by default); the button lights up green and shows the interval while it runs.
* **Reset app:** Settings → Advanced → **Reset app** deletes all app settings and restarts as if freshly installed. Installed programs, the VR backup and WiVRn/Steam settings are kept.
* **Start server with app:** Settings → Advanced → **Start WiVRn server with app** (off by default).
* **Check server status on start:** Shortly after the app opens, the server status is checked once more so the switch always matches reality. Settings → Advanced → **Check server status on start** (on by default).
* **Program picker with icons:** **+ Program** lists your installed programs with their icons; hover the (ⓘ) to see what a program does.
* **Steam programs in autostart:** **+ Program → 🎮 Add Steam program …** lists every installed Steam program (no games) and starts it via Steam.
* **Autostart with an externally started server:** If WiVRn was started outside the app, your autostart apps still start once the headset connects and close when the server is gone (checked at the moments listed above). Turn it off in Settings → Advanced (on by default).
* **VR Games Library:** The Games tab auto-detects every installed Steam VR game and shows it as a cover tile — with curated Proton profiles and tested launch options for games like VRChat, auto-recommendations for everything else, and one-click **Use** (set Proton version) and **▶ Play** (launch via Steam) buttons.
* **Proton for VRChat:** [proton-rtsp](https://github.com/SpookySkeletons/proton-rtsp) *(best compatibility)* is the main recommendation and always preselected, it plays YouTube, YouTube livestreams and Twitch. [proton-cachyos](https://github.com/CachyOS/proton-cachyos) *(performance – video player issues possible)* is the alternative, Proton 11 the safe choice. Downloaded straight from GitHub — always the newest release (SHA-512 checked), no ProtonPlus needed. **✨ Optimize** sets proton-rtsp and updates it to the newest release if needed. Tip: in USharpVideo, switch the player to **Stream** for livestreams.
* **VRChat video players on NVIDIA:** the **NVIDIA video decoder** switch (off by default, NVIDIA only) sets `LIBVA_DRIVER_NAME=nvidia NVD_BACKEND=direct`. Turn it on if video players stay black under Proton. Needs `libva-nvidia-driver`.
* **Wi-Fi power saving off:** if your PC is on Wi-Fi, **⚡ Performance setup** offers to turn off Wi-Fi power saving permanently (NetworkManager), which removes stutter in the VR stream. Button to turn it off and back on under **Settings → VR & OpenXR → Network**.
* **Proton order for every game:** ★ proton-cachyos *(performance)* is the recommendation on every distribution, Proton-GE *(GE patches & codecs)* the alternative, Proton 11 *(standard – stable)* the safe choice. VRChat and games that need Proton Renegade keep their own recommendation.
* **Proton-GE & proton-cachyos direct from GitHub:** like RTSP, always the newest release, no ProtonPlus needed. For proton-cachyos the app picks the build that matches your CPU (`x86_64_v3` only if the CPU supports it, otherwise `x86_64`; `arm64` on ARM). The experimental `-llvm` builds are skipped.
* **WiVRn APK without adb:** clicking **Download & install APK** without android-tools opens a popup to pick the install method; the install runs via the Tools tab and the APK install continues automatically.
* **Game settings popup:** hover over a game for a big ▶ (start right away) and "⚙ Settings". Settings open in the middle of the window with collapsible sections: Proton versions (description, Wayland switch, dropdown with Use / Copy / Install), game-specific options and launch options.
* **VRChat pictures are kept:** when you switch Proton for VRChat, the app offers to move your old pictures to `Pictures/Backup_VRchat/VRchat_<date>` so a fresh Proton prefix doesn't take them with it. Buttons open the pictures folder in the prefix and the backup folder. Video Player Fix & Check point to proton-rtsp, which makes VRCVideoCacher unnecessary.
* **Dead Space VR mod:** with Proton Renegade as recommendation, a button in the game popup downloads and runs `dsvr-patch-exe.sh` (Steamless + 4 GB patch) in a terminal, with "Restore original" and a status line.
* **SteamVR tracked devices (Dashboard):** turns on `use-steamvr-lh` in WiVRn's config.json, optionally clamps the pose extrapolation with a slider (0–100 ms, default 50, ↺ resets). If the server is running, a "Restart now" button applies the change. The **SteamVR joystick deadzone** (`lh-stick-deadzone`, 0.00–0.90) for Index & co. sits below it and also appears automatically in the Controls tab's ◎ Deadzone dialog when lighthouse is on.
* **VRChat options:** start straight in VR with `--launch-in-vr`, and make VRChat's cache bigger with a slider — from 30 GB (default) up to 130 GB. More cache = worlds and avatars need re-downloading less often. Saved in VRChat's own `config.json` inside the Proton prefix, applies from the next VRChat start.
* **ⓘ Proton info:** The small **ⓘ** next to a Proton version opens its website (release notes, changelog) when one is known.
* **ProtonPlus Integration:** Install the recommended Proton builds (Proton-GE, GE-RTSP, Proton-CachyOS) straight from a game's panel via the ProtonPlus CLI.
* **Advanced Autostart Chain:** Launch multiple VR companion tools (such as WayVR, VRCX, OpenComposite, SlimeVR, or OSC tools) automatically in a custom sequence.
* **VRChat launch options:** `--enable-avpro-in-proton` (and on AMD `--disable-amd-stutter-workaround`) stay on by default, but can now be turned off in the game's launch options.
* **OpenXR import for all games:** `PRESSURE_VESSEL_IMPORT_OPENXR_1_RUNTIMES=1` is on by default for every Steam game, so it finds the OpenXR runtime from inside Steam's container. Can be turned off per game in the launch options.
* **VRCX-0 in the Tools tab:** [VRCX-0](https://github.com/Map1en/VRCX-0), the Rust rewrite of VRCX (beta), can be installed as AppImage, from the AUR (`vrcx-0-bin`) or as RPM — always the newest release. **⇄ Replace VRCX** on its card installs VRCX-0 and removes VRCX in one go; your VRCX data stays and VRCX-0 imports it on first start.
* **QuestLHSync in the Tools tab (beta):** [QuestLHSync](https://github.com/CreoleVR/QuestLHSync/tree/linux-support) aligns lighthouse trackers, controllers and base stations to your headset's own tracking (the headset's cameras see the base stations). There is no package for WiVRn yet, so the new install method **Build from source** clones the `linux-support` branch and builds it in a visible terminal (missing build packages are installed first); a newer commit shows up as an update. Needs native WiVRn (not the Flatpak) with SteamVR lighthouse support turned on and SteamVR installed. Headset: Quest Pro/3/3S only with root (Magisk), Steam Frame without root, Pico is not supported.
* **Tools list updates on its own:** a **⬆** next to **Tools** in the sidebar means a newer tools list is on GitHub — load it with **⬆ Update tools list** in the Tools tab, no app update needed.
* **Outdated packages:** if an old AUR package that no longer works is still installed (currently `intiface-central`), the app offers on start to remove it and install the replacement.
* **Modding page in the Tools tab:** game mods have their own page next to Applications and OSC Apps. [Kaon](https://github.com/LorenDB/kaon) (pre-alpha, AppImage) installs UEVR and other VR mods for Windows games running through Proton; [X4VRMOD](https://github.com/Patola/X4VRMOD) (AUR/RPM) brings VR to the native Linux version of X4: Foundations.
* **Tools via Steam:** VRCFaceTracking and Baballonia can be installed through Steam. For VRCFaceTracking the app shows which beta (`avalonia`) to pick for the Linux version.
* **Clean up Proton leftovers:** **🧹 Proton leftovers** in the Games tab (or `YC-cleanup`) finds Proton prefixes and shader cache of uninstalled Steam games and deletes them after asking per game, with an optional backup of your saves first. `YC-cleanup list` only shows them. Non-Steam games are never touched, and it stops if a Steam library (drive) is missing.
* **Save launch options:** **💾 Save** in a game's settings stores your selection and writes it to Steam. If Steam is running, the app offers to close it first, because Steam would otherwise overwrite the change.
* **✨ Optimize button (game popup, next to Play):** A few quick questions and the game is set up: for VRChat the cache size (avatars & worlds, default 30 GB — keep or change), launch options one by one with an explanation (only the recommendations are pre-ticked, not what you had on before), then a summary. For VRChat it also shows how to set the SteamVR launch option in Steam. On apply the picture fix runs automatically and the recommended Proton version is selected — installed first if it's missing.
* **Connection & picture quality (Streaming tab):** 10-bit colour depth (vaapi/nvenc), TCP only, server name in the headset, turn off auto-discovery and connect by IP (custom port). Written to WiVRn's `config.json`, applies on the next server start. The autostart profiles are collapsible.
* **Set up Controls on first visit:** Opening the Controls tab for the first time asks which tools to install (xrBinder, obah, XR HOTAS — HOTAS pre-ticked only if flight/space games were found). Install / Later / Don't ask again. Never pops up during the tour or a running installation.
* **Collapsible welcome text:** In the Installation tab, click **▾ Welcome to Yakuda Connect!** to collapse or expand the notes; the app remembers it.
* **Guided app tour:** After the one-time Performance Setup and WayVR questions, the app offers a short tour. It starts with a language pick (🇩🇪 / 🇬🇧 / 🇫🇷 buttons switch the whole app), then switches through the tabs, frames each area in gold with a pulsing **ⓘ** and explains it on a card (Back / Next / End, Esc). In the Controls step, **Install everything** installs XR HOTAS and obah one after another and builds/turns on xrBinder. Start it again any time via Settings → General → **🧭 Start tour**. Own pictures per step: drop `assets/tour/<step-id>.png`.
* **Kill commands in autostart profiles:** Profile rows (Streaming tab) work like the Dashboard rows — Debug | Kill columns, kill command with suggestion; it runs whenever the profile stops its programs.
* **Autostart re-arms itself:** Once all autostart programs are closed and the headset is disconnected, the start timer resets by itself, so the programs start again on the next connect. **Close autostart programs on disconnect** is on by default and also catches a headset that is simply switched off. In that case the app also restarts the WiVRn server to clear the stuck session, if it started the server itself. Both are switches in Settings → Advanced. Headset detection reads `/proc/net/tcp` and starts no processes.
* **Audio back to the PC:** If the headset goes into standby or disconnects, sound and microphone switch from WiVRn back to your PC after a few seconds, and back to the headset when it returns. Works with the app and in terminal mode (`YC-wivrn-toggle`). Switch in Settings → Advanced.
* **Clean autostart list:** **+ Program** opens the app list straight away; **Custom command** and **Custom path** are at the top. Each row only shows the name, ⚙ and ✕ (Dashboard and profiles). ⚙ lets you switch between Custom command, Custom path and Program (**Change** picks another app or file) and holds the name, Debug and the kill command; small badges show when Debug or Kill is set. Hovering a known program shows what it does.
* **Autostart icons:** Each row shows a small icon, saved in `~/.config/yakuda-connect/icons/`. It is downloaded when you install a tool in the Tools tab; for programs installed another way, ⚙ → **Get icon** fetches it (if one is known), or pick your own. Turn icons off in Settings → Advanced.
* **Start apps & kill suggestion:** **▶ Start apps** launches the autostart list now (testing without a headset). Clicking into an empty kill field suggests a command from the start command (e.g. `pkill -f VRCX.AppImage`, `flatpak kill <id>`).
* **Collapsible autostart list:** Each Dashboard autostart program is its own card; the section **Autostart applications (count)** can be collapsed (open by default, remembered).
* **Custom kill command per autostart row:** Dashboard autostart rows have two columns, **Debug** and **Kill** (separated by lines). Tick **Kill** and the row splits into start command + kill command; the kill command runs right before the normal stop. Old entries from Settings → Advanced are moved to their matching row automatically; anything that can't be matched stays there.
* **Autostart profiles (Streaming tab):** The Dashboard keeps only the standard autostart (starts on headset connect; **＋ Program** / **✕** per row). Profiles live at the bottom of the Streaming tab (compatibility, encoder and GPU stay on top): master switch **Start with app profiles** (off by default), **＋ New profile** adds named profiles with a condition — *trigger runs **and** headset connected*, e.g. *when VRChat runs, start VRCX + OSC tools*. **Gap** starts the programs one after another (e.g. every 3 s) instead of all at once. Big **▶ Start programs / ■ Stop programs** buttons, easy to hit in VR (WayVR). A green dot on a tab shows that its programs are running. Pick the trigger from running programs or straight from the Games tab (**🎮 Games**, Steam games matched by AppId). Optional start delay (let the game load first) and auto-close when the trigger exits. **⏸ Stop / ▶ Start timer** per profile, **▶ Start programs** launches them by hand. Several profiles may share a trigger (e.g. two VRChat setups), but only **one per trigger is active**: turning on a profile's timer turns the others with the same trigger off. Checked every 3 s via `/proc` (no extra processes; the headset check reads `/proc/net/tcp` and only runs while the trigger is up). With only the VR tab, no extra timer runs at all. In terminal mode a small background watcher (`_profile-watch`) applies the same rules while the server runs; **Start in terminal** hands running programs over, and the GUI takes them back when it starts again.
* **Controls Tab (OpenVR & OpenXR):** Switch on stick control via [XR HOTAS](https://github.com/galister/xr-hotas) or binding editing via [obah](https://github.com/galister/obah) — if a tool is missing, the app asks how to install it. Pick game, controller and bindings to load from dropdowns (preset: VRChat · Oculus/Meta Touch · xrizer), then browse every action set as a tab — both controllers drawn side by side with a line from each binding to its button, SteamVR-style. Click a button to edit its bindings (everything obah can do: add/remove bindings, mode, actions, parameters), edit poses, haptics, skeleton and chords (button combinations) in their own sections, and save as xrizer, VapoR or OpenComposite binding. Drag cards into any order — the card below moves out of the way and the gap closes — move each controller drawing on its own, swap the controller images for your own (`assets/controls`), collapse cards down to their names with **Tidy view** (or one at a time by right-clicking), and keep whole arrangements as named profiles. Unsaved changes are never lost silently: switching game or closing the app asks first.
* **OpenXR games (xrBinder):** Games that use OpenXR directly (no SteamVR bindings, e.g. Unreal games under Proton) appear in the same controller editor as OpenVR games (“Controls via obah & xrBinder”). One switch on the xrBinder card builds and enables [xrBinder](https://gitlab.com/mittorn/xrBinder) by mittorn; start the game once, then click a button and assign functions — reset per button or all at once, applied live where possible.
  * **One view for OpenVR and OpenXR:** obah (SteamVR bindings) and xrBinder (OpenXR) are separate CLI/TUI tools that don't know each other — Yakuda Connect merges them into one view; you never see which one is working.
  * **Old SteamVR games without an action file** (e.g. Gal*Gun 2): nothing for obah to edit — Yakuda Connect detects the buttons via xrizer's fixed legacy layout and remaps them through xrBinder.
  * **🧩 Use OpenXR template:** a game reports its functions but no buttons (all cards “nothing bound”, e.g. VRChat via xrizer)? One click creates a common default layout (trigger, grip, sticks, A/B/X/Y, menu) — unsaved until you press Save, “Discard” undoes it.
  * **“⇄ Tilt = press” with threshold:** replaces the popular SteamVR “dpad in touch mode” community bindings, which don't exist on Linux.
  * **Deadzone against stick drift:** click the stick → “◎ Deadzone” tab with sliders for left, right and both (0–50 %, ↺ reset each); small movements around the center count as “stick at rest”. Works for OpenVR games too when they run via xrizer or OpenComposite (xrizer itself ignores SteamVR's `deadzone_pct`). In the OpenVR (obah) view the joystick dialog now has the same **◎ Deadzone** tab — it is saved straight to xrBinder (OpenXR) for that game, so users don't have to switch views. The game must have run once with xrBinder on (found via its .exe / Steam AppId). If the game reports no buttons (e.g. VRChat via xrizer), the sliders stay locked — the **🧩 OpenXR template** button right below them sets up a default layout so the deadzone can be used. Not using xrizer (e.g. SteamVR)? Tick **“I don't use xrizer – use deadzone_pct”** in the same tab: the slider then writes SteamVR's `deadzone_pct` into the game's bindings instead (pre-ticked when WiVRn's OpenVR compat is off; your choice is remembered). Quick access: the **◎ Deadzone** button right next to the action-set tabs opens the same settings for both sticks at once (OpenVR and OpenXR games).
  * **Graphical, SteamVR-style view:** both controllers side by side, lines to each button, movable cards, your own controller images, profiles.
  * **Takes care of the plumbing:** builds and patches xrBinder, registers the layer, runs the IPC service as a systemd service, reloads live only when safe, backs up foreign files.
* **Launch tools from their card:** every installed tool in the Tools tab has a **▶ Start** button — command-line tools (obah, XR HOTAS, adb) open in a terminal, everything else starts straight away.
* **LinuxVR-ViewShot in the Tools tab:** take VR photos with a hand-frame gesture — install it via AUR, AppImage or the project's own install script (**Script (curl)**, runs `curl … | bash` in a visible terminal; removing uses the same script with `uninstall`).
* **Cargo Tools on any Distro:** obah and XR HOTAS are built with `cargo install` in a visible terminal; a missing C compiler, OpenXR library or Rust toolchain is installed along the way.
* **OSC Toolbox:** One-click OSC Query fix for supported OSC tools (OSC Leash, OscGoesBrrr) when VRChat OSC acts up.
* **Help for Linux newcomers:** On Arch-based systems the Installation tab explains what happens in the terminal during an AUR install (yay/paru) — invisible password, which questions to just confirm with Enter, and how to close the long PKGBUILD text (**q**).
* **All installed Proton versions:** in a game's settings, the checkbox "Show all installed Proton versions" lists every other installed Proton build (GE, CachyOS, …) below the favorites. Proton-GE is pinned to GE-Proton11-12.
* **Submit settings:** if a game runs well (untested) or you have a suggestion (tested), "📨 Submit" opens a prefilled GitHub issue with Proton version, launch options and system (home paths replaced by ~). Nothing is sent until you confirm on GitHub.
* **Optimize right on the game tile:** hover a game in the Games tab – the button in the top right corner shows ✓ (all recommended launch options and Proton set) or ✗ and starts the optimize assistant directly.
* **App profiles:** save all settings as a profile and switch between them at the bottom left of the sidebar (above Advanced Mode) — ideal for trying things without fear of breaking your setup. 💾 saves, 🗑 in the list deletes. Settings → General → Profiles: open folder, rename / copy / delete / export the active profile, import, save on close. Language, installation state and (unless switched on in the Streaming tab) the autostart profiles stay global. Switching restarts the app briefly; profiles survive "Reset app".
* **No AUR helper? No problem:** the method list in the Installation tab always shows yay and paru — picking a missing one offers to install it (`sudo pacman -S <helper>` first, built from the AUR only if it is not in the repos). The preinstalled [Shelly](https://github.com/Seafoam-Labs/Shelly-ALPM) ([CLI reference](https://www.seafoam-labs.org/shelly-alpm/docs/cli-reference/)) on CachyOS is only used when no AUR helper is installed (`shelly install aur <package>`, updates via `shelly upgrade all` without Flatpak/AppImage). Without any helper a popup offers four ways once on first start (later via Install/Update): install paru, open the paru page, use another AUR helper (same syntax as paru/yay), or use Flatpak instead (limited functionality). The other tabs are no longer locked when WiVRn is already installed, and the lock message only appears when you click another tab.
* **Faster Arch updates:** updates run through paru first, then yay, and only then through Shelly (which asks very often, sometimes 20+ times “y”). When an update would run through Shelly without paru/yay, a popup recommends one of them — with links and install commands, plus a button that installs it automatically (paru first, then yay, finally Shelly) and then runs the update with it. “Don't show again” hides the popup.
* **One-Click Environment Setup:** Automated installation of essential WiVRn dependencies and network/firewall configuration (Port 9757).
* **One-time VR optimization:** The first time you open the Dashboard, the app offers to set everything up for maximum VR performance in one go — firewall & port 9757 (rule `wivrn`), permanent network buffers, OpenXR runtime → WiVRn + runtime fix, and VR priority (`CAP_SYS_NICE`). One password prompt. Asked automatically only once (not at all if everything is already active) — any time later via the **⚡ Performance Setup** button on the Dashboard. The single **Fix Firewall** and **network buffer** buttons now live under **Settings → VR & OpenXR** (below the Steam fix).
* **Safe VR priority:** Before setting `CAP_SYS_NICE`, Performance Setup checks if your system allows realtime priority. If not (e.g. plain Arch), it asks to install `realtime-privileges` and add you to the `realtime` group; after logging in again, VR priority is turned on. Without this, WiVRn could get killed when a game starts.
* **One-time WayVR offer:** Right after that, the app asks once (with a preview picture) whether to install WayVR to manage your desktops in VR. You pick the install method; afterwards the cubee-cb design is applied automatically (`~/.config/wayvr` is created if missing). If WayVR is already installed, only the design is offered.
* **Headset Client Installer:** Easily install and sideload the companion Android client (.apk) directly onto your standalone VR headset (Pico / Quest) via USB.
* **WiVRn version check:** With the headset on USB, the app compares the WiVRn app version on the headset with `wivrn-server` on the PC and warns if they differ — the most common reason a headset won't connect.
* **Stream Fine-Tuning:** Configure encoders, pick the graphics card WiVRn runs on (handy when an integrated GPU keeps winning the Vulkan lottery), toggle OpenVR compatibility, and manage your OpenXR runtimes directly from the UI.
* **Backup & Restore:** Instantly save or recover your entire VR environment configuration.
* **Customizable Interface:** Eight built-in themes plus per-role colour pickers, an optional background image and adjustable card opacity — under Settings → **Design**.
* **Light on resources:** starts in well under a second, builds the Tools tab only when you open it, no app-wide event filter, no UI freeze while checking packages and next to no CPU at idle — stays out of the way while you're in VR. Slow system queries (package manager, Flatpak, `pactl`, WiVRn version) run once, in the background, or are replaced by quick file checks, so the window doesn't wait for them; the AUR package and AppImage ship precompiled bytecode.
* **Terminal mode (no GUI, no Qt):** saves RAM in VR. Commands: `YC-help`, `YC-status`, `YC-wivrn-toggle` (server on/off), `YC-openvr`, `YC-encoder`, `YC-GPU`, `YC-killapps` (close autostart programs), `YC-autostart-reset` (reset start timer), `YC-pairing` (shows the PIN), `YC-cleanup` (Proton leftovers), autostart profiles included (`YC-status` shows them) — pick by number, or directly (`YC-encoder vaapi`, `YC-GPU 1`). Included with AUR and the curl installer; for AppImage/source use Settings → Advanced → **Set up commands**. **Start in terminal** opens the menu and closes the GUI (the server keeps running). Autostart programs work here too: they start once the headset connects.
* **Desktop Compatibility:** Runs smoothly across various desktop environments including KDE Plasma, GNOME, and Hyprland.

</details>
---

## 📦 Installation & Setup

Whether you are a Linux newcomer or a power user, there are several straightforward ways to get `yakuda-connect` up and running.

### Method 1: AUR (Recommended for Arch, CachyOS, EndeavourOS, Manjaro)

`yakuda-connect` is available in the [AUR](https://aur.archlinux.org/packages/yakuda-connect). Install it with your favourite AUR helper — all dependencies are pulled in automatically, and you get updates through your normal system update:

```bash
yay -S yakuda-connect
```

or

```bash
paru -S yakuda-connect
```

Then launch it from your application menu or simply run:

```bash
yakuda-connect
```

### Method 2: One-line installer (Fedora, Debian, Ubuntu, Linux Mint, …)

One command downloads the setup script, installs the tool and launches it. The setup script detects the package manager itself (pacman, dnf, apt, zypper) and installs PySide6 from the matching distribution package; if there is none, it builds its own venv, touching neither the system Python nor PEP 668:

```bash
bash <(curl -s https://raw.githubusercontent.com/yakuda-stack/yakuda-connect/main/install.sh) && yakuda-connect
```

The VR components themselves are then installed from within the app (Installation tab). On Fedora they come from the official repos; xrizer is available from the COPR `@xr-sig/xrizer` or, as an alternative, straight from the GitHub release — selectable per component.

### Method 3: AppImage (No Installation Required)

1. Navigate to the **Releases** section on GitHub.
2. Download `yakuda-connect-<version>-x86_64.AppImage`. One file for every
   system: it works with **FUSE 3** (Arch, CachyOS, Fedora 40+, Ubuntu 24.04+,
   Bazzite, SteamOS) **and FUSE 2** (Ubuntu 22.04 and earlier, Debian 11/12).
   `libfuse2` does **not** need to be installed — libfuse3 is linked statically
   into the file.
3. Make the file executable:
   - **Via GUI:** Right-click the file -> Properties -> Permissions -> Enable "Allow executing file as program".
   - **Via Terminal:** `chmod +x yakuda-connect-*.AppImage`
4. Double-click the file to launch the dashboard!

> **If it won't start** with an error mentioning `fusermount` or `/dev/fuse`
> (containers, hardened kernels, FUSE disabled), run it unpacked instead — this
> works on every system, it is just slightly slower to start:
> ```bash
> ./yakuda-connect-*.AppImage --appimage-extract-and-run
> ```

> **Something not working?** The app writes a log to `~/.cache/yakuda-connect/app.log`.
> Attaching it to a bug report or Discord message makes problems far easier to track down.
> For more detail, start with `YAKUDA_LOG_LEVEL=DEBUG yakuda-connect`.

---

### Method 4: Manual Installation (From Source)

If you prefer to clone the repository and run the application directly from the source code, run these commands in your terminal:

1. Clone the repository:
```bash
git clone https://github.com/yakuda-stack/yakuda-connect.git
```

2. Change to the project directory:
```bash
cd yakuda-connect
```

3. Run the installation script:
```bash
bash install.sh
```

---

## 🔒 Privacy & Security

Everything below is taken from the source code, and each claim names the file it can be checked against. If you find a difference between this section and the code, that is a bug — please report it.

### The short version

| Question | Answer |
| --- | --- |
| Telemetry? | **None.** No usage data, no events, no crash reporting. |
| Analytics? | **None.** No analytics SDK is present anywhere in the codebase. |
| Usage data collected? | **None.** Nothing about your usage is recorded or transmitted. |
| Data sent to a server? | **No server exists.** There is no yakuda-connect backend. |
| User account / cloud? | **Not possible.** There is no login, no account and no cloud service. |
| Unique ID / fingerprint? | **None.** Requests carry only `User-Agent: yakuda-connect` — no ID, no hardware or system information. |
| Does it open a port? | **No.** yakuda-connect never listens on a port (no socket is created anywhere in the code). |
| Where does the log go? | `~/.cache/yakuda-connect/app.log` — local only. It leaves your machine only if *you* copy or save it. |

### Outgoing network connections

These are all of them. Only the first three happen without you clicking anything.

| Host | When | Purpose | Source |
| --- | --- | --- | --- |
| `raw.githubusercontent.com` | ~1.5 s after start, automatic | Reads one file and compares its version number with the installed one | `core/install_worker.py` |
| `raw.githubusercontent.com` | ~1.5 s after start, automatic | Version of the game database (`config/games.json`) | `core/games.py` |
| `raw.githubusercontent.com` | ~1.5 s after start, automatic | Version of the tools list (`config/tools.json`); the new list is only saved when you click **Update tools list** | `core/programs.py` |
| `api.github.com` | Only on click | Finds the latest WiVRn release (APK), AppImage tools and the newest xrizer release; latest XR HOTAS commit for the update check (only if `git` is not installed — otherwise `git ls-remote` against `github.com`) | `core/main.py`, `core/appimage_installer.py`, `core/xrizer_github.py`, `core/cargo_installer.py` |
| `crates.io` | Only on click on "Check for Updates" | Latest published version of obah (JSON, one request) | `core/cargo_installer.py` |
| `ppa.launchpadcontent.net` | Only on click, apt systems only | Checks whether the WiVRn PPA has a build for this Ubuntu release before adding it (HEAD request, no download) | `core/appimage_installer.py` |
| `aur.archlinux.org` | Only on click, when installing yay/paru and it is not in the pacman repos | `git clone` of the yay/paru build recipe, built with `makepkg` in a temporary folder that is removed afterwards | `core/install_worker.py` |
| `github.com` / `codeload.github.com` | Only on click | Downloads AppImages, the WayVR design, the reference backup, the xrizer release ZIP (into `~/.local/share/xrizer`, no root) | `core/appimage_installer.py`, `core/backup_manager.py`, `core/xrizer_github.py` |
| `raw.githubusercontent.com` | When installing a tool in the Tools tab, or on click on "Get icon" | Program icon for the autostart list, saved in `~/.config/yakuda-connect/icons/` | `core/tool_icons.py` |
| `shared.fastly.steamstatic.com` | When opening the Games tab | Cover images for detected Steam games, cached locally | `core/games.py` |
| `index.crates.io`, `static.crates.io`, `github.com` | Only when installing via **Cargo**, inside the visible terminal | `cargo` downloads the source of obah (crates.io) or XR HOTAS (GitHub) and their dependencies | `core/cargo_installer.py` |
| `sh.rustup.rs`, `static.rust-lang.org` | Only when installing via **Cargo** and Rust is missing or too old (not on Arch/Fedora, which use their own packages) | Official rustup installer and Rust toolchain, installed for your user only | `core/cargo_installer.py` |

Nothing is uploaded to any of these. Every request is a plain download.

**What is received:** release metadata (JSON) from the GitHub API, `.AppImage`/`.apk`/`.tar.gz` files you asked for, the game database, and cover images. Nothing is executed automatically after download; AppImages are verified as ELF-64 binaries before being installed (`core/vrcvideocacher_install.py`, `core/vr_environment.py`). The one exception is the **Cargo** install method, and only after you pick it: it compiles the downloaded source and — if Rust is missing — runs the official rustup install script. All of that happens in a visible terminal, logged to `install.log` in the tool's folder.

**No port is opened for yakuda-connect.** The firewall button opens ports for `wivrn-server` — see the table below.

### Ports

| Port | Protocol | Used by | Purpose |
| --- | --- | --- | --- |
| 9757 | TCP + UDP | `wivrn-server` | The connection between the PC and the VR headset |
| 5353 | UDP (mDNS) | `avahi` / `wivrn-server` | Lets the headset discover the PC — without it the server list in the headset stays empty even when 9757 is open |

Defined in `core/firewall.py` (`PORT`, `MDNS_PORT`). On ufw the rule is created as the named application profile `/etc/ufw/applications.d/wivrn` — byte for byte what WiVRn's own dashboard writes (`dashboard/firewall.cpp`). The name matters: WiVRn checks whether that file exists to decide if the firewall still needs setting up, so a plain `ufw allow 9757` would open the port but leave WiVRn asking for setup forever. `ports=9757` without a protocol means TCP *and* UDP in ufw. Only the firewall that is actually active is changed (firewalld or ufw). **nftables and iptables are detected but never modified automatically** — you get the commands to copy instead, because there is no reliably identical place to insert a rule and a misplaced one can take a machine off the network.

### System permissions

Only permissions the program actually uses are listed.

| Permission / access | Purpose | When | Source |
| --- | --- | --- | --- |
| Firewall rule (`pkexec`) | Open ports 9757 and 5353 so the headset can reach the WiVRn server | Only on click on "Fix Firewall" | `core/firewall.py` |
| One-time VR optimization (`pkexec`) | Firewall rule, permanent network buffers and `CAP_SYS_NICE` together in **one** `pkexec` call (same commands as the single buttons) | Only once, when you answer "Yes" on first opening the Dashboard | `core/vr_optimize.py` |
| `CAP_SYS_NICE` (`pkexec setcap`) | Lets `wivrn-server` run reprojection at high priority. A capability on one file — not a permanently elevated process | Only on click on "Enable VR Priority" | `ui/vr_runtime_widget.py` |
| `pkexec` for OpenXR config | Write `active_runtime.json` when the file or its folder belongs to root. The folder is handed back to your user afterwards, so later fixes need no root | Only as a fallback when writing without root fails | `core/openxr_manager.py` |
| `pkexec` for restore | Copy files back to `/usr/share/openxr`, `/opt/xrizer`, `/opt/opencomposite`. A timestamped backup is made first; nothing is deleted | Only on click on "Restore" | `core/backup_manager.py` |
| `sudo` in a terminal | Package installation and updates (`yay`, `paru`, `dnf`, your own AUR helper; `pacman -S` for yay/paru, plus `git base-devel` when it has to be built from the AUR). Runs in a **visible terminal window** so you see the package list and enter the password yourself — yakuda-connect never handles your password | Only on click in the Installation tab | `core/install_worker.py` |
| `sudo` in a terminal (Cargo method) | Installs what the build needs if missing: a C compiler, the OpenXR library for XR HOTAS, and Rust itself on Arch/Fedora (`pacman`, `dnf`, `apt-get`, `zypper`). Same visible terminal, your own password prompt. The build itself runs **without** root | Only on click, when installing via Cargo in the Tools or Controls tab | `core/cargo_installer.py` |
| Read `/sys/bus/usb/devices` | Detect a connected headset. Plain file reads, no root, no `lsusb` | Background check | `core/usb_headsets.py` |
| `adb` | Install the WiVRn APK onto the headset and detect USB debugging status. Only called when a headset was found on the bus | Only on click / when a headset is present | `core/main.py`, `core/usb_headsets.py` |

**yakuda-connect is never run as root itself.** Each of the actions above elevates a single command through `pkexec`, which shows the system's own password dialog.

### Files and configuration that can be changed

| Path | What happens | Source |
| --- | --- | --- |
| `~/.config/yakuda-connect/` | This program's own settings, backups and downloaded tools | `core/paths.py` |
| `~/.cache/yakuda-connect/` | Log file, game covers, downloaded APK | `core/paths.py` |
| `~/.config/openxr/1/active_runtime.json` | Which OpenXR runtime is active. Previous file kept as `.bak.<timestamp>` | `core/openxr_manager.py` |
| `~/.config/openvr/` | OpenVR paths (read; written by WiVRn itself) | `core/vr_environment.py` |
| `~/.config/wivrn/config.json` | WiVRn server settings (encoder, bitrate, codec, OpenVR compatibility). Read, changed key by key, written back atomically — never rebuilt | `core/config_manager.py` |
| `~/.config/wivrn/wivrn-dashboard.conf` | Only the `auto_connect_usb` key | `core/wivrn_dashboard.py` |
| `~/.config/wayvr/` | WayVR design. Backed up before every change | `core/overlay_manager.py` |
| `~/.config/OSCLeash/Config.json`, `~/.config/OscGoesBrrr/config.json` | The OSCQuery fix sets exactly one key. Files that do not exist are **not** created | `core/queryfix.py` |
| `steamapps/compatdata/<AppID>`, `steamapps/shadercache/<AppID>` | **Deleted** only for uninstalled Steam games and only after you confirm it in the terminal (`YC-cleanup`) | `core/proton_cleanup.py` |
| Steam `config.vdf` / `localconfig.vdf` | Proton version and launch options for a game, when you press "Use" | `core/games.py` |
| `~/.bashrc`, `~/.zshrc` | When installing an AppImage tool: appends one marked block that puts `~/.local/bin` on your `PATH`, only if it is not already there | `core/appimage_installer.py` |
| `~/.local/bin/`, `~/.local/share/applications/` | Launcher scripts and `.desktop` entries for tools you install | `core/appimage_installer.py` |
| `~/.config/yakuda-connect/tools/cargo/<tool>/` | Cargo-built tools (obah, XR HOTAS): the binary, `install.sh` and `install.log`. "Remove" deletes the folder and its link in `~/.local/bin` | `core/cargo_installer.py` |
| `~/.cargo/`, `~/.rustup/`, `~/.profile`, `~/.bashrc`, `~/.zshenv` | **Only** if the Cargo method has to install Rust via rustup: the toolchain lands in `~/.cargo` and `~/.rustup`, and rustup adds one line to your shell profiles that puts `~/.cargo/bin` on your `PATH` (rustup's standard behaviour). Removing a Cargo tool leaves Rust installed | `core/cargo_installer.py` |
| Steam game folders | The obah section of the Controls tab looks for OpenVR action files and existing `xrizer/`, `OpenComposite/` and `vapor_binding.json` bindings and reads them to display them. **Written only when you press Save**: `<game>/xrizer/<controller>.json`, `<game>/OpenComposite/<controller>.json` or `<game>/vapor_binding.json` — the same files obah writes, including the `poses`, `skeleton`, `haptics` and `chords` sections. An existing file is first copied to `<name>.bak` | `core/obah_bindings.py`, `core/obah_editor.py` |
| `~/.config/yakuda-connect/config/controls_layout.json` | The order of the binding cards and where you moved the controller drawings in the Controls tab, per controller and hand | `core/tabs/controls_mixin.py` |
| `~/.config/yakuda-connect/config/controls_profiles.json` | Your named Controls profiles: under each name the arrangement, the complete binding, the controller type and the name of the game it came from. No paths from your library. Written only when you press "Save as …", removed again by "Delete" | `core/tabs/controls_mixin.py` |
| `/usr/share/openxr`, `/opt/xrizer`, `/opt/opencomposite` | **Only** when restoring a backup, via `pkexec`, with a timestamped backup first | `core/backup_manager.py` |

### Processes that can be started or stopped

* `wivrn-server` — started and stopped from the Dashboard; output goes to `~/.cache/yakuda-connect/wivrn-server.log`
* `wivrnctl pair` — while pairing mode is active
* Autostart programs — the ones you configured yourself in the Dashboard, plus your own kill commands (tick **Kill** on an autostart row in the Dashboard; these run as a shell command, so they do exactly what you wrote)
* `install.sh` of a Cargo tool — in a visible terminal, only when you install via Cargo
* `obah`, `xr-hotas` — in a visible terminal, only when you press **▶ Start** in the Controls tab
* Any installed tool from the Tools tab — only when you press **▶ Start** on its card; command-line tools open in a terminal
* `adb`, `pactl`, `getcap`, `pgrep`, `systemctl` — short queries; `adb` only when a headset is connected

### Diagnostics

The log is written locally and rotates at 1 MB (3 old files kept). Settings → **General & Updates** → *Diagnostics & Log* lets you open it, copy the last part, or save a report containing the log plus version, distribution and the active OpenXR runtime. The VRChat video diagnostic deliberately redacts the resolved stream URL, because it contains your public IP and signatures (`core/vrchat_check.py`).

### Advanced Mode

The switch at the bottom left of the sidebar turns on extra technical information. When enabled, actions that change something on your system show an expandable box with a short explanation, the affected files, the required permissions and the equivalent terminal command with a copy button. **The command is never executed** — there is deliberately no "run" button. No feature behaves differently in Advanced Mode; only the information appears. The existing manual OpenXR fix stays exactly where it was.

---

## 💬 Community & Support

yakuda-connect is a free hobby project — built by VR enthusiasts, for VR enthusiasts.

<table>
  <tr>
    <td align="center" width="50%">
      <h3>💬 Join the Discord</h3>
      <p>Questions, bug reports, feature ideas or just showing off your VR setup — our community is happy to help.</p>
      <a href="https://discord.gg/ShNKvvZu74">
        <img src="https://img.shields.io/badge/discord.gg%2FShNKvvZu74-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Join Discord"/>
      </a>
    </td>
    <td align="center" width="50%">
      <h3>❤️ Support the project</h3>
      <p>If yakuda-connect saved you time (or a headache), you can buy the dev a coffee on Ko-fi. Every contribution keeps Linux VR development going!</p>
      <a href="https://ko-fi.com/yakuda_">
        <img src="https://img.shields.io/badge/ko--fi.com%2Fyakuda__-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white" alt="Support me on Ko-fi"/>
      </a>
    </td>
  </tr>
</table>

> 💡 **Tip:** Both buttons are also built right into the app — Settings → **Community & Updates**, where you can also check for new versions with one click.

---

## 📝 Changelog

The full changelog lives in its own file — it is kept in both English and German:

➡️ **[CHANGELOG.md](CHANGELOG.md)**

🧭 For contributors: **[ARCHITEKTUR.md](ARCHITEKTUR.md)** (German) maps every tab to the files that hold its logic.

---

## 🦀 Rust Rewrite — Progress

> 🚧 **Work in progress, not released yet.** The Python version above stays the version you install and use. When the Rust version is ready, the Python version moves into a `legacy` folder in this repo (the curl installer keeps working), and the AUR package switches to Rust.

<table>
  <tr>
    <td><b>Installation</b><br><img src="assets/rust/install.png" alt="Rust – Installation" width="300"/></td>
    <td><b>Dashboard</b><br><img src="assets/rust/dash.png" alt="Rust – Dashboard" width="300"/></td>
    <td><b>Tools</b><br><img src="assets/rust/tools.png" alt="Rust – Tools" width="300"/></td>
  </tr>
</table>

### ✅ Already working

Roughly 85 % of the Python features are in, plus over 30 that only the Rust version has.

| Tab | What's in |
|---|---|
| **Installation** | Distro detection, components with versions and updates (AUR, dnf, apt, emerge, Flatpak), WiVRn APK for the headset via adb |
| **Dashboard** | WiVRn server with **Fix** for known errors, headset card, pairing with PIN, USB connection, autostart apps and rules |
| **Streaming** | Encoder, graphics card, connection settings, OpenVR compatibility |
| **Tools** | Install, update, start and remove tools, search and filters |
| **Games** | VR games with covers, Proton, launch options, backups, VRChat fixes, modding |
| **Controls** | Buttons for OpenVR and OpenXR games, profiles, deadzone, turning with the stick, XR HOTAS |
| **Settings** | Performance setup, OpenXR runtime, WayVR design, VR backups, audio, designs, tour, diagnostics |

### ➕ Only in the Rust version

- **Games:** search, favorites, filters, "Optimize all", Proton updates, several backups per game
- **Modding page:** Beat Saber, Portal 2, Left 4 Dead 2, Cyberpunk 2077, Dead Space, Jedi Academy, Jedi Outcast and X4
- **VR Mirror** button for live streams (needs LinuxVR-ViewShot)
- **Microphone and sound** switch automatically when the headset is connected
- **8 extra designs** with their own background, controller pictures in the design colours
- **Turning with the stick** for games that can't do it
- Tray icon, Gentoo, .deb packages, real-time permissions on more distros

### 🔄 What works differently

- **One package manager for everything** instead of a source choice per component. Shelly support was dropped, pikaur and trizen are new.
- **Flatpak on Arch / CachyOS** is opt-in with a warning about its limits.
- **Tabs stay locked until all components are installed** (a WiVRn Flatpak unlocks them too).
- **Resolution, bitrate, codec and foveated encoding** are gone: since WiVRn 25.12 they're set in the headset.
- **New config folder** `~/.config/yakuda-connect-rust/`. Importing the old settings on first start is planned.

### ⏳ Still to come

App profiles, terminal commands (`YC-…`), first-start setup, online update of the tool list, VRCVideoCacher and the OSCQuery fix, cleaning up Proton leftovers, submitting game settings, the warning for different WiVRn versions on headset and PC, and the app self-update.

---

<p align="center"><sub>🤖 <b>Transparency note:</b> This project and its documentation are proudly developed and optimized with the support of AI coding assistants (<b>Claude by Anthropic</b> &amp; <b>Gemini</b>). <b>Idea, architecture &amp; UX/UI design:</b> conceived, designed and architected entirely by me.</sub></p>
