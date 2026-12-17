# mp2fh2m

Convert Heroes of Might and Magic II `.mp2` / `.mx2` maps to fheroes2 editor `.fh2m`.

One Rust crate, a native CLI, and a static web page. The browser downloads a single `wasm32` module. Conversion runs in the tab.

Live converter: https://nielsbuus.github.io/mp2-to-fh2m/

The converter places terrain, objects, towns, heroes, signs, events, sphinxes, monsters, artifacts, capturable owners, daily events, rumors, and victory/loss settings.

Campaign maps and reverse conversion (fh2m → mp2) are out of scope.

## CLI

```bash
cargo run --release --bin mp2fh2m -- ../MAPS/SLUGFEST.MP2
cargo run --release --bin mp2fh2m -- ../MAPS/*.MP2 ../MAPS/*.MX2 -o /tmp/fh2m
```

## Web

Needs the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.105:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.105
./web/build.sh
python3 -m http.server --directory web 8080
```

Open http://127.0.0.1:8080 and drop an MP2 file. `file://` will not load WASM.

## Tests

```bash
cargo test
```

Needs the original `MAPS/SLUGFEST.MP2` next to this crate.

## License

Original converter code is MIT (`LICENSE`). `data/catalog.bin` is dumped from fheroes2 `map_object_info.cpp` and is GPL-2.0 (`LICENSE.catalog`). A binary that includes the catalog is GPL-2.0.
