# Whisker

Whisker lists every icon in your system's icon theme. Search by name, click an icon, and its name lands on your clipboard, ready to paste into code or a config file.

## Features

- Grid of every icon in the current theme, including the themes it inherits from and hicolor
- Fuzzy search ranked by match quality; `Ctrl+F` focuses the search field
- Symbolic filter that keeps only `*-symbolic` icons, tinted to match the text colour
- Hover an icon to see its name, click it to copy
- Follows your system's light or dark mode and its GNOME or KDE window style

## Build

Whisker needs Rust 1.95 or newer. The UI uses [GPUI](https://gpui.rs) through [gpui-linux-look-and-feel](https://github.com/ARKye03/gpui-linux-look-and-feel). That repository is private, so `cargo` needs GitHub access: an SSH agent or git credentials, and `CARGO_NET_GIT_FETCH_WITH_CLI=true` if the built-in git client fails.

At runtime you need the Vulkan loader, Wayland, libxkbcommon, libX11, libxcb, fontconfig and freetype.

```sh
git clone https://github.com/ARKye03/whisker
cd whisker
cargo build --release
./target/release/whisker
```

## Known limitations

Only icons whose names end in `-symbolic` are tinted, and only when they are SVG. A one-colour icon without that suffix, such as Breeze's in dark mode, draws dark on dark.

## License

Licensed under MIT license. Check [LICENSE](./LICENSE) for more information.
