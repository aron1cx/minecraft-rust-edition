use anyhow::{Context, Result};
use std::sync::Arc;
use std::time::Instant;
use voxel::Mesh;
use winit::dpi::PhysicalSize;
use winit::window::Window;

pub mod camera;
pub mod timing;

pub use camera::{
    Camera, CameraMode, DEFAULT_FOV_DEGREES, EYE_HEIGHT, MAX_PITCH_RADIANS, lerp_camera,
};
pub use timing::FrameTimingCounters;

/// GPU renderer for the client window.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    depth_view: wgpu::TextureView,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    camera: Camera,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    timing: FrameTimingCounters,
    gpu_timing: Option<GpuTiming>,
    size: PhysicalSize<u32>,
}

struct GpuTiming {
    query_set: wgpu::QuerySet,
    resolve_buffer: wgpu::Buffer,
    readback_buffer: wgpu::Buffer,
    timestamp_period_ns: f32,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Result<Self> {
        Self::new_with_timing(window, false).await
    }

    pub async fn new_with_timing(window: Arc<Window>, timing_enabled: bool) -> Result<Self> {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window)
            .context("failed to create wgpu surface")?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .context("no suitable GPU adapter found")?;

        let adapter_features = adapter.features();
        let want_gpu_timing =
            timing_enabled && adapter_features.contains(wgpu::Features::TIMESTAMP_QUERY);
        let mut required_features = wgpu::Features::empty();
        if want_gpu_timing {
            required_features |= wgpu::Features::TIMESTAMP_QUERY;
        }

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("mre-device"),
                required_features,
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                trace: wgpu::Trace::Off,
            })
            .await
            .context("failed to create GPU device")?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(caps.formats[0]);
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };
        let alpha_mode = caps.alpha_modes[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let camera = Camera::new(config.width as f32 / config.height as f32);
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera-uniform"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("camera-bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera-bg"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let depth_view = create_depth_view(&device, &config);

        let mesh = voxel::unit_cube();
        let (vertex_buffer, index_buffer, index_count) =
            create_mesh_buffers(&device, &queue, &mesh);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cube-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cube-pipeline-layout"),
            bind_group_layouts: &[&camera_bind_group_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cube-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[vertex_layout()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let gpu_timing = if want_gpu_timing {
            Some(GpuTiming {
                query_set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("frame-timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
                resolve_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("timestamp-resolve"),
                    size: 16,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                readback_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("timestamp-readback"),
                    size: 16,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                timestamp_period_ns: queue.get_timestamp_period(),
            })
        } else {
            None
        };

        let renderer = Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            depth_view,
            camera_buffer,
            camera_bind_group,
            camera,
            vertex_buffer,
            index_buffer,
            index_count,
            timing: FrameTimingCounters::new(timing_enabled, 120),
            gpu_timing,
            size,
        };
        renderer.write_camera();
        if timing_enabled && renderer.gpu_timing.is_none() {
            tracing::info!("frame timing enabled (CPU only; GPU timestamp query unsupported)");
        } else if timing_enabled {
            tracing::info!("frame timing enabled (CPU + GPU timestamps)");
        }
        Ok(renderer)
    }

    pub fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width == 0 || new_size.height == 0 {
            return;
        }
        self.size = new_size;
        self.config.width = new_size.width;
        self.config.height = new_size.height;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = create_depth_view(&self.device, &self.config);
        self.camera.aspect = new_size.width as f32 / new_size.height as f32;
        self.write_camera();
    }

    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = camera;
        self.camera.aspect = self.config.width as f32 / self.config.height.max(1) as f32;
        self.write_camera();
    }

    pub fn camera(&self) -> Camera {
        self.camera
    }

    pub fn set_mesh(&mut self, mesh: &Mesh) {
        let (vertex_buffer, index_buffer, index_count) =
            create_mesh_buffers(&self.device, &self.queue, mesh);
        self.vertex_buffer = vertex_buffer;
        self.index_buffer = index_buffer;
        self.index_count = index_count;
    }

    fn write_camera(&self) {
        let vp = self.camera.view_projection_matrix();
        let bytes = bytemuck_matrix(&vp);
        self.queue.write_buffer(&self.camera_buffer, 0, &bytes);
    }

    pub fn render(&mut self) -> Result<()> {
        if self.size.width == 0 || self.size.height == 0 {
            return Ok(());
        }
        let cpu_start = Instant::now();

        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                self.depth_view = create_depth_view(&self.device, &self.config);
                return Ok(());
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(wgpu::SurfaceError::OutOfMemory) => {
                anyhow::bail!("GPU surface out of memory")
            }
            Err(wgpu::SurfaceError::Other) => {
                anyhow::bail!("unidentified surface error")
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("render-encoder"),
            });
        if let Some(gt) = &self.gpu_timing {
            encoder.write_timestamp(&gt.query_set, 0);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cube-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.07,
                            g: 0.09,
                            b: 0.14,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }
        if let Some(gt) = &self.gpu_timing {
            encoder.write_timestamp(&gt.query_set, 1);
            encoder.resolve_query_set(&gt.query_set, 0..2, &gt.resolve_buffer, 0);
            encoder.copy_buffer_to_buffer(&gt.resolve_buffer, 0, &gt.readback_buffer, 0, 16);
        }

        self.queue.submit(Some(encoder.finish()));
        frame.present();

        let cpu_ms = cpu_start.elapsed().as_secs_f64() * 1000.0;
        self.timing.record_cpu_ms(cpu_ms);
        self.read_gpu_timing();
        if self.timing.should_log() {
            tracing::info!("frame_timing {}", self.timing);
        }
        Ok(())
    }

    fn read_gpu_timing(&mut self) {
        let Some(gt) = &self.gpu_timing else {
            return;
        };
        let slice = gt.readback_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        if rx.recv().ok().and_then(Result::ok).is_some() {
            let data = slice.get_mapped_range();
            let mut buf = [0u8; 16];
            buf.copy_from_slice(&data[..16]);
            drop(data);
            gt.readback_buffer.unmap();
            let start = u64::from_le_bytes(buf[0..8].try_into().unwrap());
            let end = u64::from_le_bytes(buf[8..16].try_into().unwrap());
            if end > start {
                let gpu_ms = (end - start) as f64 * (gt.timestamp_period_ns as f64) / 1_000_000.0;
                self.timing.record_gpu_ms(gpu_ms);
            }
        } else {
            // Mapping failed; leave counters as CPU-only for this frame.
        }
    }
}

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

fn create_depth_view(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth-texture"),
        size: wgpu::Extent3d {
            width: config.width.max(1),
            height: config.height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_mesh_buffers(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mesh: &Mesh,
) -> (wgpu::Buffer, wgpu::Buffer, u32) {
    let vertex_bytes = mesh.vertex_bytes();
    let index_bytes = mesh.index_bytes();
    let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("mesh-vertices"),
        size: vertex_bytes.len() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("mesh-indices"),
        size: index_bytes.len() as u64,
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&vertex_buffer, 0, &vertex_bytes);
    queue.write_buffer(&index_buffer, 0, &index_bytes);
    (vertex_buffer, index_buffer, mesh.indices.len() as u32)
}

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 4] = [
        wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 12,
            shader_location: 1,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 24,
            shader_location: 2,
            format: wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset: 32,
            shader_location: 3,
            format: wgpu::VertexFormat::Float32,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: 36,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRS,
    }
}

fn bytemuck_matrix(m: &[[f32; 4]; 4]) -> [u8; 64] {
    let mut out = [0u8; 64];
    let mut i = 0;
    for col in m {
        for v in col {
            let bytes = v.to_ne_bytes();
            out[i..i + 4].copy_from_slice(&bytes);
            i += 4;
        }
    }
    out
}

const SHADER: &str = r#"
struct Camera {
    vp: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> camera: Camera;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) light: vec2<f32>,
    @location(3) ao: f32,
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) light: vec2<f32>,
    @location(2) ao: f32,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.pos = camera.vp * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    out.light = in.light;
    out.ao = in.ao;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Simple deterministic lighting: sky/block combine and modulate color.
    let sky = clamp(in.light.x, 0.0, 1.0);
    let block = clamp(in.light.y, 0.0, 1.0);
    let light = max(sky * 0.9, block);
    let shade = clamp((0.2 + 0.8 * light) * clamp(in.ao, 0.0, 1.0), 0.0, 1.0);
    return vec4<f32>(in.color * shade, 1.0);
}
"#;
#[cfg(test)]
mod tests {
    use super::{SHADER, vertex_layout};

    #[test]
    fn shader_has_entry_points() {
        assert!(SHADER.contains("fn vs_main"));
        assert!(SHADER.contains("fn fs_main"));
    }

    #[test]
    fn vertex_layout_matches_voxel_mesh() {
        let layout = vertex_layout();
        assert_eq!(layout.array_stride, 36);
        assert_eq!(layout.attributes.len(), 4);
        assert_eq!(layout.attributes[0].offset, 0);
        assert_eq!(layout.attributes[1].offset, 12);
        assert_eq!(layout.attributes[2].offset, 24);
        assert_eq!(layout.attributes[3].offset, 32);
    }
}
