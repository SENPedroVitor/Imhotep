use std::fmt;
use std::sync::Mutex;

use iced::widget::shader::{self, Viewport};
use iced::Rectangle;
use vello::wgpu;
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions};

use crate::scene::{build_vello_scene, OverlayState};
use crate::CanvasProps;

const BLIT_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0)
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 2.0),
        vec2<f32>(2.0, 0.0),
        vec2<f32>(0.0, 0.0)
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(src_tex, src_sampler, in.uv);
}
"#;

pub struct VelloCanvasPrimitive {
    pub props: CanvasProps,
    pub overlay: OverlayState,
}

impl fmt::Debug for VelloCanvasPrimitive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VelloCanvasPrimitive")
            .field("nodes", &self.props.document.nodes.len())
            .finish()
    }
}

pub struct VelloCanvasPipeline {
    vello: Mutex<Renderer>,
    blit_pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    target_texture: Option<wgpu::Texture>,
    target_view: Option<wgpu::TextureView>,
    bind_group: Option<wgpu::BindGroup>,
    width: u32,
    height: u32,
}

impl shader::Pipeline for VelloCanvasPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let cpu = std::env::var("IMHOTEP_VELLO_CPU").as_deref() == Ok("1");
        let trace = std::env::var_os("IMHOTEP_TRACE_STARTUP").is_some();
        if trace {
            eprintln!("Imhotep: preparing Vello (CPU stages: {cpu})");
        }
        let vello = Renderer::new(
            device,
            RendererOptions {
                use_cpu: cpu,
                antialiasing_support: AaSupport::area_only(),
                ..Default::default()
            },
        )
        .expect("Falha ao inicializar Vello GPU Renderer");

        if trace {
            eprintln!("Imhotep: Vello ready");
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("imhotep-vello-blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("imhotep-vello-blit-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("imhotep-vello-blit-layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("imhotep-vello-blit-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("imhotep-vello-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            vello: Mutex::new(vello),
            blit_pipeline,
            bind_group_layout,
            sampler,
            target_texture: None,
            target_view: None,
            bind_group: None,
            width: 0,
            height: 0,
        }
    }
}

impl VelloCanvasPipeline {
    fn ensure_target(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.width == width && self.height == height && self.target_view.is_some() {
            return;
        }
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("imhotep-vello-target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("imhotep-vello-blit-bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.target_texture = Some(tex);
        self.target_view = Some(view);
        self.bind_group = Some(bg);
        self.width = width;
        self.height = height;
    }
}

impl shader::Primitive for VelloCanvasPrimitive {
    type Pipeline = VelloCanvasPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let sf = viewport.scale_factor();
        let phys_w = ((bounds.width * sf).ceil() as u32).max(1);
        let phys_h = ((bounds.height * sf).ceil() as u32).max(1);
        pipeline.ensure_target(device, phys_w, phys_h);

        let scene = build_vello_scene(
            &self.props,
            &self.overlay,
            bounds.width as f64,
            bounds.height as f64,
            sf as f64,
        );

        let base_color = if self.props.dark_canvas {
            vello::peniko::Color::from_rgba8(20, 20, 23, 255)
        } else {
            vello::peniko::Color::from_rgba8(240, 240, 238, 255)
        };

        if let Some(view) = pipeline.target_view.as_ref() {
            if let Ok(mut renderer) = pipeline.vello.lock() {
                let _ = renderer.render_to_texture(
                    device,
                    queue,
                    &scene,
                    view,
                    &RenderParams {
                        base_color,
                        width: phys_w,
                        height: phys_h,
                        antialiasing_method: AaConfig::Area,
                    },
                );
            }
        }
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some(bg) = pipeline.bind_group.as_ref() {
            render_pass.set_pipeline(&pipeline.blit_pipeline);
            render_pass.set_bind_group(0, bg, &[]);
            render_pass.draw(0..3, 0..1);
        }
        true
    }
}
