//! The apps' songs and videos, played by `GStreamer` (as `WebKitGTK` plays the
//! web's): one song at a time for all the apps, as a phone's speaker plays
//! it, what plays told to every window four times a second while it does;
//! and a video for each app that plays one, its frames, at most 960 pixels
//! wide, handed to the app's picture as they come. `BEK_BROWSER_MUTE` plays
//! them to no speaker, at their pace: what a test does.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use browser::apps::{AudioAsk, AudioView, VideoAsk, shared_file};
use gst::prelude::*;
use gst_video::prelude::*;
use gtk::glib;

use crate::program::complain;

/// Who asked: a window's number, and its tab's.
pub type Owner = (u64, u64);

/// How often what plays is told while it plays.
const TELL: Duration = Duration::from_millis(250);
/// What a video's frames become: straight RGBA, at most 960 pixels wide,
/// square pixels.
const FRAMES: &str = "videoconvert ! videoscale ! \
                      video/x-raw,format=RGBA,width=(int)[1,960],pixel-aspect-ratio=(fraction)1/1 \
                      ! appsink name=frames max-buffers=1 drop=true";

/// What a video's app is told.
pub enum Seen {
    /// A frame, `width` by `height`, straight RGBA.
    Frame { width: u32, height: u32, rgba: Vec<u8> },
    /// It ended, or could not play.
    Ended,
}

/// The song that plays.
struct Sound {
    playbin: gst::Element,
    /// Its path in the shared files, as the app named it.
    path: String,
    owner: Owner,
    paused: bool,
    _watch: gst::bus::BusWatchGuard,
}

/// A video that plays, and its latest frame, until the window takes it.
struct Film {
    playbin: gst::Element,
    latest: Arc<Mutex<Option<Picture>>>,
    waiting: Arc<AtomicBool>,
    seen: Rc<dyn Fn(Seen)>,
    _watch: gst::bus::BusWatchGuard,
}

type Picture = (u32, u32, Vec<u8>);

/// Who hears of what plays: false once it is gone.
type Listener = Box<dyn Fn(&AudioView) -> bool>;

thread_local! {
    static SOUND: RefCell<Option<Sound>> = const { RefCell::new(None) };
    static FILMS: RefCell<HashMap<Owner, Film>> = RefCell::new(HashMap::new());
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
    static TELLING: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
}

/// `GStreamer` made ready, once: whether it is there.
fn ready() -> bool {
    static READY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READY.get_or_init(|| match gst::init() {
        Ok(()) => true,
        Err(error) => {
            complain(format_args!("GStreamer: {error}"));
            false
        }
    })
}

/// `listener` told what plays, each time it changes and while it plays,
/// until it says it is gone.
pub fn listen(listener: Listener) {
    LISTENERS.with_borrow_mut(|listeners| listeners.push(listener));
}

/// What `owner`'s app asked of the sound.
pub fn audio(owner: Owner, ask: AudioAsk) {
    if !ready() {
        return;
    }
    match ask {
        AudioAsk::Play(path) => play(owner, path),
        AudioAsk::Stop => stop(),
        AudioAsk::Pause | AudioAsk::Resume => {
            let pause = ask == AudioAsk::Pause;
            SOUND.with_borrow_mut(|sound| {
                if let Some(sound) = sound {
                    let state = if pause { gst::State::Paused } else { gst::State::Playing };
                    let _ = sound.playbin.set_state(state);
                    sound.paused = pause;
                }
            });
        }
        AudioAsk::Seek(ms) => SOUND.with_borrow(|sound| {
            if let Some(sound) = sound {
                let flags = gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT;
                let _ = sound.playbin.seek_simple(flags, gst::ClockTime::from_mseconds(ms.into()));
            }
        }),
    }
    tell();
}

/// The song at `path` of the shared files played from its start, in the
/// place of what played.
fn play(owner: Owner, path: String) {
    stop();
    let Some((playbin, watch)) = playbin(&shared_file(&path), false, owner) else {
        return;
    };
    if playbin.set_state(gst::State::Playing).is_err() {
        let _ = playbin.set_state(gst::State::Null);
        return;
    }
    SOUND.set(Some(Sound { playbin, path, owner, paused: false, _watch: watch }));
    TELLING.with_borrow_mut(|telling| {
        if telling.is_none() {
            *telling = Some(glib::timeout_add_local(TELL, || {
                tell();
                let plays = SOUND.with_borrow(Option::is_some);
                if !plays {
                    TELLING.set(None);
                }
                glib::ControlFlow::from(plays)
            }));
        }
    });
}

/// The song stopped, if one plays.
fn stop() {
    if let Some(sound) = SOUND.take() {
        let _ = sound.playbin.set_state(gst::State::Null);
    }
}

/// The song and the videos of a window's (`window`) apps stopped: it
/// closed.
pub fn forget_window(window: u64) {
    if SOUND.with_borrow(|sound| sound.as_ref().is_some_and(|sound| sound.owner.0 == window)) {
        stop();
        tell();
    }
    FILMS.with_borrow_mut(|films| {
        films.retain(|owner, film| {
            let kept = owner.0 != window;
            if !kept {
                let _ = film.playbin.set_state(gst::State::Null);
            }
            kept
        });
    });
}

/// What plays now.
fn view() -> AudioView {
    SOUND.with_borrow(|sound| {
        let Some(sound) = sound else {
            return AudioView::default();
        };
        let ms = |time: Option<gst::ClockTime>| {
            time.map_or(0, |time| u32::try_from(time.mseconds()).unwrap_or(u32::MAX))
        };
        AudioView {
            playing: Some(sound.path.clone()),
            paused: sound.paused,
            position_ms: ms(sound.playbin.query_position::<gst::ClockTime>()),
            duration_ms: ms(sound.playbin.query_duration::<gst::ClockTime>()),
        }
    })
}

/// Every listener told what plays now; those gone forgotten.
fn tell() {
    let view = view();
    let listeners = LISTENERS.take();
    let kept: Vec<Listener> = listeners.into_iter().filter(|listener| listener(&view)).collect();
    LISTENERS.with_borrow_mut(|listeners| {
        let added = std::mem::take(listeners);
        *listeners = kept;
        listeners.extend(added);
    });
}

/// What `owner`'s app asked of its video; `seen` told its frames and its
/// end.
pub fn video(owner: Owner, ask: VideoAsk, seen: Rc<dyn Fn(Seen)>) {
    if !ready() {
        return;
    }
    if let Some(film) = FILMS.with_borrow_mut(|films| films.remove(&owner)) {
        let _ = film.playbin.set_state(gst::State::Null);
    }
    let VideoAsk::Play(path) = ask else {
        return;
    };
    let Some((playbin, watch)) = playbin(&shared_file(&path), true, owner) else {
        seen(Seen::Ended);
        return;
    };
    let (latest, waiting) = (Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(false)));
    if !hand_frames(&playbin, owner, &latest, &waiting)
        || playbin.set_state(gst::State::Playing).is_err()
    {
        let _ = playbin.set_state(gst::State::Null);
        seen(Seen::Ended);
        return;
    }
    let film = Film { playbin, latest, waiting, seen, _watch: watch };
    FILMS.with_borrow_mut(|films| films.insert(owner, film));
}

/// A player of `file`: of its sound alone, or of its pictures too, made
/// into frames for the app; its end and its failure followed on GTK's
/// thread.
fn playbin(
    file: &Path,
    pictures: bool,
    owner: Owner,
) -> Option<(gst::Element, gst::bus::BusWatchGuard)> {
    let uri = glib::filename_to_uri(file, None).ok()?;
    let playbin =
        gst::ElementFactory::make("playbin").property("uri", uri.as_str()).build().ok()?;
    let sink = if pictures {
        gst::parse::bin_from_description(FRAMES, true).ok().map(Cast::upcast::<gst::Element>)
    } else {
        gst::ElementFactory::make("fakesink").build().ok()
    };
    playbin.set_property("video-sink", sink?);
    if std::env::var_os("BEK_BROWSER_MUTE").is_some() {
        let silent = gst::ElementFactory::make("fakesink").property("sync", true).build().ok()?;
        playbin.set_property("audio-sink", silent);
    }
    let bus = playbin.bus()?;
    let watch = bus
        .add_watch_local(move |_, message| {
            let ended = match message.view() {
                gst::MessageView::Eos(_) => true,
                gst::MessageView::Error(error) => {
                    let source = file_name(message.src());
                    complain(format_args!("{source}: {}", error.error()));
                    true
                }
                _ => false,
            };
            if ended {
                ended_for(owner, pictures);
            }
            glib::ControlFlow::Continue
        })
        .ok()?;
    Some((playbin, watch))
}

fn file_name(source: Option<&gst::Object>) -> String {
    source.map(|source| source.name().to_string()).unwrap_or_default()
}

/// The song, or `owner`'s video, ended or failed: stopped, and said.
fn ended_for(owner: Owner, pictures: bool) {
    if !pictures {
        stop();
        tell();
        return;
    }
    let film = FILMS.with_borrow_mut(|films| films.remove(&owner));
    if let Some(film) = film {
        let _ = film.playbin.set_state(gst::State::Null);
        (film.seen)(Seen::Ended);
    }
}

/// The frames of `playbin`'s pictures kept as they come, on `GStreamer`'s
/// thread, the latest handed to its app on GTK's: whether it could be.
fn hand_frames(
    playbin: &gst::Element,
    owner: Owner,
    latest: &Arc<Mutex<Option<Picture>>>,
    waiting: &Arc<AtomicBool>,
) -> bool {
    let sink = playbin.property::<Option<gst::Element>>("video-sink");
    let frames = sink
        .and_then(|sink| sink.downcast::<gst::Bin>().ok())
        .and_then(|bin| bin.by_name("frames"))
        .and_then(|sink| sink.downcast::<gst_app::AppSink>().ok());
    let Some(frames) = frames else {
        return false;
    };
    let (latest, waiting) = (Arc::clone(latest), Arc::clone(waiting));
    let callbacks = gst_app::AppSinkCallbacks::builder()
        .new_sample(move |sink| {
            let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
            if let Some(picture) = picture(&sample) {
                *latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(picture);
                if !waiting.swap(true, Ordering::AcqRel) {
                    // Not at idle's priority: an app that plays a video asks
                    // for frames all the while, and idle would never come.
                    let context = glib::MainContext::default();
                    context.invoke_with_priority(glib::Priority::DEFAULT, move || deliver(owner));
                }
            }
            Ok(gst::FlowSuccess::Ok)
        })
        .build();
    frames.set_callbacks(callbacks);
    true
}

/// A sample's picture, its rows packed: width, height, RGBA.
fn picture(sample: &gst::Sample) -> Option<Picture> {
    let info = gst_video::VideoInfo::from_caps(sample.caps()?).ok()?;
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(sample.buffer()?, &info).ok()?;
    let (width, height) = (info.width(), info.height());
    let stride = usize::try_from(*frame.plane_stride().first()?).ok()?;
    let data = frame.plane_data(0).ok()?;
    let row = width as usize * 4;
    let mut rgba = Vec::with_capacity(row * height as usize);
    for line in data.chunks(stride).take(height as usize) {
        rgba.extend_from_slice(line.get(..row)?);
    }
    Some((width, height, rgba))
}

/// `owner`'s latest frame handed to its app, on GTK's thread.
fn deliver(owner: Owner) {
    let taken = FILMS.with_borrow(|films| {
        let film = films.get(&owner)?;
        film.waiting.store(false, Ordering::Release);
        let picture = film.latest.lock().unwrap_or_else(PoisonError::into_inner).take()?;
        Some((Rc::clone(&film.seen), picture))
    });
    if let Some((seen, (width, height, rgba))) = taken {
        seen(Seen::Frame { width, height, rgba });
    }
}
