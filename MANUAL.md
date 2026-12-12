OPENTANK MANUAL
===============

opentank plays Tanktics (DMA Design, 1999) from your own copy of the retail CD.

~~~~
Table of Contents
        I. THE STORY

        II. INSTALLING OPENTANK
                A. What You Need
                B. Unpacking Your CD
                C. The Movies
                D. Starting the Game

        III. THE BASICS OF PLAY
                A. Goal of the Game
                B. The Crane
                C. The Magnet
                D. Building a Tank
                E. Choosing Tanks and Giving Orders

        IV. CONTROLS
                A. Keyboard and Mouse
                B. The Main Menu
                C. Game Options
                D. OPENTANK.TOML
                E. The Command Line

        V. THE GAME
                A. The Screen
                B. The Sidebar
                C. Messages
                D. Winning and Losing
                E. Saving
                F. Cheat Mode

        VI. YOUR NEW ENVIRONMENT
                A. Parts
                B. The Part-o-Matic
                C. Pickups
                D. Sheep
                E. Hazards and Dangers and Blockers, Oh My!

        VII. COMMONLY ASKED QUESTIONS

        VIII. TECH SUPPORT

        IX. LEGAL BOILERPLATE
~~~~

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


I. THE STORY
------------

Is it a bird? Is it a plane? Yes! It's you, the Crane.

Evil tanks are taking over the world, and it's up to you and your Part-o-Matic to go back in time
and put a stop to their plans. Find resources, enlist the help of Flossy and her friends, and
take the fight to them. Drive, swim and hover your way through four eras, each with its own
parts, weapons and enemies. Use the environment to your advantage: make choke points and
blockades out of obstacles like boulders to protect your Part-o-Matic.

Show those evil tanks just what you're made of and send them back to the Stone Age. Literally.

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


II. INSTALLING OPENTANK
-----------------------

### A. What You Need

 -  An image of the Tanktics retail CD-ROM: an Alcohol 120% `.mds` with its `.mdf` beside it, or a
    `.cue` sheet with its `.bin` files. Rip it from your own disc. opentank holds none of the
    game's data, and won't work without it. The CD itself, in your drive, will do at a pinch,
    minus the music (see B).
 -  `opentank` for your operating system.
 -  `ffmpeg`, for the movies. opentank can help with this one (see C below).

### B. Unpacking Your CD

opentank only needs the image once, to unpack it. The easy way is to start the game. The first
time, it finds nothing to play, so it goes looking for your image: beside opentank itself, in
the folder you started it from, and in your CD drive. It offers you what it finds, or asks you to
pick the image if it finds nothing, unpacks it into your own opentank folder, and starts the
game.

Your own opentank folder is:

 -  Linux: `~/.local/share/opentank`
 -  Windows: `%APPDATA%\opentank`
 -  macOS: `~/Library/Application Support/opentank`

The CD in your drive gets you the game's files and its movies, but no music. A drive reads the
CD's audio tracks for playing, and won't hand them over as files. Unpack an image over the top
later and the music joins in.

The hard way, from a terminal:

~~~~
opentank unpack <disc_image>
~~~~

Replace `<disc_image>` with the name of your disc image, e.g. `tanktics.mdf` or `tanktics.cue`.

This extracts the game's files, its CD audio and its movies into a folder called `data`, in the
folder where you ran it. `--output` puts it somewhere else, such as your own opentank folder.

Every time it starts, the game looks for its data in this order, and plays the first it finds:

1.  `data`, in the folder you started it from
2.  `data`, beside opentank's executable
3.  your own opentank folder

Unpacking is a one-off. After that the image is no longer needed, but we'd recommend keeping it
handy in case you ever need it again.

### C. The Movies

opentank can't play the movies as they are, because of their very old compression codec.

*(dev note: I didn't feel like porting 2,000 lines of C++ to Rust for Indeo's codec)*

So `unpack` transcodes them with `ffmpeg` as its last step.

 -  With `ffmpeg` on your path, there's nothing to do.
 -  With it somewhere else on your computer, point at it with `--ffmpeg PATH`.
 -  With none at all, `--download-ffmpeg` can fetch it for you into the data folder. When the
    game unpacks your CD for you, it asks before fetching anything.
 -  `--no-movies` skips them, and the game goes straight past every movie.

If you skipped them and change your mind, `opentank movies` redoes this step.

### D. Starting the Game

 -  **Windows:** run the `setup.exe` installer. It needs no administrator, and puts opentank in
    your Start Menu. Its uninstaller, in Add or Remove Programs, leaves your opentank folder and
    your saves alone. The zip works too: extract it anywhere and run `opentank.exe`.
 -  **Linux:** on Debian, Ubuntu and their relatives, install the `.deb` with
    `sudo apt install ./opentank-<version>-linux-x86_64.deb`. Anywhere else, extract the
    `.tar.gz` and run its `install.sh`. opentank lands in `~/.local/bin`, with an entry in your
    desktop's launcher. `PREFIX=/usr/local ./install.sh` installs it for everyone instead, and
    `./install.sh --uninstall` takes it away again, saves untouched.
 -  **macOS:** extract the package and drag `opentank.app` into Applications.

Or skip all that and run `./opentank` straight from the folder you extracted it into.

That's it. Couldn't be easier, right?

~~~~
=============================================================================
== TIP: Already unpacked your CD into a folder called data? Put it beside  ==
== opentank's executable and the game finds it there.                      ==
=============================================================================
~~~~

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


III. THE BASICS OF PLAY
-----------------------

### A. Goal of the Game

Every level has its own goal, and the messages at the start of it tell you what that is. The
level decides when you've won or lost. Losing every tank doesn't always end a level, and neither
does killing every enemy, so pay attention to the conditions.

There are four eras of six levels each: Stone Age, Medieval, Modern and Future. Stone Age is open
from the start, and each era opens when you finish the one before. Training (eight levels) and
Time Trial (eight levels) are always available. Get some practice before you play the campaign!

### B. The Crane

You fly the crane, and whatever is under the crane is what you're pointing at.

 -  **Move the mouse** and the crane follows.
 -  **The arrow keys** fly it in eight directions.
 -  **Home** warps the crane back to your Part-o-Matic.

### C. The Magnet

The **right mouse button** (or **G**) turns the magnet on and off.

With the magnet on, the crane picks up the nearest thing below it that it can lift: loose tank
parts, sheep, boulders and pickups. Turn the magnet off and it drops what it's holding. Momentum
is kept, so letting go while flying fast throws it.

Over one of your own tanks, the magnet takes the top part off. That's how you take a tank apart.
This won't work on an enemy tank until its radar is destroyed.

~~~~
=============================================================================
== TIP: You can recycle enemy tank parts for resources at the              ==
== Part-o-Matic!                                                           ==
=============================================================================
~~~~

### D. Building a Tank

A working tank needs just two parts: an engine and a radar.

A typical tank is a stack of parts, from the bottom up:

1.  **Propulsion.** Something to move with: wheels, tracks or hover jets!
2.  **An engine.** Engines vary in size. Bigger ones move the tank faster or drive more weapons.
3.  **Weapons.** Something to deal damage with, in two kinds: direct and indirect.
4.  **A radar.** This is your tank's “brain”.

Stack up to ten parts in total.

Parts must be from the same era, so you can't just steal an enemy's Medieval cannon and bolt it
onto a Stone Age platform.

~~~~
=============================================================================
== TIP: Every weapon needs a unit of engine power. Fit more weapons than   ==
== the engine can drive and the extra one is thrown straight off. Boing.   ==
=============================================================================
~~~~

### E. Choosing Tanks and Giving Orders

The **left mouse button** (or **F**) acts on what's under the crane:

| Under the crane                  | Click does                                                  |
| -------------------------------- | ----------------------------------------------------------- |
| Your tank                        | Selects it, or deselects it if it was the only one selected |
| Your tank, with **Shift**        | Adds it to the selection, or removes it                     |
| Open ground, with tanks selected | Sends them there                                            |
| An enemy, with tanks selected    | Attacks it                                                  |
| Anything, with **Ctrl**          | Force-attacks it, or the spot under the crane               |

Tanks find their own way round obstacles, and fire at enemies they meet on the way. Send several
at once and they spread out round the spot. Only tanks with a weapon accept an attack order.

The marker under the crane shows what a click will do: green to select or move, red to attack.

Hover over one of your tanks and a ring of stars shows its weapons' range.

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


IV. CONTROLS
------------

### A. Keyboard and Mouse

~~~~
FLYING THE CRANE
Fly                             mouse, or arrow keys
Act (select, move, attack)      left mouse button, or F
Magnet on / off                 right mouse button, or G
Add to or take from selection   Shift + act
Force attack                    Ctrl + act
Warp to Part-o-Matic            Home

TANKS
Clear selection                 Space
Make a group                    Shift + 1 to 6
Select a group                  1 to 6
Remove selection from group     Backspace
Next / previous in the group    ] / [
Stop                            S

THE VIEW
Zoom out / in                   mouse wheel
Back to normal zoom             Z
Radar map zoom out / in         , / .
Show or hide the sidebar        T
Switch the sidebar's lower view Tab

EVERYTHING ELSE
Pause                           P
Quit level                      Escape, then Y
Game options                    O
Quicksave                       F5
Quickload                       F8
Mouse pointer mode *            F9
Full screen toggle              Alt + Enter
~~~~

\* F9 lets go of the mouse, so you can reach the rest of your desktop. While it's let go, the
crane steers like a joystick, by how far the pointer is from the middle of the screen. Press F9
again to take the mouse back.

### B. The Main Menu

Point and click. The buttons are:

 -  **Campaign:** Training, Time Trial and the four eras, plus **Load Game** and **Save Game**,
    with ten slots for your progress. Choose an era, then a level on its map. Right-click a level
    to see its high scores.
 -  **Difficulty.**
 -  **Game Options.**
 -  **Credits.**
 -  **Exit Game.**

The difficulty picks a **standard** or **tough** game. In a standard game, every part from an
era other than yours is made at half strength, the enemy's included. In a tough game nothing is
halved. It only applies to new games: saved games remember their difficulty.

### C. Game Options

Press **O** in a level, or use the main menu's **Game Options** button.

| Option         | What it does                                                                        |
| -------------- | ----------------------------------------------------------------------------------- |
| Music, Effects | The two volume sliders                                                              |
| MUSIC, EFFECTS | On or off                                                                           |
| SPEED          | Slow, normal or fast                                                                |
| DRAW ORDER     | Depth or original (see VII)                                                         |
| UI SCALE       | How large a level is drawn: higher shows less of the map, bigger. Best left on auto |
| WINDOW SCALE   | The window's size, in multiples of 640 by 480                                       |
| FULL SCREEN    | On or off                                                                           |
| SCALING        | Integer (sharp pixels) or smooth; integer is recommended                            |
| ZOOM LIMIT     | How far the mouse wheel zooms out, 1 to 3                                           |

Click a box to step it forward, right-click to step it back. The keyboard works too: Up and Down
move between them, Left and Right step, Escape leaves. Everything takes effect immediately and
is saved when you leave.

### D. OPENTANK.TOML

Your options are saved in `opentank.toml`, in the data folder. You can edit it by hand, but we
don't recommend it. If you get a value wrong, the game logs a warning and uses its default in
its place, and won't touch the file until you fix it.

~~~~ toml
[sound]
effects = true
effects_volume = 75
music = true
music_volume = 75

[game]
# slow, normal or fast
speed = "normal"

[display]
# depth or original
draw_order = "depth"
# 1 or more: the window opens at this many times 640 by 480
scale = 2
# true or false; Alt+Enter switches it
full_screen = false
# integer or smooth
scaling = "integer"
# auto or 1 or more: a level's picture is the window's size over this, at least 640 by 480
ui_scale = "auto"
# 1 to 3 in steps of 0.25: how far the mouse wheel zooms a level out
zoom_limit = 2
~~~~

### E. The Command Line

~~~~
opentank                        starts the game normally
opentank --window               play in a window this time
opentank --data FOLDER          play from this data folder
opentank --cheats               start every level in cheat mode (see V)
opentank unpack <disc_image>    unpack your CD image into ./data (see II)
opentank movies                 transcode the movies again, in the data folder found
opentank --help                 the full list
~~~~

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


V. THE GAME
-----------

### A. The Screen

The map fills the screen, with the sidebar down the left. The clock and your score sit under the
map. Messages from the level appear in the top corner.

On a big screen opentank shows more of the battlefield at the original's pixel size, and scales
the whole picture up. Zoom out with the mouse wheel to see more still, and press **Z** to come
back.

### B. The Sidebar

Press **T** to hide it, and again to bring it back.

 -  **The radar map**, in the diamond at the top, shows sheep, Part-o-Matics, receivers and tanks
    in their owners' colours. Your selected tanks flash. Use **,** and **.** to zoom it.
 -  **The group buttons** show which of your six groups is selected.
 -  **The gauges** show your Part-o-Matic's health and the health of what the magnet holds.
 -  **The slider** shows how far the Part-o-Matic has got with the part it's making.

The segmented vertical bar next to the part queue is how many resources you currently have
stockpiled.

Press **Tab** to switch the lower part of the sidebar between two views: the Part-o-Matic's
production queue, or the health of the parts under the crane.

### C. Messages

The game talks to you in a box at the top of the playing field view.

They're probably important, so it's best to read them.

### D. Winning and Losing

Complete the objectives given at the start of the level to win. Losing your Part-o-Matic is an
instant fail. Win every level in an era to complete it and drive the evil tanks away.

Each level has a finite amount of resources, so the longer you take, the harder it gets.

You're given a score for each level, with bonuses for:

 -  Your Part-o-Matic's health
 -  The tanks you have left
 -  The sheep that survived
 -  The parts you made

If you lose (and you will), you'll be asked if you want to **Play Again?**. Press **Escape** at
any time in a level to **Quit**.

A Time Trial is a single level, with objectives to complete in the time allowed. Get the lowest
time to earn bragging rights among your friends.

### E. Saving

**Campaign saves:** Load Game and Save Game on the campaign menu keep your progress through the
eras, in ten slots, in `data/saves`.

If you still have saves from the original game on an old PC or a backup disk, copy the files
`SAVE.000` to `SAVE.009` into `data/saves` and they turn up in their slots, ready to carry on
from. opentank reads each one, writes it out as one of its own saves and leaves the original
file alone. If a slot has both, opentank's own save wins.

**High scores:** Every level's top ten lives in `data/saves/scores.sav`, which turns up the first
time you get on a table. Every table starts full of DMA Design's own scores to beat.

Your `hstable` from the original game can also be imported in the sane way as the saves: copy it 
into `data/data` and it'll be read the next time you look at a table, and then written to the new
`scores.sav`, leaving the original file alone. If both are there, opentank's takes priority.

**Files opentank can't read:** If a save or the scores file is damaged, or comes from a newer
opentank than the one you're running, it won't be overwritten. opentank simply renames it
with `bad_1_` on the front (`bad_2_` if that's taken, and so on), leaves it in `data/saves` and
carries on with an empty slot or a fresh set of tables.

**Quicksave:** There is a single, global quicksave slot. Press **F5** in a level to save it
exactly as it is, and **F8** to load it back. Press F8 on a different level from the one you
quicksaved and the game tells you “Can't load, Wrong level!”. The quicksave survives quitting
the game, and pressing F5 again overwrites it.

~~~~
=============================================================================
== TIP: F5 and F8 sit three keys apart on purpose. Overwriting a good      ==
== quicksave by accident is a special kind of misery.                      ==
=============================================================================
~~~~

### F. Cheat Mode

Start the game with `opentank --cheats` and be treated to having “Cheat Mode Enabled” in the
bottom left of the screen just to let everyone know. I won't judge you though.

Two keys control it, and because the world can't agree on keyboard layout:

~~~~
Next cheat              Shift + the key right of the semicolon (' on a US or UK keyboard), 
Use the cheat shown     the key beside Enter: \ on a US keyboard, # on a UK one
~~~~

Why those? because of how keyboard scancodes work…

The first press of the next-cheat key shows the cheat you're on, and each press after that moves
on to the next, round and round. The cheat's name will show for three seconds. Some are single use
and some toggle, they will show ON or OFF as you do.

| Cheat                           | What it does                                                         |
| ------------------------------- | -------------------------------------------------------------------- |
| Instant Win                     | \* You win the level, it's that easy                                 |
| Repair Tank                     | Repairs your selected tanks, as a repair pickup does                 |
| Repair All Tanks                | Repairs every tank you have                                          |
| Repair Part-o-Matic             | Your Part-o-Matic back to full health                                |
| Promote All Tanks               | \* Every tank you have goes up a rank                                |
| Disable Beam-in Tanks           | Switch: \* No reinforcements appear                                  |
| Stronks                         | Switch: Strong tanks! Do double damage                               |
| Babanks                         | Switch: Enemy tanks take double damage (such babies)                 |
| Infinite Part-o-Matic Resources | Switch: your Part-o-Matic builds without using up its resources      |
| Infinite Part-o-Frenzy          | Switch: your Part-o-Matic goes into a frenzy until you switch it off |
| Power-up                        | Your selected tanks get a damage boost                               |
| Shield                          | Your selected tanks get a shield                                     |

Cheat mode is remembered forever: a game saved with cheats, quicksave or campaign slot, loads
with cheats, even without `--cheats` parameter being given. A level won with cheats still give you a score sheet, but won't
be recorded in the high score table.

Cheats marked with a `*` can cause unintended side effects.

~~~~
=============================================================================
== TIP: A level may wait for a tank to beam in, or for a tank to reach a   ==
== rank. Disable beam-in or promote at the wrong moment and it may never   ==
== end. Instant Win is the only way out if that happens. Use caution.      ==
=============================================================================
~~~~

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


VI. YOUR NEW ENVIRONMENT
------------------------

### A. Parts

| Part       | What it does                                                                        |
| ---------- | ----------------------------------------------------------------------------------- |
| Propulsion | How fast the tank goes, and what ground and liquids it can cross                    |
| Engine     | Power. Each weapon needs one unit of it, and a tank with power to spare goes faster |
| Weapon     | Each has a shortest and longest range, an arc and a turning speed                   |
| Radar      | Makes the tank its owner's. The more spare power it has, the faster the radar spins |

Every part has its own strength. Hit a tank and it loses parts one at a time. A tank falls apart
if it loses its engine, and the loose parts are anyone's to pick up.

If a tank's radar is removed or destroyed, any experience the tank gained is lost.

~~~~
    .--._____,
 .-='=='==-, "
(O_o_o_o_o_O)
~~~~

### B. The Part-o-Matic

Your Part-o-Matic has three pieces: the **hopper**, the **ring** and the **funnel**.

**The hopper.** Drop things in it to raise the resources:

| Dropped in               | Resources |
| ------------------------ | --------- |
| A part from your own era | 1         |
| A part from another era  | 2         |
| A boulder                | 2         |
| A sheep                  | 6         |
| A crate                  | 20        |

Each part it makes costs 2 resources and comes out of the funnel. Tanks carrying resource crates
deliver them by driving up to the hopper.

**The ring** is a treadmill for sheep. Drop a sheep on it and the machine speeds up for a while,
by one level for each sheep, up to six. A sheep runs until it's worn out and then falls off. A
worn-out sheep won't climb back on by itself, and it gets its stamina back slowly. A quick dunk
in the sheep dip restores it at once.

Hover over the hopper to see your Part-o-Matic's health. Keep the enemy away from it at all
costs.

### C. Pickups

Pickups spin in place, and the ones that wear off blink before they do. A pickup only works if
your magnet has held it first. Drop it on a tank:

| Pickup      | Effect                                                       |
| ----------- | ------------------------------------------------------------ |
| Repair      | Every part back to full strength                             |
| Full repair | The same, and ends any slowing or ceasefire                  |
| Promote     | The tank goes up a rank, to five at most                     |
| Demote      | The tank goes down a rank                                    |
| Shield      | Every part gets a shield that soaks up a good deal of damage |
| Slow        | Wheels and weapons at half speed for a while                 |
| Ceasefire   | Nobody attacks the tank for a while                          |

Some pickups go in the Part-o-Matic's hopper instead:

| Pickup         | Effect                                                                    |
| -------------- | ------------------------------------------------------------------------- |
| Frenzy         | Throws the sheep off and runs the machine flat out for a while            |
| Freeze         | Freezes every enemy tank for a while, and they take four times the damage |
| Machine repair | The Part-o-Matic back to full strength                                    |

### D. Sheep

Sheep will happily wander into danger to graze. Watch out for black sheep: they walk around the map,
sneezing and spreading their infection. A white sheep that has been sneezed on slowly turns black.
A quick bath in the sheep dip cures a sheep that's turning. Black sheep are your enemies,
they can't be picked up, used to power the Part-o-Matic, nor converted into resources. Fancy a 100
points? Drop a boulder on them.

With a sheep in your magnet's grasp, hover over the Part-o-Matic to see where the sheep will
land if you let go. Make sure it lands on the treadmill, or it'll be turned into tank parts.
Unless, of course, that was the plan.

### E. Hazards and Dangers and Blockers, Oh My!

 -  **Boulders.** Carry them, drop them, throw them. One dropped on a part or a sheep squashes it.
    Rolled into a tank, it hurts every part. Game of tank bowling anyone?
 -  **Liquids.** Lava, acid, mud, quicksand, oil, water and sheep dip. Learn which is which, or your
    tanks are “gonna have a bad time”.
 -  **Gates.** Find a switch, or meet the level's conditions, to open them.
 -  **Receivers.** Invulnerable while their barrier is closed. Hit the switch to open the barrier,
    then destroy them to stop enemy reinforcements.
 -  **New tanks.** Enemy reinforcements “drop in” regularly and head straight for your
    Part-o-Matic.

~~~~
=============================================================================
== TIP: Your tanks will blindly drive through dangerous substances if      ==
== their propulsion can get there. They're not very intelligent, so keep an ==
== eye on the route they're taking.                                        ==
=============================================================================
~~~~

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


VII. COMMONLY ASKED QUESTIONS
-----------------------------

**Q. Where's the mouse pointer?**  
A. You're flying it.

**Q. My tank won't move.**  
A. Has it got a radar? No radar, no brain, no orders.

**Q. My weapon fell off.**  
A. The engine can't drive it. Fit a bigger engine, or fewer weapons.

**Q. Why can't I pick up that sheep?**  
A. It's black. Nobody wants a black sheep. Squash it instead.

**Q. What's the “DRAW ORDER” option?**  
A. TL;DR: Best to leave it on `depth`.

The original rendering engine sorted each model's faces by their
average depth, so a big face could be drawn over a small one in front of it.

 -  `depth` draws every pixel in the right order.
 -  `original` puts the old look back, if you really want to.

**Q. Can I skip straight to an era?**  
A. No. Play the levels in order and earn them, like everybody else.

**Q. Is multiplayer coming?**  
A. Eventually. Probably.

**Q. Will you give me the data files?**  
A. No. Get your own copy of the original game.

**Q. Is this really how they wrote manuals in the 90s?**  
A. Yes.

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


VIII. TECH SUPPORT
------------------

There's no phone line, and no charges by the minute. When something goes wrong:

1.  Check which data folder the game found: the terminal's output names it (see II.B for the
    order it looks in). An old `data` folder lying around can win over the one you meant.
2.  Run the game from a terminal to see its log messages.
3.  Run it as `RUST_LOG=debug opentank` for even more of them.
4.  Check `opentank.toml` for a value the game warned you about.
5.  No sound? Check the logs (See #2 and #3), it'll say why, usual suspects are:
     -  Your sound system may not be correctly configured and SDL (the platform we use) can't use it
        for some reason.
     -  You have a development build without the sound system feature enabled
6.  No videos? Did you have `ffmpeg` installed when you first ran the game or used the `unpack`
    command?

Report a bug with:

~~~~
Version (opentank --version):
Operating system:
Graphics and sound hardware:
What happened:
How to make it happen again:
The terminal's output:
~~~~

   - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -


IX. LEGAL BOILERPLATE
---------------------

Tanktics was made by DMA Design and published by Interplay and Gremlin in 1999. See
<CREDITS.md> for the people who made it. This project has none of their work: every
picture, sound, model and level comes from your own copy of the original game.

opentank is free software, released under the GNU General Public License version 3. See
<LICENSE>.

How opentank differs from the original is documented in
<docs/differences.md>.

~~~~
  Flossy says:

  ,---@>
   W-W'

  Thanks for playing!
~~~~
