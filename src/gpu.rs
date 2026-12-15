use std::{borrow::Cow, num::NonZeroIsize, ptr::null_mut, sync::mpsc};
use wgpu as vk;

use crate::{CreateCompatibleDC, DeleteDC, DeleteObject, Handle, SelectObject};
use crate::game::Game;
use crate::render::{DrawVertex, Scene, hud, scenery};
use crate::ui::{Page, Ui};

const SHADOW_SIZE: u32 = 2048;
const DEPTH_FORMAT: vk::TextureFormat = vk::TextureFormat::Depth32Float;
const OVERLAY_FORMAT: vk::TextureFormat = vk::TextureFormat::Bgra8Unorm;
const VERTEX_ATTRIBUTES: [vk::VertexAttribute; 3] =
    vk::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];

#[repr(C)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    resolution: [i32; 2],
    colors: [u32; 2],
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateDIBSection(dc: Handle, header: *const BitmapHeader, usage: u32,
        bits: *mut *mut u8, section: Handle, offset: u32) -> Handle;
    fn GdiFlush() -> i32;
}

// GDI rasterizes the existing Windows text into a top-down bitmap. Vulkan composites it.
struct HudBitmap {
    dc: Handle,
    bitmap: Handle,
    old: Handle,
    pixels: *mut u8,
    size: vk::Extent3d,
}

impl HudBitmap {
    fn new(size: vk::Extent3d) -> Result<Self, String> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() { return Err("Не удалось создать контекст интерфейса.".into()); }
            let header = BitmapHeader {
                size: size_of::<BitmapHeader>() as u32, width: size.width as i32, height: -(size.height as i32),
                planes: 1, bits: 32, compression: 0, image_size: 0, resolution: [0; 2], colors: [0; 2],
            };
            let mut pixels = null_mut();
            let bitmap = CreateDIBSection(dc, &header, 0, &mut pixels, null_mut(), 0);
            if bitmap.is_null() || pixels.is_null() {
                if !bitmap.is_null() { DeleteObject(bitmap); }
                DeleteDC(dc);
                return Err("Не удалось выделить буфер интерфейса.".into());
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() || old as isize == -1 {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Err("Не удалось выбрать буфер интерфейса.".into());
            }
            Ok(Self { dc, bitmap, old, pixels, size })
        }
    }

    fn rasterize(&mut self, game: &Game, menu: &Ui) -> &[u8] {
        let count = self.size.width as usize * self.size.height as usize * 4;
        unsafe {
            std::ptr::write_bytes(self.pixels, 0, count);
            hud(self.dc, self.size.width as i32, self.size.height as i32, game, menu);
            GdiFlush();
            std::slice::from_raw_parts(self.pixels, count)
        }
    }
}

impl Drop for HudBitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct FrameTargets {
    depth: vk::TextureView,
    hud: HudBitmap,
    overlay_texture: vk::Texture,
    overlay_group: vk::BindGroup,
}

impl FrameTargets {
    fn new(device: &vk::Device, layout: &vk::BindGroupLayout, size: vk::Extent3d) -> Result<Self, String> {
        let hud = HudBitmap::new(size)?;
        let depth = texture(device, "World depth", size, DEPTH_FORMAT, vk::TextureUsages::RENDER_ATTACHMENT)
            .create_view(&Default::default());
        let overlay_texture = texture(device, "HUD texture", size, OVERLAY_FORMAT,
            vk::TextureUsages::COPY_DST | vk::TextureUsages::TEXTURE_BINDING);
        let view = overlay_texture.create_view(&Default::default());
        let overlay_group = device.create_bind_group(&vk::BindGroupDescriptor {
            label: Some("HUD texture group"), layout,
            entries: &[vk::BindGroupEntry { binding: 0, resource: vk::BindingResource::TextureView(&view) }],
        });
        Ok(Self { depth, hud, overlay_texture, overlay_group })
    }
}

fn extent(width: u32, height: u32) -> vk::Extent3d {
    vk::Extent3d { width, height, depth_or_array_layers: 1 }
}

fn texture(device: &vk::Device, name: &str, size: vk::Extent3d, format: vk::TextureFormat, usage: vk::TextureUsages) -> vk::Texture {
    device.create_texture(&vk::TextureDescriptor {
        label: Some(name), size, mip_level_count: 1, sample_count: 1,
        dimension: vk::TextureDimension::D2, format, usage, view_formats: &[],
    })
}

fn buffer(device: &vk::Device, name: &str, size: u64, usage: vk::BufferUsages) -> vk::Buffer {
    device.create_buffer(&vk::BufferDescriptor { label: Some(name), size, usage, mapped_at_creation: false })
}

struct Program {
    scene: vk::RenderPipeline,
    glass: vk::RenderPipeline,
    overlay: vk::RenderPipeline,
    shadow: vk::RenderPipeline,
    shadow_view: vk::TextureView,
    shadow_group: vk::BindGroup,
    frame_buffer: vk::Buffer,
    frame_group: vk::BindGroup,
    mirrors:[(vk::Buffer,vk::BindGroup);2],
    overlay_layout: vk::BindGroupLayout,
}

impl Program {
    fn new(device: &vk::Device, queue:&vk::Queue, format: vk::TextureFormat) -> Self {
        let frame_layout = device.create_bind_group_layout(&vk::BindGroupLayoutDescriptor {
            label: Some("World frame layout"),
            entries: &[vk::BindGroupLayoutEntry {
                binding: 0, visibility: vk::ShaderStages::VERTEX_FRAGMENT,
                ty: vk::BindingType::Buffer { ty: vk::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let overlay_layout = device.create_bind_group_layout(&vk::BindGroupLayoutDescriptor {
            label: Some("HUD layout"),
            entries: &[vk::BindGroupLayoutEntry {
                binding: 0, visibility: vk::ShaderStages::FRAGMENT,
                ty: vk::BindingType::Texture { sample_type: vk::TextureSampleType::Float { filterable: false },
                    view_dimension: vk::TextureViewDimension::D2, multisampled: false },
                count: None,
            }],
        });
        let frame_buffer = buffer(device, "World frame constants", size_of::<Frame>() as u64,
            vk::BufferUsages::COPY_DST | vk::BufferUsages::UNIFORM);
        let frame_group = device.create_bind_group(&vk::BindGroupDescriptor {
            label: Some("World frame group"), layout: &frame_layout,
            entries: &[vk::BindGroupEntry { binding: 0, resource: frame_buffer.as_entire_binding() }],
        });

        let mirrors=std::array::from_fn(|_|{
            let b=buffer(device,"Rear view",size_of::<Frame>() as u64,vk::BufferUsages::COPY_DST|vk::BufferUsages::UNIFORM);
            let group=device.create_bind_group(&vk::BindGroupDescriptor{label:None,layout:&frame_layout,entries:&[vk::BindGroupEntry{binding:0,resource:b.as_entire_binding()}]});
            (b,group)
        });
        let shadow_layout = device.create_bind_group_layout(&vk::BindGroupLayoutDescriptor {
            label: Some("Sun shadow map layout"),
            entries: &[
                vk::BindGroupLayoutEntry {
                    binding: 0, visibility: vk::ShaderStages::FRAGMENT,
                    ty: vk::BindingType::Texture { sample_type: vk::TextureSampleType::Depth,
                        view_dimension: vk::TextureViewDimension::D2, multisampled: false }, count: None,
                },
                vk::BindGroupLayoutEntry {
                    binding: 1, visibility: vk::ShaderStages::FRAGMENT,
                    ty: vk::BindingType::Sampler(vk::SamplerBindingType::Comparison), count: None,
                },
                vk::BindGroupLayoutEntry {
                    binding:2,visibility:vk::ShaderStages::FRAGMENT,
                    ty:vk::BindingType::Texture{sample_type:vk::TextureSampleType::Float{filterable:true},
                        view_dimension:vk::TextureViewDimension::D2,multisampled:false},count:None,
                },
                vk::BindGroupLayoutEntry {
                    binding:3,visibility:vk::ShaderStages::FRAGMENT,
                    ty:vk::BindingType::Sampler(vk::SamplerBindingType::Filtering),count:None,
                },
            ],
        });
        let shadow_view = texture(device, "Sun shadow depth", extent(SHADOW_SIZE, SHADOW_SIZE), DEPTH_FORMAT,
            vk::TextureUsages::RENDER_ATTACHMENT | vk::TextureUsages::TEXTURE_BINDING)
            .create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&vk::SamplerDescriptor {
            label: Some("Filtered sun shadows"), compare: Some(vk::CompareFunction::LessEqual),
            mag_filter: vk::FilterMode::Linear, min_filter: vk::FilterMode::Linear, ..Default::default()
        });
        let photo=texture(device,"Family portrait",extent(384,256),vk::TextureFormat::Rgba8Unorm,
            vk::TextureUsages::TEXTURE_BINDING|vk::TextureUsages::COPY_DST);
        queue.write_texture(photo.as_image_copy(),include_bytes!("../assets/family.rgba"),
            vk::ImageDataLayout{offset:0,bytes_per_row:Some(384*4),rows_per_image:None},extent(384,256));
        let portrait=photo.create_view(&Default::default());
        let linear=device.create_sampler(&vk::SamplerDescriptor{mag_filter:vk::FilterMode::Linear,min_filter:vk::FilterMode::Linear,..Default::default()});
        let shadow_group = device.create_bind_group(&vk::BindGroupDescriptor {
            label: Some("Sun shadow map"), layout: &shadow_layout,
            entries: &[
                vk::BindGroupEntry { binding: 0, resource: vk::BindingResource::TextureView(&shadow_view) },
                vk::BindGroupEntry { binding: 1, resource: vk::BindingResource::Sampler(&shadow_sampler) },
                vk::BindGroupEntry{binding:2,resource:vk::BindingResource::TextureView(&portrait)},
                vk::BindGroupEntry{binding:3,resource:vk::BindingResource::Sampler(&linear)},
            ],
        });

        let scene_vertex = device.create_shader_module(vk::ShaderModuleDescriptor {
            label: Some("Desert vertex"),
            source: vk::ShaderSource::Glsl {
                shader: Cow::Borrowed(concat!(include_str!("shaders/frame.glsl"), "
", include_str!("shaders/desert.vert"))),
                stage: vk::naga::ShaderStage::Vertex,
                defines: Default::default(),
            },
        });
        let scene_fragment = device.create_shader_module(vk::ShaderModuleDescriptor {
            label: Some("Desert fragment"),
            source: vk::ShaderSource::Glsl {
                shader: Cow::Borrowed(concat!(include_str!("shaders/frame.glsl"), "
", include_str!("shaders/desert.frag"))),
                stage: vk::naga::ShaderStage::Fragment,
                defines: Default::default(),
            },
        });
        let overlay_shader = device.create_shader_module(vk::ShaderModuleDescriptor {
            label: Some("HUD shader"),
            source: vk::ShaderSource::Wgsl(Cow::Borrowed(include_str!("shaders/overlay.wgsl"))),
        });
        let pipelines = |name, group_layouts, vertex, vertex_entry, fragment, fragment_entry, buffers, depth_test:bool, glass:bool| {
            let color_target = [Some(vk::ColorTargetState { format, blend: (glass || !depth_test).then_some(vk::BlendState::ALPHA_BLENDING), write_mask: vk::ColorWrites::ALL })];
            let layout = device.create_pipeline_layout(&vk::PipelineLayoutDescriptor {
                label: Some(name), bind_group_layouts: group_layouts, push_constant_ranges: &[],
            });
            device.create_render_pipeline(&vk::RenderPipelineDescriptor {
                label: Some(name), layout: Some(&layout),
                vertex: vk::VertexState { module: vertex, entry_point: vertex_entry, compilation_options: Default::default(), buffers },
                fragment: Some(vk::FragmentState {
                    module: fragment, entry_point: fragment_entry, compilation_options: Default::default(), targets: &color_target,
                }),
                primitive: vk::PrimitiveState::default(),
                depth_stencil: Some(vk::DepthStencilState {
                    format: DEPTH_FORMAT, depth_write_enabled: depth_test && !glass,
                    depth_compare: if depth_test { vk::CompareFunction::LessEqual } else { vk::CompareFunction::Always },
                    stencil: Default::default(), bias: Default::default(),
                }),
                multisample: Default::default(), multiview: None,
            })
        };
        let scene_buffers = [vk::VertexBufferLayout {
            array_stride: size_of::<DrawVertex>() as u64, step_mode: vk::VertexStepMode::Vertex, attributes: &VERTEX_ATTRIBUTES,
        }];
        let world_layouts = [&frame_layout, &shadow_layout];
        let scene = pipelines("World pipeline", &world_layouts[..], &scene_vertex, "main", &scene_fragment, "main", &scene_buffers, true, false);
        let glass = pipelines("Greenhouse panes", &world_layouts[..], &scene_vertex, "main", &scene_fragment, "main", &scene_buffers, true, true);
        let overlay = pipelines("HUD pipeline", &[&overlay_layout][..], &overlay_shader, "full_screen",
            &overlay_shader, if format.is_srgb() { "draw_srgb" } else { "draw_unorm" }, &[], false, false);
        let shadow_shader = device.create_shader_module(vk::ShaderModuleDescriptor {
            label: Some("Sun shadow vertex"),
            source: vk::ShaderSource::Glsl {
                shader: Cow::Borrowed(concat!(include_str!("shaders/frame.glsl"), "\n", include_str!("shaders/shadow.vert"))),
                stage: vk::naga::ShaderStage::Vertex, defines: Default::default(),
            },
        });
        let layout = device.create_pipeline_layout(&vk::PipelineLayoutDescriptor {
            label: Some("Sun shadow pipeline layout"), bind_group_layouts: &[&frame_layout], push_constant_ranges: &[],
        });
        let shadow = device.create_render_pipeline(&vk::RenderPipelineDescriptor {
            label: Some("Sun shadow pipeline"), layout: Some(&layout),
            vertex: vk::VertexState { module: &shadow_shader, entry_point: "main",
                compilation_options: Default::default(), buffers: &scene_buffers },
            fragment: None, primitive: Default::default(),
            depth_stencil: Some(vk::DepthStencilState {
                format: DEPTH_FORMAT, depth_write_enabled: true, depth_compare: vk::CompareFunction::Less,
                stencil: Default::default(), bias: vk::DepthBiasState { constant: 2, slope_scale: 1.1, clamp: 0.0 },
            }),
            multisample: Default::default(), multiview: None,
        });
        Self { scene, glass, overlay, shadow, shadow_view, shadow_group, frame_buffer, frame_group, mirrors, overlay_layout }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    eye: [f32; 4],
    angles: [f32; 4],
    viewport: [f32; 4],
    train: [f32; 4],
    spotlight: [f32; 4],
    station_light: [f32; 4],
    tunnel: [f32; 4],
    lake: [f32; 4],
    weather: [f32; 4],
    light_cycle: [f32; 4],
    texture_origin: [f32; 4],
    graphics: [f32; 4],
    houses: [[f32; 4]; 3],
    ridges: [[f32; 4]; 16],
    journey: [f32;4],
    sky_weather: [f32;4],
    optics: [f32;4],
    weather_fx: [f32;4],
    grading: [f32;4],
}

impl Frame {
    fn new(game: &Game, scene: &Scene, config: &vk::SurfaceConfiguration, settings: crate::settings::Settings) -> Self {
        let [x, y, z] = scene.eye;
        let mut houses = [[10_000.0, 10_000.0, 0.0, 0.0]; 3];
        let mut nearby: Vec<_> = game.houses_near(z, settings.draw_distance()).collect();
        nearby.sort_by(|a,b| (a.z-z).abs().total_cmp(&(b.z-z).abs()));
        for (shadow, house) in houses.iter_mut().zip(nearby) {
            *shadow = [house.x + 2.0, house.z - 3.0, if house.kind()==crate::game::SiteKind::House { 1. } else { 0. }, 0.0];
        }
        let spotlight = game.spotlight().map_or([0.0; 4], |(x,z)| [x,z,1.0,0.0]);
        let station_light = game.stations_near(z, 115.0).find(|&station| game.station_open(station))
            .map_or([0.0; 4], |station| [station.x,station.z,1.0,0.0]);
        let tunnel = game.tunnel_near(z, settings.draw_distance()).map_or([0.0; 4],
            |tunnel| [tunnel.start, tunnel.end(), crate::route::Tunnel::HALF_WIDTH, 1.0]);
        let lake = crate::route::Lake::near(game.origin(), z, settings.draw_distance()).map_or([0.0; 4], |lake| {
            use crate::route::Lake;
            [Lake::X, lake.z, Lake::WIDTH, Lake::LENGTH]
        });
        let mut ridges = [[0.;4];16];
        let v=settings.video;
        if lake[2]>0. && v.reflections {
            for (i,r) in ridges.iter_mut().enumerate() {
                let row = crate::terrain::Row::new(game,(lake[1]/4.).round() as i32+(i%8) as i32*5-17);
                for k in 11..29 {
                    let [rx,h,rz] = row.vertex(if i<8 {-k} else {k});
                    if h/(rx-lake[0]).abs()>r[1]/(r[0]-lake[0]).abs().max(1.) {
                        *r=[rx,h,rz,row.rock];
                    }
                }
            }
        }
        Self {
            eye: [x,y,z,0.0], angles: scene.angles,
            viewport: [config.width as f32 * 0.5, config.height as f32 * 0.5, scene.focal, config.format.is_srgb() as u8 as f32],
            train: [game.train_x(), game.train, game.track_yaw(game.train), 0.0],
            spotlight, station_light, tunnel, lake, houses, ridges,
            journey: [game.origin().rem_euclid(2280) as f32,game.bridge(z),game.lit() as u8 as f32,game.motion_time],
            optics: [v.reflections,v.rays,v.puddles,v.vignette].map(|b|b as u8 as f32),
            weather_fx: [v.particles,v.drops,v.lightning,v.mist].map(|b|b as u8 as f32),
            grading: [v.brightness as f32/10.,v.contrast as f32/10.,v.saturation as f32/10.,v.grain as u8 as f32],
            sky_weather: [game.rain(),game.day_clock.min(160.-game.day_clock),game.sheltered() as u8 as f32,(if game.blood(){2.}else{0.})+(game.cab && game.aboard) as u8 as f32],
            weather: [game.storm(), game.storm_clock, game.grit, (game.biome(z)==4) as u8 as f32],
            light_cycle: [game.darkness(), game.shot_flash * 11.1, (!game.aboard) as u8 as f32, game.day_clock],
            texture_origin: [game.origin().rem_euclid(65_536) as f32, (1440+4560*(game.origin()+z.floor() as i64-1440+2280).div_euclid(4560)-game.origin()) as f32, game.powered.contains(&game.site(z).0) as u8 as f32, game.road.lamp as u8 as f32],
            graphics: [u8::from(settings.effects) as f32, u8::from(settings.shadows) as f32,
                settings.draw_distance(), (game.road.panel==1) as u8 as f32],
        }
    }
}

pub struct Renderer {
    surface: vk::Surface<'static>,
    device: vk::Device,
    queue: vk::Queue,
    adapter: String,
    config: vk::SurfaceConfiguration,
    program: Program,
    targets: FrameTargets,
    world_vertices: Vec<DrawVertex>,
    vertex_buffer: vk::Buffer,
    vertex_capacity: u64,
}

impl Renderer {
    /// The caller keeps the window alive until this renderer is dropped.
    pub unsafe fn new(instance_handle: Handle, window: Handle, width: u32, height: u32) -> Result<Self, String> {
        futures_lite::future::block_on(Self::initialize(instance_handle, window, width, height))
    }

    async fn initialize(instance_handle: Handle, window: Handle, width: u32, height: u32) -> Result<Self, String> {
        use raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
        let instance = vk::Instance::new(vk::InstanceDescriptor { backends: vk::Backends::VULKAN, ..Default::default() });
        let mut handle = Win32WindowHandle::new(NonZeroIsize::new(window as isize).ok_or("Нет окна игры.")?);
        handle.hinstance = NonZeroIsize::new(instance_handle as isize);
        let surface = unsafe {
            instance.create_surface_unsafe(vk::SurfaceTargetUnsafe::RawHandle {
                raw_window_handle: RawWindowHandle::Win32(handle),
                raw_display_handle: RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
            })
        }.map_err(|error| format!("Не удалось создать поверхность Vulkan: {error}"))?;
        let adapter = instance.request_adapter(&vk::RequestAdapterOptions {
            compatible_surface: Some(&surface), power_preference: vk::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
        }).await.ok_or("Видеокарта с рабочим драйвером Vulkan не найдена.")?;
        let info = adapter.get_info();
        if info.backend != vk::Backend::Vulkan { return Err("Драйвер Vulkan не найден.".into()); }
        let (device, queue) = adapter.request_device(&vk::DeviceDescriptor {
            label: Some("Desert Rail Vulkan device"), required_features: vk::Features::empty(),
            required_limits: vk::Limits::downlevel_defaults().using_resolution(adapter.limits()),
        }, None).await.map_err(|error| format!("Не удалось подключиться к Vulkan: {error}"))?;
        let mut config = surface.get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("Этот драйвер Vulkan не поддерживает вывод в окно.")?;
        config.present_mode = vk::PresentMode::Fifo;
        let caps = surface.get_capabilities(&adapter);
        config.format = [vk::TextureFormat::Bgra8Unorm, vk::TextureFormat::Bgra8UnormSrgb,
            vk::TextureFormat::Rgba8Unorm, vk::TextureFormat::Rgba8UnormSrgb]
            .into_iter().find(|format| caps.formats.contains(format))
            .ok_or("Поверхность Vulkan не поддерживает 8-битный цвет.")?;
        device.push_error_scope(vk::ErrorFilter::Validation);
        surface.configure(&device, &config);
        let program = Program::new(&device,&queue, config.format);
        if let Some(error) = device.pop_error_scope().await {
            return Err(format!("Не удалось настроить шейдеры Vulkan:\n{error}"));
        }
        let targets = FrameTargets::new(&device, &program.overlay_layout, extent(config.width, config.height))?;
        let vertex_capacity = 2 * 1024 * 1024;
        let vertex_buffer = buffer(&device, "World vertices", vertex_capacity,
            vk::BufferUsages::VERTEX | vk::BufferUsages::COPY_DST);
        Ok(Self { surface, device, queue, adapter: info.name, config, program, targets,
            world_vertices: Vec::with_capacity(32_768), vertex_buffer, vertex_capacity })
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if width == self.config.width && height == self.config.height { return Ok(()); }
        let limit = self.device.limits().max_texture_dimension_2d;
        if width > limit || height > limit { return Err("Размер окна превышает предел видеокарты.".into()); }
        self.targets = FrameTargets::new(&self.device, &self.program.overlay_layout, extent(width, height))?;
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        Ok(())
    }

    fn encode(&mut self, game: &Game, menu: &Ui, view: &vk::TextureView, encoder: &mut vk::CommandEncoder) {
        let size = extent(self.config.width, self.config.height);
        let mut scene = Scene::new(game, size.width, size.height, std::mem::take(&mut self.world_vertices));
        if let Some(time) = menu.village_scene && let Some((x, z)) = game.signal_village() {
            let t = (time / crate::story::ARRIVAL_LENGTH).clamp(0.0, 1.0);
            let dx = -30.0 + t * 13.0;
            let dz = -21.0 + t * 32.0;
            let height = 14.0 - t * 5.0;
            let (sy, cy) = (-dx).atan2(-dz).sin_cos();
            let (sp, cp) = (2.0_f32 - height).atan2(dx.hypot(dz)).sin_cos();
            scene.eye = [x + dx, height, z + dz];
            scene.angles = [sy, cy, sp, cp];
        } else if matches!(menu.page, Page::Title | Page::Intro) {
            let intro = menu.page == Page::Intro;
            let phase = (menu.intro_elapsed / crate::ui::INTRO_LENGTH).clamp(0.0, 1.0);
            let bearing: f32 = if intro { 0.84 + phase * 2.26 } else { 1.04+(menu.title_time*0.095).sin()*0.13 };
            let radius = if intro { 14.0 + phase * 4.0 } else { 16.0-(menu.title_time*0.13).sin()*0.65 };
            let (side, forward) = bearing.sin_cos();
            let x = game.train_x();
            let yaw = (-side).atan2(-forward) - if intro { 0.0 } else { 0.35 };
            let height = if intro { 3.2 + phase * 3.8 } else { 3.65 };
            let pitch = (2.1_f32 - height).atan2(radius);
            let (sin, cos) = yaw.sin_cos();
            let (pitch_sin, pitch_cos) = pitch.sin_cos();
            scene.eye = [x + side * radius, height, game.train + forward * radius];
            scene.angles = [sin, cos, pitch_sin, pitch_cos];
            if intro {
                let t=menu.intro_elapsed;
                if (35.0..51.0).contains(&t) || (125.0..132.0).contains(&t) {
                    let pull=if t<51. {(t-35.)*0.024}else{(t-125.)*0.08};
                    scene.eye=[x+0.31,2.95,game.train-1.82-pull];
                    scene.angles=[0.,1.,0.035,0.9993873];
                } else if (82.0..100.0).contains(&t) {
                    scene.eye=[x,0.76,game.train+6.+(t-82.)*0.21];
                    scene.angles=[0.,-1.,0.18,0.9836666];
                } else if (100.0..125.0).contains(&t) {
                    scene.eye=[x+1.08,3.22,game.train-2.37];
                    let yaw=-0.42+(t-100.)*0.02;
                    scene.angles=[yaw.sin(),yaw.cos(),-0.09,0.9959418];
                }
            }
        }
        if game.road.dream>0. && menu.page==Page::Playing && let Some((x,z))=game.signal_village(){
            let t=game.road.dream;
            scene.eye=[x-0.9*t,1.3,z+0.04*(15.*t).sin()];
            scene.angles=[1.,0.,0.,1.];
        }
        scene.vertices.clear();

        for [x,y] in [[-1.0,-1.0],[3.0,-1.0],[-1.0,3.0]] {
            let mut vertex = DrawVertex::new([x,y,0.0], [0.0,1.0,0.0], [0,0,0]);
            vertex.color[3] = 1.0;
            scene.vertices.push(vertex);
        }
        let [x, _, z] = scene.eye;
        let corners = [[x-600.0,0.0,z-600.0],[x-600.0,0.0,z+600.0],
            [x+600.0,0.0,z+600.0],[x+600.0,0.0,z-600.0]];
        for i in [0,1,2,0,2,3] {
            let mut ground = DrawVertex::new(corners[i], [0.0,1.0,0.0], [205,151,96]);
            ground.color[3] = -0.75;
            scene.vertices.push(ground);
        }
        if game.road.panel==1 {crate::render::inspect(&mut scene,game);}else{scenery(&mut scene, game, menu.settings.draw_distance());}
        if menu.page==Page::Playing && game.road.panel==0 && menu.village_scene.is_none(){
            scene.focal*=menu.settings.focal_scale();
        }
        let mut constants = Frame::new(game, &scene, &self.config, menu.settings);
        if game.road.dream>0. && menu.page==Page::Playing{constants.graphics[3]= -game.road.dream;}
        let opaque_count = scene.vertices.len() as u32;
        // Blend complete panes back to front after the train, vegetation and terrain.
        let distance = |pane: &[DrawVertex;6]| {
            (0..3).map(|i| ((pane[0].position[i]+pane[2].position[i])*0.5-scene.eye[i]).powi(2)).sum::<f32>()
        };
        scene.panes.sort_unstable_by(|a,b| distance(b).total_cmp(&distance(a)));
        scene.vertices.extend(scene.panes.into_iter().flatten());
        self.world_vertices = scene.vertices;
        let bytes = bytemuck::cast_slice(&self.world_vertices);
        if bytes.len() as u64 > self.vertex_capacity {
            self.vertex_capacity = (bytes.len() as u64).next_power_of_two();
            self.vertex_buffer = buffer(&self.device, "World vertices", self.vertex_capacity,
                vk::BufferUsages::VERTEX | vk::BufferUsages::COPY_DST);
        }
        self.queue.write_buffer(&self.vertex_buffer, 0, bytes);
        self.queue.write_buffer(&self.program.frame_buffer, 0, bytemuck::bytes_of(&constants));
        let pixels = self.targets.hud.rasterize(game, menu);
        self.queue.write_texture(
            self.targets.overlay_texture.as_image_copy(), pixels,
            vk::ImageDataLayout { offset: 0, bytes_per_row: Some(size.width * 4), rows_per_image: Some(size.height) }, size,
        );

        if menu.settings.shadows && game.darkness() < 0.98 {
            let mut shadows = encoder.begin_render_pass(&vk::RenderPassDescriptor {
                label: Some("Sun shadow pass"), color_attachments: &[],
                depth_stencil_attachment: Some(vk::RenderPassDepthStencilAttachment {
                    view: &self.program.shadow_view,
                    depth_ops: Some(vk::Operations { load: vk::LoadOp::Clear(1.0), store: vk::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None, occlusion_query_set: None,
            });
            shadows.set_pipeline(&self.program.shadow);
            shadows.set_bind_group(0, &self.program.frame_group, &[]);
            shadows.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            shadows.draw(3..opaque_count, 0..1);
        }

        let mut pass = encoder.begin_render_pass(&vk::RenderPassDescriptor {
            label: Some("Vulkan world and HUD"),
            color_attachments: &[Some(vk::RenderPassColorAttachment {
                view, resolve_target: None, ops: vk::Operations { load: vk::LoadOp::Clear(vk::Color::BLACK), store: vk::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(vk::RenderPassDepthStencilAttachment {
                view: &self.targets.depth,
                depth_ops: Some(vk::Operations { load: vk::LoadOp::Clear(1.0), store: vk::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None, occlusion_query_set: None,
        });
        pass.set_pipeline(&self.program.scene);
        pass.set_bind_group(0, &self.program.frame_group, &[]);
        pass.set_bind_group(1, &self.program.shadow_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.draw(0..opaque_count, 0..1);
        if opaque_count < self.world_vertices.len() as u32 {
            pass.set_pipeline(&self.program.glass);
            pass.draw(opaque_count..self.world_vertices.len() as u32, 0..1);
        }
        if menu.settings.video.mirrors && game.aboard && game.cab && menu.page==Page::Playing && game.road.panel==0 && game.road.dream<=0. && menu.village_scene.is_none() && size.width>=800 {
            drop(pass);
            pass=encoder.begin_render_pass(&vk::RenderPassDescriptor{
                label:Some("Cab mirrors"),
                color_attachments:&[Some(vk::RenderPassColorAttachment{view,resolve_target:None,ops:vk::Operations{load:vk::LoadOp::Load,store:vk::StoreOp::Store}})],
                depth_stencil_attachment:Some(vk::RenderPassDepthStencilAttachment{view:&self.targets.depth,depth_ops:Some(vk::Operations{load:vk::LoadOp::Clear(1.),store:vk::StoreOp::Discard}),stencil_ops:None}),
                timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.program.scene);
            pass.set_vertex_buffer(0,self.vertex_buffer.slice(..));
            pass.set_bind_group(1,&self.program.shadow_group,&[]);
            let width=(size.width/5) as f32;
            for (j,(buf,group)) in self.program.mirrors.iter().enumerate(){
                let sign=if j==0{-1.}else{1.};
                let mut frame=constants;
                let yaw=game.track_yaw(game.train);
                let (sn,cs)=yaw.sin_cos();
                frame.eye=[game.train_x()+2.55*sign*cs-2.*sn,3.55,game.train-2.*cs-2.55*sign*sn,1.];
                let (a,b)=(yaw+std::f32::consts::PI+sign*0.12).sin_cos();
                frame.angles=[a,b,-0.16,0.9871];
                frame.viewport[2]=frame.viewport[0]*1.37;
                self.queue.write_buffer(buf,0,bytemuck::bytes_of(&frame));
                let x=size.width as f32/2.+if j==0{-width-6.}else{6.};
                pass.set_viewport(x,12.,width,72.,0.,1.);
                pass.set_bind_group(0,group,&[]);
                pass.draw(0..opaque_count,0..1);
            }
            pass.set_viewport(0.,0.,size.width as f32,size.height as f32,0.,1.);
        }
        pass.set_pipeline(&self.program.overlay);
        pass.set_bind_group(0, &self.targets.overlay_group, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn draw(&mut self, width: u32, height: u32, game: &Game, menu: &Ui) -> Result<(), String> {
        if width == 0 || height == 0 { return Ok(()); }
        self.resize(width, height)?;
        let image = match self.surface.get_current_texture() {
            Ok(image) => image,
            Err(vk::SurfaceError::Timeout) => return Ok(()),
            Err(vk::SurfaceError::Lost | vk::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(vk::SurfaceError::OutOfMemory) => return Err("Vulkan исчерпал видеопамять.".into()),
        };
        let view = image.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode(game, menu, &view, &mut encoder);
        self.queue.submit([encoder.finish()]);
        image.present();
        Ok(())
    }

    fn sample(&mut self, game: &Game, ui: &Ui, points: &[(u32, u32)]) -> Result<Vec<[u8; 3]>, String> {
        let size = extent(self.config.width, self.config.height);
        let output = texture(&self.device, "Vulkan verification image", size, self.config.format,
            vk::TextureUsages::RENDER_ATTACHMENT | vk::TextureUsages::COPY_SRC);
        let view = output.create_view(&Default::default());
        let readback = buffer(&self.device, "Vulkan verification readback", points.len() as u64 * 256,
            vk::BufferUsages::COPY_DST | vk::BufferUsages::MAP_READ);
        let mut commands = self.device.create_command_encoder(&Default::default());
        self.encode(game, ui, &view, &mut commands);
        for (index, &(x, y)) in points.iter().enumerate() {
            commands.copy_texture_to_buffer(
                vk::ImageCopyTexture { origin: vk::Origin3d { x,y,z:0 }, ..output.as_image_copy() },
                vk::ImageCopyBuffer {
                    buffer: &readback, layout: vk::ImageDataLayout { offset: index as u64 * 256, bytes_per_row: None, rows_per_image: None },
                },
                extent(1,1),
            );
        }
        self.queue.submit([commands.finish()]);
        let slice = readback.slice(..);
        let (send, receive) = mpsc::channel();
        slice.map_async(vk::MapMode::Read, move |result| { let _ = send.send(result); });
        self.device.poll(vk::Maintain::Wait);
        receive.recv().map_err(|error| error.to_string())?.map_err(|error| error.to_string())?;
        let mapped = slice.get_mapped_range();
        let bgra = matches!(self.config.format, vk::TextureFormat::Bgra8Unorm | vk::TextureFormat::Bgra8UnormSrgb);
        Ok(mapped.chunks_exact(256).map(|p| if bgra { [p[2],p[1],p[0]] } else { [p[0],p[1],p[2]] }).collect())
    }

    pub fn verify(&mut self) -> Result<String, String> {
        let w = self.config.width;
        let h = self.config.height;
        if std::env::var_os("RAIL_UI_PREVIEW").is_some(){
            self.resize(1024,640)?;
            for (i,page) in [Page::Title,Page::Playing,Page::Craft,Page::Playing,Page::Playing,Page::Settings,Page::Playing,Page::Playing,Page::Title,Page::Pause,Page::Settings,Page::Settings,Page::Settings,Page::Settings,Page::SaveAs,Page::Settings,Page::Settings].into_iter().enumerate(){
                let mut g=Game::with_seed(11);let mut ui=Ui::playing();ui.open(page,&g);
                if (10..14).contains(&i){ui.apply(crate::ui::Choice::Tab((i-9).min(3)),&mut g,&crate::game::save::Slot::user());}
                if i==5{ui.settings.distance=3;}
                if i>=15{ui.apply(crate::ui::Choice::Video(i-14),&mut g,&crate::game::save::Slot::user());}
                if i==13{ui.apply(crate::ui::Choice::Group(1),&mut g,&crate::game::save::Slot::user());}
                if i==3{g.road.panel=1;} if i==4{g.road.panel=2;}
                if i==6{ui.help=true;}if i==7{g.interact();}if i==8{ui.direct=Some("26.10.2.12 123456".into());}
                let size=extent(1024,640);
                let image=texture(&self.device,"preview",size,self.config.format,vk::TextureUsages::RENDER_ATTACHMENT|vk::TextureUsages::COPY_SRC);
                let view=image.create_view(&Default::default());
                let buf=buffer(&self.device,"preview",1024*640*4,vk::BufferUsages::COPY_DST|vk::BufferUsages::MAP_READ);
                let mut cmd=self.device.create_command_encoder(&Default::default());
                self.encode(&g,&ui,&view,&mut cmd);
                cmd.copy_texture_to_buffer(image.as_image_copy(),vk::ImageCopyBuffer{buffer:&buf,layout:vk::ImageDataLayout{offset:0,bytes_per_row:Some(4096),rows_per_image:None}},size);
                self.queue.submit([cmd.finish()]);
                let slice=buf.slice(..);slice.map_async(vk::MapMode::Read,|r|r.unwrap());
                self.device.poll(vk::Maintain::Wait);
                std::fs::write(format!("target/menu{i}.raw"),&*slice.get_mapped_range()).map_err(|e|e.to_string())?;
            }
            self.resize(w,h)?;
        }
        let mut game = Game::with_seed(11);
        let playing = Ui::playing();
        self.draw(w, h, &game, &playing)?;
        let points = [(w*7/10,h/10),(w*3/4,h*3/4)];
        let day = self.sample(&game, &playing, &points)?;
        game.look(380.0, 0.0);
        let turn_point = [(w*3/10, h/10)];
        let turned = self.sample(&game, &playing, &turn_point)?[0];
        game.look(-380.0, 0.0);
        let straight = self.sample(&game, &playing, &turn_point)?[0];
        game.interact();
        let aim = self.sample(&game, &playing, &[(w/2,h/2)])?[0];
        let clear = self.sample(&game, &playing, &points)?;
        let mut dim=Ui::playing();
        dim.settings.video.brightness=5;
        let dimmed=self.sample(&game,&dim,&points)?;
        game.storm_clock = game.storm_eta() + 6.0;
        let storm = self.sample(&game, &playing, &points)?;
        let mut basic = Ui::playing();
        basic.settings.preset(0);

        let basic_storm = self.sample(&game, &basic, &points)?;
        game.storm_clock = 0.0;
        game.day_clock = 106.0;
        let night = self.sample(&game, &playing, &points)?;
        let mut menu = Ui::playing();
        menu.open(Page::Title, &game);
        let title = self.sample(&game, &menu, &[(12,h/2)])?[0];
        menu.open(Page::Intro, &game);
        let intro_points = [(w/2, 8), (w/2, h/2), (w*3/5, h*3/5)];
        let intro_start = self.sample(&game, &menu, &intro_points)?;
        menu.intro_elapsed = 6.0;
        let intro_later = self.sample(&game, &menu, &intro_points)?;
        menu.open(Page::Craft, &game);
        let craft = self.sample(&game, &menu, &[((w-740.min(w-40))/2 + 12,h/2)])?[0];
        let mut tunnel_game = Game::with_seed(11);
        let tunnel = tunnel_game.tunnel_near(800.0, 0.0).ok_or("Missing test tunnel")?;
        tunnel_game.aboard = false;
        tunnel_game.z = tunnel.blockage() - 28.0;
        tunnel_game.train = tunnel_game.z - 10.0;
        tunnel_game.yaw = 0.0;
        tunnel_game.pitch = 0.0;
        tunnel_game.wagons = vec![crate::route::Wagon::Spotlight];
        let tunnel_points = [(w/2-w/160, h*51/100), (w/2, h*52/100), (w/2+w/160, h*52/100)];
        let dark_tunnel = self.sample(&tunnel_game, &playing, &tunnel_points)?;
        tunnel_game.spotlight_on = true;
        let lit_tunnel = self.sample(&tunnel_game, &playing, &tunnel_points)?;
        let mut lake_game = Game::with_seed(11);
        let lake = crate::route::Lake::near(lake_game.origin(), 967.0, 3.0).ok_or("Missing test lake")?;
        lake_game.aboard = false;
        lake_game.x = -6.5;
        lake_game.z = lake.z;
        lake_game.yaw = -std::f32::consts::FRAC_PI_2;
        lake_game.pitch = -0.14;
        let water_points = [(w*48/100,h*51/100),(w*51/100,h*52/100),(w*53/100,h*54/100)];
        let first_water = self.sample(&lake_game, &playing, &water_points)?;
        lake_game.day_clock += 0.81;
        let next_water = self.sample(&lake_game, &playing, &water_points)?;
        let water_animates = first_water.iter().flatten().zip(next_water.iter().flatten())
            .any(|(&a, &b)| a.abs_diff(b) >= 3);
        let mut trip=Game::with_seed(11);
        trip.wagons.push(crate::route::Wagon::Greenhouse);
        trip.crops.insert(0,60.);
        trip.train=trip.bridge(1196.);
        trip.speed=19.;
        let exterior=self.sample(&trip,&playing,&points)?;
        trip.controls(13);
        let cab=self.sample(&trip,&playing,&points)?;
        trip.storm_clock=31.;
        let lightning=self.sample(&trip,&playing,&points)?;
        trip.controls(13);
        for z in [610.,1490.,2050.] {
            trip.train=z;
            self.sample(&trip,&playing,&points)?;
        }
        let brightness = |samples: &[[u8; 3]]| samples.iter().flatten().map(|&channel| u32::from(channel)).sum::<u32>();
        let close = |a: [u8; 3], b: [u8; 3]| a.into_iter().zip(b).all(|(a,b)| a.abs_diff(b) <= 2);
        if day[0][1] > 80 && day[1][0] > day[1][2] && night[0][0] + 30 < day[0][0]
            && turned != straight && storm != clear && close(aim, [244,247,246]) && title[0]<65 && title[2]<80 && close(craft, [19,29,39])
            && brightness(&lit_tunnel) > brightness(&dark_tunnel) + 180
            && clear!=dimmed && water_animates && basic_storm != storm && exterior!=cab && lightning!=cab
            && close(intro_start[0], [19,29,39]) && intro_start[1..] != intro_later[1..]
        {
            Ok(format!("Vulkan verified on {}: swapchain, camera, day/night, weather, HUD, title, intro, crafting, graphics settings, tunnel spotlight animated lake, bridge, cab, greenhouse, biomes and lightning", self.adapter))
        } else {
            Err(format!("Unexpected Vulkan frame: day {day:?}, night {night:?}, aim {aim:?}, title {title:?}, craft {craft:?}, dark tunnel {dark_tunnel:?}, lit tunnel {lit_tunnel:?}, lake {first_water:?} -> {next_water:?}"))
        }
    }
}
