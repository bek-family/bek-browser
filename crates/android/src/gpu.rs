//! The window's frames put together by the phone's graphics processor: the
//! page kept in its memory as a texture, moved there as it scrolls, with
//! only what was drawn anew sent to it. The page's own pixels are 13 MB on
//! a screen of today, which the processor's memory carries some 120 times a
//! second at most and nothing else; what comes into view as a page scrolls
//! is a fiftieth of it.
//!
//! The one way there is EGL's and OpenGL ES's C interface: this module
//! alone calls it.

#![allow(unsafe_code)]

use browser::Change;
use glow::HasContext;
use khronos_egl as egl;
use ndk::native_window::NativeWindow;
use render::{Canvas, Cells, Color};

// Android's own EGL, for the library to be loaded with.
#[link(name = "EGL")]
unsafe extern "C" {}

/// EGL, linked with the library.
type Egl = egl::Instance<egl::Static>;

/// A box of a picture, or of where it is drawn, put there: in pixels, down
/// from the top.
const VERTEX: &str = "#version 300 es
uniform vec4 drawn;
uniform vec4 taken;
uniform vec2 target;
uniform vec2 size;
uniform float up;
out highp vec2 at;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 place = (drawn.xy + corner * drawn.zw) / target * 2.0 - 1.0;
    gl_Position = vec4(place.x, place.y * up, 0.0, 1.0);
    at = (taken.xy + corner * taken.zw) / size;
}";
const FRAGMENT: &str = "#version 300 es
uniform highp sampler2D page;
in highp vec2 at;
out highp vec4 color;
void main() { color = vec4(texture(page, at).rgb, 1.0); }";

/// The graphics processor, and the page it keeps.
pub struct Gpu {
    egl: Egl,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
    surface: Option<egl::Surface>,
    gl: glow::Context,
    program: glow::Program,
    array: glow::VertexArray,
    page: Option<Page>,
}

/// Pixels drawn by the core: RGBA, a row after another, and how large they
/// are.
#[derive(Clone, Copy)]
pub struct Pixels<'a> {
    pub rgba: &'a [u8],
    pub size: (i32, i32),
}

impl<'a> From<&'a Canvas> for Pixels<'a> {
    fn from(canvas: &'a Canvas) -> Self {
        let size = (canvas.width() as i32, canvas.height() as i32);
        Self { rgba: canvas.rgba(), size }
    }
}

/// A page as it was drawn last, in one of two textures: what moves is
/// drawn from one into the other.
struct Page {
    size: (i32, i32),
    sides: [Side; 2],
    front: usize,
}

struct Side {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
}

/// Where a picture is drawn: how large that is, and whether its first row
/// is at its top, as a window's is, or its foot, as a texture's.
#[derive(Clone, Copy)]
struct Target {
    size: (i32, i32),
    from_top: bool,
}

/// A box of the screen's of one color: its left, its top, how wide and how
/// high.
pub type Strip = ([i32; 4], Color);

impl Gpu {
    /// The phone's graphics processor, no window yet; `None` when it has
    /// none that can do this.
    pub fn new() -> Option<Self> {
        let egl = Egl::new(egl::Static);
        // SAFETY: EGL's default display, which every Android phone has.
        let display = unsafe { egl.get_display(egl::DEFAULT_DISPLAY) }?;
        egl.initialize(display).ok()?;
        let asked = [
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
            egl::NONE,
        ];
        let config = egl.choose_first_config(display, &asked).ok()??;
        egl.bind_api(egl::OPENGL_ES_API).ok()?;
        let version = [egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE];
        let context = egl.create_context(display, config, None, &version).ok()?;
        // Made current with no window, to make the program: EGL 1.5 has it.
        egl.make_current(display, None, None, Some(context)).ok()?;
        // SAFETY: the context is current, and EGL gives its functions.
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                egl.get_proc_address(name).map_or(std::ptr::null(), |found| found as *const _)
            })
        };
        let program = program(&gl).map_err(|why| log::warn!("the frames' program: {why}")).ok()?;
        // SAFETY: the context is current.
        let array = unsafe { gl.create_vertex_array() }.ok()?;
        let (surface, page) = (None, None);
        Some(Self { egl, display, config, context, surface, gl, program, array, page })
    }

    /// The frames go to `window` from now on: whether they can.
    pub fn attach(&mut self, window: &NativeWindow) -> bool {
        self.detach();
        let window = window.ptr().as_ptr().cast();
        // SAFETY: the window is alive, and EGL takes its own hold of it.
        let made =
            unsafe { self.egl.create_window_surface(self.display, self.config, window, None) };
        self.surface = made.map_err(|error| log::warn!("the window's surface: {error}")).ok();
        self.is_current()
    }

    /// The window gone; the page is kept.
    pub fn detach(&mut self) {
        let _ = self.egl.make_current(self.display, None, None, Some(self.context));
        if let Some(surface) = self.surface.take() {
            let _ = self.egl.destroy_surface(self.display, surface);
        }
    }

    fn is_current(&self) -> bool {
        self.surface.is_some_and(|surface| {
            let (display, context) = (self.display, Some(self.context));
            self.egl.make_current(display, Some(surface), Some(surface), context).is_ok()
        })
    }

    /// The page changed as `change` says, its new places in `pixels`.
    pub fn take(&mut self, pixels: Pixels<'_>, change: &Change) {
        let size = pixels.size;
        if self.page.as_ref().is_none_or(|page| page.size != size) {
            self.forget();
            self.page = Page::new(&self.gl, size);
        }
        if let Some((area, by)) = change.moved {
            self.shift(area, by);
        }
        let Some(page) = &self.page else {
            return;
        };
        let gl = &self.gl;
        // SAFETY: the context is current; each place is within the pixels,
        // whose rows the unpacking is told of.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(page.sides[page.front].texture));
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, size.0);
            for place in &change.places {
                send(gl, pixels, *place);
            }
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
        }
    }

    /// What is in `area` of the page moved by (`dx`, `dy`).
    fn shift(&mut self, area: Cells, (dx, dy): (i32, i32)) {
        let Some(page) = &self.page else {
            return;
        };
        let (from, into) = (&page.sides[page.front], &page.sides[1 - page.front]);
        let (width, height) = page.size;
        let target = Target { size: page.size, from_top: false };
        let whole = [0, 0, width, height];
        let [x, y, wide, high] = [area.x, area.y, area.width, area.height].map(|side| side as i32);
        // SAFETY: the context is current; the textures and framebuffers
        // are its own.
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(into.framebuffer));
            self.draw(from.texture, page.size, (whole, whole), target);
            self.gl.enable(glow::SCISSOR_TEST);
            self.gl.scissor(x, y, wide, high);
            self.draw(from.texture, page.size, (whole, [dx, dy, width, height]), target);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        if let Some(page) = &mut self.page {
            page.front = 1 - page.front;
        }
    }

    /// The page shown in the window, `screen` large, its corner at `at`,
    /// `strips` around it; the display waited for to take the frame before.
    /// Whether it was: a window lost is not shown in.
    pub fn show(&mut self, screen: (i32, i32), at: (i32, i32), strips: &[Strip]) -> bool {
        let (Some(page), Some(surface)) = (&self.page, self.surface) else {
            return false;
        };
        let target = Target { size: screen, from_top: true };
        let (width, height) = page.size;
        let places = ([0, 0, width, height], [at.0, at.1, width, height]);
        // SAFETY: the context is current with the window's surface.
        unsafe {
            self.gl.enable(glow::SCISSOR_TEST);
            for ([x, y, wide, high], color) in strips {
                let [red, green, blue] = [color.red, color.green, color.blue].map(f32::from);
                self.gl.scissor(*x, screen.1 - y - high, *wide, *high);
                self.gl.clear_color(red / 255.0, green / 255.0, blue / 255.0, 1.0);
                self.gl.clear(glow::COLOR_BUFFER_BIT);
            }
            self.gl.disable(glow::SCISSOR_TEST);
            self.draw(page.sides[page.front].texture, page.size, places, target);
        }
        let shown = self.egl.swap_buffers(self.display, surface);
        shown.map_err(|error| log::warn!("a frame was not shown: {error}")).is_ok()
    }

    /// The box `taken` of `texture`, `size` large, drawn in the box `drawn`
    /// of `target`.
    ///
    /// # Safety
    ///
    /// The context is current, `target` bound.
    unsafe fn draw(
        &self,
        texture: glow::Texture,
        size: (i32, i32),
        (taken, drawn): ([i32; 4], [i32; 4]),
        target: Target,
    ) {
        let gl = &self.gl;
        let place = |name: &str| unsafe { gl.get_uniform_location(self.program, name) };
        let all =
            |[x, y, width, height]: [i32; 4]| (x as f32, y as f32, width as f32, height as f32);
        let (drawn, taken) = (all(drawn), all(taken));
        // SAFETY: the caller's: the context is current, and all this is its.
        unsafe {
            gl.viewport(0, 0, target.size.0, target.size.1);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.array));
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.uniform_4_f32(place("drawn").as_ref(), drawn.0, drawn.1, drawn.2, drawn.3);
            gl.uniform_4_f32(place("taken").as_ref(), taken.0, taken.1, taken.2, taken.3);
            let (wide, high) = (target.size.0 as f32, target.size.1 as f32);
            gl.uniform_2_f32(place("target").as_ref(), wide, high);
            gl.uniform_2_f32(place("size").as_ref(), size.0 as f32, size.1 as f32);
            gl.uniform_1_f32(place("up").as_ref(), if target.from_top { -1.0 } else { 1.0 });
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    /// The page's textures given back.
    fn forget(&mut self) {
        for side in self.page.take().into_iter().flat_map(|page| page.sides) {
            // SAFETY: the context is current; they are its own, used no more.
            unsafe {
                self.gl.delete_framebuffer(side.framebuffer);
                self.gl.delete_texture(side.texture);
            }
        }
    }
}

impl Page {
    fn new(gl: &glow::Context, size: (i32, i32)) -> Option<Self> {
        let sides = [side(gl, size)?, side(gl, size)?];
        Some(Self { size, sides, front: 0 })
    }
}

/// A texture `size` large, and what draws into it.
fn side(gl: &glow::Context, (width, height): (i32, i32)) -> Option<Side> {
    // SAFETY: the context is current.
    unsafe {
        let texture = gl.create_texture().ok()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, width, height);
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        let framebuffer = gl.create_framebuffer().ok()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
        let (point, kind) = (glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D);
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, point, kind, Some(texture), 0);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Some(Side { texture, framebuffer })
    }
}

/// `place` of `pixels` sent into the texture bound.
///
/// # Safety
///
/// The context is current, its rows unpacked as long as the pixels'.
unsafe fn send(gl: &glow::Context, pixels: Pixels<'_>, place: Cells) {
    if place.width == 0 || place.height == 0 {
        return;
    }
    let stride = pixels.size.0 as usize * 4;
    let first = place.y as usize * stride + place.x as usize * 4;
    let last = (place.y + place.height - 1) as usize * stride;
    let pixels = &pixels.rgba[first..last + (place.x + place.width) as usize * 4];
    let [x, y, width, height] =
        [place.x, place.y, place.width, place.height].map(|side| side as i32);
    let pixels = glow::PixelUnpackData::Slice(Some(pixels));
    // SAFETY: the caller's; the pixels reach to the place's last row's end.
    unsafe {
        let (kind, format, channel) = (glow::TEXTURE_2D, glow::RGBA, glow::UNSIGNED_BYTE);
        gl.tex_sub_image_2d(kind, 0, x, y, width, height, format, channel, pixels);
    }
}

fn program(gl: &glow::Context) -> Result<glow::Program, String> {
    // SAFETY: the context is current.
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if gl.get_program_link_status(program) {
            Ok(program)
        } else {
            Err(gl.get_program_info_log(program))
        }
    }
}
