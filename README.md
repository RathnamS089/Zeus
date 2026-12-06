<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/readme/art-banner-light.png">
  <img src="docs/readme/art-banner-dark.png" alt="Zeus: WhatsApp, native and fast. For Windows, macOS and Linux. Three Zeus windows fanned out, in the Dark, Light and Catppuccin themes." width="100%">
</picture>

<br>

<a href="https://github.com/ItIsNotKeshav/Zeus/releases/latest"><img src="https://img.shields.io/github/v/release/ItIsNotKeshav/Zeus?style=for-the-badge&label=release&color=7c5cff&labelColor=18181b" alt="Latest release"></a>
<a href="https://github.com/ItIsNotKeshav/Zeus/releases"><img src="https://img.shields.io/github/downloads/ItIsNotKeshav/Zeus/total?style=for-the-badge&label=downloads&color=00bfa6&labelColor=18181b" alt="Total downloads"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-a1a1aa?style=for-the-badge&labelColor=18181b" alt="MIT license"></a>

**[Download](https://github.com/ItIsNotKeshav/Zeus/releases/latest)** &nbsp;&nbsp;•&nbsp;&nbsp; [Install](#install) &nbsp;&nbsp;•&nbsp;&nbsp; [User guide](USER-GUIDE.md) &nbsp;&nbsp;•&nbsp;&nbsp; [Credits](#credits)

<br>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/readme/art-features-light.png">
  <img src="docs/readme/art-features-dark.png" alt="Six features: native and light, nine themes, private by design, everything you send, voice and video calls, several numbers." width="100%">
</picture>

<br><br>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/readme/art-themes-light.png">
  <img src="docs/readme/art-themes-dark.png" alt="Make it yours: Zeus in its Dark, Light, Dracula, Catppuccin and Nord themes, and with accent-coloured doodles." width="100%">
</picture>

<br><br>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/readme/art-bento-light.png">
  <img src="docs/readme/art-bento-dark.png" alt="A group video call, the built-in PDF reader, search beside the chat, the contact info panel and Settings, Appearance." width="100%">
</picture>

<br>

<sub>Every picture comes from Zeus's built-in demo, with made-up chats.</sub>

</div>

<br>

Zeus links to your phone as a companion device, the way WhatsApp Web does,
and keeps your chats in an encrypted archive on your own computer. It is a
fork of [ZapFast](https://github.com/crmne/zapfast) by
[Carmine Paolino](https://github.com/crmne), with its own themes, call
settings and polish on top.

## Install

| Platform | How |
|---|---|
| **Windows** | Download `zeus-v<version>-x86_64-pc-windows-msvc-setup.exe` from [Releases](https://github.com/ItIsNotKeshav/Zeus/releases/latest). It installs for your user without administrator rights and updates itself from then on. It is not code-signed, so Windows SmartScreen warns once: choose **More info**, then **Run anyway**. |
| **macOS** | Download `zeus-v<version>-macos-universal.dmg` (Apple Silicon and Intel), open it and drag Zeus to Applications. The app is not signed by Apple, so the first time, right-click Zeus in Applications and choose **Open**. |
| **Linux** | Download the `.deb`, `.rpm`, AppImage or `.tar.gz` for x86_64 or aarch64. The AppImage and `.tar.gz` update themselves; `.deb` and `.rpm` update through a new download. |
| **From source** | Install Rust, then run `cargo build --release --locked`. Linux needs ALSA, PipeWire, and clang headers, and every platform needs cmake. |

Only the Windows build is tested by the maintainer. The macOS and Linux builds
are produced by GitHub Actions and are not yet tried on real machines, so
please report what you find.

## Link your phone

1. Open Zeus. It shows a QR code.
2. On your phone, open WhatsApp, go to **Linked devices**, and choose **Link a device**.
3. Scan the code. Your recent chats appear, and Zeus asks your phone for older history as you scroll.

Your phone remains the main account, and nothing goes to a server of ours.
The [user guide](USER-GUIDE.md) covers everyday use, and the
[ZapFast guides](https://zapfast.rocks/) cover settings, shortcuts and making
your own theme.

<details>
<summary><b>More screenshots</b></summary>
<br>
<p align="center">
  <img src="docs/readme/chat-dark.png" alt="Zeus's Dark theme" width="49%">
  <img src="docs/readme/chat-light.png" alt="Zeus's Light theme" width="49%">
  <img src="docs/readme/chat-dracula.png" alt="Zeus with the Dracula theme" width="49%">
  <img src="docs/readme/chat-catppuccin.png" alt="Zeus with the Catppuccin theme" width="49%">
  <img src="docs/readme/chat-nord.png" alt="Zeus with the Nord theme" width="49%">
  <img src="docs/readme/chat-messages.png" alt="Zeus with the Messages look" width="49%">
  <img src="docs/readme/doodles.png" alt="Accent-coloured travel doodles" width="49%">
  <img src="docs/readme/composer.png" alt="The composer's attachment and poll menu" width="49%">
  <img src="docs/readme/reactions.png" alt="The reaction picker" width="49%">
  <img src="docs/readme/pdf.png" alt="The built-in PDF reader" width="49%">
  <img src="docs/readme/chat-search.png" alt="Searching a chat" width="49%">
  <img src="docs/readme/settings-appearance.png" alt="Settings, Appearance" width="49%">
  <img src="docs/readme/settings-chats.png" alt="Settings, Chats" width="49%">
  <img src="docs/readme/settings-notifications.png" alt="Settings, Notifications" width="49%">
  <img src="docs/readme/settings-camera.png" alt="Settings, Calls and voice" width="49%">
  <img src="docs/readme/settings-app-icon.png" alt="Settings, the app icon picker" width="49%">
</p>
</details>

## Credits

Zeus exists because of [ZapFast](https://github.com/crmne/zapfast), created
and maintained by **Carmine Paolino** ([@crmne](https://github.com/crmne)) and
its [contributors](https://github.com/crmne/zapfast/graphs/contributors).
The app, its design, and almost all of its code are their work. Please
[star and support the original project](https://github.com/crmne/zapfast).

Zeus also builds on:

- [whatsapp-rust](https://github.com/oxidezap/whatsapp-rust) for the WhatsApp protocol
- [egui](https://www.egui.rs) and [fastframe](https://fastframe.dev) for the interface and desktop integration
- the open-source libraries listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)

The README's pictures are made by `scripts/readme-shots.sh` from the demo
(see [DEMO.md](DEMO.md)).

## Disclaimer

Zeus is an unofficial client. It is not affiliated with, endorsed by, or
connected to WhatsApp or Meta. Use it at your own risk: WhatsApp can limit
accounts that use unofficial clients.

## License

MIT. Copyright (c) 2026 Carmine Paolino, and Keshav for the changes in this
fork. See [LICENSE](LICENSE).
