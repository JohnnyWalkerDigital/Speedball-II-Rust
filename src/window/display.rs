//! The GPU side of the window: the game's frame uploaded as a texture each
//! frame and drawn, through the CRT look or plain, into the middle of the
//! window with black around it.

use std::sync::{Arc, Mutex};

use super::crt::{Crt, Look};
use super::oranges::soften;
use super::plain::Plain;

use crate::graphics::Canvas;
use crate::menu::ui::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// What librashader would like from the device, as far as the GPU has it.
const WANTED_FEATURES: wgpu::Features = wgpu::Features::ADDRESS_MODE_CLAMP_TO_BORDER
    .union(wgpu::Features::PIPELINE_CACHE)
    .union(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
    .union(wgpu::Features::FLOAT32_FILTERABLE);

/// The frame's format: a `0xAARRGGBB` pixel is these bytes on a
/// little-endian machine.
const FRAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// Draws frames into textures: the window's, or any other.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The first GPU error since it was last looked at. wgpu reports them
    /// here rather than to the call that caused them (some come from the
    /// threads librashader compiles on), and would otherwise panic.
    gpu_error: Arc<Mutex<Option<String>>>,
    frame: wgpu::Texture,
    pixels: Vec<u32>,
    /// How much to soften the oranges and reds under the CRT look, 0 to 1.
    soften_oranges: f32,
    plain: Plain,
    crt: Option<Crt>,
    frame_count: usize,
}

impl Renderer {
    /// A device on `adapter`, drawing into `format`, through `look` (or
    /// plain, without).
    pub fn new(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        look: Option<Look>,
        soften_oranges: f32,
    ) -> Result<Self, String> {
        let mut limits = wgpu::Limits::default();
        limits.max_inter_stage_shader_variables = adapter.limits().max_inter_stage_shader_variables;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("speedball2"),
            required_features: adapter.features() & WANTED_FEATURES,
            required_limits: limits,
            ..Default::default()
        }))
        .map_err(|error| error.to_string())?;
        let gpu_error = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&gpu_error);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
            slot.get_or_insert_with(|| error.to_string());
        }));
        let frame = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frame"),
            size: wgpu::Extent3d {
                width: SCREEN_WIDTH as u32,
                height: SCREEN_HEIGHT as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FRAME_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let plain = Plain::new(&device, format);
        let cache = device.features().contains(wgpu::Features::PIPELINE_CACHE);
        let crt = look.map(|look| Crt::new(look, adapter.get_info(), cache));
        Ok(Self {
            device,
            queue,
            gpu_error,
            frame,
            pixels: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT],
            soften_oranges,
            plain,
            crt,
            frame_count: 0,
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Draws `canvas` into the middle of `target` (`size` pixels), black
    /// around it, and submits it.
    pub fn render(
        &mut self,
        canvas: &Canvas,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) {
        self.upload(canvas);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        clear(&mut encoder, target);
        let crt_on = self.crt.is_some();
        let viewport = picture(size, crt_on);
        if let Some(crt) = &mut self.crt {
            let drawn = crt.draw(
                &self.device,
                &self.queue,
                &mut encoder,
                &self.frame,
                target,
                format,
                viewport,
                self.frame_count,
            );
            if let Err(error) = drawn.and_then(|()| self.take_gpu_error()) {
                eprintln!("CRT look off: {error}");
                self.crt = None;
                // Start the frame again without whatever the CRT recorded.
                encoder = self
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("frame"),
                    });
                clear(&mut encoder, target);
            }
        }
        if self.crt.is_none() {
            let view = self
                .frame
                .create_view(&wgpu::TextureViewDescriptor::default());
            let viewport = picture(size, false);
            self.plain
                .draw(&self.device, &mut encoder, &view, target, viewport);
        }
        self.queue.submit([encoder.finish()]);
        self.frame_count += 1;
        if let Err(error) = self.take_gpu_error() {
            if self.crt.take().is_some() {
                eprintln!("CRT look off: {error}");
            } else {
                eprintln!("display: {error}");
            }
        }
    }

    fn take_gpu_error(&self) -> Result<(), String> {
        let mut slot = self.gpu_error.lock().unwrap_or_else(|e| e.into_inner());
        slot.take().map_or(Ok(()), Err)
    }

    fn upload(&mut self, canvas: &Canvas) {
        // The canvas leaves alpha alone; the shaders should see it opaque.
        for (out, &pixel) in self.pixels.iter_mut().zip(canvas.pixels()) {
            let pixel = if self.crt.is_some() {
                soften(pixel, self.soften_oranges)
            } else {
                pixel
            };
            *out = pixel | 0xFF00_0000;
        }
        let bytes: Vec<u8> = self.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
        self.queue.write_texture(
            self.frame.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SCREEN_WIDTH as u32 * 4),
                rows_per_image: Some(SCREEN_HEIGHT as u32),
            },
            self.frame.size(),
        );
    }
}

fn clear(encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

/// Where the picture goes in a target `size` pixels: as large as fits,
/// centred, with square pixels (as on a PAL monitor). Plain pixels keep to
/// whole multiples so they stay even; the CRT look can use any size.
/// Returns x, y, width and height.
pub fn picture(size: (u32, u32), any_scale: bool) -> [f32; 4] {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let (frame_width, frame_height) = (SCREEN_WIDTH as f32, SCREEN_HEIGHT as f32);
    let mut scale = (width / frame_width).min(height / frame_height);
    if !any_scale && scale >= 1.0 {
        scale = scale.floor();
    }
    let (w, h) = (
        (frame_width * scale).floor(),
        (frame_height * scale).floor(),
    );
    [
        ((width - w) / 2.0).floor(),
        ((height - h) / 2.0).floor(),
        w.max(1.0),
        h.max(1.0),
    ]
}

/// Tells a Mac that the window's colours are sRGB. `wgpu` leaves that
/// unsaid, and a Mac then shows them as the screen's own, which on a
/// wide-gamut screen makes them too strong, reds and oranges most of all.
/// Configuring the surface forgets it.
#[cfg(target_os = "macos")]
fn declare_srgb(surface: &wgpu::Surface) {
    use objc2_core_graphics::{kCGColorSpaceSRGB, CGColorSpace};
    // SAFETY: the surface is not destroyed through the handle, and the name
    // is one of the system's constants.
    let (surface, name) = unsafe { (surface.as_hal::<wgpu::hal::api::Metal>(), kCGColorSpaceSRGB) };
    if let Some(surface) = surface {
        let srgb = CGColorSpace::with_name(Some(name));
        surface.render_layer().lock().setColorspace(srgb.as_deref());
    }
}

/// A window's surface with its renderer.
pub struct Display {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

impl Display {
    pub fn new(
        window: Arc<winit::window::Window>,
        look: Option<Look>,
        soften_oranges: f32,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let size = window.inner_size();
        let surface = instance
            .create_surface(window)
            .map_err(|error| error.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|error| error.to_string())?;
        let capabilities = surface.get_capabilities(&adapter);
        // The shaders, and the plain picture, write the colours as they
        // should be shown: no conversion on the way out.
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .unwrap_or(capabilities.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities.alpha_modes[0],
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: vec![],
        };
        let renderer = Renderer::new(&adapter, format, look, soften_oranges)?;
        let display = Self {
            surface,
            config,
            renderer,
        };
        display.configure();
        Ok(display)
    }

    fn configure(&self) {
        self.surface.configure(self.renderer.device(), &self.config);
        #[cfg(target_os = "macos")]
        declare_srgb(&self.surface);
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.configure();
    }

    /// Shows `canvas`. A frame the surface can't take (hidden, or being
    /// resized) is skipped.
    pub fn show(&mut self, canvas: &Canvas) {
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.configure();
                return;
            }
            _ => return,
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let size = (self.config.width, self.config.height);
        self.renderer
            .render(canvas, &view, self.config.format, size);
        self.renderer.queue().present(texture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_fills_the_window_centred() {
        // A 4x window, exactly.
        assert_eq!(picture((1280, 800), true), [0.0, 0.0, 1280.0, 800.0]);
        // Wider: black either side.
        assert_eq!(picture((1600, 800), true), [160.0, 0.0, 1280.0, 800.0]);
        // Taller: black above and below.
        assert_eq!(picture((1280, 1000), true), [0.0, 100.0, 1280.0, 800.0]);
    }

    #[test]
    fn plain_pixels_keep_to_whole_multiples() {
        assert_eq!(picture((1000, 700), false), [20.0, 50.0, 960.0, 600.0]);
        assert_eq!(picture((1000, 700), true), [0.0, 37.0, 1000.0, 625.0]);
        // Smaller than the frame: shrink rather than crop.
        assert_eq!(picture((160, 100), false), [0.0, 0.0, 160.0, 100.0]);
    }

    /// Renders a test card through both CRT looks offscreen, at a size for
    /// each mask, and checks they come out lit and different. With
    /// `SPEEDBALL_FRAMES_DIR` set, saves each as a BMP to look at; with
    /// `SPEEDBALL_FRAME` set to a BMP the other tests saved, renders that.
    #[test]
    #[ignore = "needs a GPU"]
    fn the_crt_look_renders_offscreen() {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect("a GPU adapter");
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let canvas = test_card();
        for size in [(1280, 800), (2560, 1600)] {
            let [rf, rgb] = [("rf", Look::Rf), ("rgb", Look::Rgb)].map(|(name, look)| {
                let mut renderer = Renderer::new(&adapter, format, Some(look), 0.4).unwrap();
                let target = renderer.device().create_texture(&wgpu::TextureDescriptor {
                    label: Some("target"),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let view = target.create_view(&Default::default());
                // A few frames, for the looks that remember the last ones.
                for _ in 0..8 {
                    renderer.render(&canvas, &view, format, size);
                }
                assert!(renderer.crt.is_some(), "the CRT look fell back to plain");
                let pixels = read_back(&renderer, &target, size);
                let lit = pixels.iter().filter(|&&p| p & 0xFF_FFFF != 0).count();
                assert!(lit > pixels.len() / 4, "{name}: only {lit} pixels lit");
                if let Ok(dir) = std::env::var("SPEEDBALL_FRAMES_DIR") {
                    let mut image = Canvas::new(size.0 as usize, size.1 as usize);
                    image.pixels_mut().copy_from_slice(&pixels);
                    let path =
                        std::path::Path::new(&dir).join(format!("crt_{name}_{}.bmp", size.1));
                    std::fs::write(path, crate::simulation_tests::bmp(&image)).unwrap();
                }
                pixels
            });
            assert!(rf != rgb, "RF and RGB look the same");
        }
    }

    fn test_card() -> Canvas {
        let mut canvas = Canvas::new(SCREEN_WIDTH, SCREEN_HEIGHT);
        let saved = std::env::var("SPEEDBALL_FRAME").map(|path| std::fs::read(path).unwrap());
        for (i, pixel) in canvas.pixels_mut().iter_mut().enumerate() {
            if let Ok(bmp) = &saved {
                let b = &bmp[54 + i * 4..][..4];
                *pixel = u32::from_le_bytes([b[0], b[1], b[2], 0]);
                continue;
            }
            let (x, y) = (i % SCREEN_WIDTH, i / SCREEN_WIDTH);
            // Colour bars, and white every eighth row.
            let bar = [0xFF0000, 0x00FF00, 0x0000FF, 0xFFFFFF][x * 4 / SCREEN_WIDTH];
            *pixel = if y % 8 == 0 { 0xFFFFFF } else { bar };
        }
        canvas
    }

    /// The pixels of a `Bgra8Unorm` texture, as `0x00RRGGBB`.
    fn read_back(renderer: &Renderer, texture: &wgpu::Texture, size: (u32, u32)) -> Vec<u32> {
        let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = renderer.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(row * size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = renderer
            .device()
            .create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(size.1),
                },
            },
            texture.size(),
        );
        renderer.queue().submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| result.unwrap());
        renderer
            .device()
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let data = slice.get_mapped_range().expect("mapped");
        let mut pixels = Vec::with_capacity((size.0 * size.1) as usize);
        for y in 0..size.1 as usize {
            let line = &data[y * row as usize..][..size.0 as usize * 4];
            pixels.extend(
                line.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes([b[0], b[1], b[2], 0])),
            );
        }
        pixels
    }
}
