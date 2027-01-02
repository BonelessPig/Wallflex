# Making a style

A style gives every widget the same look. You can make one from a few
colours in a minute, add pictures of your own later, and share it as a
folder. There's nothing to program or build.

## The quick way: the settings app

1. Open the settings app's **Themes** tab and click **Make a theme**
   (there, a style is a theme of your own).
2. Give it a name, choose what it starts from (Pirate, Wild West or
   Beach), and pick your colours.
3. Tick **Keep a copy of the wallpaper I have now with it** if it should
   come with that wallpaper.
4. Click **Save theme**, then the theme to put it on everything, and
   **Save** to see it on the desktop.

Each widget's **Look** then offers it too, so you can use it on just one.

## By hand

A style is a folder in `Styles`, next to `config.toml`
(`%APPDATA%\Wallflex\Styles`), with a file called `style.toml` in it. For
example `Styles\midnight\style.toml`:

```toml
name = "Midnight cabin"        # the only line it needs
about = "Blue timber and silver under the stars"
like = "west"                  # starts from "pirate" (if left out),
                               # "west" or "beach"
sign = "star"                  # "skull", "star", "palm" or "none"

[colors]                       # leave out any to keep the original's
wood = "#2F4A78"               # the boards
metal = "#B8C4D8"              # metal, or the bamboo
accent = "#C04A8A"             # details
button = "#22365C"             # buttons
icon = "#E6EEFF"               # the icons on them
screen = "#0C1428"             # behind text; it has to be dark
light = "#9FD0FF"              # headings
```

The folder's name is what the config calls it: letters, digits, `-` and
`_`, and not the name of a look there already is. Use it as any other:
`style = "midnight"` on a widget or in `[panel]`, and
`tv = "midnight"` in `[youtube]`.

Wallflex notices when you save the file, so you can try colours with the
widgets in front of you. If something's wrong with it, the settings app's
Themes tab says what, and so does `wallflex.log`; the widgets stay as they
were.

### What the colours do

What Wallflex draws itself (panes, buttons, the clock, the camera) uses
your colours as they are. The pictures (the TV, player, monitor, lamp, mug
and telephone) are recoloured: whatever is near one of the original's
colours moves to yours, shading and all, and the rest stays. So:

- Colours about as light or dark as the original's look best.
- Light icons on dark buttons read best, as the originals have them.
- Books keep their own colours. Choose others under `[looks]`.

### Mixing in other looks

`[looks]` gives some widgets a look that's built in, in its own colours:

```toml
[looks]
clock = "flip"
books = "pile"
tv = "vintage"
```

It can have `tv`, `player`, `monitor`, `clock`, `lamp`, `mug`, `books` and
`phone`. If a name is wrong, the message lists the right ones.

## Your own pictures

Put any of these in the style's folder. They're shown as they are, not
recoloured, and see-through PNGs work best.

| File | What it is |
| --- | --- |
| `wallpaper.jpg` or `.png` | The wallpaper that comes with it. |
| `tv.png` and `tv.toml` | A TV, as in [Your own TVs](SETUP.md#your-own-tvs). |
| `player.png` and `player.toml` | A music player, as in [Your own players](SETUP.md#your-own-players). |
| `monitor.png` and `monitor.toml` | The panel's monitor, as in [Your own monitors](SETUP.md#your-own-monitors). |
| `lamp.png` | A lamp, drawn unlit: a warm light shines behind it while it's on. |
| `mug.png` | A mug, as wide as it's tall. |
| `phone.png` | A telephone. |

The lamp and the telephone stand in the middle of the space the
original's has, as big as fits: draw them right to the picture's bottom
edge. In the mug's picture the drink is drawn over the rim, a quarter of
the way down and in the middle, 44% of the picture wide; leave the handle
on the right, as it tips to the left.

A picture about twice as big as it's shown stays sharp on a 4K monitor:
500 pixels across is plenty for a lamp.

## Sharing it

Share the folder, zipped if you like. Whoever gets it puts it in their own
`Styles` folder (**Open the folder** in the settings app takes them
there); it holds only settings and pictures, never a program. Only put
in pictures you made or may pass on, and look at the wallpaper before you
share it: it may be a photo of your own.
