# Happy Mask

The part of Bombers you look at: home and the panes, drawn in Rust with [GPUI](https://github.com/zed-industries/gpui), and
the swap to a web view when a game opens.

It is early. What the panes say is made up.

## Run it

Windows 11, with Rust from `rust-toolchain.toml` (rustup gets it by itself).

```
cargo run --release
```

The controller key in the bar opens a three.js game from `../../../../game-vibes-kit/games`, which isn't part of this repo.
In a game, touch the top edge for the bar, or press F10 to go between the game and the panes.

```
cargo run --release --features pictures -- --check
```

tries the swap by itself, `--check-panes` tries the panes, and both save what they drew in `shots/`.

## Good to know

`vendor/gpui_renderer_d3d11` is GPUI's own Windows renderer (Apache-2.0) with one word changed, in
`src/directx_renderer.rs`: it draws over the web view instead of under it. The change has to be made again at each GPUI update.
