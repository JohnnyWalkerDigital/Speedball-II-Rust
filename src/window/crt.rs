//! The CRT look: a PAL television, as many Amigas were played on. It is
//! guest.r's `crt-guest-advanced-pal` with settings for the game, run by
//! librashader. The shaders are in `shaders/`, laid out as in libretro's
//! slang-shaders, with the game's presets (`tv-*.slangp`) beside them. Any
//! other preset can be used instead.

use std::path::{Path, PathBuf};

use librashader::presets::ShaderFeatures;
use librashader::runtime::wgpu::{FilterChain, FilterChainOptions, WgpuOutputView};
use librashader::runtime::{Size, Viewport};

/// From this many lines of picture, the television's mask is drawn twice
/// the size, to be as visible as it is on smaller screens.
const LARGE_MASK_FROM_HEIGHT: u32 = 1600;

/// How the game looks, other than plain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    /// A television fed through the aerial socket: soft, colours bleeding.
    Rf,
    /// The same television fed by SCART: clean.
    Rgb,
    /// Any `.slangp` preset.
    Preset(PathBuf),
}

impl Look {
    /// The preset for a picture `height` physical pixels high.
    fn preset(&self, height: u32) -> PathBuf {
        let large = height >= LARGE_MASK_FROM_HEIGHT;
        let name = match (self, large) {
            (Look::Rf, false) => "tv-rf.slangp",
            (Look::Rf, true) => "tv-rf-4k.slangp",
            (Look::Rgb, false) => "tv-rgb.slangp",
            (Look::Rgb, true) => "tv-rgb-4k.slangp",
            (Look::Preset(path), _) => return path.clone(),
        };
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("shaders")
            .join(name)
    }
}

/// A look's filter chains, each loaded when first needed.
pub struct Crt {
    look: Look,
    options: FilterChainOptions,
    chains: Vec<(PathBuf, FilterChain)>,
}

impl Crt {
    /// `cache`: keep the compiled shaders between runs, which needs the
    /// device's pipeline cache (Metal has none).
    pub fn new(look: Look, adapter: wgpu::AdapterInfo, cache: bool) -> Self {
        Self {
            look,
            options: FilterChainOptions {
                enable_cache: cache,
                adapter_info: Some(adapter),
                ..Default::default()
            },
            chains: Vec::new(),
        }
    }

    /// The chain for a picture `height` pixels high.
    fn chain(
        &mut self,
        height: u32,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<&mut FilterChain, String> {
        let preset = self.look.preset(height);
        let index = match self.chains.iter().position(|(path, _)| *path == preset) {
            Some(index) => index,
            None => {
                let chain = FilterChain::load_from_path(
                    &preset,
                    ShaderFeatures::NONE,
                    device,
                    queue,
                    Some(&self.options),
                )
                .map_err(|error| format!("{}: {error}", preset.display()))?;
                self.chains.push((preset, chain));
                self.chains.len() - 1
            }
        };
        Ok(&mut self.chains[index].1)
    }

    /// Records the passes that draw `input` over `viewport` (x, y, width,
    /// height) of `target`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        input: &wgpu::Texture,
        target: &wgpu::TextureView,
        target_format: wgpu::TextureFormat,
        viewport: [f32; 4],
        frame_count: usize,
    ) -> Result<(), String> {
        let [x, y, width, height] = viewport;
        let chain = self.chain(height as u32, device, queue)?;
        let size = Size::new(width as u32, height as u32);
        let viewport = Viewport {
            x,
            y,
            mvp: None,
            output: WgpuOutputView::new_from_raw(target, size, target_format),
            size,
        };
        chain
            .frame(input, &viewport, encoder, frame_count, None)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tall_pictures_get_the_large_mask() {
        for look in [Look::Rf, Look::Rgb] {
            let name = |height| look.preset(height).display().to_string();
            assert!(!name(1080).ends_with("-4k.slangp"));
            assert!(name(1600).ends_with("-4k.slangp"));
            for height in [1080, 1600] {
                assert!(look.preset(height).is_file(), "{}", name(height));
            }
        }
        let own = Look::Preset("my.slangp".into());
        assert_eq!(own.preset(800), own.preset(2160));
    }
}
