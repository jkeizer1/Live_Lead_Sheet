//! The GPU side: picks the graphics adapter, configures the window's
//! surface, and draws frames. Knows nothing about windows or the operating
//! system; it is handed a wgpu surface.

use crate::block_on::block_on;
use crate::canvas::Frame;
use crate::error::RenderError;
use crate::glyph_atlas::GlyphAtlas;
use crate::glyph_pipeline::GlyphPipeline;
use crate::line_pipeline::LinePipeline;
use crate::theme;

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    configuration: wgpu::SurfaceConfiguration,
    /// The format frames are drawn in: always an sRGB one, so the colours,
    /// given in linear light (`screen_theme::srgb`), are encoded back to the
    /// sRGB values chosen. The surface's own format, or its sRGB view.
    render_format: wgpu::TextureFormat,
    line_pipeline: LinePipeline,
    glyph_pipeline: GlyphPipeline,
    /// The same two, for the layer drawn on top (menus and dialogs).
    overlay_line_pipeline: LinePipeline,
    overlay_glyph_pipeline: GlyphPipeline,
    /// The same two, for the top layer (the message list).
    top_line_pipeline: LinePipeline,
    top_glyph_pipeline: GlyphPipeline,
    adapter_summary: String,
}

impl Renderer {
    /// Chooses the high-performance adapter that can draw to `surface`,
    /// starts it, configures the surface for a window of the given size, and
    /// uploads the glyph atlas.
    ///
    /// # Errors
    ///
    /// When no adapter can draw to the surface, the adapter will not start,
    /// or the surface cannot be configured at that size.
    pub fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        width_pixels: u32,
        height_pixels: u32,
        atlas: &GlyphAtlas,
    ) -> Result<Renderer, RenderError> {
        let adapter: wgpu::Adapter =
            block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..wgpu::RequestAdapterOptions::default()
            }))
            .map_err(|source| RenderError::NoAdapter { source })?;
        let info: wgpu::AdapterInfo = adapter.get_info();
        let (device, queue): (wgpu::Device, wgpu::Queue) = block_on(
            adapter.request_device(&wgpu::DeviceDescriptor::default()),
        )
        .map_err(|source| RenderError::NoDevice {
            adapter_name: info.name.clone(),
            source,
        })?;
        let Some(mut configuration): Option<wgpu::SurfaceConfiguration> =
            surface.get_default_config(&adapter, width_pixels, height_pixels)
        else {
            return Err(RenderError::SurfaceUnsupported {
                adapter_name: info.name,
                width_pixels,
                height_pixels,
            });
        };
        // The default can be Immediate (no wait for the screen), which would
        // redraw thousands of times a second. Fifo waits for the screen's
        // refresh and is the one mode every Vulkan driver must offer.
        configuration.present_mode = wgpu::PresentMode::Fifo;
        // Every colour is given in linear light, so frames must be drawn in
        // an sRGB format, which encodes linear light back to the sRGB
        // values chosen. The default format may be a plain one (Bgra8Unorm
        // on some Vulkan drivers): written to it, linear values show darker
        // and greyer than chosen. Prefer an sRGB format the surface offers;
        // else draw through an sRGB view of the plain one.
        let render_format: wgpu::TextureFormat = if configuration.format.is_srgb() {
            configuration.format
        } else if let Some(srgb) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(wgpu::TextureFormat::is_srgb)
        {
            configuration.format = srgb;
            srgb
        } else {
            let view_format: wgpu::TextureFormat = configuration.format.add_srgb_suffix();
            configuration.view_formats = vec![view_format];
            view_format
        };
        surface.configure(&device, &configuration);
        let adapter_summary: String = format!(
            "{} ({:?}, {:?}), surface format {:?}, drawn as {:?}, present mode {:?}",
            info.name,
            info.backend,
            info.device_type,
            configuration.format,
            render_format,
            configuration.present_mode
        );
        let line_pipeline: LinePipeline = LinePipeline::new(&device, render_format);
        let glyph_pipeline: GlyphPipeline =
            GlyphPipeline::new(&device, &queue, render_format, atlas);
        let overlay_line_pipeline: LinePipeline = LinePipeline::new(&device, render_format);
        let overlay_glyph_pipeline: GlyphPipeline =
            GlyphPipeline::new(&device, &queue, render_format, atlas);
        let top_line_pipeline: LinePipeline = LinePipeline::new(&device, render_format);
        let top_glyph_pipeline: GlyphPipeline =
            GlyphPipeline::new(&device, &queue, render_format, atlas);
        Ok(Renderer {
            surface,
            device,
            queue,
            configuration,
            render_format,
            line_pipeline,
            glyph_pipeline,
            overlay_line_pipeline,
            overlay_glyph_pipeline,
            top_line_pipeline,
            top_glyph_pipeline,
            adapter_summary,
        })
    }

    /// Which adapter and surface settings were chosen, for the start-up line.
    #[must_use]
    pub fn adapter_summary(&self) -> &str {
        &self.adapter_summary
    }

    /// Follows the window's new size. A zero size (the window is minimised)
    /// is ignored: wgpu cannot configure a surface of zero pixels.
    pub fn resize(&mut self, width_pixels: u32, height_pixels: u32) {
        if width_pixels == 0 || height_pixels == 0 {
            return;
        }
        self.configuration.width = width_pixels;
        self.configuration.height = height_pixels;
        self.surface.configure(&self.device, &self.configuration);
    }

    /// Draws one frame: the background, the lines, then the
    /// glyphs on top, then the overlay layer's lines and glyphs, then the
    /// top layer's.
    ///
    /// # Errors
    ///
    /// When the surface is lost or the driver rejects the frame. A frame
    /// that simply cannot be drawn now (window hidden, surface out of date)
    /// is skipped, and the next call tries again.
    pub fn draw_frame(&mut self, frame: &Frame) -> Result<(), RenderError> {
        // Window sizes are far below 2^24, so the conversion to f32 is exact.
        #[allow(clippy::cast_precision_loss)]
        let (width_pixels, height_pixels): (f32, f32) = (
            self.configuration.width as f32,
            self.configuration.height as f32,
        );
        self.glyph_pipeline
            .prepare(&self.queue, width_pixels, height_pixels, &frame.glyphs)?;
        self.line_pipeline.prepare(
            &self.queue,
            self.configuration.width,
            self.configuration.height,
            &frame.lines,
        )?;
        self.overlay_glyph_pipeline.prepare(
            &self.queue,
            width_pixels,
            height_pixels,
            &frame.overlay_glyphs,
        )?;
        self.overlay_line_pipeline.prepare(
            &self.queue,
            self.configuration.width,
            self.configuration.height,
            &frame.overlay_lines,
        )?;
        self.top_glyph_pipeline.prepare(
            &self.queue,
            width_pixels,
            height_pixels,
            &frame.top_glyphs,
        )?;
        self.top_line_pipeline.prepare(
            &self.queue,
            self.configuration.width,
            self.configuration.height,
            &frame.top_lines,
        )?;
        let surface_texture: wgpu::SurfaceTexture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                // Drawable, but the surface no longer matches the window:
                // draw this frame, then reconfigure for the next.
                self.draw_to(&texture);
                self.queue.present(texture);
                self.surface.configure(&self.device, &self.configuration);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.configuration);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => return Err(RenderError::SurfaceLost),
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderError::SurfaceRejectedFrame);
            }
        };
        self.draw_to(&surface_texture);
        self.queue.present(surface_texture);
        Ok(())
    }

    fn draw_to(&self, surface_texture: &wgpu::SurfaceTexture) {
        let view: wgpu::TextureView =
            surface_texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor {
                    format: Some(self.render_format),
                    ..wgpu::TextureViewDescriptor::default()
                });
        let mut encoder: wgpu::CommandEncoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass: wgpu::RenderPass<'_> =
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("background"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(theme::BACKGROUND),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..wgpu::RenderPassDescriptor::default()
                });
            self.line_pipeline.draw(&mut pass);
            self.glyph_pipeline.draw(&mut pass);
            self.overlay_line_pipeline.draw(&mut pass);
            self.overlay_glyph_pipeline.draw(&mut pass);
            self.top_line_pipeline.draw(&mut pass);
            self.top_glyph_pipeline.draw(&mut pass);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
    }
}
