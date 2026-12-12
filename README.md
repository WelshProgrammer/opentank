opentank
========

opentank is a fan project to write a new, modern engine for Tanktics (DMA Design, 1999).

I've been working on this alongside [Robigo] (my
Settlers 2 engine) for well over a year, but decided to keep it quiet so as not to be put under
pressure with the development.

This engine faithfully mirrors the vast majority of the original 90s game, with some of its quirks
preserved and others fixed. Most of the ones fixed were genuine or annoying bugs, and some were
potential crashes.

All 40 levels of the single-player game play, with the original's movies, music and saves.
Multiplayer is not in yet, but I do plan on trying to add it. To my surprise, it seems DMA actually
intended the game to have network play (powered by DirectX's DirectPlay): there are placeholder
assets, text and code snippets that strongly point to its inclusion, but it was either cut from the
final build or abandoned during development, possibly due to time constraints.

[Robigo]: https://github.com/WelshProgrammer/RobigoEngine


Screenshots
-----------

|                                                                                                     |                                                                                                  |
| --------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| ![The Tanktics main menu](res/sshots/MainMenu.png)                                                  | ![The campaign menu with the pointer over the Stone Age button](res/sshots/CampaignMenu.png)     |
| The main menu                                                                                       | The campaign menu                                                                                |
| ![Two tanks and a Part-o-Matic at the start of the first Stone Age level](res/sshots/StoneAge1.png) | ![The crane over a wood full of switches at the start of a Time Trial](res/sshots/TimeTrial.png) |
| The first Stone Age level                                                                           | A Time Trial                                                                                     |
| ![A receiver in the snow, seen from further out than the original allowed](res/sshots/Zoom.png)     | ![The game options, with the window, scaling and zoom settings](res/sshots/Options.png)          |
| Zoomed out with the mouse wheel                                                                     | The game options                                                                                 |

![A level filling a 4K widescreen window, with the sidebar down the left](res/sshots/HighRes.png)

On a big screen opentank shows more of the battlefield.


What you need
-------------

 -  An image of the Tanktics retail CD: an Alcohol 120% `.mds` with its `.mdf`, or a `.cue` sheet
    with its `.bin` files, ripped from your own disc. The CD in a drive works too, but without the
    music. Either pressing will do: the first release of 1999, which image collections list as
    “Tanktics (USA)”, or Interplay's of 2000. Both hold the same game.
 -  `ffmpeg`, for the movies. opentank offers to fetch it when it is missing, and the game plays
    without the movies if you would rather skip them.


Installing
----------

Each release has a package per system:

| System  | Package                                       | What to do                                                                                        |
| ------- | --------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Windows | `opentank-<version>-windows-x86_64-setup.exe` | Run it. It installs for your user only and needs no administrator.                                |
| Windows | `opentank-<version>-windows-x86_64.zip`       | Extract it anywhere and run `opentank.exe`.                                                       |
| Linux   | `opentank-<version>-linux-x86_64.deb`         | For Debian, Ubuntu and their relatives: `sudo apt install ./opentank-<version>-linux-x86_64.deb`. |
| Linux   | `opentank-<version>-linux-x86_64.tar.gz`      | Extract it and run `./install.sh`, or run `./opentank` where it is.                               |

The Linux packages need glibc 2.28 or newer, which is Debian 10, Ubuntu 18.10, RHEL 8 and anything
since.

There is no macOS package yet. `scripts/package-macos.sh` builds `opentank.app` on a Mac, and the
result is untested since I don't have a Mac to test it on.


The first run
-------------

Just start `opentank`. With no game data, it looks for your disc image beside itself, in the folder
you started it from and in your CD drive, offers what it finds or asks you to pick the image, and
unpacks it into your own opentank folder:

 -  Linux: `~/.local/share/opentank`
 -  Windows: `%APPDATA%\opentank`
 -  macOS: `~/Library/Application Support/opentank`

opentank needs the disc or its image only once. From a terminal the same step is:

~~~~
opentank unpack <disc_image>
~~~~

That writes a `data` folder where you ran it, or the folder `--output` names.


Playing
-------

<MANUAL.md> covers most things with a dash of humour (very 90s): how to build a tank, the
controls, the options, `opentank.toml`, the command line and saving. Chapter VIII is what to check
when something goes wrong, and what to put in a bug report.

<docs/differences.md> lists every place opentank departs from the original
game, and why.


Building from source
--------------------

opentank needs Rust 1.100 or newer. SDL 3 is built from source and linked in, so the build also
needs CMake and Ninja, and on Linux the development packages of X11 and Wayland for the window and
of ALSA, PulseAudio and PipeWire for the sound.

I plan to add a `COMPILING.md` at some point to document this process. For now, you can read
`.github/workflows/ci.yml` and extrapolate what you need, which is mostly headers for sound,
graphics and a few other supporting libraries. Building for Windows is quite a bit more involved,
due to the required SDK install.

~~~~
cargo build --release
~~~~

The tests run without any game data. The ones that read the real disc are ignored unless
`OPENTANK_IMAGE` points at your image:

~~~~
cargo test --workspace
OPENTANK_IMAGE=/path/to/tanktics.mds cargo test --workspace -- --ignored
~~~~

<CONTRIBUTING.md> has the rules for code and for what may go in the repository.


FAQ
---

**Where are all the commits? Where's all the history?**

I chose to squash the entire history of the project before releasing it on GitHub, for a number of
reasons:

 -  It contained a lot of tools that I used for inspection and documentation of the original game.
 -  The commit messages weren't great (read: lots of foul language 😂).
 -  I accidentally committed files that weren't supposed to end up in the repo.
 -  I made many, many mistakes.

I worked on this project mostly in the evenings and at weekends, in my spare time. The engine,
whilst now in a decent state, went through some very rough development with several do-overs and
rewrites. So, to keep the history clean from this point on, instead of trying to filter it all out
or rewrite history, I chose to start with a fresh slate in a public repository.

## Licence

opentank is free software under the GNU General Public License, version 3 or later: see
<LICENSE>.

Tanktics belongs to its owners. opentank holds none of the game's code, art, sound or text, and
<CREDITS.md> lists the people who made it.
