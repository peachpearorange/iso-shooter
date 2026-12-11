//! wgpu renderer: scene at low res -> whole-number upscale with sub-texel
//! offset and the HUD on top. The low-res size follows the window (see `fit`).

use crate::camera::Frame;
use crate::game::Draw;
use crate::models::MeshStore;
use crate::palette as pal;
use crate::tuning::*;
use glam::{IVec2, UVec2, Vec2};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

const MAX_DRAWS: u64 = 4096;
const COLOR_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DrawData {
    model: [[f32; 4]; 4],
    params: [f32; 4],
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    to_linear: bool,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    globals: wgpu::Buffer,
    draws: wgpu::Buffer,
    blit_params: wgpu::Buffer,
    scene_pipe: wgpu::RenderPipeline,
    blit_pipe: wgpu::RenderPipeline,
    scene_bg: wgpu::BindGroup,
    targets: Targets,
}

/// Everything sized by the low-res image, rebuilt when the window resizes.
struct Targets {
    size: UVec2,
    hud_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    low_view: wgpu::TextureView,
    blit_bg: wgpu::BindGroup,
}

fn targets(device: &wgpu::Device, blit_pipe: &wgpu::RenderPipeline, blit_params: &wgpu::Buffer, size: UVec2) -> Targets {
    let (lw, lh) = (size.x + 2 * MARGIN, size.y + 2 * MARGIN);
    let target = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let view = |t: wgpu::Texture| t.create_view(&Default::default());
    let depth_view = view(low_texture(device, lw, lh, DEPTH_FMT, wgpu::TextureUsages::RENDER_ATTACHMENT));
    let low_view = view(low_texture(device, lw, lh, COLOR_FMT, target));
    let hud_tex = low_texture(device, size.x, size.y, COLOR_FMT, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    let blit_bg = bind_group(
        device,
        blit_pipe,
        &[
            wgpu::BindingResource::TextureView(&low_view),
            wgpu::BindingResource::TextureView(&hud_tex.create_view(&Default::default())),
            blit_params.as_entire_binding(),
        ],
    );
    Targets { size, hud_tex, depth_view, low_view, blit_bg }
}

fn low_texture(device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn mesh_buffers(device: &wgpu::Device, meshes: &MeshStore) -> (wgpu::Buffer, wgpu::Buffer) {
    let buf = |contents, usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage });
    (
        buf(bytemuck::cast_slice(&meshes.verts), wgpu::BufferUsages::VERTEX),
        buf(bytemuck::cast_slice(&meshes.indices), wgpu::BufferUsages::INDEX),
    )
}

fn fullscreen_pipeline(device: &wgpu::Device, src: &str, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn bind_group(device: &wgpu::Device, pipe: &wgpu::RenderPipeline, res: &[wgpu::BindingResource]) -> wgpu::BindGroup {
    let entries: Vec<_> = res
        .iter()
        .enumerate()
        .map(|(i, r)| wgpu::BindGroupEntry { binding: i as u32, resource: r.clone() })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &entries })
}

/// For a window of w x h pixels: the low-res image size, the top-left of
/// its upscaled image in window pixels, and the whole-number scale. The
/// scale is the largest that still shows LOW_W x LOW_H; the image is then
/// grown (to even sizes) until it covers the window, and centred.
pub fn fit(w: u32, h: u32) -> (UVec2, Vec2, f32) {
    let scale = (w / LOW_W).min(h / LOW_H).max(1);
    let even = |n: u32| n.div_ceil(scale).next_multiple_of(2);
    let size = UVec2::new(even(w), even(h));
    let origin = (IVec2::new(w as i32, h as i32) - (size * scale).as_ivec2()) / 2;
    (size, origin.as_vec2(), scale as f32)
}

impl Renderer {
    pub fn new(window: Arc<Window>, meshes: &MeshStore) -> Renderer {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .expect("device");

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| !f.has_srgb_suffix()).unwrap_or(caps.formats[0]);
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).expect("config");
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        let (vbuf, ibuf) = mesh_buffers(&device, meshes);
        let uniform = |size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let globals = uniform(128);
        let blit_params = uniform(64);
        let draws = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: MAX_DRAWS * std::mem::size_of::<DrawData>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let scene_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/scene.wgsl").into()),
        });
        let scene_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &scene_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<crate::mesh::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32, 4 => Uint32],
                }), Some(wgpu::VertexBufferLayout {
                    // one instance per draw: model matrix columns, then params
                    array_stride: std::mem::size_of::<DrawData>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FMT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &scene_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FMT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let blit_pipe = fullscreen_pipeline(&device, include_str!("shaders/blit.wgsl"), format);

        let scene_bg = bind_group(&device, &scene_pipe, &[globals.as_entire_binding()]);
        let targets = targets(&device, &blit_pipe, &blit_params, fit(config.width, config.height).0);

        Renderer {
            surface,
            device,
            queue,
            config,
            to_linear: format.has_srgb_suffix(),
            vbuf,
            ibuf,
            globals,
            draws,
            blit_params,
            scene_pipe,
            blit_pipe,
            scene_bg,
            targets,
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
            let size = fit(w, h).0;
            if size != self.targets.size {
                self.targets = targets(&self.device, &self.blit_pipe, &self.blit_params, size);
            }
        }
    }

    /// Upload the mesh store again after meshes were added to it.
    pub fn upload(&mut self, meshes: &MeshStore) {
        (self.vbuf, self.ibuf) = mesh_buffers(&self.device, meshes);
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn render(&mut self, frame: &Frame, draws: &[Draw], hud: &[u8], star_scroll: f32) {
        let surface_tex = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            _ => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
        };

        let l = glam::Vec3::from(LIGHT_DIR).normalize();
        let mut g = frame.view_proj.to_cols_array().to_vec();
        g.extend([l.x, l.y, l.z, 0.0]);
        g.extend([BAND_THRESHOLDS[0], BAND_THRESHOLDS[1], AMBIENT, 0.0]);
        g.extend([BAND_LEVELS[0], BAND_LEVELS[1], BAND_LEVELS[2], 0.0]);
        g.extend([LOWER_FLOOR_DARKEN, LOWER_FLOOR_DESATURATE, 0.0, 0.0]);
        self.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&g));

        let data: Vec<DrawData> = draws
            .iter()
            .take(MAX_DRAWS as usize)
            .map(|d| DrawData { model: d.model.to_cols_array_2d(), params: [d.depth, d.unlit as u32 as f32, d.flash as u32 as f32, 0.0] })
            .collect();
        self.queue.write_buffer(&self.draws, 0, bytemuck::cast_slice(&data));

        let (size, origin, scale) = fit(self.config.width, self.config.height);
        let t = &self.targets;
        let bp = [
            origin.x, origin.y, scale, self.to_linear as u32 as f32, frame.frac.x, frame.frac.y, size.x as f32, size.y as f32,
            pal::SPACE[0], pal::SPACE[1], pal::SPACE[2], star_scroll, pal::STAR[0], pal::STAR[1], pal::STAR[2], STAR_DENSITY,
        ];
        self.queue.write_buffer(&self.blit_params, 0, bytemuck::cast_slice(&bp));

        self.queue.write_texture(
            t.hud_tex.as_image_copy(),
            hud,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.size.x * 4), rows_per_image: None },
            wgpu::Extent3d { width: t.size.x, height: t.size.y, depth_or_array_layers: 1 },
        );

        let mut enc = self.device.create_command_encoder(&Default::default());
        let attach = |view, clear: [f32; 3], alpha: f64| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: clear[0] as f64, g: clear[1] as f64, b: clear[2] as f64, a: alpha }),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[attach(&t.low_view, pal::SPACE, 0.0)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.scene_pipe);
            pass.set_bind_group(0, &self.scene_bg, &[]);
            pass.set_vertex_buffer(0, self.vbuf.slice(..));
            pass.set_vertex_buffer(1, self.draws.slice(..));
            pass.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint32);
            for (i, d) in draws.iter().take(data.len()).enumerate() {
                let (m, i) = (d.mesh, i as u32);
                pass.draw_indexed(m.first_index..m.first_index + m.index_count, m.base_vertex, i..i + 1);
            }
        }
        let surface_view = surface_tex.texture.create_view(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[attach(&surface_view, [0.0; 3], 1.0)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit_pipe);
            pass.set_bind_group(0, &t.blit_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(surface_tex);
    }
}
