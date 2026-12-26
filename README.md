# Happy Mask

The part of Bombers you look at: home and the panes, drawn in Rust with [GPUI](https://github.com/zed-industries/gpui), and
the swap to a web view when a game opens.

It is early. Two words: the **pre-built apps** come with Bombers (Notebook, Calendar, Habits, Moods, Clock, Money, Fitness, Weather, Music, Monitor), and an **app** is what [Link](https://github.com/tabuhana/bombers-link)
makes out of a GitHub repo. Games are neither, and none is part of this program. What the pre-built apps say is what you write in them: Bombers' brain keeps it, in a notebook on your own PC.

## Run it

Windows 11, with Rust from `rust-toolchain.toml` (rustup gets it by itself). [Bombers' brain](https://github.com/tabuhana/bombers-notebook) has to lie
beside this folder, as `../brain`, and [Link](https://github.com/tabuhana/bombers-link) as `../link`. The brain is the program that keeps the settings, the themes and the keys, and the window starts it by itself when it
finds `bombers.exe` beside its own program:

```
cargo build --release --manifest-path ../brain/Cargo.toml --target-dir target/brain
mkdir target/release
copy target\brain\release\bombers.exe target\release
cargo run --release
```

Without the brain the window looks as it did last, and what is chosen waits until the brain is back.

The controller key in the bar goes to the games: a desk with a computer on it, whose screen is the games menu, and the consoles beside it. The desk is
`../games/desk` and the games are in `../../../../game-vibes-kit/games`; neither is part of this repo, and without the desk the menu opens by itself. From Home in 3D the way there leads through its television, and from the flat one Home itself becomes
the picture on the computer. Any key ends the way at once. The desk's window looks out on the place that is picked for Home in 3D.
The programs that run console games are in `../consoles`. No console game comes with them: you point them at a file of your own.
The key beside the window's own three switches between two looks: bars that float inside, or bars on the outside.

Drop a picture on Home from a folder or a web page, or paste one, and it comes out in a frame. A sticker of your own works too: an
SVG or a PNG that is see-through at its corners comes in without a frame. **Arrange** in the bar unlocks Home: move, resize and turn
things, write on a picture's edge, change its frame and its tape, and take widgets, pictures and wallpapers from the rail on the left.
A widget comes in set sizes and more than one style. **Scene** is a small living picture that says the same as the plain one: the weather is a town on a bay,
under the sky your own town has now, and the hour of the day is where its sun or moon stands. Scenes are painted dot by dot in the theme's colours (`src/scene/`), and
stand still when nobody sees them or when Windows is set to show less movement.
**Opens** gives a picture, a sticker, words, or several things put together with Ctrl+G something to open when you press it.
How new pictures come in is set there too, under Pictures. Home and copies of its pictures are kept in `saves/`. It remembers the file each came from,
and the folder key in a picture's tools shows it. One that wasn't a file yet is saved in `saves/dropped/`.

**Notebook, Calendar, Habits and Moods** are pre-built apps you open in a pane or keep small on Home. In the notebook you type, and `/` brings what else a line can be:
headings, lists, boxes to tick, tables, columns, a picture, or a drawing with the pens. In the calendar, Alt+C, type a line such as `Swim every Friday at 18:00` under
the date and it shows what it will be before you add it; pull over the hours of a day to make something there. Habits has a square for each day of the year, darker for
more. In Moods a day's marbles fall in the month's jar. Ctrl+Z takes back the last thing in any of them.

They are in the bar at the top too. A press there opens a small panel, and the key in its corner, or Return, makes it all of it.

**Weather** asks for a town once, and never guesses it. **Music** plays files, links and radio stations, and goes on when the window is closed. **Monitor** is how busy
this PC is.

**Alt+Space** opens everything there is; type a few letters of it. **Alt+B** opens the wallpapers; the ones you add stay on the list until you take them off. **Alt+L** locks parts, or all of Bombers, behind a PIN.

A wallpaper can move: a GIF, a video, or a video or web page you have from [Wallpaper Engine](https://www.wallpaperengine.io), whose folder is only read. They make no sound,
and rest when something covers them. **Night rain** comes with Bombers: a painting in layers (`paintings/`), whose rain, lantern and leaves are moved by the graphics card.

The bar at the bottom opens what is used most: everything there is, the notebook, the terminal and the game. It stays out of sight until the mouse touches
the bottom edge, or until Alt+M. Drag what is in it to another place, and right click it to keep it or take it out.
The weather and the wind of the 3D Home are in Arrange, or follow the real forecast. Left alone the room turns back to how it was looked at first.

The speaker in the bar has the volume of everything, of each thing that can be heard, and which speakers to use. The wheel over it turns everything up and
down. Windows' own volume stays as it is.

**Theme** on the same rail changes the colours, for everything or for one pre-built app, and what things are made of: solid, glass, or terminal,
which is flat with a drawn border. Glass goes from matte to clear, and from clear to frosted. **Glass** and **Acrylic** are two themes to show it.
The themes come from the brain, which has all of [Omarchy](https://omarchy.org)'s. To add another, put its folder in `.config/bombers/themes` in your
own folder, and it shows at once.

**Alt+T** opens the theme picker: a card for each theme, with everything behind trying on the one in the middle. The arrows, the wheel or typing a name move
it, Return keeps it, and Escape puts the old one back.

**Alt+K** opens the list of keys. Type to search it, and Return does what is picked. Press a key on it, or Tab, to give that line another one; it says so when
something else has that key, and nothing changes until you pick. One press puts a key back as it came, and another puts all of them back. The keys are the
brain's, so the list is never out of date.

**The screensaver** plays a word in letters that come together, wave a while and fall apart, another way every time, in the theme's colours. Open it by typing
its name in the list of keys, where it can also get a key. Any key or press leaves it, and music plays on. It comes by itself after 5 to 30 minutes if you
turn that on, under the same name; it never comes over a game. The word is also there for a moment while Bombers opens.

To have your own art, drop a text file, an SVG or a PNG on the screensaver. It is kept as `art.txt` in `.config/bombers` in your own folder, where you can also
change it by hand. The one before stays beside it, and without the file it is the word Bombers again.

**Terminal** is a pane like the others, with the shell Windows Terminal opens with, in the theme's own colours. A file dropped on it types its path, in
quotes when it has to be, and a picture from a web page is kept in `saves/dropped/` first so it has one. Ctrl+C copies when something is chosen, Ctrl+V
pastes, a right click does either, and the wheel or Shift+Page Up goes back through what was said. Hold Shift to choose text in a program that uses the mouse.

The cube in the bar shows Home in 3D: six small scenes on floating tiles, and a clock, a calendar, a window and a shelf hanging behind them. The clock and
the calendar show the real time and date. Drag to turn it, scroll to come closer, and click a thing to open what it stands for: the desk is the terminal.
The ring around it is the day. The sun follows the real time; drag it to pick an hour, and click it to go back. After dark the lamps are lit.
Arrange lets you pick things up and drop them on another place, and change the models, the time, the wallpaper and the theme.

It is a page, in `town/room/`, made with Fuse, Bombers' games engine, which it looks for in `../games/engines/3d` and which isn't in this repo. It draws
only while something moves. What lies behind the room, a forest, a city, a river or a colour, is in `town/places/`, one model each, painted by `town/room/behind.js`; their little pictures are in `town/behind/`. A set of models is a folder in `town/looks/` with a `look.json`; what it doesn't have comes from `cosy`. One with a television also says where its `glass` is.

The models are made by scripts, in Blender 5.3. Name the parts to make only those:

```
blender -b --factory-startup --python town/blender/make.py -- town/looks/cosy desk
blender -b --factory-startup --python town/blender/first.py -- town/looks/first
```

In a game, touch the top edge for the bar, or press F10 to go between the game and the panes. The other keys are the game's.

```
cargo run --release --features pictures -- --check
```

tries the swap by itself, `--check-panes` tries the panes, `--check-home` tries Home, `--check-looks` tries the two looks, `--check-themes` tries the themes, `--check-glass` tries glass, `--check-terminal` tries the terminal with a shell that knows nothing of yours, `--check-town` tries Home in 3D and says how smooth it is, `--check-brain` tries the brain and its keys, `--check-keys` the keys as Windows sends them, `--check-key-list` the list of keys, `--check-picker` the theme picker, `--check-saver` the screensaver, `--check-parts` the built-in parts with a notebook of its own, `--check-shown` the weather, the music and the monitor
from made-up numbers, `--check-games` the games menu, `--check-desk` the desk and the consoles, `--check-every` each game once, `--check-walls` the wallpapers, `--check-flat` the moving ones and what is new on Home, `--check-scenes` the living widgets, `--check-apps` the menu of everything,
`--check-old` what a game had saved in the Bombers from before, `--check-added` an app that was added with [Link](https://github.com/tabuhana/bombers-link), `--check-lock` the lock, and `--check-alone` doing without the brain. You don't see them: their window is outside every screen. Each has
a Home and a brain of its own, and saves what it drew in `shots/`.

## Good to know

Most icons in `art/` are [Lucide](https://lucide.dev) icons, the same ones today's Bombers uses (ISC, some from Feather, MIT). Their licence is
`art/LICENSE-lucide.txt`.

[alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0) runs the shell and knows what is on its screen. Drawing it is `src/terminal/draw.rs`.

What takes the keys for words on a picture, `src/field.rs`, follows GPUI's own `examples/input.rs` (Apache-2.0).

`vendor/gpui_renderer_d3d11` is GPUI's own Windows renderer (Apache-2.0) with two changes, which have to be made again at each GPUI update:
- One word in `src/directx_renderer.rs` has it draw over the web view instead of under it.
- It draws glass, gives the window its own corners, and leaves a hole where the page of an added app shows through: `src/glass.rs` and `src/glass.hlsl`, with a few lines for them in `build.rs`, `src/directx_renderer.rs` and `src/shaders.hlsl`.
  How the glass bends and catches light follows [liquid-glass-studio](https://github.com/iyinchao/liquid-glass-studio) (MIT,
  `vendor/gpui_renderer_d3d11/LICENSE-liquid-glass-studio`), by way of today's Bombers.
