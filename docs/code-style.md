# Code style

Every change keeps the code as clean as the code around it. `cargo xtask check` must pass before a commit: formatting, clippy's `all` and `pedantic` lints with warnings refused, and the unit tests.

## Shape

- **Formatting:** `rustfmt`, lines of at most 100 characters, short structs and calls kept on one line while they fit (`rustfmt.toml`).
- **Functions:** short, at most 40 lines (`clippy.toml`). A long function is split by what its parts do, not by line count.
- **Arguments:** at most 6. Values that travel together are a struct.
- **Files:** one concern each. A module that grows two concerns becomes two modules.
- **Names:** full words (`address`, not `addr`; `forward`, not `fwd`), except the conventional `x`, `y`, `dx`.

## Meaning

- **Types over strings:** an action, a mode or a button is an enum, never a string compared by hand.
- **No magic numbers:** a value that means something is a named constant with a comment saying what it is and why it is that.
- **Errors:** libraries return typed errors (`thiserror`). Only `xtask`, a developer's tool, uses `Box<dyn Error>`. The browser does not panic on a bad page, a bad app or a bad address; it says what went wrong where the person is looking and goes on. `expect` is for invariants, and its message says which.
- **`unsafe` is forbidden** in the whole workspace (`unsafe_code = "forbid"`). GTK and WebKit are reached through their safe bindings. The one exception is `crates/android`, where Android is reached through its C and Java interfaces: there `unsafe_code` is denied, and the two places that must (the entry point Android calls, and `java.rs` taking hold of the virtual machine) allow it, each with a `SAFETY` comment saying why it holds.

## Where things live

- **The browser's logic is in `crates/browser`**, which knows nothing of GTK: what a person does comes in as an event, and what the window must do goes out as an effect. Everything a test can check without a screen is checked there.
- **A platform's window is its own crate** (`crates/linux`, with `crates/desk`, which shows the apps and knows no web engine; `crates/android`): it turns the platform's input into events and the effects into widgets, and holds no browser logic of its own. What it can decide without the platform (`crates/android`'s layout, touch, typing and frame) is plain Rust, tested on the desktop.
- **The browser's own pages** (its bar, its start page, its settings) are markup and CSS in files of their own (`crates/browser/ui/`), drawn by Bek's engine: no HTML or CSS built in code.

## Documentation and comments

- Every module starts with a `//!` paragraph saying what it is for.
- Every public item has a `///` comment saying what it is, not how it is built. Functions returning `Result` say when they fail (`# Errors`).
- Comments explain why, and what the code cannot say. They do not repeat the code.
- English throughout the code and the README. The plan and the sprints are in Uzbek (`docs/plan.md`, `docs/sprints.md`).

## Tests

- Unit tests sit next to the code (`#[cfg(test)] mod tests`). Their names are sentences: `an_address_with_a_dot_is_a_site`.
- `cargo xtask shot` opens the browser under Xvfb and saves its window as a PNG; what it shows is looked at before it is called done. Pages it loads are local (`tests/pages`), so no test needs the internet.
