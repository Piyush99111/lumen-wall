//! DX12-only procedural wallpapers. All rendering is driven by the daemon.
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use win_desktop::Layer;
use windows::{
    core::{Error, Interface, Result},
    Win32::Foundation::{E_FAIL, E_INVALIDARG},
};

pub const DEFAULT_SHADER: &str = include_str!("drift.wgsl");

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub render_scale: f32,
    pub idle_fps: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            render_scale: 0.75,
            idle_fps: 24,
        }
    }
}
impl Settings {
    pub fn validate(self) -> Result<Self> {
        if !(self.render_scale > 0.0
            && self.render_scale <= 1.0
            && (1..=240).contains(&self.idle_fps))
        {
            return Err(Error::new(
                E_INVALIDARG,
                "Expected 0 < scale <= 1 and 1..=240 fps",
            ));
        }
        Ok(self)
    }
    fn dimensions(self, (w, h): (u32, u32)) -> (u32, u32) {
        let scaled = |n| ((n as f32 * self.render_scale).round() as u32).max(1);
        (scaled(w), scaled(h))
    }
}
fn failure(e: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, e.to_string())
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    queue: wgpu::Queue,
    device: wgpu::Device,
    config: wgpu::SurfaceConfiguration,
    error: Arc<OnceLock<String>>,
    layer: Layer,
    start: Instant,
    next: Instant,
    period: Duration,
}

impl Renderer {
    pub fn new(layer: Layer, settings: Settings, wgsl: &str) -> Result<Self> {
        let (width, height) = settings.validate()?.dimensions(layer.size());
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..Default::default()
        });
        // SAFETY: the pointer belongs to a live IDCompositionVisual. wgpu takes
        // a COM reference and the surface drops before the owning layer.
        let surface = unsafe {
            instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(
                    layer.visual().as_raw(),
                ))
                .map_err(failure)?
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .map_err(failure)?;
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return Err(failure("A hardware DX12 adapter is required"));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(failure)?;
        let error = Arc::new(OnceLock::new());
        let report = error.clone();
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            let _ = report.set(e.to_string());
        }));
        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| failure("No DX12 composition format"))?;
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);
        if let Some(e) = error.get() {
            return Err(failure(e));
        }
        layer.commit(width, height)?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wallpaper"),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        if let Some(e) = error.get() {
            return Err(failure(e));
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(16),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(config.format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        if let Some(e) = error.get() {
            return Err(failure(e));
        }
        let start = Instant::now();
        Ok(Self {
            surface,
            pipeline,
            group,
            uniforms,
            queue,
            device,
            config,
            error,
            layer,
            start,
            next: start,
            period: Duration::from_secs_f64(1.0 / settings.idle_fps as f64),
        })
    }

    pub fn alive(&self) -> bool {
        self.layer.alive()
    }
    pub fn deadline(&self) -> Instant {
        self.next
    }

    pub fn draw(&mut self) -> Result<()> {
        if let Some(e) = self.error.get() {
            return Err(failure(e));
        }
        let now = Instant::now();
        if now < self.next {
            return Ok(());
        }
        self.next = (self.next + self.period).max(now + self.period / 2);
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return self.layer.commit(self.config.width, self.config.height);
            }
            Err(e) => return Err(failure(e)),
        };
        let mut bytes = [0u8; 16];
        for (dst, x) in bytes.as_chunks_mut::<4>().0.iter_mut().zip([
            self.start.elapsed().as_secs_f32(),
            self.config.width as f32,
            self.config.height as f32,
            0.0,
        ]) {
            dst.copy_from_slice(&x.to_le_bytes());
        }
        self.queue.write_buffer(&self.uniforms, 0, &bytes);
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_and_input_validation() {
        let mut cfg = Settings::default();
        assert_eq!(cfg.dimensions((1920, 1080)), (1440, 810));
        assert_eq!(cfg.idle_fps, 24);
        cfg.render_scale = f32::NAN;
        assert!(cfg.validate().is_err());
        cfg.render_scale = 1.0;
        cfg.idle_fps = 0;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn builtin_shader_validates() {
        let module = naga::front::wgsl::parse_str(DEFAULT_SHADER).expect("WGSL syntax");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("WGSL validation");
    }
}
