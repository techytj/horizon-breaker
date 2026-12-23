# Horizon Breaker

A marble shooter set at the edge of space. A chain of burning meteors rolls along
the rails toward a black hole. Fire into it, match three or more of a colour, and
clear the chain before it crosses the horizon.

![Horizon Breaker title screen](docs/title.png)

![Horizon Breaker in play](docs/play.png)

## How it plays

- **Fill the Horizon bar** and no more marbles roll in. Then clear what's left.
- **Chains:** if the ends left behind match, they snap together and score more.
- **Gaps:** shoot through a gap in the chain for a bonus.
- **Three stars a track:** one to clear it, one for speed, one for never letting
  the chain get close. Spend stars on upgrades in the Workshop.
- **Cannons:** most tracks have one that turns on the spot. Others have two pads
  to hop between, or a cannon that slides along a rail.

## Modes

- **Adventure:** sixty tracks and six bosses. Lose all your lives and the world you've reached starts over from its first track (you keep your stars). Beat the last one to see the ending; after that you can watch it again from the map.
- **Endless:** one track, no end. It only gets faster.
- **Against the Clock:** replay any track you've cleared and set your fastest time.
- **Unbroken:** ten new tracks, one life.
- **Boss Run:** all six bosses, back to back, on the clock.

Each of the six worlds has its own song, and the music builds as a chain closes in on the hole.

## Power marbles

| Marble | What it does |
| --- | --- |
| Burst | Blows up every marble close by |
| Slow | Slows the chain to a crawl for a while |
| Rewind | Rolls the whole chain backwards |
| True Sight | Faster shots and a guide line |
| Nova Shot | Your next shot explodes on impact |
| Star Beam | Four beams that each remove one marble |
| Ion Storm | Clears every marble of the colour you hit |
| Double | Doubles all points for a while |
| Rocket Volley | Three rockets: one straight ahead, one to each side |
| Paint Splash | Spreads the colour of the marble you hit to three on each side |

## Victories

Fifty victories to earn, in five groups: Adventure, Skill, Powers, Modes and Mastery.
**Victories** on the title screen shows what each one takes and how far along you are.

## Players

Up to three people can play on one machine. Each keeps their own progress, stars,
upgrades, best scores, settings and victories. Add, switch or rename players under
**Players** on the title screen. Progress from before 1.2 belongs to the first player.

## Controls

| | Mouse and keyboard | Controller |
| --- | --- | --- |
| Aim or slide | Move the mouse, or A and D | Left stick or d-pad (right stick for fine aim) |
| Fire | Click or W | A or a trigger |
| Swap marbles, or save a power for later | Right-click or Space | B, X or a shoulder button |
| Hop to the other pad | Click the pad or Tab | Y |
| Pause | Esc or P | Start |
| Full screen | F11 | |

Change the keys and controller buttons in **Settings > Controls**.

Ctrl+Shift+F shows the frame rate. Settings lets you swap the
meteors for glass marbles, and has a calm setting with less shaking.

## Install

**Windows 10 / 11** (64-bit): run `HorizonBreaker-1.5.0-Setup.exe`, or unzip
`HorizonBreaker-1.5.0-windows-portable.zip` and run `horizon-breaker.exe`. Windows
may warn about an unknown publisher: choose **More info > Run anyway**. Without an
OpenGL graphics driver the game uses a bundled software renderer, which is slower.

**Mac** (macOS 11 or newer): open the `.dmg` and drag the game onto Applications. It
isn't notarized by Apple, so the first time, click **Done** on the warning, then go to
**System Settings > Privacy & Security** and click **Open Anyway**.

**Debian / Ubuntu** (Ubuntu 22.04 or newer, Debian 12 or newer):

    sudo apt install ./horizon-breaker_1.5.0_amd64.deb

**Fedora** (the package isn't signed):

    sudo rpm -U --nosignature ./horizon-breaker-1.5.0-1.x86_64.rpm

**Arch Linux:**

    sudo pacman -U horizon-breaker-1.5.0-1-x86_64.pkg.tar.zst

**Any other Linux:**

    chmod +x HorizonBreaker-1.5.0-x86_64.AppImage
    ./HorizonBreaker-1.5.0-x86_64.AppImage

**Android TV** (made for the Nvidia Shield): install
`HorizonBreaker-1.5.0-android-tv.apk`. It needs a controller or the remote; phones
aren't supported.

The game can update itself from **Settings > Updates**.

## Build it yourself

You need Rust, and on Linux the ALSA development files.

    cargo run --release

- `packaging/build-packages.sh` builds the Linux and Windows packages (needs podman or docker).
- `packaging/android/build-apk.sh` builds the Android TV app.
- `horizon-breaker --selftest` has an automatic player try every track.
- `horizon-breaker --bench` measures the frame rate.

`vendor/miniquad` is miniquad 0.4.11 with fixes for leaving and returning to the game on
Android.

## Credits

All art and sound is made by the program itself. The bundled files are two open fonts,
with their licences in `assets/fonts`, and the world songs in `assets/music`. The songs
are composed by the game's own code (`src/music.rs`) and saved ahead of time with
`tools/render-music.sh`, so they load instantly.
