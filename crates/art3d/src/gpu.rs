//! The graphics chip: programs, memory, and one picture from start to end.
use crate::build::Scene;
use crate::relief::Relief;
use anyhow::{Context, Result, anyhow};
use bytemuck::{Pod, Zeroable};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use wgpu::*;

pub const NO_CHIP: &str = "This style needs a graphics chip; choose another style.";

/// The same structs as at the top of shader/scene.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct View {
    pub eye: [f32; 4],
    pub plane: [f32; 4],
    pub roll: [f32; 4],
    pub lens: [f32; 4],
    pub size: [u32; 4],
    pub count: [u32; 4],
    pub low: [f32; 4],
    pub high: [f32; 4],
    pub sky_up: [f32; 4],
    pub sky_low: [f32; 4],
    pub fill: [f32; 4],
    pub moon: [f32; 4],
    pub grade: [f32; 4],
    pub rim: [f32; 4],
    pub wash: [f32; 4],
    pub ink: [f32; 4],
}
/// Two ways to light the same shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// Soft plastic under real lamps.
    #[default]
    Toy,
    /// Flat light with one hard edge, light from behind, lines of ink.
    Drawn,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Shape {
    pub m: [[f32; 4]; 3],
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub s: [f32; 4],
    pub i: [u32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Stuff {
    pub base: [f32; 4],
    pub other: [f32; 4],
    pub p: [f32; 4],
    pub q: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Light {
    pub at: [f32; 4],
    pub color: [f32; 4],
    pub dir: [f32; 4],
    pub more: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Lens {
    size: [u32; 4],
    blur: [f32; 4],
    tone: [f32; 4],
    grade: [f32; 4],
}

/// What a picture may cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// How often a point at an edge is looked at; 1 = no smooth edges.
    pub samples: u32,
    /// Steps on the way to a lamp.
    pub shadow: u32,
    /// Directions from which thrown back light is collected.
    pub cones: u32,
}
impl Quality {
    pub const FULL: Self = Self { samples: 6, shadow: 40, cones: 5 };
    /// For small pictures while somebody edits.
    pub const PREVIEW: Self = Self { samples: 3, shadow: 22, cones: 3 };
    pub fn at(scale: f32) -> Self {
        if scale < 0.5 { Self::PREVIEW } else { Self::FULL }
    }
}

const CELLS: [u64; 3] = [56, 32, 44];
const LIST: u64 = 48;
/// Points of the fine lattice (distance) and of the rough one (light).
const ROOM: [u32; 3] = [224, 128, 176];
const GLOW: [u32; 3] = [112, 64, 88];
const GLOW_SIZES: u32 = 6;
const SHINES: usize = 5;
pub const MOST_SHAPES: usize = 900;
const MOST_STUFFS: usize = 256;
const MOST_LIGHTS: usize = 8;
/// Pictures in work at the same time: one is drawn while another is read back.
const SLOTS: usize = 2;
/// Reliefs that are kept on the chip.
const SHELF: u32 = 40;
const PRINT: u32 = 512;
const HEIGHT: u32 = 256;

pub struct Gpu {
    device: Device,
    queue: Queue,
    pipes: Pipes,
    /// Made when the first picture of the drawn look is wanted.
    drawn: OnceLock<std::result::Result<Drawn, String>>,
    soft: Sampler,
    tiled: Sampler,
    dust: TextureView,
    prints: Texture,
    heights: Texture,
    room_format: TextureFormat,
    slots: Mutex<Pool>,
    free: Condvar,
    /// Which relief lies in which place; also: only one picture is handed over at a time.
    shelf: Mutex<Shelf>,
    /// Something went wrong on the chip, such as too little memory; the next picture says so.
    ill: Arc<AtomicBool>,
    pub name: String,
}
struct Pipes {
    sort: ComputePipeline,
    fill: ComputePipeline,
    bounce: ComputePipeline,
    half: ComputePipeline,
    ahead: ComputePipeline,
    trace: ComputePipeline,
    veil: ComputePipeline,
    picture: ComputePipeline,
    edges: ComputePipeline,
    reach: ComputePipeline,
    blur: ComputePipeline,
    smaller: ComputePipeline,
    larger: ComputePipeline,
    develop: ComputePipeline,
}
/// The programs that are different in the drawn look.
struct Drawn {
    picture: ComputePipeline,
    edges: ComputePipeline,
    ink: ComputePipeline,
    print: ComputePipeline,
}
#[derive(Default)]
struct Shelf {
    keys: Vec<(u64, u64)>,
    clock: u64,
}
#[derive(Default)]
struct Pool {
    idle: Vec<Slot>,
    made: usize,
}
/// Everything one picture needs while it is drawn.
struct Slot {
    size: (u32, u32),
    look: Look,
    view: Buffer,
    shapes: Buffer,
    stuffs: Buffer,
    lights: Buffer,
    lens: [Buffer; 3],
    /// The points at edges, and how many groups of 64 they are.
    list: Buffer,
    groups: Buffer,
    film: Buffer,
    read: Buffer,
    /// The passes in their order.
    work: Vec<Pass>,
}
struct Pass {
    name: &'static str,
    pipe: ComputePipeline,
    groups: Vec<BindGroup>,
    size: [u32; 3],
    /// The size is known only on the chip.
    counted: Option<Buffer>,
}
impl Pass {
    fn run(&self, e: &mut CommandEncoder) {
        let mut c = e.begin_compute_pass(&Default::default());
        c.set_pipeline(&self.pipe);
        for (i, g) in self.groups.iter().enumerate() {
            c.set_bind_group(i as u32, g, &[]);
        }
        match &self.counted {
            Some(b) => c.dispatch_workgroups_indirect(b, 0),
            None => c.dispatch_workgroups(self.size[0], self.size[1], self.size[2]),
        }
    }
}

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

fn source(parts: &[&str]) -> String {
    parts.concat()
}

/// Waits for the graphics chip: this thread sleeps until somebody rings.
fn answer<T>(of: impl Future<Output = T>) -> T {
    struct Bell(std::thread::Thread);
    impl std::task::Wake for Bell {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let bell = Arc::new(Bell(std::thread::current())).into();
    let (mut of, mut c) = (std::pin::pin!(of), std::task::Context::from_waker(&bell));
    loop {
        match of.as_mut().poll(&mut c) {
            std::task::Poll::Ready(t) => return t,
            std::task::Poll::Pending => std::thread::park(),
        }
    }
}

fn chip(backends: Backends) -> Result<Adapter> {
    let instance = Instance::new(InstanceDescriptor { backends, ..InstanceDescriptor::new_without_display_handle() });
    let adapter = answer(instance.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() })).map_err(|e| anyhow!("{e}").context(NO_CHIP))?;
    // a graphics chip that is only pretended by the processor would need minutes for a picture
    if adapter.get_info().device_type == DeviceType::Cpu {
        return Err(anyhow!("{NO_CHIP}"));
    }
    Ok(adapter)
}

impl Gpu {
    /// Looks for a graphics chip that can do it. Without one the error is one plain sentence; "{:#}" also gives the reason.
    pub fn new() -> Result<Self> {
        Self::on(Backends::METAL | Backends::VULKAN)
    }
    /// Only asks whether there is a chip; quick, because nothing is prepared for drawing.
    pub fn there() -> Result<()> {
        chip(Backends::METAL | Backends::VULKAN).map(|_| ())
    }
    fn on(backends: Backends) -> Result<Self> {
        let adapter = chip(backends)?;
        let info = adapter.get_info();
        let small = adapter.get_texture_format_features(TextureFormat::R16Float).allowed_usages.contains(TextureUsages::STORAGE_BINDING);
        let extra = adapter.features() & Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        let room_format = if small && !extra.is_empty() { TextureFormat::R16Float } else { TextureFormat::Rgba16Float };
        let (device, queue) = answer(adapter.request_device(&DeviceDescriptor { label: Some("studio"), required_features: extra, required_limits: adapter.limits(), ..Default::default() })).map_err(|e| anyhow!("{e}").context(NO_CHIP))?;
        // the default is to end the whole program
        let ill = Arc::new(AtomicBool::new(false));
        let tell = ill.clone();
        device.on_uncaptured_error(Arc::new(move |_: Error| tell.store(true, Ordering::Relaxed)));
        let wrong = device.push_error_scope(ErrorFilter::Validation);
        let pipes = Pipes::new(&device, room_format);
        if let Some(e) = answer(wrong.pop()) {
            return Err(anyhow!("{e}").context(NO_CHIP));
        }
        let soft = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, ..Default::default() });
        let around = AddressMode::Repeat;
        let tiled = device.create_sampler(&SamplerDescriptor { address_mode_u: around, address_mode_v: around, address_mode_w: around, mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, ..Default::default() });
        let dust = dust(&device, &queue);
        let shelf = |label, side, format, levels| {
            device.create_texture(&TextureDescriptor { label: Some(label), size: Extent3d { width: side, height: side, depth_or_array_layers: SHELF }, mip_level_count: levels, sample_count: 1, dimension: TextureDimension::D2, format, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None })
        };
        let prints = shelf("prints", PRINT, TextureFormat::Rgba8Unorm, 5);
        let heights = shelf("heights", HEIGHT, TextureFormat::Rg16Float, 1);
        Ok(Self { device, queue, pipes, drawn: OnceLock::new(), soft, tiled, dust, prints, heights, room_format, slots: Mutex::default(), free: Condvar::new(), shelf: Mutex::default(), ill, name: info.name })
    }

    /// Draws a scene. The answer depends only on the scene.
    pub fn draw(&self, scene: &Scene, width: u32, height: u32, q: Quality) -> Result<Picture> {
        let slot = self.take(width, height, scene.look)?;
        let done = self.draw_in(&slot, scene, q);
        self.give(slot);
        if self.ill.swap(false, Ordering::Relaxed) {
            return Err(anyhow!("The graphics chip could not draw this picture; close other programs and try again."));
        }
        Ok(Picture { width, height, rgba: done? })
    }

    /// How long every pass takes, in milliseconds: for docs/3D.md and for whoever makes it faster.
    pub fn cost(&self, scene: &Scene, width: u32, height: u32, q: Quality) -> Result<Vec<(String, f64)>> {
        self.draw(scene, width, height, q)?;
        let slot = self.take(width, height, scene.look)?;
        let mut all: Vec<(String, f64)> = vec![];
        for p in &slot.work {
            let mut ms = f64::MAX;
            for _ in 0..5 {
                let start = std::time::Instant::now();
                if p.name == "picture" {
                    self.no_edges(&slot);
                }
                let mut e = self.device.create_command_encoder(&Default::default());
                p.run(&mut e);
                let index = self.queue.submit([e.finish()]);
                self.device.poll(PollType::Wait { submission_index: index, timeout: None }).context("the graphics chip stopped")?;
                ms = ms.min(start.elapsed().as_secs_f64() * 1000.0);
            }
            match all.iter_mut().find(|a| a.0 == p.name) {
                Some(a) => a.1 += ms,
                None => all.push((p.name.to_string(), ms)),
            }
        }
        self.give(slot);
        Ok(all)
    }

    fn no_edges(&self, s: &Slot) {
        self.queue.write_buffer(&s.list, 0, bytemuck::bytes_of(&0u32));
        self.queue.write_buffer(&s.groups, 0, bytemuck::cast_slice(&[0u32, 1, 1, 0]));
    }

    fn drawn(&self) -> Result<&Drawn> {
        let made = self.drawn.get_or_init(|| {
            let wrong = self.device.push_error_scope(ErrorFilter::Validation);
            let d = Drawn::new(&self.device);
            answer(wrong.pop()).map_or(Ok(d), |e| Err(e.to_string()))
        });
        made.as_ref().map_err(|e| anyhow!("{e}").context(NO_CHIP))
    }

    fn take(&self, width: u32, height: u32, look: Look) -> Result<Slot> {
        if look == Look::Drawn {
            self.drawn()?;
        }
        let mut pool = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(i) = pool.idle.iter().position(|s| s.size == (width, height) && s.look == look) {
                return Ok(pool.idle.swap_remove(i));
            }
            if pool.made < SLOTS {
                pool.made += 1;
                break;
            }
            // one of another size makes room
            if pool.idle.pop().is_some() {
                break;
            }
            pool = self.free.wait(pool).unwrap_or_else(|e| e.into_inner());
        }
        drop(pool);
        Ok(Slot::new(self, width, height, look))
    }
    fn give(&self, s: Slot) {
        self.slots.lock().unwrap_or_else(|e| e.into_inner()).idle.push(s);
        self.free.notify_one();
    }

    fn draw_in(&self, s: &Slot, scene: &Scene, q: Quality) -> Result<Vec<u8>> {
        let (w, h) = s.size;
        let mut view = scene.view;
        view.size = [w, h, q.samples, q.shadow];
        let shapes = &scene.shapes[..scene.shapes.len().min(MOST_SHAPES)];
        let lights = &scene.lights[..scene.lights.len().min(MOST_LIGHTS)];
        view.count = [shapes.len() as u32, lights.len() as u32, LIST as u32, q.cones];
        // the plane is given for a picture 1 high; now the size is known
        view.plane[2] = scene.view.plane[2] / h as f32;
        let unit = h.max(w) as f32 / 1920.0;
        let index = {
            // reliefs may change place on the shelf, so look, write and hand over belong together
            let mut shelf = self.shelf.lock().unwrap_or_else(|e| e.into_inner());
            let mut own = shapes.to_vec();
            self.lay_out(&mut shelf, scene, &mut own);
            self.queue.write_buffer(&s.view, 0, bytemuck::bytes_of(&view));
            self.queue.write_buffer(&s.shapes, 0, bytemuck::cast_slice(&own));
            self.queue.write_buffer(&s.stuffs, 0, bytemuck::cast_slice(&scene.stuffs[..scene.stuffs.len().min(MOST_STUFFS)]));
            self.queue.write_buffer(&s.lights, 0, bytemuck::cast_slice(lights));
            let grain = (view.eye[3] * 24.0).floor() as i32 as u32;
            for (i, b) in s.lens.iter().enumerate() {
                let l = Lens {
                    size: [w, h, grain, (unit * 1.5).round().max(1.0) as u32],
                    blur: [view.eye[2], view.lens[0] * unit, 26.0 * unit, 0.0],
                    tone: [view.lens[1], view.lens[2], 0.07, if i == 1 { 1.0 } else { 0.0 }],
                    grade: [1.16, view.grade[3], view.lens[3], 0.0],
                };
                self.queue.write_buffer(b, 0, bytemuck::bytes_of(&l));
            }
            self.no_edges(s);
            let mut e = self.device.create_command_encoder(&Default::default());
            for p in &s.work {
                p.run(&mut e);
            }
            e.copy_buffer_to_buffer(&s.film, 0, &s.read, 0, s.read.size());
            self.queue.submit([e.finish()])
        };
        let (tell, told) = std::sync::mpsc::channel();
        s.read.map_async(MapMode::Read, .., move |r| {
            let _ = tell.send(r);
        });
        self.device.poll(PollType::Wait { submission_index: index, timeout: None }).context("the graphics chip stopped")?;
        told.recv().context("the graphics chip did not answer")?.context("the picture could not be read back")?;
        let px = s.read.get_mapped_range(..).context("the picture could not be read back")?.to_vec();
        s.read.unmap();
        Ok(px)
    }

    /// Brings the reliefs of a scene to the chip and tells the shapes where they lie.
    fn lay_out(&self, shelf: &mut Shelf, scene: &Scene, shapes: &mut [Shape]) {
        shelf.clock += 1;
        let clock = shelf.clock;
        let mut places = vec![0u32; scene.reliefs.len()];
        for (i, r) in scene.reliefs.iter().enumerate() {
            let known = shelf.keys.iter().position(|k| k.0 == r.key);
            let at = known.unwrap_or_else(|| {
                let free = if shelf.keys.len() < SHELF as usize {
                    shelf.keys.push((0, 0));
                    shelf.keys.len() - 1
                } else {
                    // the one that was not used for the longest time
                    shelf.keys.iter().enumerate().min_by_key(|(_, k)| k.1).map_or(0, |(i, _)| i)
                };
                self.put(r, free as u32);
                free
            });
            shelf.keys[at] = (r.key, clock);
            places[i] = at as u32;
        }
        for s in shapes.iter_mut().filter(|s| s.i[0] == crate::build::RELIEF) {
            s.c[2] = places.get(s.c[2] as usize).copied().unwrap_or(0) as f32;
        }
    }
    fn put(&self, r: &Arc<Relief>, layer: u32) {
        let write = |t: &Texture, level: u32, side: u32, bytes: u32, data: &[u8]| {
            self.queue.write_texture(
                TexelCopyTextureInfo { texture: t, mip_level: level, origin: Origin3d { x: 0, y: 0, z: layer }, aspect: TextureAspect::All },
                data,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * bytes), rows_per_image: Some(side) },
                Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            );
        };
        for (l, px) in r.prints.iter().enumerate() {
            write(&self.prints, l as u32, PRINT >> l, 4, px);
        }
        write(&self.heights, 0, HEIGHT, 4, bytemuck::cast_slice(&r.heights));
    }
}

impl Pipes {
    fn new(d: &Device, room: TextureFormat) -> Self {
        let scene = include_str!("shader/scene.wgsl");
        let map = include_str!("shader/map.wgsl");
        let stuff = include_str!("shader/stuff.wgsl");
        let light = include_str!("shader/light.wgsl");
        let module = |label: &str, text: String| d.create_shader_module(ShaderModuleDescriptor { label: Some(label), source: ShaderSource::Wgsl(text.into()) });
        let sort = module("sort", source(&[&scene.replace("var<storage, read> cells", "var<storage, read_write> cells"), include_str!("shader/sort.wgsl")]));
        let fill = include_str!("shader/fill.wgsl");
        let fill = if room == TextureFormat::R16Float { fill.to_string() } else { fill.replace("r16float", "rgba16float") };
        let fill = module("fill", source(&[scene, map, &fill]));
        let bounce = module("bounce", source(&[scene, map, stuff, light, include_str!("shader/bounce.wgsl")]));
        let half = module("half", include_str!("shader/half.wgsl").to_string());
        let picture = module("picture", source(&[scene, map, stuff, light, include_str!("shader/clay.wgsl"), include_str!("shader/picture.wgsl")]));
        let lens = module("lens", include_str!("shader/lens.wgsl").to_string());
        let pipe = |module: &ShaderModule, name: &str| d.create_compute_pipeline(&ComputePipelineDescriptor { label: Some(name), layout: None, module, entry_point: Some(name), compilation_options: Default::default(), cache: None });
        Self {
            sort: pipe(&sort, "sort"),
            fill: pipe(&fill, "fill"),
            bounce: pipe(&bounce, "bounce"),
            half: pipe(&half, "half_size"),
            ahead: pipe(&picture, "ahead"),
            trace: pipe(&picture, "trace"),
            veil: pipe(&picture, "veil"),
            picture: pipe(&picture, "picture"),
            edges: pipe(&picture, "edges"),
            reach: pipe(&lens, "reach"),
            blur: pipe(&lens, "blur"),
            smaller: pipe(&lens, "smaller"),
            larger: pipe(&lens, "larger"),
            develop: pipe(&lens, "develop"),
        }
    }
}

impl Drawn {
    fn new(d: &Device) -> Self {
        let module = |label: &str, text: String| d.create_shader_module(ShaderModuleDescriptor { label: Some(label), source: ShaderSource::Wgsl(text.into()) });
        let picture = module("drawn", source(&[include_str!("shader/scene.wgsl"), include_str!("shader/map.wgsl"), include_str!("shader/stuff.wgsl"), include_str!("shader/light.wgsl"), include_str!("shader/drawn.wgsl"), include_str!("shader/picture.wgsl")]));
        let lens = module("print", source(&[include_str!("shader/lens.wgsl"), include_str!("shader/print.wgsl")]));
        let pipe = |module: &ShaderModule, name: &str| d.create_compute_pipeline(&ComputePipelineDescriptor { label: Some(name), layout: None, module, entry_point: Some(name), compilation_options: Default::default(), cache: None });
        Self { picture: pipe(&picture, "picture"), edges: pipe(&picture, "edges"), ink: pipe(&picture, "ink"), print: pipe(&lens, "print") }
    }
}

impl Slot {
    fn new(g: &Gpu, w: u32, h: u32, look: Look) -> Self {
        let d = &g.device;
        let buffer = |label, size: u64, usage| d.create_buffer(&BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let list = |label, n: usize, one: usize| buffer(label, (n * one) as u64, BufferUsages::STORAGE | BufferUsages::COPY_DST);
        let view = buffer("view", size_of::<View>() as u64, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let shapes = list("shapes", MOST_SHAPES, size_of::<Shape>());
        let stuffs = list("stuffs", MOST_STUFFS, size_of::<Stuff>());
        let lights = list("lights", MOST_LIGHTS, size_of::<Light>());
        let cells = buffer("cells", CELLS.iter().product::<u64>() * LIST * 4, BufferUsages::STORAGE);
        let lens = [0, 1, 2].map(|_| buffer("lens", size_of::<Lens>() as u64, BufferUsages::UNIFORM | BufferUsages::COPY_DST));
        let bytes = (w * h * 4) as u64;
        let film = buffer("film", bytes, BufferUsages::STORAGE | BufferUsages::COPY_SRC);
        let read = buffer("read", bytes, BufferUsages::MAP_READ | BufferUsages::COPY_DST);
        let texture = |label, size: [u32; 3], levels, dimension, format| {
            d.create_texture(&TextureDescriptor { label: Some(label), size: Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] }, mip_level_count: levels, sample_count: 1, dimension, format, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING, view_formats: &[], texture_binding_view_dimension: None })
        };
        let hdr = TextureFormat::Rgba16Float;
        let room = texture("room", ROOM, 1, TextureDimension::D3, g.room_format);
        let glow = texture("glow", GLOW, GLOW_SIZES, TextureDimension::D3, hdr);
        let flat = |label, w: u32, h: u32| texture(label, [w.max(1), h.max(1), 1], 1, TextureDimension::D2, hdr).create_view(&Default::default());
        let (first, second) = (flat("first", w, h), flat("second", w, h));
        let plain = |label, w: u32, h: u32, format| texture(label, [w, h, 1], 1, TextureDimension::D2, format).create_view(&Default::default());
        let hits = plain("hits", w, h, TextureFormat::Rgba32Float);
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        let ahead = plain("ahead", w.div_ceil(8), h.div_ceil(8), TextureFormat::R32Float);
        let veil_a = plain("veil a", hw, hh, TextureFormat::Rgba8Unorm);
        let veil_b = plain("veil b", hw, hh, TextureFormat::Rgba8Unorm);
        let veil_c = plain("veil c", hw, hh, hdr);
        let list = buffer("edges", (w * h * 4 + 4) as u64, BufferUsages::STORAGE | BufferUsages::COPY_DST);
        let groups = buffer("groups", 16, BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::INDIRECT);
        let down: Vec<TextureView> = (1..=SHINES).map(|i| flat("down", w >> i, h >> i)).collect();
        let up: Vec<TextureView> = (1..SHINES).map(|i| flat("up", w >> i, h >> i)).collect();
        let whole = |t: &Texture| t.create_view(&Default::default());
        let level = |t: &Texture, l| t.create_view(&TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() });
        let (room, glow_all) = (whole(&room), whole(&glow));
        let (prints, heights) = (whole(&g.prints), whole(&g.heights));

        let group = |pipe: &ComputePipeline, index: u32, items: &[(u32, BindingResource)]| {
            let entries: Vec<BindGroupEntry> = items.iter().map(|(binding, r)| BindGroupEntry { binding: *binding, resource: r.clone() }).collect();
            d.create_bind_group(&BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(index), entries: &entries })
        };
        let all: Vec<(u32, BindingResource)> = vec![
            (0, view.as_entire_binding()),
            (1, shapes.as_entire_binding()),
            (2, stuffs.as_entire_binding()),
            (3, lights.as_entire_binding()),
            (4, cells.as_entire_binding()),
            (5, BindingResource::TextureView(&prints)),
            (6, BindingResource::TextureView(&heights)),
            (7, BindingResource::Sampler(&g.soft)),
            (8, BindingResource::TextureView(&g.dust)),
            (9, BindingResource::Sampler(&g.tiled)),
        ];
        let some: Vec<(u32, BindingResource)> = all.iter().filter(|a| [0, 1, 4, 6, 7].contains(&a.0)).cloned().collect();
        let by = |n: u32, k: u32| n.div_ceil(k);
        let screen = [by(w, 8), by(h, 8), 1];
        let mut work = vec![];
        let mut add = |name, pipe: &ComputePipeline, groups: Vec<BindGroup>, size: [u32; 3]| work.push(Pass { name, pipe: pipe.clone(), groups, size, counted: None });
        let p = &g.pipes;
        let own = (look == Look::Drawn).then(|| g.drawn().ok()).flatten();
        let (picture, edges, develop) = own.map_or((&p.picture, &p.edges, &p.develop), |d| (&d.picture, &d.edges, &d.print));
        add("sort", &p.sort, vec![group(&p.sort, 0, &some)], [by(CELLS[0] as u32, 4), by(CELLS[1] as u32, 4), by(CELLS[2] as u32, 4)]);
        add("fill", &p.fill, vec![group(&p.fill, 0, &some), group(&p.fill, 1, &[(0, tv(&room))])], ROOM.map(|n| by(n, 4)));
        let glow0 = level(&glow, 0);
        add("bounce", &p.bounce, vec![group(&p.bounce, 0, &all), group(&p.bounce, 1, &[(0, tv(&room)), (1, tv(&glow0))])], GLOW.map(|n| by(n, 4)));
        for l in 1..GLOW_SIZES {
            let (big, small) = (level(&glow, l - 1), level(&glow, l));
            add("half", &p.half, vec![group(&p.half, 0, &[(0, tv(&big)), (1, BindingResource::Sampler(&g.soft)), (2, tv(&small))])], GLOW.map(|n| by((n >> l).max(1), 4)));
        }
        let known = [(0, tv(&room)), (1, tv(&glow_all)), (3, tv(&hits)), (7, tv(&veil_a)), (8, tv(&veil_b)), (9, tv(&veil_c)), (10, tv(&first))];
        add("ahead", &p.ahead, vec![group(&p.ahead, 0, &[all[0].clone(), all[7].clone()]), group(&p.ahead, 1, &[(0, tv(&room)), (14, tv(&ahead))])], [by(w, 64), by(h, 64), 1]);
        add("trace", &p.trace, vec![group(&p.trace, 0, &some), group(&p.trace, 1, &[(0, tv(&room)), (2, tv(&hits)), (15, tv(&ahead))])], screen);
        add("veil", &p.veil, vec![group(&p.veil, 0, &[all[0].clone(), all[3].clone(), all[7].clone(), all[8].clone(), all[9].clone()]), group(&p.veil, 1, &[(0, tv(&room)), (1, tv(&glow_all)), (3, tv(&hits)), (4, tv(&veil_a)), (5, tv(&veil_b)), (6, tv(&veil_c))])], [by(hw, 8), by(hh, 8), 1]);
        add("picture", picture, vec![group(picture, 0, &all), group(picture, 1, &[&known[..], &[(11, list.as_entire_binding()), (12, groups.as_entire_binding())]].concat())], screen);
        add("edges", edges, vec![group(edges, 0, &all), group(edges, 1, &[&known[..], &[(13, list.as_entire_binding())]].concat())], screen);
        let lined = own.map(|d| {
            let lined = flat("lined", w, h);
            add("ink", &d.ink, vec![group(&d.ink, 0, &[all[0].clone()]), group(&d.ink, 1, &[(3, tv(&hits)), (10, tv(&lined)), (16, tv(&first))])], screen);
            lined
        });
        let first = lined.unwrap_or(first);
        let soft = || BindingResource::Sampler(&g.soft);
        let reach = flat("reach", w.div_ceil(32), h.div_ceil(32));
        add("reach", &p.reach, vec![group(&p.reach, 0, &[(0, lens[0].as_entire_binding()), (1, tv(&first)), (3, tv(&reach))])], [by(w, 128), by(h, 128), 1]);
        add("blur", &p.blur, vec![group(&p.blur, 0, &[(0, lens[0].as_entire_binding()), (1, tv(&first)), (2, soft()), (3, tv(&second)), (4, tv(&reach))])], screen);
        // the glow around lamps: down to very small pictures and up again
        for i in 0..SHINES {
            let from = if i == 0 { &second } else { &down[i - 1] };
            let l = if i == 0 { &lens[1] } else { &lens[2] };
            add("smaller", &p.smaller, vec![group(&p.smaller, 0, &[(0, l.as_entire_binding()), (1, tv(from)), (2, soft()), (3, tv(&down[i]))])], [by((w >> (i + 1)).max(1), 8), by((h >> (i + 1)).max(1), 8), 1]);
        }
        for i in (0..SHINES - 1).rev() {
            let from = if i == SHINES - 2 { &down[SHINES - 1] } else { &up[i + 1] };
            add("larger", &p.larger, vec![group(&p.larger, 0, &[(1, tv(from)), (2, soft()), (3, tv(&up[i])), (4, tv(&down[i]))])], [by((w >> (i + 1)).max(1), 8), by((h >> (i + 1)).max(1), 8), 1]);
        }
        add("develop", develop, vec![group(develop, 0, &[(0, lens[0].as_entire_binding()), (1, tv(&second)), (2, soft()), (4, tv(&up[0])), (5, film.as_entire_binding())])], screen);
        for p in work.iter_mut().filter(|p| p.name == "edges") {
            p.counted = Some(groups.clone());
        }
        Self { size: (w, h), look, view, shapes, stuffs, lights, lens, list, groups, film, read, work }
    }
}

fn tv(t: &TextureView) -> BindingResource<'_> {
    BindingResource::TextureView(t)
}

/// Random numbers in a cube, and smaller copies of it. All bumps and grains come from here.
fn dust(d: &Device, q: &Queue) -> TextureView {
    let n = 64usize;
    let levels = 7;
    let t = d.create_texture(&TextureDescriptor { label: Some("dust"), size: Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: n as u32 }, mip_level_count: levels, sample_count: 1, dimension: TextureDimension::D3, format: TextureFormat::Rg16Float, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
    let mut now: Vec<f32> = (0..n * n * n).map(|i| studio_art::gfx::rnd(71, i as u32) * 2.0 - 1.0).collect();
    let mut side = n;
    for l in 0..levels {
        let data: Vec<[u16; 2]> = now.iter().map(|v| [crate::relief::half(*v), 0]).collect();
        let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: side as u32 };
        q.write_texture(TexelCopyTextureInfo { texture: &t, mip_level: l, origin: Origin3d::ZERO, aspect: TextureAspect::All }, bytemuck::cast_slice(&data), TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32 * 4), rows_per_image: Some(side as u32) }, size);
        let s = side / 2;
        if s > 0 {
            let at = |x: usize, y: usize, z: usize| now[x + side * (y + side * z)];
            let next = (0..s * s * s).map(|i| {
                let (x, y, z) = (i % s * 2, i / s % s * 2, i / (s * s) * 2);
                (0..8).map(|k| at(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2))).sum::<f32>() / 8.0
            });
            now = next.collect();
            side = s;
        }
    }
    t.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_chip_it_says_so_in_one_sentence() {
        // no driver is allowed, so nothing can be found
        let e = Gpu::on(Backends::empty()).err().expect("no chip");
        assert_eq!(e.to_string(), NO_CHIP);
    }
}
