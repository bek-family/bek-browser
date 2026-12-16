# Bek Store's app

The pages of Bek Store: what a person sees of the store on a phone and on a
computer. It is a Bek app, of Bek UI's widgets, that needs `store`: the
device it runs on reads the repository, installs, updates and keeps the
apps, and this app shows what the device tells of it and asks it for what a
person wants.

The program (`crates/bek-store`) and the phone's (`crates/android`) carry it
built, in `crates/browser/assets/store.wasm`. After a change:

```sh
bek-app test                 # its headless tests; --bless takes new shots
bek-app lint
cargo xtask store-app        # built, and put in crates/browser/assets
```

To look at it: `bek-app build`, then
`bek-preview target/bek/bek-store.wasm --store <a repository's folder>`,
the folder as `bek-app index` made it.

| Path | What |
| --- | --- |
| `src/lib.rs` | The app: its state and messages |
| `src/shop.rs` | The store as the device tells of it: the apps, their states, the search |
| `src/pictures.rs` | The repository's pictures, asked for as they are shown |
| `src/words.rs` | Sizes, dates, and what an app may do, in words |
| `src/view/` | The pages: home, lists, library, an app's, its screenshots |
| `tests/store/` | The tests' repository: four apps, their pictures small |
