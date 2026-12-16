//! `cargo xtask try [--theme T] [--private] [--keep] [--open a,b] step…`:
//! the browser driven
//! under Xvfb as a person drives it — xdotool's clicks, drags and keys,
//! through X like a mouse and a keyboard — its window saved between the
//! steps. Places are in the shots' pixels: the bar's top left is 0 0
//! (the browser says where that is in its window, past the frame).
//!
//! Steps: `click X Y`, `middle X Y`, `right X Y`, `double X Y`, `move X Y`,
//! `drag X Y TO_X TO_Y`, `key COMBO…` (xdotool's names: `ctrl+t`,
//! `Return`, `alt+Left`), `type TEXT`, `wheel X Y N` (N notches of the
//! wheel, down; up for less than 0), `wait MS`, `shot NAME` (into
//! `target/try/NAME.png`), `windows` (the names of the windows shown),
//! `run ARGUMENT…` (the browser started again, as another program starts
//! it: the one running opens what it is given), `start ARGUMENT…` (the
//! same, not waited for: an app's own window, `start --app NAME`),
//! `screen NAME` (the whole screen saved, with every window on it, by
//! ffmpeg) and `at X Y [BUTTON]` (a click, with the first button or the
//! one named, 3 the second, at a place of the screen's, not the
//! bar's: in another window).
//!
//! `--serve` serves `target/serve` over HTTP on this machine for the run
//! (Python's `http.server`): the test pages and apps, and a store's
//! repository of the test apps (`serve.rs`), which the browser is told of;
//! `{server}` in `--open`'s addresses is its address
//! (`{server}/pages/b2.html`, `{server}/apps/counter.wasm`). What only a
//! site does — a download, a site's icon, an app fetched, the store — is
//! tried there. The browser keeps its data under `target/try` for the run;
//! `--keep` keeps the last run's too, as a start after a quit finds it
//! (the tabs it left open, its settings). `--private` opens a private
//! window. `--store` drives the store's window (`bek-store`) in place of the
//! browser's; a place is then in its shots, its title bar their top.
//!
//! xdotool types what the keyboard has no key for by remapping a key for
//! a moment, which Xvfb's clients do not always see in time: letters
//! beyond ASCII come out wrong in WebKit's own fields as in the bar's. Type
//! ASCII here; the bar's handling of other letters is the core's tests'.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::product::{BROWSER, Product, STORE};
use crate::{Result, cargo, root};

/// The screen Xvfb gives the browser.
const SCREEN: &str = "1440x900x24";
/// How long the browser has to open its window and load local pages.
const START: Duration = Duration::from_secs(3);
/// How long a step's effect has to reach the window.
const SETTLE: Duration = Duration::from_millis(250);
/// How long a shot may take to be written.
const SHOT: Duration = Duration::from_secs(10);

/// The display, the browser on it, and where its shots go.
struct Session {
    /// The program driven: the browser, or the store.
    product: &'static Product,
    xvfb: Child,
    /// The session bus the browser is alone on.
    bus: Child,
    browser: Child,
    /// What the browser runs with: its display, its folders, its store.
    environment: Vec<(String, String)>,
    display: String,
    window: String,
    pid: String,
    /// Where the bar's top left is in the window.
    origin: (f32, f32),
    raw: PathBuf,
    out: PathBuf,
    taken: usize,
    /// What `start` started, ended with the run.
    started: Vec<Child>,
}

pub fn run(arguments: &[String]) -> Result {
    let (mut options, mut steps) = split(arguments);
    let mut http = None;
    let mut served = None;
    if let Some(at) = options.iter().position(|option| option == "--serve") {
        options.remove(at);
        let (child, address, named) = serve()?;
        (http, served) = (Some(child), Some((named, address.clone())));
        for option in options.iter_mut().chain(steps.iter_mut()) {
            *option = option.replace("{server}", &address);
        }
    }
    let product = if taken(&mut options, "--store") { &STORE } else { &BROWSER };
    cargo(&["build", "-q", "-p", product.name])?;
    let keep = taken(&mut options, "--keep");
    let result =
        Session::start(product, &options, served.as_ref(), keep).and_then(|mut session| {
            let done = steps.iter().try_for_each(|step| session.step(step));
            session.end();
            done
        });
    if let Some(mut http) = http {
        let _ = http.kill();
        let _ = http.wait();
    }
    result
}

/// `option` taken out of `options`: whether it was there.
fn taken(options: &mut Vec<String>, option: &str) -> bool {
    let at = options.iter().position(|given| given == option);
    at.map(|at| options.remove(at)).is_some()
}

/// `target/serve` made and served over HTTP on a port no one holds: the
/// server, its address, and the file naming its repository.
fn serve() -> Result<(Child, String, PathBuf)> {
    let port = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let address = format!("http://127.0.0.1:{port}");
    let (folder, repository) = crate::serve::prepare(&address)?;
    let server = Command::new("python3")
        .args(["-I", "-m", "http.server", &port.to_string(), "--bind", "127.0.0.1"])
        .arg("--directory")
        .arg(&folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        if started.elapsed() > START {
            return Err("the test pages' server did not start".into());
        }
        sleep(Duration::from_millis(50));
    }
    Ok((server, address, repository))
}

/// The browser's own arguments (`--theme`, and `--open`'s addresses), and
/// the steps.
fn split(arguments: &[String]) -> (Vec<String>, Vec<String>) {
    let mut options = Vec::new();
    let mut rest = arguments.iter();
    let mut steps = Vec::new();
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--theme" => {
                options.extend(["--theme".to_owned(), rest.next().cloned().unwrap_or_default()]);
            }
            "--serve" | "--private" | "--keep" | "--store" => options.push(argument.clone()),
            "--open" => {
                options.extend(rest.next().iter().flat_map(|a| a.split(',')).map(str::to_owned));
            }
            _ => steps.push(argument.clone()),
        }
    }
    (options, steps)
}

/// What a run serves: the file naming its repository, and the server's
/// address.
type Served = (PathBuf, String);

impl Session {
    /// The browser started on `options`, of the store and updates `served`
    /// names; its data kept from the last run when `keep`.
    fn start(
        product: &'static Product,
        options: &[String],
        served: Option<&Served>,
        keep: bool,
    ) -> Result<Self> {
        let display = free_display();
        let xvfb = Command::new("Xvfb")
            .args([display.as_str(), "-screen", "0", SCREEN, "-nolisten", "tcp"])
            .stderr(Stdio::null())
            .spawn()?;
        let out = root().join("target/try");
        let raw = folders(&out, keep)?;
        wait_for(&Path::new("/tmp/.X11-unix").join(format!("X{}", &display[1..])), START)?;
        let (bus, address) = session_bus()?;
        let environment = environment(&out, (&display, &address), served);
        let browser = Command::new(root().join("target/debug").join(product.name))
            .args(options)
            .arg("--shots")
            .arg(&raw)
            .envs(environment.iter().map(|(name, value)| (name, value)))
            .stderr(Stdio::null())
            .spawn()?;
        let (window, pid, origin) = found(product, &display, &raw)?;
        sleep(START);
        let taken = 0;
        let started = Vec::new();
        Ok(Self {
            product,
            xvfb,
            bus,
            browser,
            environment,
            display,
            window,
            pid,
            origin,
            raw,
            out,
            taken,
            started,
        })
    }

    fn step(&mut self, step: &str) -> Result {
        let words: Vec<&str> = step.split_whitespace().collect();
        let (verb, rest) = words.split_first().ok_or("an empty step")?;
        match (*verb, rest) {
            ("click", [x, y]) => self.mouse(place(x, y)?, &["click", "1"]),
            ("middle", [x, y]) => self.mouse(place(x, y)?, &["click", "2"]),
            ("right", [x, y]) => self.mouse(place(x, y)?, &["click", "3"]),
            ("double", [x, y]) => self.mouse(place(x, y)?, &["click", "--repeat", "2", "1"]),
            ("move", [x, y]) => self.mouse(place(x, y)?, &[]),
            ("wheel", [x, y, notches]) => {
                let notches: i32 = notches.parse()?;
                let button = if notches < 0 { "4" } else { "5" };
                let repeat = notches.unsigned_abs().to_string();
                self.mouse(place(x, y)?, &["click", "--repeat", &repeat, "--delay", "30", button])
            }
            ("drag", [x, y, to_x, to_y]) => self.drag(place(x, y)?, place(to_x, to_y)?),
            ("key", combos) => self.xdo(&[&["key", "--delay", "60"], combos].concat()),
            ("type", _) => self.xdo(&["type", "--delay", "40", step["type ".len()..].trim()]),
            ("wait", [ms]) => {
                sleep(Duration::from_millis(ms.parse()?));
                Ok(())
            }
            ("shot", [name]) => self.shot(name),
            ("run", arguments) => self.run_again(arguments),
            ("start", arguments) => self.start_again(arguments),
            ("screen", [name]) => self.screen(name),
            ("at", [x, y]) => self.xdo(&["mousemove", x, y, "click", "1"]),
            ("at", [x, y, button]) => self.xdo(&["mousemove", x, y, "click", button]),
            ("windows", []) => {
                let names = xdotool(&self.display, &["search", "--onlyvisible", "--name", "."]);
                for window in names?.lines() {
                    let name = xdotool(&self.display, &["getwindowname", window])?;
                    println!("window {window}: {}", name.trim());
                }
                Ok(())
            }
            _ => Err(format!("no step {step:?}").into()),
        }
    }

    /// The pointer moved to `at` (in the shots' pixels), then `then`.
    fn mouse(&self, at: (f32, f32), then: &[&str]) -> Result {
        let x = format!("{:.0}", at.0 + self.origin.0);
        let y = format!("{:.0}", at.1 + self.origin.1);
        self.xdo(&[&["mousemove", "--window", &self.window, &x, &y], then].concat())
    }

    fn drag(&self, from: (f32, f32), to: (f32, f32)) -> Result {
        self.mouse(from, &["mousedown", "1"])?;
        // In steps, as a hand moves, so that each move is seen.
        for step in 1..=8 {
            let along = step as f32 / 8.0;
            let at = (from.0 + (to.0 - from.0) * along, from.1 + (to.1 - from.1) * along);
            self.mouse(at, &[])?;
        }
        self.xdo(&["mouseup", "1"])
    }

    fn xdo(&self, arguments: &[&str]) -> Result {
        xdotool(&self.display, arguments)?;
        sleep(SETTLE);
        Ok(())
    }

    /// The window saved by the browser, on SIGUSR1, as `NAME.png`.
    fn shot(&mut self, name: &str) -> Result {
        self.taken += 1;
        let status = Command::new("kill").args(["-USR1", &self.pid]).status()?;
        if !status.success() {
            return Err("the browser is gone".into());
        }
        let raw = self.raw.join(format!("{}.png", self.taken));
        wait_for(&raw, SHOT)?;
        let out = self.out.join(format!("{name}.png"));
        std::fs::rename(&raw, &out)?;
        println!("{}", out.display());
        Ok(())
    }

    /// The browser started again with `arguments`, as another program
    /// starts it; the one running given time to open what it is handed.
    fn run_again(&self, arguments: &[&str]) -> Result {
        let status = Command::new(root().join("target/debug").join(self.product.name))
            .args(arguments)
            .envs(self.environment.iter().map(|(name, value)| (name, value)))
            .stderr(Stdio::null())
            .status()?;
        if !status.success() {
            return Err(format!("{} {}: {status}", self.product.name, arguments.join(" ")).into());
        }
        sleep(START);
        Ok(())
    }

    /// The browser started again with `arguments`, not waited for: an
    /// app's own window, which runs until the run ends.
    fn start_again(&mut self, arguments: &[&str]) -> Result {
        let child = Command::new(root().join("target/debug").join(self.product.name))
            .args(arguments)
            .envs(self.environment.iter().map(|(name, value)| (name, value)))
            .stderr(Stdio::null())
            .spawn()?;
        self.started.push(child);
        sleep(START);
        Ok(())
    }

    /// The whole screen saved as `NAME.png`, every window on it.
    fn screen(&self, name: &str) -> Result {
        let out = self.out.join(format!("{name}.png"));
        let status = Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-f", "x11grab", "-video_size"])
            .arg(SCREEN.rsplit_once('x').map_or(SCREEN, |(size, _)| size))
            .args(["-i", &self.display, "-frames:v", "1"])
            .arg(&out)
            .status()
            .map_err(|error| format!("ffmpeg: {error}"))?;
        if !status.success() {
            return Err(format!("ffmpeg: {status}").into());
        }
        println!("{}", out.display());
        Ok(())
    }

    fn end(mut self) {
        for mut child in self.started.drain(..) {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = Command::new("kill").arg(&self.pid).status();
        let _ = self.browser.wait();
        let _ = self.bus.kill();
        let _ = self.bus.wait();
        let _ = self.xvfb.kill();
        let _ = self.xvfb.wait();
    }
}

/// `target/try` made ready for a run: the shots' folder emptied, and the
/// browser's data and settings too unless kept; its desktop entry put
/// where the desktop finds the apps installed, as a package puts it. The
/// shots' folder.
fn folders(out: &Path, keep: bool) -> Result<PathBuf> {
    let raw = out.join("raw");
    let _ = std::fs::remove_dir_all(&raw);
    if !keep {
        for emptied in [out.join("data"), out.join("config")] {
            let _ = std::fs::remove_dir_all(emptied);
        }
    }
    std::fs::create_dir_all(&raw)?;
    let entry = "io.github.bek_family.Browser.desktop";
    let applications = out.join("data/applications");
    std::fs::create_dir_all(&applications)?;
    std::fs::copy(root().join("packaging").join(entry), applications.join(entry))?;
    // A check for updates each run.
    let _ = std::fs::remove_file(root().join("target/cache/bek-browser/updates-checked"));
    Ok(raw)
}

/// What the browser runs with: the display and the bus, its folders
/// under `out`, the store and the release `served` (none: updates asked
/// of no one), and itself on the path, as when installed.
fn environment(
    out: &Path,
    (display, bus): (&str, &str),
    served: Option<&Served>,
) -> Vec<(String, String)> {
    let path = |path: PathBuf| path.to_string_lossy().into_owned();
    let updates = served.map_or_else(
        || "http://127.0.0.1:9/none".to_owned(),
        |(_, address)| format!("{address}/updates/latest.json"),
    );
    let programs = std::env::var("PATH").unwrap_or_default();
    let programs = format!("{}:{programs}", path(root().join("target/debug")));
    let mut environment = vec![
        ("DISPLAY".to_owned(), display.to_owned()),
        ("GDK_BACKEND".to_owned(), "x11".to_owned()),
        ("DBUS_SESSION_BUS_ADDRESS".to_owned(), bus.to_owned()),
        // What the browser keeps, apart from the person's: emptied for
        // each run unless kept. What it compiles is kept from one run to
        // the next.
        ("XDG_DATA_HOME".to_owned(), path(out.join("data"))),
        ("XDG_CONFIG_HOME".to_owned(), path(out.join("config"))),
        ("XDG_CACHE_HOME".to_owned(), path(root().join("target/cache"))),
        ("BEK_BROWSER_UPDATES".to_owned(), updates),
        // Songs and videos play at their pace, to no speaker.
        ("BEK_BROWSER_MUTE".to_owned(), "1".to_owned()),
        ("PATH".to_owned(), programs),
    ];
    if let Some((named, _)) = served {
        environment.push(("BEK_BROWSER_REPOSITORY".to_owned(), path(named.clone())));
    }
    environment
}

/// The browser's window once shown: its id, its process, and where its
/// bar's top left is in it (the browser writes it into `raw`).
fn found(product: &Product, display: &str, raw: &Path) -> Result<(String, String, (f32, f32))> {
    let title = format!("^{}$", product.title);
    let window = xdotool(display, &["search", "--sync", "--onlyvisible", "--name", &title])?;
    let window = window.lines().next().unwrap_or_default().to_owned();
    let pid = xdotool(display, &["getwindowpid", &window])?.trim().to_owned();
    wait_for(&raw.join("origin"), START)?;
    let origin = std::fs::read_to_string(raw.join("origin"))?;
    let (x, y) = origin.split_once(' ').ok_or("the browser said no origin")?;
    Ok((window, pid, (x.trim().parse()?, y.trim().parse()?)))
}

/// A session bus of the run's own, and its address: the browser is the
/// only one on it.
fn session_bus() -> Result<(Child, String)> {
    let mut bus = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address=1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut address = String::new();
    let out = bus.stdout.take().ok_or("dbus-daemon gave no address")?;
    std::io::BufRead::read_line(&mut std::io::BufReader::new(out), &mut address)?;
    Ok((bus, address.trim().to_owned()))
}

/// A place a step names.
fn place(x: &str, y: &str) -> Result<(f32, f32)> {
    Ok((x.parse()?, y.parse()?))
}

/// An X display no server holds.
fn free_display() -> String {
    let number =
        (90..200).find(|n| !Path::new(&format!("/tmp/.X11-unix/X{n}")).exists()).unwrap_or(99);
    format!(":{number}")
}

fn xdotool(display: &str, arguments: &[&str]) -> Result<String> {
    let output = Command::new("xdotool").args(arguments).env("DISPLAY", display).output()?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!("xdotool {}: {error}", arguments.join(" ")).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn wait_for(path: &Path, within: Duration) -> Result {
    let started = Instant::now();
    while !path.exists() {
        if started.elapsed() > within {
            return Err(format!("{} did not come", path.display()).into());
        }
        sleep(Duration::from_millis(50));
    }
    Ok(())
}
