# Multi-RL

[Português](README.md) | **English**

An app for people with more than one Rocket League account on Epic. Switch accounts in one click and take your deadzone with you. Free and open source.

**[Download the latest version](https://github.com/hyanxnz/Multi-RL/releases/latest)** (Windows 10 and 11)

![Garage, with four example accounts and the play time of each](imagens/garagem-en.png)

## What it does

- Keeps several accounts, each with its own name, color and emblem.
- Has controller profiles: Cross, Circle, Square or no deadzone, anti-deadzone, triggers and button remapping.
- Shows on top of the game, if you want, what your controller sends and what the game gets. You choose the theme, position, size and what appears. Ctrl+F8 hides and shows it.
- Shares your deadzone as a code: copy it, send it to a friend and they paste it in **Controller > Share**. The code only carries the profile's name and settings.
- Shows how much you played on each account, by day and by week. It counts games opened from the app, while the app is open or minimized.
- Tells you when there is a new version. Downloading it is up to you.
- Speaks English and Portuguese. It follows your Windows language, and you can change it in **Settings > Language**.
- Opens the game in two ways:

| Option | What happens |
|---|---|
| **Deadzone on** | Multi-RL applies your controller profile, no Steam needed. Changes apply right away, even with the game running. |
| **Deadzone off** | Opens the game and leaves your controller alone. |

The math is the same as Steam Input. It was compared with 26 thousand values measured on Steam, across 17 setups: 97% identical and the rest at most 0.01% apart.

![Controller tab: what your finger does and what the game gets](imagens/controle-en.png)

## How to use it

1. In **[Releases](https://github.com/hyanxnz/Multi-RL/releases/latest)**, download one of the two options:
   - **Installer** (`-instalador.exe`): installs, creates the shortcuts and shows up in Installed apps. No administrator needed.
   - **Portable** (`-portatil.zip`): installs nothing. Right-click the file and choose **Extract All**. Use a folder of your own, such as Documents, and not Program Files. Don't open the app from inside the zip.
2. Open Multi-RL. It isn't digitally signed, so Windows may show a blue warning. If you downloaded it from this page and want to continue, click **More info** and then **Run anyway**.
3. Click **Add account** and sign in on Epic's page. Multi-RL finds Rocket League by itself. If it can't, it asks you to choose `RocketLeague.exe`, in `rocketleague\Binaries\Win64`.
4. Choose **Deadzone on** or **off** and click **Play**.

You need 64-bit Windows 10 or 11, WebView2 (Windows 11 already has it) and the Epic version of Rocket League.

### Deadzone on

The first time, click **Prepare**. Multi-RL downloads what is missing from the official pages, checks each file and asks for Windows permission once:

- [ViGEmBus](https://github.com/nefarius/ViGEmBus), which creates the controller the game sees;
- [HidHide](https://github.com/nefarius/HidHide), which hides the physical controller so the game doesn't get everything twice. If it gets installed now, restart Windows before playing;
- a helper, which gives the physical controller back if the engine crashes.

It works with one Xbox or compatible (XInput) controller at a time, preferably over USB cable. To remove the helper, use **Settings > Remove**. The two drivers are removed through **Installed apps** in Windows.

### Overlay

![The overlays in four of the seven themes](imagens/temas-en.png)

Two overlays that you turn on separately: the **deadzone** and a **controller** whose buttons light up. Each has its own position, size and background opacity, from 0 to 100%.

There are seven color themes. The controller can have Xbox or PlayStation buttons and also show the D-pad, the right stick, Start and Select.

They work with the game in **Borderless** or windowed. In **Fullscreen**, Windows won't let anything show on top. If you play stretched, turn on **Stretched screen** and choose your resolution: when you open the game from the app, it runs in Borderless with your monitor at that resolution. On Alt+Tab and when the game closes, the screen goes back to normal. They are ordinary transparent windows: nothing is put inside the game.

![Overlay tab, with themes, position and size](imagens/natela-en.png)

## Security

- You type your password on Epic's page. Multi-RL never sees or keeps it.
- The saved sign-in is protected by Windows and only opens with your user, on your PC. It stays in the `dados` folder, next to the app. Uninstalling only deletes that folder if you confirm. **Don't send that folder to anyone.**
- It connects to Epic, to sign in, and to GitHub, to download the drivers when you ask and to check for a new version. That check carries nothing of yours and can be turned off in **Settings**.

## Notices

- Fan project. Not affiliated with Epic Games, Psyonix, Valve or Nefarius.
- Signing in uses the public identification of Epic's launcher, not an official API for other programs. It may stop working if Epic changes something.
- I found no official Psyonix rule about virtual controllers. Using Deadzone on is at your own risk. With it off, Multi-RL doesn't touch your controller.

## Building

You need Python 3.12, Rust 1.100, Visual Studio Build Tools (C++) and Git Bash. The installer uses NSIS 3.

```sh
python -m pip install pywebview pyinstaller pillow
sh motor/construir.sh
python -m unittest discover testes
python construir.py --zip
```

The files to publish go to `publicar/`.

## License

[Apache-2.0](LICENSE). The engine uses parts of [PadForge](https://github.com/hyanxnz/PadForge). The other components are listed in [LICENCAS-DE-TERCEIROS.txt](motor/LICENCAS-DE-TERCEIROS.txt).
